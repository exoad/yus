use std::collections::HashMap;

use super::lexer::{lex, LexError, Token, TokenKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub namespaces: Vec<Namespace>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Namespace {
    pub name: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub fields: HashMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    String(String),
    Number(i64),
    Null,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for ParseError {}

impl From<LexError> for ParseError {
    fn from(e: LexError) -> Self {
        Self {
            line: e.line,
            col: e.col,
            message: e.message,
        }
    }
}

const FIELD_KEYS: &[&str] = &["cmd", "hotkey", "mnemonic"];

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

pub fn parse(source: &str) -> Result<Document, ParseError> {
    if is_v2_source(source) {
        parse_v2(source)
    } else if is_legacy_inline_source(source) {
        parse_legacy_inline(source)
    } else {
        parse_kv_blocks(source)
    }
}

fn is_legacy_inline_source(source: &str) -> bool {
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        if trimmed.contains('<') || trimmed.contains("[[") {
            return true;
        }
        let indent = line.len() - trimmed.len();
        if indent == 4 {
            if let Ok((_, tail)) = split_first_token(trimmed, 1, 1) {
                if !tail.is_empty() {
                    return true;
                }
            }
        }
        if indent == 8
            && !(trimmed.starts_with("alias ")
                || trimmed.starts_with("cmd ")
                || trimmed.starts_with("hotkey "))
        {
            return true;
        }
    }
    false
}

fn is_v2_source(source: &str) -> bool {
    source.contains('{') || source.contains('=')
}

fn parse_v2(source: &str) -> Result<Document, ParseError> {
    let tokens = lex(source)?;
    let mut p = Parser { tokens, pos: 0 };
    let mut namespaces = Vec::new();
    while !matches!(p.peek().kind, TokenKind::Eof) {
        namespaces.push(p.parse_namespace()?);
    }
    Ok(Document { namespaces })
}

struct SourceLine {
    indent: usize,
    content: String,
    line: usize,
    col: usize,
}

struct EntryBuilder {
    name: String,
    fields: HashMap<String, Value>,
    line: usize,
    col: usize,
}

fn parse_kv_blocks(source: &str) -> Result<Document, ParseError> {
    let lines = collect_source_lines(source)?;
    let mut namespaces = Vec::new();
    let mut current_ns: Option<(String, Vec<Entry>)> = None;
    let mut current_entry: Option<EntryBuilder> = None;

    let mut idx = 0;
    while idx < lines.len() {
        let sl = &lines[idx];
        match sl.indent {
            0 => {
                if let Some(entry) = current_entry.take() {
                    push_entry(&mut current_ns, finalize_entry(entry)?)?;
                }
                if let Some((name, entries)) = current_ns.take() {
                    namespaces.push(Namespace { name, entries });
                }
                let name = parse_name(&sl.content, sl.line, sl.col)?;
                current_ns = Some((name, Vec::new()));
            }
            4 => {
                if let Some(entry) = current_entry.take() {
                    push_entry(&mut current_ns, finalize_entry(entry)?)?;
                }
                if current_ns.is_none() {
                    return Err(ParseError {
                        line: sl.line,
                        col: sl.col,
                        message: "entry must appear inside a namespace".into(),
                    });
                }
                let name = parse_name(&sl.content, sl.line, sl.col)?;
                if lines.get(idx + 1).map(|l| l.indent) == Some(8) {
                    current_entry = Some(EntryBuilder {
                        name,
                        fields: HashMap::new(),
                        line: sl.line,
                        col: sl.col,
                    });
                } else {
                    let mut fields = HashMap::new();
                    fields.insert("cmd".into(), Value::String(name.clone()));
                    validate_entry_fields(&name, &fields, sl.line, sl.col)?;
                    push_entry(&mut current_ns, Entry { name, fields })?;
                }
            }
            8 => {
                let Some(entry) = current_entry.as_mut() else {
                    return Err(ParseError {
                        line: sl.line,
                        col: sl.col,
                        message: "property must appear inside an entry".into(),
                    });
                };
                let (key, value) = parse_property_line(&sl.content, sl.line, sl.col)?;
                apply_property(entry, &key, value, sl.line, sl.col)?;
            }
            other => {
                return Err(ParseError {
                    line: sl.line,
                    col: sl.col,
                    message: format!("invalid indent {other} (expected 0, 4, or 8 spaces)"),
                });
            }
        }
        idx += 1;
    }

    if let Some(entry) = current_entry.take() {
        push_entry(&mut current_ns, finalize_entry(entry)?)?;
    }
    if let Some((name, entries)) = current_ns.take() {
        namespaces.push(Namespace { name, entries });
    }

    Ok(Document { namespaces })
}

fn parse_property_line(
    content: &str,
    line: usize,
    col: usize,
) -> Result<(String, String), ParseError> {
    let (key, tail) = split_first_token(content, line, col)?;
    match key.as_str() {
        "alias" | "cmd" | "hotkey" => {}
        other => {
            return Err(ParseError {
                line,
                col,
                message: format!(
                    "unknown property '{other}' (expected alias, cmd, or hotkey)"
                ),
            });
        }
    }
    let value = tail.trim();
    if value.is_empty() {
        return Err(ParseError {
            line,
            col,
            message: format!("property '{key}' requires a value"),
        });
    }
    let parsed = if key == "hotkey" {
        parse_hotkey_value(value, line, col)?
    } else {
        parse_cmd_value(value, line, col)?
    };
    Ok((key, parsed))
}

fn apply_property(
    entry: &mut EntryBuilder,
    key: &str,
    value: String,
    line: usize,
    col: usize,
) -> Result<(), ParseError> {
    let field_key = match key {
        "alias" => "mnemonic",
        "cmd" => "cmd",
        "hotkey" => "hotkey",
        _ => unreachable!(),
    };
    if entry.fields.contains_key(field_key) {
        return Err(ParseError {
            line,
            col,
            message: format!("duplicate property '{key}' in entry '{}'", entry.name),
        });
    }
    entry
        .fields
        .insert(field_key.into(), Value::String(value));
    Ok(())
}

fn parse_legacy_inline(source: &str) -> Result<Document, ParseError> {
    let lines = collect_source_lines(source)?;
    let mut namespaces = Vec::new();
    let mut current_ns: Option<(String, Vec<Entry>)> = None;
    let mut current_entry: Option<EntryBuilder> = None;

    let mut idx = 0;
    while idx < lines.len() {
        let sl = &lines[idx];
        match sl.indent {
            0 => {
                if let Some(entry) = current_entry.take() {
                    push_entry(&mut current_ns, finalize_entry(entry)?)?;
                }
                if let Some((name, entries)) = current_ns.take() {
                    namespaces.push(Namespace { name, entries });
                }
                let name = parse_name(&sl.content, sl.line, sl.col)?;
                current_ns = Some((name, Vec::new()));
            }
            4 => {
                if let Some(entry) = current_entry.take() {
                    push_entry(&mut current_ns, finalize_entry(entry)?)?;
                }
                if current_ns.is_none() {
                    return Err(ParseError {
                        line: sl.line,
                        col: sl.col,
                        message: "entry must appear inside a namespace".into(),
                    });
                }
                let (name, tail) = split_first_token(&sl.content, sl.line, sl.col)?;
                if tail.is_empty() {
                    let next_indent = lines.get(idx + 1).map(|l| l.indent);
                    if next_indent == Some(8) {
                        current_entry = Some(EntryBuilder {
                            name,
                            fields: HashMap::new(),
                            line: sl.line,
                            col: sl.col,
                        });
                    } else {
                        let mut fields = HashMap::new();
                        fields.insert("cmd".into(), Value::String(name.clone()));
                        validate_entry_fields(&name, &fields, sl.line, sl.col)?;
                        push_entry(
                            &mut current_ns,
                            Entry {
                                name,
                                fields,
                            },
                        )?;
                    }
                } else if tail.starts_with("hotkey ") {
                    let hotkey = parse_hotkey_value(
                        tail["hotkey ".len()..].trim(),
                        sl.line,
                        sl.col,
                    )?;
                    let fields = build_fields(
                        &name,
                        EntryProps {
                            mnemonic: None,
                            cmd: None,
                            hotkey: Some(hotkey),
                        },
                    );
                    validate_entry_fields(&name, &fields, sl.line, sl.col)?;
                    push_entry(&mut current_ns, Entry { name, fields })?;
                } else {
                    let props = parse_entry_tail(&tail, &name, sl.line, sl.col)?;
                    let next_indent = lines.get(idx + 1).map(|l| l.indent);
                    if props.cmd.is_none() && next_indent == Some(8) {
                        let mut fields = HashMap::new();
                        if let Some(m) = props.mnemonic.clone() {
                            if m != name {
                                fields.insert("mnemonic".into(), Value::String(m));
                            }
                        }
                        if let Some(h) = props.hotkey {
                            fields.insert("hotkey".into(), Value::String(h));
                        }
                        current_entry = Some(EntryBuilder {
                            name,
                            fields,
                            line: sl.line,
                            col: sl.col,
                        });
                    } else {
                        let fields = build_fields(&name, props);
                        validate_entry_fields(&name, &fields, sl.line, sl.col)?;
                        push_entry(&mut current_ns, Entry { name, fields })?;
                    }
                }
            }
            8 => {
                let Some(entry) = current_entry.as_mut() else {
                    return Err(ParseError {
                        line: sl.line,
                        col: sl.col,
                        message: "cmd/hotkey must appear inside an entry".into(),
                    });
                };
                if sl.content.starts_with("hotkey ") {
                    let rest = sl.content["hotkey ".len()..].trim();
                    if entry.fields.contains_key("hotkey") {
                        return Err(ParseError {
                            line: sl.line,
                            col: sl.col,
                            message: format!("duplicate hotkey in entry '{}'", entry.name),
                        });
                    }
                    let hotkey = parse_hotkey_value(rest, sl.line, sl.col)?;
                    entry
                        .fields
                        .insert("hotkey".into(), Value::String(hotkey));
                } else {
                    if entry.fields.contains_key("cmd") {
                        return Err(ParseError {
                            line: sl.line,
                            col: sl.col,
                            message: format!("duplicate cmd in entry '{}'", entry.name),
                        });
                    }
                    let cmd = parse_block_cmd_line(&sl.content, sl.line, sl.col)?;
                    entry.fields.insert("cmd".into(), Value::String(cmd));
                }
            }
            other => {
                return Err(ParseError {
                    line: sl.line,
                    col: sl.col,
                    message: format!("invalid indent {other} (expected 0, 4, or 8 spaces)"),
                });
            }
        }
        idx += 1;
    }

    if let Some(entry) = current_entry.take() {
        push_entry(&mut current_ns, finalize_entry(entry)?)?;
    }
    if let Some((name, entries)) = current_ns.take() {
        namespaces.push(Namespace { name, entries });
    }

    Ok(Document { namespaces })
}

fn collect_source_lines(source: &str) -> Result<Vec<SourceLine>, ParseError> {
    let mut out = Vec::new();
    for (i, raw) in source.lines().enumerate() {
        let line = i + 1;
        let trimmed_start = raw.trim_start();
        if trimmed_start.is_empty() || trimmed_start.starts_with("//") {
            continue;
        }
        let indent = raw.len() - trimmed_start.len();
        if indent % 4 != 0 {
            return Err(ParseError {
                line,
                col: 1,
                message: format!("indent must be a multiple of 4 spaces, got {indent}"),
            });
        }
        if raw[..indent].contains('\t') {
            return Err(ParseError {
                line,
                col: 1,
                message: "tabs are not allowed for indentation".into(),
            });
        }
        out.push(SourceLine {
            indent,
            content: trimmed_start.to_string(),
            line,
            col: indent + 1,
        });
    }
    Ok(out)
}

fn parse_name(content: &str, line: usize, col: usize) -> Result<String, ParseError> {
    let (name, tail) = split_first_token(content, line, col)?;
    if !tail.is_empty() {
        return Err(ParseError {
            line,
            col,
            message: format!("expected single identifier, got '{content}'"),
        });
    }
    Ok(name)
}

fn split_first_token(content: &str, line: usize, col: usize) -> Result<(String, String), ParseError> {
    let bytes = content.as_bytes();
    if bytes.is_empty() {
        return Err(ParseError {
            line,
            col,
            message: "expected name".into(),
        });
    }
    if !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_') {
        return Err(ParseError {
            line,
            col,
            message: format!("invalid identifier in '{content}'"),
        });
    }
    let mut i = 1usize;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-')
    {
        i += 1;
    }
    let name = content[..i].to_string();
    if !is_ident(&name) {
        return Err(ParseError {
            line,
            col,
            message: format!("invalid identifier '{name}'"),
        });
    }
    let tail = content[i..].trim_start().to_string();
    Ok((name, tail))
}

