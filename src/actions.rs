use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use crate::dsl::{self, field_str, format_document, Document, Entry, Namespace, Value};

#[derive(Clone)]
pub struct Action {
    pub name: String,
    pub command: String,
    pub category: String,
    pub hotkey: Option<char>,
    pub mnemonic: Option<String>,
}

#[derive(Clone)]
pub struct Provider {
    pub name: String,
    pub label: String,
    pub command: String,
}

pub fn providers() -> Vec<Provider> {
    vec![]
}

pub fn actions_config_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config/yus/actions.yus")
}

pub fn load_actions() -> Vec<Action> {
    let doc = match load_document_internal() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("yus: {}", e);
            return vec![];
        }
    };
    let mut actions = document_to_actions(&doc);
    sort_actions(&mut actions);
    actions
}

fn load_document_internal() -> Result<Document, String> {
    let path = actions_config_path();
    if !path.is_file() {
        migrate_config();
    }
    let source = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let doc = dsl::parse(&source).map_err(|e| e.to_string())?;
    if dsl::needs_upgrade(&source, &doc) {
        let upgraded = dsl::upgrade_document(doc);
        save_document(&upgraded).map_err(|e| e.to_string())?;
        eprintln!("yus: upgraded actions.yus to latest format");
        Ok(upgraded)
    } else {
        Ok(doc)
    }
}

pub fn load_document() -> Document {
    load_document_internal().unwrap_or(Document {
        namespaces: vec![],
    })
}

pub fn save_document(doc: &Document) -> std::io::Result<()> {
    let path = actions_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, format_document(doc))
}

pub fn delete_entry(category: &str, name: &str) -> std::io::Result<bool> {
    let mut doc = load_document();
    let mut removed = false;
    for ns in &mut doc.namespaces {
        if ns.name == category {
            let before = ns.entries.len();
            ns.entries.retain(|e| e.name != name);
            removed = ns.entries.len() < before;
        }
    }
    doc.namespaces.retain(|ns| !ns.entries.is_empty());
    if removed {
        save_document(&doc)?;
    }
    Ok(removed)
}

pub fn append_entry(category: &str, entry: dsl::Entry) -> std::io::Result<()> {
    let mut doc = load_document();
    if let Some(ns) = doc.namespaces.iter_mut().find(|n| n.name == category) {
        ns.entries.push(entry);
    } else {
        doc.namespaces.push(Namespace {
            name: category.to_string(),
            entries: vec![entry],
        });
    }
    save_document(&doc)
}

pub fn action_mnemonic(a: &Action) -> String {
    a.mnemonic.clone().unwrap_or_else(|| a.name.clone())
}

pub fn provider_mnemonic(name: &str) -> String {
    match name {
        "claude-anthropic" => "claude".into(),
        "deepseek-v4-pro" => "deepseek".into(),
        "deepseek-v4-flash" => "deepseek-flash".into(),
        "grok-4.3" => "grok".into(),
        "grok-build-0.1" => "grok-build".into(),
        "gemma-4-26b" => "gemma".into(),
        other => other.to_string(),
    }
}

fn document_to_actions(doc: &Document) -> Vec<Action> {
    let mut actions = Vec::new();
    for ns in &doc.namespaces {
        for entry in &ns.entries {
            if let Some(action) = entry_to_action(&ns.name, entry) {
                actions.push(action);
            }
        }
    }
    actions
}

fn entry_to_action(category: &str, entry: &Entry) -> Option<Action> {
    let cmd = field_str(entry, "cmd")?;
    let mnemonic = field_str(entry, "mnemonic");
    let hotkey = field_str(entry, "hotkey").and_then(|s| s.chars().next());
    Some(Action {
        name: entry.name.clone(),
        command: cmd,
        category: category.to_string(),
        hotkey,
        mnemonic,
    })
}

fn actions_to_document(actions: &[Action]) -> Document {
    use std::collections::BTreeMap;

    let mut map: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
    for a in actions {
        let mut fields = HashMap::new();
        fields.insert("cmd".into(), Value::String(a.command.clone()));
        if let Some(ref m) = a.mnemonic {
            if m != &a.name {
                fields.insert("mnemonic".into(), Value::String(m.clone()));
            }
        }
        if let Some(h) = a.hotkey {
            fields.insert("hotkey".into(), Value::String(h.to_string()));
        }
        map.entry(a.category.clone())
            .or_default()
            .push(Entry {
                name: a.name.clone(),
                fields,
            });
    }

    Document {
        namespaces: map
            .into_iter()
            .map(|(name, entries)| Namespace { name, entries })
            .collect(),
    }
}

