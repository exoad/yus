#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Ident(String),
    String(String),
    Number(i64),
    Null,
    LBrace,
    RBrace,
    Eq,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

pub fn lex(source: &str) -> Result<Vec<Token>, LexError> {
    let mut tokens = Vec::new();
    let bytes = source.as_bytes();
    let mut i = 0;
    let mut line = 1usize;
    let mut col = 1usize;

    while i < bytes.len() {
        let b = bytes[i];

        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        if b.is_ascii_whitespace() {
            if b == b'\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
            i += 1;
            continue;
        }

        let start_line = line;
        let start_col = col;

        match b {
            b'{' => {
                tokens.push(Token {
                    kind: TokenKind::LBrace,
                    line: start_line,
                    col: start_col,
                });
                i += 1;
                col += 1;
            }
            b'}' => {
                tokens.push(Token {
                    kind: TokenKind::RBrace,
                    line: start_line,
                    col: start_col,
                });
                i += 1;
                col += 1;
            }
            b'=' => {
                tokens.push(Token {
                    kind: TokenKind::Eq,
                    line: start_line,
                    col: start_col,
                });
                i += 1;
                col += 1;
            }
            b'"' => {
                i += 1;
                col += 1;
                let mut s = String::new();
                while i < bytes.len() && bytes[i] != b'"' {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 1;
                        col += 1;
                        s.push(bytes[i] as char);
                    } else {
                        s.push(bytes[i] as char);
                    }
                    i += 1;
                    col += 1;
                }
                if i >= bytes.len() {
                    return Err(LexError {
                        line: start_line,
                        col: start_col,
                        message: "unterminated string".into(),
                    });
                }
                i += 1;
                col += 1;
                tokens.push(Token {
                    kind: TokenKind::String(s),
                    line: start_line,
                    col: start_col,
                });
            }
            b'0'..=b'9' | b'-' => {
                let start = i;
                if b == b'-' {
                    i += 1;
                    col += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                    col += 1;
                }
                let num_str = std::str::from_utf8(&bytes[start..i]).unwrap_or("0");
                let n: i64 = num_str.parse().map_err(|_| LexError {
                    line: start_line,
                    col: start_col,
                    message: format!("invalid number '{num_str}'"),
                })?;
                tokens.push(Token {
                    kind: TokenKind::Number(n),
                    line: start_line,
                    col: start_col,
                });
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                i += 1;
                col += 1;
                while i < bytes.len() {
                    let c = bytes[i];
                    if c.is_ascii_alphanumeric() || c == b'_' || c == b'-' {
                        i += 1;
                        col += 1;
                    } else {
                        break;
                    }
                }
                let ident = std::str::from_utf8(&bytes[start..i]).unwrap_or("").to_string();
                let kind = if ident == "null" {
                    TokenKind::Null
                } else {
                    TokenKind::Ident(ident)
                };
                tokens.push(Token {
                    kind,
                    line: start_line,
                    col: start_col,
                });
            }
            _ => {
                return Err(LexError {
                    line: start_line,
                    col: start_col,
                    message: format!("unexpected character '{}'", b as char),
                });
            }
        }
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        line,
        col,
    });
    Ok(tokens)
}
