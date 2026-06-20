use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const FRECENCY_FILE: &str = ".cache/yus/frecency";

#[derive(Clone)]
pub struct FrecencyEntry {
    pub timestamp: u64,
    pub path: String,
}

#[derive(Clone)]
pub struct JumpEntry {
    pub path: PathBuf,
    pub count: usize,
    pub score: u64,
}

fn frecency_path() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(FRECENCY_FILE)
}

pub fn load_frecency() -> Vec<FrecencyEntry> {
    let path = frecency_path();
    let mut entries = Vec::new();
    if let Ok(file) = fs::File::open(&path) {
        for line in BufReader::new(file).lines() {
            if let Ok(line) = line {
                if let Some((ts_str, p)) = line.split_once('|') {
                    if let Ok(ts) = ts_str.parse::<u64>() {
                        entries.push(FrecencyEntry {
                            timestamp: ts,
                            path: p.to_string(),
                        });
                    }
                }
            }
        }
    }
    entries
}

pub fn score_entries(entries: &[FrecencyEntry]) -> Vec<JumpEntry> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut agg: HashMap<String, (usize, u64)> = HashMap::new();
    for e in entries {
        let entry = agg.entry(e.path.clone()).or_insert((0, 0));
        entry.0 += 1;
        if e.timestamp > entry.1 {
            entry.1 = e.timestamp;
        }
    }

    let mut scored: Vec<JumpEntry> = agg
        .into_iter()
        .filter(|(path, _)| PathBuf::from(path).is_dir())
        .map(|(path, (count, last_visit))| {
            let age = now.saturating_sub(last_visit);
            let weight = if age < 3600 {
                100
            } else if age < 86400 {
                80
            } else if age < 604800 {
                50
            } else {
                30
            };
            let score = count as u64 * weight;
            JumpEntry {
                path: PathBuf::from(&path),
                count,
                score,
            }
        })
        .collect();

    scored.sort_by(|a, b| b.score.cmp(&a.score));
    scored
}