fn sort_actions(actions: &mut [Action]) {
    actions.sort_by(|a, b| {
        let a_ming = a.category == "ming" || a.command.contains("ming");
        let b_ming = b.category == "ming" || b.command.contains("ming");
        if a_ming && !b_ming {
            std::cmp::Ordering::Less
        } else if !a_ming && b_ming {
            std::cmp::Ordering::Greater
        } else {
            a.name.cmp(&b.name)
        }
    });
}

pub fn is_kitty() -> bool {
    std::env::var("TERM").map(|t| t.contains("kitty")).unwrap_or(false)
}

pub fn kitty_actions(cwd: &str) -> Vec<Action> {
    if !is_kitty() {
        return vec![];
    }
    let cwd = cwd.to_string();
    vec![
        Action {
            name: "kitty-grid".into(),
            command: make_kitty_session(&cwd, "new_os_window\nlayout grid\nlaunch\nlaunch\nlaunch\nlaunch\n"),
            category: "kitty".into(),
            hotkey: None,
            mnemonic: None,
        },
        Action {
            name: "kitty-3col".into(),
            command: make_kitty_session(
                &cwd,
                "new_os_window\nlaunch\nlaunch --location vsplit\nlaunch --location vsplit\n",
            ),
            category: "kitty".into(),
            hotkey: None,
            mnemonic: None,
        },
        Action {
            name: "kitty-2x3".into(),
            command: make_kitty_session(
                &cwd,
                "new_os_window\nlayout grid\nlaunch\nlaunch\nlaunch\nlaunch\nlaunch\nlaunch\n",
            ),
            category: "kitty".into(),
            hotkey: None,
            mnemonic: None,
        },
    ]
}

fn make_kitty_session(cwd: &str, body: &str) -> String {
    format!("kitty:cd {cwd}\n{body}")
}

// ── migration + seed ─────────────────────────────────────────────

#[derive(serde::Deserialize)]
struct LegacyActionsFile {
    #[serde(default)]
    actions: Vec<LegacyActionDef>,
}

#[derive(serde::Deserialize)]
struct LegacyActionDef {
    name: String,
    command: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    hotkey: Option<char>,
    #[serde(default)]
    mnemonic: Option<String>,
}

fn migrate_config() {
    let mut collected = Vec::new();
    let home = dirs::home_dir().unwrap_or_default();

    for path in [
        home.join(".config/yus/builtins.toml"),
        home.join(".config/yus/actions.toml"),
    ] {
        collected.extend(load_legacy_toml(&path, "global"));
    }

    let code = home.join("Code");
    if let Ok(entries) = fs::read_dir(&code) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let yus_toml = path.join(".yus.toml");
                let cat = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                collected.extend(load_legacy_toml(&yus_toml, &cat));
            }
        }
    }

    if collected.is_empty() {
        collected = seed_actions();
        let doc = actions_to_document(&collected);
        let _ = save_document(&doc);
        return;
    }

    // dedupe by category+name, later sources override
    let mut seen = HashMap::new();
    for a in collected {
        seen.insert((a.category.clone(), a.name.clone()), a);
    }
    let mut actions: Vec<Action> = seen.into_values().collect();
    sort_actions(&mut actions);

    let doc = actions_to_document(&actions);
    let path = actions_config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(e) = save_document(&doc) {
        eprintln!("yus: migration failed: {e}");
        return;
    }
    eprintln!("yus: migrated config to {}", path.display());
}

fn load_legacy_toml(path: &PathBuf, default_cat: &str) -> Vec<Action> {
    let contents = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let parsed: LegacyActionsFile = match toml::from_str(&contents) {
        Ok(p) => p,
        Err(_) => return Vec::new(),
    };
    parsed
        .actions
        .into_iter()
        .map(|a| Action {
            name: dsl::to_kebab_case(&a.name),
            command: a.command,
            category: a.category.unwrap_or_else(|| default_cat.to_string()),
            hotkey: a.hotkey,
            mnemonic: a.mnemonic,
        })
        .collect()
}

fn seed_actions() -> Vec<Action> {
    const DEFAULT: &str = include_str!("../examples/actions.yus");
    match dsl::parse(DEFAULT) {
        Ok(doc) => document_to_actions(&doc),
        Err(e) => {
            eprintln!("yus: built-in example config invalid: {e}");
            Vec::new()
        }
    }
}
