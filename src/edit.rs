use crate::actions;
use crate::dsl::{self, Entry, Value};

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

const ACTION_TEMPLATE: &str = r#"// Add a new action below. Save and quit to register.

custom
    my-action
        alias ma
        cmd echo hello
"#;

pub fn open(args: &[String]) -> io::Result<()> {
    let target = args.first().map(|s| s.as_str()).unwrap_or("actions");
    match target {
        "actions" | "" => edit_actions_file(),
        "projects" => {
            let path = crate::registry::projects_list_path();
            ensure_file(&path, target)?;
            run_editor(&path).map(|_| ())
        }
        "aliases" => {
            let path = crate::registry::aliases_config_path();
            ensure_file(&path, target)?;
            run_editor(&path).map(|_| ())
        }
        other => {
            eprintln!("yus edit: unknown target '{other}' (try actions, projects, aliases)");
            std::process::exit(1);
        }
    }
}

pub fn edit_actions_file() -> io::Result<()> {
    let path = actions::actions_config_path();
    if !path.is_file() {
        actions::load_actions();
    }
    run_editor(&path).map(|_| ())
}

pub fn edit_all_actions() -> io::Result<()> {
    edit_actions_file()
}

pub fn add_action_template() -> io::Result<()> {
    let tmp = std::env::temp_dir().join(format!("yus-action-{}.yus", std::process::id()));
    fs::write(&tmp, ACTION_TEMPLATE)?;

    let status = run_editor(&tmp)?;
    if !status.success() {
        let _ = fs::remove_file(&tmp);
        return Ok(());
    }

    let contents = fs::read_to_string(&tmp)?;
    let _ = fs::remove_file(&tmp);

    let doc = dsl::parse(&contents).map_err(|e| {
        io::Error::new(io::ErrorKind::InvalidData, e.to_string())
    })?;

    let mut added = 0usize;
    for ns in &doc.namespaces {
        for entry in &ns.entries {
            actions::append_entry(&ns.name, entry.clone())?;
            added += 1;
        }
    }

    if added == 0 {
        println!("yus: no action added (empty or comment-only)");
    } else {
        println!("yus: added {added} action(s)");
    }
    Ok(())
}

pub fn edit_action_file(path: &PathBuf) -> io::Result<()> {
    if !path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} not found", path.display()),
        ));
    }
    run_editor(path).map(|_| ())
}

fn ensure_file(path: &Path, kind: &str) -> io::Result<()> {
    if path.is_file() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let default = match kind {
        "projects" => "# One path per line\n".into(),
        "aliases" => "[aliases]\n".into(),
        _ => String::new(),
    };
    if !default.is_empty() {
        fs::write(path, default)?;
    }
    Ok(())
}

fn editor() -> String {
    std::env::var("EDITOR").unwrap_or_else(|_| "nvim".into())
}

fn run_editor(path: &Path) -> io::Result<std::process::ExitStatus> {
    let editor = editor();
    let program = editor.split_whitespace().next().unwrap_or("nvim");
    let extra: Vec<&str> = editor.split_whitespace().skip(1).collect();
    let mut cmd = Command::new(program);
    for arg in &extra {
        cmd.arg(arg);
    }
    cmd.arg(path);
    cmd.status()
}

#[allow(dead_code)]
pub fn make_entry(cmd: &str, mnemonic: Option<&str>, hotkey: Option<char>) -> Entry {
    use std::collections::HashMap;
    let mut fields = HashMap::new();
    fields.insert("cmd".into(), Value::String(cmd.into()));
    if let Some(m) = mnemonic {
        fields.insert("mnemonic".into(), Value::String(m.into()));
    }
    if let Some(h) = hotkey {
        fields.insert("hotkey".into(), Value::String(h.to_string()));
    }
    Entry {
        name: "my-action".into(),
        fields,
    }
}
