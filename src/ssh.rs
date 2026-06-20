use std::fs;
use std::io::{BufRead, BufReader};

const SSH_CONFIG: &str = ".ssh/config";

#[derive(Clone)]
pub struct SshHost {
    pub hostname: String,
    pub host: String,
    pub user: Option<String>,
    pub port: Option<u16>,
}

pub fn parse_ssh_config() -> Vec<SshHost> {
    let path = dirs::home_dir()
        .unwrap_or_default()
        .join(SSH_CONFIG);
    let file = match fs::File::open(&path) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };

    let mut hosts = Vec::new();
    let mut current_hostname = String::new();
    let mut current_host = String::new();
    let mut current_user: Option<String> = None;
    let mut current_port: Option<u16> = None;
    let mut in_host = false;

    for line in BufReader::new(file).lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => continue,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let lower = trimmed.to_lowercase();
        if lower.starts_with("host ") {
            // Save previous host
            if in_host && !current_hostname.is_empty() {
                hosts.push(SshHost {
                    hostname: current_hostname.clone(),
                    host: if current_host.is_empty() {
                        current_hostname.clone()
                    } else {
                        current_host.clone()
                    },
                    user: current_user.clone(),
                    port: current_port,
                });
            }
            // Start new host
            current_hostname = trimmed[5..].trim().to_string();
            current_host = String::new();
            current_user = None;
            current_port = None;
            in_host = true;
        } else if in_host {
            let (key, value) = match trimmed.split_once(char::is_whitespace) {
                Some((k, v)) => (k.trim().to_lowercase(), v.trim().to_string()),
                None => continue,
            };
            match key.as_str() {
                "hostname" => current_host = value,
                "user" => current_user = Some(value),
                "port" => current_port = value.parse().ok(),
                _ => {}
            }
        }
    }

    // Save last host
    if in_host && !current_hostname.is_empty() {
        hosts.push(SshHost {
            hostname: current_hostname.clone(),
            host: if current_host.is_empty() {
                current_hostname.clone()
            } else {
                current_host
            },
            user: current_user,
            port: current_port,
        });
    }

    hosts.sort_by(|a, b| a.hostname.cmp(&b.hostname));
    hosts
}
