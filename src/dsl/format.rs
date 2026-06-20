use std::collections::HashMap;

use super::parser::{Document, Entry, Namespace, Value};
use super::upgrade::{field_str, YUS_DSL_HEADER};

pub fn format_document(doc: &Document) -> String {
    let mut namespaces = doc.namespaces.clone();
    namespaces.sort_by(|a, b| a.name.cmp(&b.name));

    let mut out = format!("{YUS_DSL_HEADER}\n\n");
    for ns in namespaces {
        out.push_str(&format_namespace(&ns));
        out.push('\n');
    }
    out
}

fn format_namespace(ns: &Namespace) -> String {
    let mut out = format!("{}\n", ns.name);
    let mut entries = ns.entries.clone();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    for entry in entries {
        out.push_str(&format_entry(&entry));
    }
    out
}

fn format_entry(entry: &Entry) -> String {
    let cmd = field_str(entry, "cmd").unwrap_or_else(|| entry.name.clone());
    let alias = field_str(entry, "mnemonic").filter(|m| m != &entry.name);
    let hotkey = field_str(entry, "hotkey");

    let has_props = alias.is_some() || cmd != entry.name || hotkey.is_some();
    if !has_props {
        return format!("    {}\n", entry.name);
    }

    let mut out = format!("    {}\n", entry.name);
    if let Some(a) = alias {
        out.push_str(&format!("        alias {a}\n"));
    }
    if cmd != entry.name {
        out.push_str(&format!("        cmd {}\n", format_value(&cmd)));
    }
    if let Some(h) = hotkey {
        out.push_str(&format!("        hotkey {h}\n"));
    }
    out
}

fn format_value(s: &str) -> String {
    if s.contains('"') || s.starts_with(' ') || s.ends_with(' ') {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        s.to_string()
    }
}

#[allow(dead_code)]
pub fn document_from_parts(namespaces: Vec<(String, Vec<(String, HashMap<String, Value>)>)>) -> Document {
    Document {
        namespaces: namespaces
            .into_iter()
            .map(|(name, entries)| Namespace {
                name,
                entries: entries
                    .into_iter()
                    .map(|(ename, fields)| Entry { name: ename, fields })
                    .collect(),
            })
            .collect(),
    }
}
