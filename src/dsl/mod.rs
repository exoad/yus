mod format;
mod lexer;
mod parser;
mod upgrade;

pub use format::format_document;
pub use parser::{Document, Entry, Namespace, ParseError, Value};
pub use upgrade::{field_str, needs_upgrade, to_kebab_case, upgrade_document};

pub fn parse(source: &str) -> Result<Document, ParseError> {
    parser::parse(source)
}
