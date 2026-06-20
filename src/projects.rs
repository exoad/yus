use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CODE_DIR: &str = "Code";
const PROJECTS_LIST: &str = ".config/yus/projects.list";

#[derive(Clone)]
pub struct Project {
    pub name: String,
    pub path: PathBuf,
    pub git_branch: Option<String>,
    pub git_dirty: bool,
    pub git_ahead: u32,
    pub git_behind: u32,
}

pub fn scan_projects() -> Vec<Project> {
    let home = dirs::home_dir().unwrap_or_default();
    let code = home.join(CODE_DIR);
    let mut seen = std::collections::HashSet::new();
    let mut projects = Vec::new();

    if code.is_dir() {
        if let Ok(entries) = fs::read_dir(&code) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if name.starts_with('.') {
                        continue;
                    }
                    seen.insert(path.clone());
                    let (branch, dirty, ahead, behind) = git_status(&path);
                    projects.push(Project {
                        name,
                        git_branch: branch,
                        git_dirty: dirty,
                        git_ahead: ahead,
                        git_behind: behind,
                        path,
                    });
                }
            }
        }
    }

    // Extra paths from projects.list
    let list_path = home.join(PROJECTS_LIST);
    if let Ok(contents) = fs::read_to_string(&list_path) {
        for line in contents.lines() {
            let line = line.trim().to_string();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let path = shellexpand(&line);
            if path.is_dir() && !seen.contains(&path) {
                seen.insert(path.clone());
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let (branch, dirty, ahead, behind) = git_status(&path);
                projects.push(Project {
                    name,
                    git_branch: branch,
                    git_dirty: dirty,
                    git_ahead: ahead,
                    git_behind: behind,
                    path,
                });
            }
        }
    }

    projects.sort_by(|a, b| a.name.cmp(&b.name));
    projects
}

fn git_status(path: &Path) -> (Option<String>, bool, u32, u32) {
    let output = match Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["status", "--porcelain", "-b", "--no-optional-locks"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return (None, false, 0, 0),
    };

    if !output.status.success() {
        return (None, false, 0, 0);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();

    // First line: ## branch...remote [ahead X, behind Y]
    let branch_line = lines.next().unwrap_or("");
    let (branch, ahead, behind) = parse_branch_line(branch_line);

    // Remaining lines indicate dirty state
    let dirty = lines.next().is_some();

    (branch, dirty, ahead, behind)
}

fn parse_branch_line(line: &str) -> (Option<String>, u32, u32) {
    // "## main...origin/main [ahead 2, behind 3]"
    // "## main"
    // "## main...origin/main"
    if !line.starts_with("## ") {
        return (None, 0, 0);
    }
    let rest = &line[3..];
    let branch = if let Some(pos) = rest.find("...") {
        rest[..pos].to_string()
    } else if let Some(pos) = rest.find('[') {
        rest[..pos].trim().to_string()
    } else {
        rest.trim().to_string()
    };

    let ahead = extract_count(rest, "ahead ");
    let behind = extract_count(rest, "behind ");

    (Some(branch), ahead, behind)
}

fn extract_count(s: &str, prefix: &str) -> u32 {
    if let Some(pos) = s.find(prefix) {
        let start = pos + prefix.len();
        let end = s[start..]
            .find(|c: char| !c.is_ascii_digit())
            .map(|p| start + p)
            .unwrap_or(s.len());
        s[start..end].parse().unwrap_or(0)
    } else {
        0
    }
}

fn shellexpand(s: &str) -> PathBuf {
    let s = s.replace("$HOME", &dirs::home_dir().unwrap_or_default().to_string_lossy());
    let s = s.replace('~', &dirs::home_dir().unwrap_or_default().to_string_lossy());
    PathBuf::from(s)
}