struct EntryProps {
    mnemonic: Option<String>,
    cmd: Option<String>,
    hotkey: Option<String>,
}

fn build_fields(name: &str, props: EntryProps) -> HashMap<String, Value> {
    let mut fields = HashMap::new();
    let cmd = props.cmd.unwrap_or_else(|| name.to_string());
    fields.insert("cmd".into(), Value::String(cmd));
    if let Some(m) = props.mnemonic {
        if m != name {
            fields.insert("mnemonic".into(), Value::String(m));
        }
    }
    if let Some(h) = props.hotkey {
        fields.insert("hotkey".into(), Value::String(h));
    }
    fields
}

fn parse_entry_tail(
    tail: &str,
    _entry_name: &str,
    line: usize,
    col: usize,
) -> Result<EntryProps, ParseError> {
    let (rest, hotkey) = split_hotkey_suffix(tail, line, col)?;
    let mut remaining = rest;
    let mut mnemonic = None;
    let mut cmd = None;

    if remaining.starts_with('<') {
        let (alias, rest2) = parse_angle_mnemonic(&remaining, line, col)?;
        mnemonic = Some(alias);
        remaining = rest2.trim().to_string();
    }

    if remaining.starts_with("[[") {
        let (c, rest2) = parse_double_bracket_cmd(&remaining, line, col)?;
        cmd = Some(c);
        remaining = rest2.trim().to_string();
    }

    if !remaining.is_empty() {
        if mnemonic.is_some() || cmd.is_some() {
            return Err(ParseError {
                line,
                col,
                message: format!("unexpected trailing content '{remaining}'"),
            });
        }
        cmd = Some(parse_cmd_value(&remaining, line, col)?);
    }

    Ok(EntryProps {
        mnemonic,
        cmd,
        hotkey,
    })
}

