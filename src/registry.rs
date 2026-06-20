use crate::actions::{self, Action};
use crate::frecency::{self, JumpEntry};
use crate::projects::{self, Project};
use crate::sessions::{self, Session};
use crate::ssh::{self, SshHost};

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Action,
    Project,
    Host,
    Jump,
    Session,
}

impl EntryKind {
    pub fn prefix(&self) -> &'static str {
        match self {
            EntryKind::Action => "a",
            EntryKind::Project => "p",
            EntryKind::Host => "h",
            EntryKind::Jump => "j",
            EntryKind::Session => "s",
        }
    }

    pub fn from_prefix(s: &str) -> Option<Self> {
        match s {
            "p" | "proj" | "project" | "projects" => Some(EntryKind::Project),
            "a" | "act" | "action" | "actions" => Some(EntryKind::Action),
            "h" | "host" | "hosts" => Some(EntryKind::Host),
            "j" | "jump" => Some(EntryKind::Jump),
            "s" | "sess" | "session" | "sessions" => Some(EntryKind::Session),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum EntrySource {
    Action(String),
    Project,
    Host,
    Jump,
    Session,
    Alias,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub kind: EntryKind,
    pub mnemonic: String,
    pub label: String,
    pub output: String,
    pub source: EntrySource,
}

pub struct Registry {
    entries: Vec<Entry>,
}

#[derive(Debug)]
pub enum ResolveError {
    NotFound { query: String, suggestions: Vec<String> },
    Ambiguous { query: String, matches: Vec<(EntryKind, String)> },
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::NotFound { query, suggestions } => {
                writeln!(f, "yus: no match for '{query}'")?;
                if !suggestions.is_empty() {
                    writeln!(f, "did you mean:")?;
                    for s in suggestions {
                        writeln!(f, "  {s}")?;
                    }
                }
                write!(f, "run `yus` to browse all entries")
            }
            ResolveError::Ambiguous { query, matches } => {
                writeln!(f, "yus: ambiguous mnemonic '{query}'")?;
                for (kind, m) in matches {
                    writeln!(f, "  yus {} {m}", kind.prefix())?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ResolveError {}

pub fn build() -> Registry {
    let mut entries = Vec::new();
    let mut seen: HashMap<String, EntryKind> = HashMap::new();

    let mut actions = actions::load_actions();
    if let Ok(cwd) = std::env::current_dir() {
        actions.extend(actions::kitty_actions(&cwd.to_string_lossy()));
    }

    for a in &actions {
        if let Some(idx) = a.command.strip_prefix("pick:") {
            if let Ok(i) = idx.parse::<usize>() {
                let providers = actions::providers();
                if let Some(p) = providers.get(i) {
                    let m = actions::action_mnemonic(a);
                    push_entry(
                        &mut entries,
                        &mut seen,
                        Entry {
                            kind: EntryKind::Action,
                            mnemonic: m,
                            label: a.name.clone(),
                            output: p.command.clone(),
                            source: EntrySource::Action(a.name.clone()),
                        },
                    );
                }
            }
            continue;
        }
        let m = actions::action_mnemonic(a);
        push_entry(
            &mut entries,
            &mut seen,
            Entry {
                kind: EntryKind::Action,
                mnemonic: m,
                label: a.name.clone(),
                output: a.command.clone(),
                source: EntrySource::Action(a.name.clone()),
            },
        );
    }

    for p in projects::scan_projects() {
        push_entry(
            &mut entries,
            &mut seen,
            Entry {
                kind: EntryKind::Project,
                mnemonic: p.name.clone(),
                label: p.name.clone(),
                output: p.path.to_string_lossy().to_string(),
                source: EntrySource::Project,
            },
        );
    }

    for h in ssh::parse_ssh_config() {
        let user_flag = h
            .user
            .as_ref()
            .map(|u| format!(" -l {u}"))
            .unwrap_or_default();
        let port_flag = h.port.map(|p| format!(" -p {p}")).unwrap_or_default();
        push_entry(
            &mut entries,
            &mut seen,
            Entry {
                kind: EntryKind::Host,
                mnemonic: h.hostname.clone(),
                label: h.hostname.clone(),
                output: format!("ssh{port_flag}{user_flag} {}", h.host),
                source: EntrySource::Host,
            },
        );
    }

    for e in frecency::score_entries(&frecency::load_frecency()) {
        let m = jump_mnemonic(&e.path);
        push_entry(
            &mut entries,
            &mut seen,
            Entry {
                kind: EntryKind::Jump,
                mnemonic: m,
                label: e.path.to_string_lossy().to_string(),
                output: e.path.to_string_lossy().to_string(),
                source: EntrySource::Jump,
            },
        );
    }

    for s in sessions::list_sessions() {
        push_entry(
            &mut entries,
            &mut seen,
            Entry {
                kind: EntryKind::Session,
                mnemonic: s.name.clone(),
                label: s.name.clone(),
                output: s.name.clone(),
                source: EntrySource::Session,
            },
        );
    }

    load_aliases(&mut entries, &mut seen);

    Registry { entries }
}

fn push_entry(
    entries: &mut Vec<Entry>,
    seen: &mut HashMap<String, EntryKind>,
    mut entry: Entry,
) {
    entry.mnemonic = unique_mnemonic(entries, entry.kind, &entry.mnemonic, &entry.label);
    seen.insert(entry.mnemonic.clone(), entry.kind);
    entries.push(entry);
}

fn unique_mnemonic(entries: &[Entry], kind: EntryKind, base: &str, label: &str) -> String {
    if !entries
        .iter()
        .any(|e| e.kind == kind && e.mnemonic.eq_ignore_ascii_case(base))
    {
        return base.to_string();
    }
    let full = label.to_lowercase().replace(' ', "-");
    if !entries
        .iter()
        .any(|e| e.kind == kind && e.mnemonic.eq_ignore_ascii_case(&full))
    {
        return full;
    }
    let mut n = 2;
    loop {
        let candidate = format!("{full}-{n}");
        if !entries
            .iter()
            .any(|e| e.kind == kind && e.mnemonic.eq_ignore_ascii_case(&candidate))
        {
            return candidate;
        }
        n += 1;
    }
}

fn jump_mnemonic(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

fn aliases_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config/yus/aliases.toml")
}

#[derive(serde::Deserialize)]
struct AliasesFile {
    #[serde(default)]
    aliases: HashMap<String, AliasDef>,
}

#[derive(serde::Deserialize)]
struct AliasDef {
    kind: String,
    target: String,
}

fn load_aliases(entries: &mut Vec<Entry>, seen: &mut HashMap<String, EntryKind>) {
    let path = aliases_path();
    let contents = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return,
    };
    let parsed: AliasesFile = match toml::from_str(&contents) {
        Ok(p) => p,
        Err(_) => return,
    };

    for (alias, def) in parsed.aliases {
        let kind = match def.kind.as_str() {
            "project" | "projects" => EntryKind::Project,
            "action" | "actions" => EntryKind::Action,
            "host" | "hosts" => EntryKind::Host,
            "jump" => EntryKind::Jump,
            "session" | "sessions" => EntryKind::Session,
            _ => continue,
        };
        if let Some(target) = entries.iter().find(|e| e.kind == kind && e.mnemonic == def.target) {
            push_entry(
                entries,
                seen,
                Entry {
                    kind,
                    mnemonic: alias.clone(),
                    label: format!("{} → {}", alias, target.label),
                    output: target.output.clone(),
                    source: EntrySource::Alias,
                },
            );
        }
    }
}

impl Registry {
    pub fn mnemonic_for_action(&self, action: &Action) -> String {
        if let Some(idx) = action.command.strip_prefix("pick:") {
            if let Ok(i) = idx.parse::<usize>() {
                if let Some(p) = actions::providers().get(i) {
                    return actions::provider_mnemonic(&p.name);
                }
            }
        }
        if let Some(e) = self.entries.iter().find(|e| {
            e.kind == EntryKind::Action
                && matches!(&e.source, EntrySource::Action(name) if name == &action.name)
        }) {
            return e.mnemonic.clone();
        }
        actions::action_mnemonic(action)
    }

    pub fn mnemonic_for_project(&self, project: &Project) -> String {
        self.entries
            .iter()
            .find(|e| e.kind == EntryKind::Project && e.label == project.name)
            .map(|e| e.mnemonic.clone())
            .unwrap_or_else(|| project.name.clone())
    }

    pub fn mnemonic_for_host(&self, host: &SshHost) -> String {
        host.hostname.clone()
    }

    pub fn mnemonic_for_jump(&self, entry: &JumpEntry) -> String {
        jump_mnemonic(&entry.path)
    }

    pub fn mnemonic_for_session(&self, session: &Session) -> String {
        session.name.clone()
    }

    pub fn resolve(&self, args: &[String]) -> Result<Entry, ResolveError> {
        if args.is_empty() {
            return Err(ResolveError::NotFound {
                query: String::new(),
                suggestions: vec![],
            });
        }

        let (kind_filter, query) = if args.len() >= 2 {
            if let Some(k) = EntryKind::from_prefix(&args[0]) {
                (Some(k), args[1..].join(" "))
            } else {
                (None, args.join(" "))
            }
        } else {
            (None, args[0].clone())
        };

        let query_lower = query.to_lowercase();

        let candidates: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|e| kind_filter.is_none_or(|k| e.kind == k))
            .filter(|e| {
                e.mnemonic.eq_ignore_ascii_case(&query)
                    || e.label.eq_ignore_ascii_case(&query)
                    || (kind_filter.is_some()
                        && (e.mnemonic.to_lowercase().starts_with(&query_lower)
                            || e.label.to_lowercase().contains(&query_lower)))
            })
            .collect();

        let exact: Vec<&Entry> = candidates
            .iter()
            .filter(|e| {
                e.mnemonic.eq_ignore_ascii_case(&query) || e.label.eq_ignore_ascii_case(&query)
            })
            .copied()
            .collect();

        if exact.len() == 1 {
            return Ok(exact[0].clone());
        }

        if exact.len() > 1 {
            let mut matches: Vec<(EntryKind, String)> = exact
                .iter()
                .map(|e| (e.kind, e.mnemonic.clone()))
                .collect();
            matches.sort_by(|a, b| a.1.cmp(&b.1));
            matches.dedup();
            return Err(ResolveError::Ambiguous {
                query: query.clone(),
                matches,
            });
        }

        if kind_filter.is_some() && candidates.len() == 1 {
            return Ok(candidates[0].clone());
        }

        if kind_filter.is_none() {
            let flat_exact: Vec<&Entry> = self
                .entries
                .iter()
                .filter(|e| {
                    e.mnemonic.eq_ignore_ascii_case(&query) || e.label.eq_ignore_ascii_case(&query)
                })
                .collect();
            if flat_exact.len() == 1 {
                return Ok(flat_exact[0].clone());
            }
            if flat_exact.len() > 1 {
                let mut matches: Vec<(EntryKind, String)> = flat_exact
                    .iter()
                    .map(|e| (e.kind, e.mnemonic.clone()))
                    .collect();
                matches.sort_by(|a, b| a.1.cmp(&b.1));
                matches.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
                return Err(ResolveError::Ambiguous {
                    query: query.clone(),
                    matches,
                });
            }
        }

        let suggestions: Vec<String> = self
            .entries
            .iter()
            .filter(|e| {
                e.mnemonic.to_lowercase().contains(&query_lower)
                    || e.label.to_lowercase().contains(&query_lower)
            })
            .take(5)
            .map(|e| format!("yus {} {}", e.kind.prefix(), e.mnemonic))
            .collect();

        Err(ResolveError::NotFound {
            query,
            suggestions,
        })
    }

    pub fn execute(&self, entry: &Entry) -> std::io::Result<Option<String>> {
        if entry.kind == EntryKind::Session {
            sessions::load_session(&entry.output)?;
            return Ok(None);
        }
        Ok(Some(entry.output.clone()))
    }
}

pub fn aliases_config_path() -> PathBuf {
    aliases_path()
}

pub fn projects_list_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config/yus/projects.list")
}
