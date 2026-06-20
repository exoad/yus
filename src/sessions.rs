use std::fs;
use std::io::{self, BufRead};
use std::path::PathBuf;
use std::process::Command;

const SESSIONS_DIR: &str = ".config/yus/sessions";

#[derive(Clone)]
pub struct Session {
    pub name: String,
    pub window_count: usize,
}

pub fn sessions_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(SESSIONS_DIR)
}

pub fn list_sessions() -> Vec<Session> {
    let dir = sessions_dir();
    let mut sessions = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let name = path
                    .file_stem()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let count = count_lines(&path);
                sessions.push(Session {
                    name,
                    window_count: count,
                });
            }
        }
    }
    sessions.sort_by(|a, b| a.name.cmp(&b.name));
    sessions
}

pub fn save_session(name: &str) -> io::Result<usize> {
    let dir = sessions_dir();
    fs::create_dir_all(&dir)?;

    let output = Command::new("kitty")
        .args(["@", "ls"])
        .output()?;

    if !output.status.success() {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            "kitty @ ls failed — are you in a kitty terminal?",
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let cwds: Vec<String> = parse_kitty_ls(&stdout);

    let path = dir.join(name);
    fs::write(&path, cwds.join("\n") + "\n")?;
    Ok(cwds.len())
}

pub fn load_session(name: &str) -> io::Result<()> {
    let path = sessions_dir().join(name);
    if !path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("session '{name}' not found"),
        ));
    }

    let file = fs::File::open(&path)?;
    for line in io::BufReader::new(file).lines() {
        let dir = line?;
        if dir.is_empty() || !PathBuf::from(&dir).is_dir() {
            continue;
        }
        // Try launch first (new OS window), then new-window (new tab)
        let result = Command::new("kitty")
            .args(["@", "launch", "--cwd", &dir])
            .output();
        if result.is_err() || result.unwrap().status.success() == false {
            let _ = Command::new("kitty")
                .args(["@", "new-window", "--cwd", &dir])
                .output();
        }
    }
    Ok(())
}

pub fn delete_session(name: &str) -> io::Result<()> {
    let path = sessions_dir().join(name);
    if path.is_file() {
        fs::remove_file(&path)?;
    }
    Ok(())
}

fn count_lines(path: &std::path::Path) -> usize {
    fs::read_to_string(path)
        .map(|s| s.lines().filter(|l| !l.is_empty()).count())
        .unwrap_or(0)
}

fn parse_kitty_ls(json: &str) -> Vec<String> {
    // Simple byte-level parsing — extract "cwd" values from JSON
    let mut cwds = Vec::new();
    let bytes = json.as_bytes();
    let mut i = 0;
    while i + 5 <= bytes.len() {
        if &bytes[i..i + 5] == b"\"cwd\"" {
            // Skip ": "
            let mut j = i + 5;
            while j < bytes.len() && (bytes[j] == b':' || bytes[j] == b' ') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'"' {
                j += 1;
                let start = j;
                while j < bytes.len() {
                    if bytes[j] == b'\\' {
                        j += 2;
                    } else if bytes[j] == b'"' {
                        break;
                    } else {
                        j += 1;
                    }
                }
                let val = String::from_utf8_lossy(&bytes[start..j]).to_string();
                if !val.is_empty() && val != "/" {
                    cwds.push(val);
                }
                i = j;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    cwds
}