fn split_hotkey_suffix(
    tail: &str,
    line: usize,
    col: usize,
) -> Result<(String, Option<String>), ParseError> {
    if let Some(idx) = tail.rfind(" hotkey ") {
        let rest = tail[..idx].to_string();
        let hotkey_part = tail[idx + " hotkey ".len()..].trim();
        let hotkey = parse_hotkey_value(hotkey_part, line, col)?;
        return Ok((rest, Some(hotkey)));
    }
    Ok((tail.to_string(), None))
}

fn parse_angle_mnemonic(
    content: &str,
    line: usize,
    col: usize,
) -> Result<(String, String), ParseError> {
    if !content.starts_with('<') {
        return Err(ParseError {
            line,
            col,
            message: "expected '<alias>'".into(),
        });
    }
    let end = content.find('>').ok_or_else(|| ParseError {
        line,
        col,
        message: "unclosed '<alias>'".into(),
    })?;
    if end == 1 {
        return Err(ParseError {
            line,
            col,
            message: "alias cannot be empty".into(),
        });
    }
    let alias = content[1..end].trim().to_string();
    if alias.is_empty() || alias.contains(' ') {
        return Err(ParseError {
            line,
            col,
            message: format!("invalid alias '<{alias}>'"),
        });
    }
    Ok((alias, content[end + 1..].to_string()))
}

