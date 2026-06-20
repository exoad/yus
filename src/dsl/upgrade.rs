use std::collections::HashMap;

use super::format::format_document;
use super::parser::{Document, Entry, Namespace, Value};

pub const YUS_DSL_HEADER: &str = r#"// yus actions — quick launcher config
//
// Structure:
//   namespace          column 0
//     entry-id         descriptive name (4 spaces)
//       alias …        short CLI mnemonic (8 spaces)
//       cmd …          shell command
//       hotkey …       TUI hotkey (single char)
//
// Examples:
//   yus mb             → runs alias mb
//   yus ming-build     → also works via entry-id
//
// Run: yus <alias> | yus <namespace> <alias> | bare yus for menu"#;

pub fn needs_upgrade(source: &str, doc: &Document) -> bool {
    if source.contains('{') || source.contains('=') {
        return true;
    }
    if !source.contains("// yus actions") {
        return true;
    }
    if !source.contains("Structure:") {
        return true;
    }
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        if trimmed.contains('<') || trimmed.contains("[[") {
            return true;
        }
        if !trimmed.starts_with("alias ")
            && !trimmed.starts_with("cmd ")
            && !trimmed.starts_with("hotkey ")
        {
            let indent = line.len() - trimmed.len();
            if indent == 4 {
                if let Some(rest) = trimmed.split_once(char::is_whitespace) {
                    if !rest.1.trim().is_empty() {
                        return true;
                    }
                }
            } else if indent == 8 {
                return true;
            }
        }
    }
    for ns in &doc.namespaces {
        for entry in &ns.entries {
            if entry.name.chars().any(|c| c.is_uppercase() && c.is_alphabetic()) {
                return true;
            }
            for key in entry.fields.keys() {
                if key != &key.to_lowercase() {
                    return true;
                }
            }
        }
    }
    let upgraded = upgrade_document(doc.clone());
    if normalize_newlines(&format_document(&upgraded)) != normalize_newlines(source) {
        return true;
    }
    false
}

fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n")
}

pub fn upgrade_document(doc: Document) -> Document {
    let mut used_aliases: HashMap<String, usize> = HashMap::new();
    Document {
        namespaces: doc
            .namespaces
            .into_iter()
            .map(|ns| Namespace {
                name: ns.name,
                entries: ns
                    .entries
                    .into_iter()
                    .filter_map(|e| upgrade_entry(e, &mut used_aliases))
                    .collect(),
            })
            .filter(|ns| !ns.entries.is_empty())
            .collect(),
    }
}

fn upgrade_entry(mut entry: Entry, used_aliases: &mut HashMap<String, usize>) -> Option<Entry> {
    normalize_field_keys(&mut entry.fields);

    let cmd = field_str(&entry, "cmd")?;
    entry.name = to_kebab_case(&entry.name);

    if entry.fields.get("hotkey") == Some(&Value::Null) {
        entry.fields.remove("hotkey");
    }

    if field_str(&entry, "mnemonic").is_none() {
        if let Some(alias) = suggest_alias(&entry.name, &cmd) {
            let unique = unique_alias(alias, used_aliases);
            entry.fields.insert("mnemonic".into(), Value::String(unique));
        }
    } else if let Some(m) = field_str(&entry, "mnemonic") {
        if m == entry.name {
            entry.fields.remove("mnemonic");
        } else {
            let unique = unique_alias(m, used_aliases);
            entry.fields.insert("mnemonic".into(), Value::String(unique));
        }
    }

    Some(entry)
}

pub fn suggest_alias(name: &str, cmd: &str) -> Option<String> {
    if name == cmd && name.len() <= 4 {
        return None;
    }

    if name.contains('-') {
        let alias: String = name
            .split('-')
            .filter_map(|part| part.chars().next())
            .collect();
        if alias.len() >= 2 {
            return Some(alias);
        }
    }

    if name.len() < 2 {
        return None;
    }

    if !name.contains('-') && name.len() <= 4 && name != cmd {
        return Some(name.chars().take(1).collect());
    }

    if name == cmd {
        if name.len() <= 5 {
            return None;
        }
        let chars: Vec<char> = name.chars().collect();
        if chars.len() >= 3 {
            return Some(format!("{}{}", chars[0], chars[2]));
        }
        return Some(name.chars().take(2).collect());
    }

    Some(name.chars().take(2).collect())
}

fn unique_alias(base: String, used: &mut HashMap<String, usize>) -> String {
    let lower = base.to_lowercase();
    let count = used.entry(lower.clone()).or_insert(0);
    *count += 1;
    if *count == 1 {
        lower
    } else {
        format!("{lower}{count}")
    }
}

fn normalize_field_keys(fields: &mut HashMap<String, Value>) {
    let keys: Vec<String> = fields.keys().cloned().collect();
    for key in keys {
        if let Some(val) = fields.remove(&key) {
            fields.insert(key.to_lowercase(), val);
        }
    }
}

pub fn field_str(entry: &Entry, key: &str) -> Option<String> {
    match entry.fields.get(key)? {
        Value::String(s) => Some(s.clone()),
        Value::Null => None,
        Value::Number(n) => Some(n.to_string()),
    }
}

pub fn to_kebab_case(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() && i > 0 && !out.ends_with('-') {
            out.push('-');
        }
        if c == '_' {
            if !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out
}

#[allow(dead_code)]
pub fn upgrade_file_contents(source: &str) -> Option<String> {
    let doc = super::parse(source).ok()?;
    if !needs_upgrade(source, &doc) {
        return None;
    }
    let upgraded = upgrade_document(doc);
    Some(format_document(&upgraded))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggest_alias_ming_build() {
        assert_eq!(suggest_alias("ming-build", "ming build"), Some("mb".into()));
    }

    #[test]
    fn suggest_alias_claude() {
        assert_eq!(suggest_alias("claude", "pick:0"), Some("cl".into()));
    }

    #[test]
    fn suggest_alias_reload() {
        assert_eq!(suggest_alias("reload", "reload"), Some("rl".into()));
    }

    #[test]
    fn suggest_alias_btop() {
        assert_eq!(suggest_alias("btop", "btop"), None);
    }
}