fn parse_double_bracket_cmd(
    content: &str,
    line: usize,
    col: usize,
) -> Result<(String, String), ParseError> {
    if !content.starts_with("[[") {
        return Err(ParseError {
            line,
            col,
            message: "expected '[[command]]'".into(),
        });
    }
    let end = content.find("]]").ok_or_else(|| ParseError {
        line,
        col,
        message: "unclosed '[[command]]'".into(),
    })?;
    if end == 2 {
        return Err(ParseError {
            line,
            col,
            message: "command cannot be empty".into(),
        });
    }
    let cmd = content[2..end].to_string();
    Ok((cmd, content[end + 2..].to_string()))
}

fn parse_block_cmd_line(content: &str, line: usize, col: usize) -> Result<String, ParseError> {
    let trimmed = content.trim();
    if trimmed.starts_with("[[") {
        let (cmd, rest) = parse_double_bracket_cmd(trimmed, line, col)?;
        if !rest.trim().is_empty() {
            return Err(ParseError {
                line,
                col,
                message: format!("unexpected content after '[[command]]': '{rest}'"),
            });
        }
        return Ok(cmd);
    }
    parse_cmd_value(trimmed, line, col)
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn parse_hotkey_value(rest: &str, line: usize, col: usize) -> Result<String, ParseError> {
    if rest.is_empty() {
        return Err(ParseError {
            line,
            col,
            message: "hotkey requires a value".into(),
        });
    }
    if rest.chars().count() != 1 {
        return Err(ParseError {
            line,
            col,
            message: format!("hotkey must be a single character, got '{rest}'"),
        });
    }
    Ok(rest.to_string())
}

fn parse_cmd_value(content: &str, line: usize, col: usize) -> Result<String, ParseError> {
    if content.is_empty() {
        return Err(ParseError {
            line,
            col,
            message: "cmd cannot be empty".into(),
        });
    }
    if content.starts_with('"') {
        return parse_quoted_string(content, line, col);
    }
    Ok(content.to_string())
}

fn parse_quoted_string(content: &str, line: usize, col: usize) -> Result<String, ParseError> {
    let bytes = content.as_bytes();
    if bytes.len() < 2 || bytes[0] != b'"' {
        return Err(ParseError {
            line,
            col,
            message: "expected quoted string".into(),
        });
    }
    let mut out = String::new();
    let mut i = 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 1;
            out.push(bytes[i] as char);
            i += 1;
            continue;
        }
        if bytes[i] == b'"' {
            if i + 1 != bytes.len() {
                return Err(ParseError {
                    line,
                    col,
                    message: "unexpected content after closing quote".into(),
                });
            }
            return Ok(out);
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    Err(ParseError {
        line,
        col,
        message: "unterminated string".into(),
    })
}

fn push_entry(
    current_ns: &mut Option<(String, Vec<Entry>)>,
    entry: Entry,
) -> Result<(), ParseError> {
    let Some((_, entries)) = current_ns.as_mut() else {
        return Err(ParseError {
            line: 1,
            col: 1,
            message: "entry must appear inside a namespace".into(),
        });
    };
    entries.push(entry);
    Ok(())
}

fn finalize_entry(builder: EntryBuilder) -> Result<Entry, ParseError> {
    let EntryBuilder {
        name,
        mut fields,
        line,
        col,
    } = builder;
    if !fields.contains_key("cmd") {
        fields.insert("cmd".into(), Value::String(name.clone()));
    }
    validate_entry_fields(&name, &fields, line, col)?;
    Ok(Entry { name, fields })
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let t = self.tokens[self.pos].clone();
        if !matches!(t.kind, TokenKind::Eof) {
            self.pos += 1;
        }
        t
    }

    fn expect_lbrace(&mut self) -> Result<(), ParseError> {
        if !matches!(self.peek().kind, TokenKind::LBrace) {
            let t = self.peek().clone();
            return Err(ParseError {
                line: t.line,
                col: t.col,
                message: "expected '{'".into(),
            });
        }
        self.advance();
        Ok(())
    }

    fn expect_rbrace(&mut self) -> Result<(), ParseError> {
        if !matches!(self.peek().kind, TokenKind::RBrace) {
            let t = self.peek().clone();
            return Err(ParseError {
                line: t.line,
                col: t.col,
                message: "expected '}'".into(),
            });
        }
        self.advance();
        Ok(())
    }

    fn expect_eq(&mut self) -> Result<(), ParseError> {
        if !matches!(self.peek().kind, TokenKind::Eq) {
            let t = self.peek().clone();
            return Err(ParseError {
                line: t.line,
                col: t.col,
                message: "expected '='".into(),
            });
        }
        self.advance();
        Ok(())
    }

    fn parse_namespace(&mut self) -> Result<Namespace, ParseError> {
        let name = self.parse_ident()?;
        self.expect_lbrace()?;
        let mut entries = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RBrace) {
            entries.push(self.parse_entry()?);
        }
        self.expect_rbrace()?;
        Ok(Namespace { name, entries })
    }

    fn parse_entry(&mut self) -> Result<Entry, ParseError> {
        let name = self.parse_ident()?;
        let entry_line = self.peek().line;
        let entry_col = self.peek().col;

        if matches!(self.peek().kind, TokenKind::Eq) {
            self.expect_eq()?;
            let value = self.parse_value()?;
            let cmd = value_to_cmd(value, entry_line, entry_col)?;
            let mut fields = HashMap::new();
            fields.insert("cmd".into(), Value::String(cmd));
            return Ok(Entry { name, fields });
        }

        self.expect_lbrace()?;
        let mut fields = HashMap::new();
        while !matches!(self.peek().kind, TokenKind::RBrace) {
            let key = normalize_field_key(&self.parse_ident()?);
            self.expect_eq()?;
            let value = self.parse_value()?;
            if fields.insert(key.clone(), value).is_some() {
                return Err(ParseError {
                    line: entry_line,
                    col: entry_col,
                    message: format!("duplicate field '{key}' in entry '{name}'"),
                });
            }
        }
        self.expect_rbrace()?;

        validate_entry_fields(&name, &fields, entry_line, entry_col)?;
        Ok(Entry { name, fields })
    }

    fn parse_ident(&mut self) -> Result<String, ParseError> {
        let t = self.advance();
        match t.kind {
            TokenKind::Ident(s) => Ok(s),
            other => Err(ParseError {
                line: t.line,
                col: t.col,
                message: format!("expected identifier, found {other:?}"),
            }),
        }
    }

    fn parse_value(&mut self) -> Result<Value, ParseError> {
        let t = self.advance();
        match t.kind {
            TokenKind::String(s) => Ok(Value::String(s)),
            TokenKind::Number(n) => Ok(Value::Number(n)),
            TokenKind::Null => Ok(Value::Null),
            other => Err(ParseError {
                line: t.line,
                col: t.col,
                message: format!("expected value, found {other:?}"),
            }),
        }
    }
}

fn normalize_field_key(key: &str) -> String {
    key.to_lowercase()
}

fn validate_entry_fields(
    name: &str,
    fields: &HashMap<String, Value>,
    line: usize,
    col: usize,
) -> Result<(), ParseError> {
    let cmd = fields.get("cmd").or_else(|| fields.get("Cmd"));
    if cmd.is_none() {
        return Err(ParseError {
            line,
            col,
            message: format!("entry '{name}' missing required field cmd"),
        });
    }
    if matches!(cmd, Some(Value::Null)) {
        return Err(ParseError {
            line,
            col,
            message: format!("entry '{name}' cmd cannot be null"),
        });
    }

    for key in fields.keys() {
        let lower = key.to_lowercase();
        if !FIELD_KEYS.contains(&lower.as_str()) {
            return Err(ParseError {
                line,
                col,
                message: format!(
                    "unknown field '{key}' in entry '{name}' (allowed: cmd, hotkey, mnemonic)"
                ),
            });
        }
    }
    Ok(())
}

fn value_to_cmd(value: Value, line: usize, col: usize) -> Result<String, ParseError> {
    match value {
        Value::String(s) => Ok(s),
        Value::Number(n) => Ok(n.to_string()),
        Value::Null => Err(ParseError {
            line,
            col,
            message: "shorthand entry value cannot be null".into(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_v5_kv_block() {
        let src = "ming\n    ming-build\n        alias mb\n        cmd ming build\n";
        let doc = parse_kv_blocks(src).unwrap();
        let entry = &doc.namespaces[0].entries[0];
        assert_eq!(entry.name, "ming-build");
        assert_eq!(
            entry.fields.get("mnemonic").unwrap(),
            &Value::String("mb".into())
        );
        assert_eq!(
            entry.fields.get("cmd").unwrap(),
            &Value::String("ming build".into())
        );
    }

    #[test]
    fn parse_v5_collapsed() {
        let src = "system\n    btop\n";
        let doc = parse_kv_blocks(src).unwrap();
        assert_eq!(
            doc.namespaces[0].entries[0].fields.get("cmd").unwrap(),
            &Value::String("btop".into())
        );
    }

    #[test]
    fn parse_v5_duplicate_property() {
        let src = "ming\n    ming-build\n        alias mb\n        alias x\n";
        assert!(parse_kv_blocks(src).is_err());
    }

    #[test]
    fn parse_legacy_from_inline() {
        let src = "ming\n    ming-build <mb> [[ming build]]\n";
        assert!(is_legacy_inline_source(src));
        let doc = parse(src).unwrap();
        assert_eq!(
            doc.namespaces[0].entries[0].fields.get("mnemonic").unwrap(),
            &Value::String("mb".into())
        );
    }

    #[test]
    fn parse_v4_bracket_syntax() {
        let src = "ming\n    ming-build <mb> [[ming build]]\n";
        let doc = parse_legacy_inline(src).unwrap();
        let entry = &doc.namespaces[0].entries[0];
        assert_eq!(entry.name, "ming-build");
        assert_eq!(
            entry.fields.get("mnemonic").unwrap(),
            &Value::String("mb".into())
        );
        assert_eq!(
            entry.fields.get("cmd").unwrap(),
            &Value::String("ming build".into())
        );
    }

    #[test]
    fn parse_v4_collapsed() {
        let src = "system\n    btop\n";
        let doc = parse_legacy_inline(src).unwrap();
        assert_eq!(
            doc.namespaces[0].entries[0].fields.get("cmd").unwrap(),
            &Value::String("btop".into())
        );
    }

    #[test]
    fn parse_v4_alias_hotkey() {
        let src = "shell\n    reload <rl> hotkey f\n";
        let doc = parse_legacy_inline(src).unwrap();
        let entry = &doc.namespaces[0].entries[0];
        assert_eq!(entry.fields.get("mnemonic").unwrap(), &Value::String("rl".into()));
        assert_eq!(entry.fields.get("cmd").unwrap(), &Value::String("reload".into()));
    }

    #[test]
    fn parse_v3_collapsed_hotkey() {
        let src = "shell\n    reload hotkey f\n";
        let doc = parse_legacy_inline(src).unwrap();
        let entry = &doc.namespaces[0].entries[0];
        assert_eq!(entry.name, "reload");
        assert_eq!(entry.fields.get("cmd").unwrap(), &Value::String("reload".into()));
        assert_eq!(entry.fields.get("hotkey").unwrap(), &Value::String("f".into()));
    }

    #[test]
    fn parse_v3_collapsed() {
        let src = "system\n    btop\n";
        let doc = parse_legacy_inline(src).unwrap();
        let entry = &doc.namespaces[0].entries[0];
        assert_eq!(entry.name, "btop");
        assert_eq!(entry.fields.get("cmd").unwrap(), &Value::String("btop".into()));
    }

    #[test]
    fn parse_v3_inline() {
        let src = "ming\n    ming-build ming build\n";
        let doc = parse_legacy_inline(src).unwrap();
        let entry = &doc.namespaces[0].entries[0];
        assert_eq!(entry.name, "ming-build");
        assert_eq!(
            entry.fields.get("cmd").unwrap(),
            &Value::String("ming build".into())
        );
    }

    #[test]
    fn parse_v3_inline_hotkey() {
        let src = "projects\n    app-src /path hotkey p\n";
        let doc = parse_legacy_inline(src).unwrap();
        let entry = &doc.namespaces[0].entries[0];
        assert_eq!(entry.name, "app-src");
        assert_eq!(entry.fields.get("cmd").unwrap(), &Value::String("/path".into()));
        assert_eq!(entry.fields.get("hotkey").unwrap(), &Value::String("p".into()));
    }

    #[test]
    fn parse_v3_block_not_collapsed() {
        let src = "ming\n    ming\n        /path\n        hotkey m\n";
        let doc = parse_legacy_inline(src).unwrap();
        let entry = &doc.namespaces[0].entries[0];
        assert_eq!(entry.name, "ming");
        assert_eq!(entry.fields.get("cmd").unwrap(), &Value::String("/path".into()));
        assert_eq!(entry.fields.get("hotkey").unwrap(), &Value::String("m".into()));
    }

    #[test]
    fn parse_v3_basic() {
        let src = r#"ming
    ming-build
        ming build
    ming
        /path/to/ming
        hotkey m
"#;
        let doc = parse_legacy_inline(src).unwrap();
        assert_eq!(doc.namespaces.len(), 1);
        assert_eq!(doc.namespaces[0].name, "ming");
        assert_eq!(doc.namespaces[0].entries.len(), 2);
    }

    #[test]
    fn parse_dispatches_v2() {
        let src = "tools { btop = \"btop\" }\n";
        assert!(is_v2_source(src));
        let doc = parse(src).unwrap();
        assert_eq!(doc.namespaces[0].entries[0].name, "btop");
    }
}
