use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

use crate::app::{App, Mode, Tab};

// ── gruvbox dark theme ─────────────────────────────────────────
const BLUE: Color = Color::Rgb(69, 133, 136);          // #458588
const GREEN: Color = Color::Rgb(152, 151, 26);         // #98971a
const YELLOW: Color = Color::Rgb(215, 153, 33);        // #d79921
const AQUA: Color = Color::Rgb(104, 157, 106);          // #689d6a
const FG0: Color = Color::Rgb(251, 241, 199);           // #fbf1c7  lightest
const FG1: Color = Color::Rgb(235, 219, 178);           // #ebdbb2  bright
const FG4: Color = Color::Rgb(168, 153, 132);           // #a89984  dim/muted

pub fn render(f: &mut Frame, app: &mut App) {
    app.term_height = f.area().height;
    app.frame_count = app.frame_count.wrapping_add(1);
    let area = f.area();
    let chunks = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(area);

    // Content
    let inner = inner_block(chunks[0]);
    if matches!(app.mode, Mode::PickingProvider) {
        render_picker(f, app, inner);
    } else {
        match app.tab {
            Tab::Actions => render_actions(f, app, inner),
            Tab::Projects => render_projects(f, app, inner),
            Tab::Sessions => render_sessions(f, app, inner),
            Tab::Jump => render_jump(f, app, inner),
            Tab::Hosts => render_hosts(f, app, inner),
        }
    }

    // Info ticker (real-world: quotes, weather, HN) — slower scroll
    render_ticker_info(f, app, chunks[1]);

    // System ticker (time, battery, uptime, stats) — faster scroll
    render_ticker_sys(f, app, chunks[2]);

    // Tab bar
    let (tabs, hints) = status_bars(app);
    f.render_widget(
        Paragraph::new(tabs).style(Style::default().fg(FG4)),
        chunks[3],
    );

    // Hint bar (or message)
    let hint_line = app.message.as_ref().map(|m| m.as_str()).unwrap_or(&hints);
    let hint_style = if app.message.is_some() {
        Style::default().fg(YELLOW)
    } else {
        Style::default().fg(FG4)
    };
    f.render_widget(Paragraph::new(hint_line).style(hint_style), chunks[4]);
}

fn status_bars(app: &App) -> (String, String) {
    let tabs = tab_pills(app);
    let filter = if !app.composer.is_empty() {
        format!(" /{}█", app.composer)
    } else {
        String::new()
    };
    let shortcuts = match app.tab {
        Tab::Actions => "<CR> run | e edit | n new | d delete | j/k nav | gg/G | <C-c> quit",
        Tab::Projects => "<CR> open | e edit | s save | l load | gg/G | <C-c> quit",
        Tab::Sessions => "s save | <CR> load | d delete | gg/G | <C-c> quit",
        Tab::Jump => "<CR> jump | gg/G | <C-c> quit",
        Tab::Hosts => "<CR> connect | e edit | gg/G | <C-c> quit",
    };
    let picker_hint = match app.mode {
        Mode::PickingProvider => format!("<CR> launch | j/k nav | <Esc> back | <C-c> quit"),
        _ => format!("{filter}  {shortcuts}"),
    };
    (tabs, picker_hint)
}

fn tab_pills(app: &App) -> String {
    let names = ["1 Actions", "2 Projects", "3 Sessions", "4 Jump", "5 Hosts"];
    let idx = match app.tab {
        Tab::Actions => 0,
        Tab::Projects => 1,
        Tab::Sessions => 2,
        Tab::Jump => 3,
        Tab::Hosts => 4,
    };
    names
        .iter()
        .enumerate()
        .map(|(i, n)| if i == idx { format!(" {n} ") } else { n.to_string() })
        .collect::<Vec<_>>()
        .join("  ")
}

fn sel_style(app: &App, selected: bool) -> Style {
    if selected && (app.frame_count / 5) % 2 == 0 {
        Style::default().fg(FG0).bg(BLUE)
    } else if selected {
        Style::default().fg(BLUE).bg(FG0)
    } else {
        Style::default().fg(FG1)
    }
}

fn dim_style(app: &App, selected: bool) -> Style {
    if selected && (app.frame_count / 5) % 2 == 0 {
        Style::default().fg(FG0).bg(BLUE)
    } else if selected {
        Style::default().fg(BLUE).bg(FG0)
    } else {
        Style::default().fg(FG4)
    }
}


// ── Actions tab ──────────────────────────────────────────────────

fn render_actions(f: &mut Frame, app: &App, area: Rect) {
    let inner = inner_block(area);
    let actions = app.filtered_actions();
    if actions.is_empty() {
        f.render_widget(
            Paragraph::new("  no matches").style(Style::default().fg(FG4)),
            inner,
        );
        return;
    }

    let visible = visible_range(inner.height as usize, actions.len(), app.selected);
    let mut lines: Vec<Line> = Vec::new();
    let mut last_cat = String::new();

    for i in visible.start..visible.end {
        if i >= actions.len() { break; }
        let a = &actions[i];
        let is_selected = i == app.selected;

        // Category header
        if a.category != last_cat {
            last_cat = a.category.clone();
            lines.push(Line::from(Span::styled(
                format!("  ── {last_cat} ──"),
                Style::default().fg(AQUA).add_modifier(Modifier::BOLD),
            )));
        }

        let sel = sel_style(app, is_selected);
        let dim = dim_style(app, is_selected);
        let marker = if is_selected { "● " } else { "  " };
        let mne = app.display_mnemonic_action(a);

        lines.push(Line::from(vec![
            Span::styled(marker, sel),
            Span::styled(format!("{:<14}", mne), sel.clone()),
            Span::styled(format!(" {:<22}", a.name), sel),
            Span::styled(format!("{:<36}", friendly_cmd(&a.command)), dim),
        ]));
    }

    f.render_widget(Paragraph::new(lines), inner);
}

// ── Projects tab ──────────────────────────────────────────────────

fn render_projects(f: &mut Frame, app: &App, area: Rect) {
    let inner = inner_block(area);
    let projects = app.filtered_projects();
    let visible = visible_range(inner.height as usize, projects.len(), app.selected);
    let mut lines: Vec<Line> = Vec::new();

    for i in visible.start..visible.end {
        if i >= projects.len() { break; }
        let p = &projects[i];
        let is_selected = i == app.selected;
        let marker = if is_selected { "● " } else { "  " };
        let sel = sel_style(app, is_selected);
        let git = if is_selected && (app.frame_count / 5) % 2 == 0 {
            Style::default().fg(FG0).bg(BLUE)
        } else if is_selected {
            Style::default().fg(BLUE).bg(FG0)
        } else {
            git_style_for(p)
        };

        lines.push(Line::from(vec![
            Span::styled(marker, sel),
            Span::styled(format!("{:<14}", app.display_mnemonic_project(p)), sel.clone()),
            Span::styled(format!("{:<25}", p.name), sel),
            Span::styled(format!("  {}", format_git_info(p)), git),
        ]));
    }

    f.render_widget(Paragraph::new(lines), inner);
}

// ── Sessions tab ──────────────────────────────────────────────────

fn render_sessions(f: &mut Frame, app: &App, area: Rect) {
    let inner = inner_block(area);
    let mut lines: Vec<Line> = Vec::new();

    if app.sessions.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No saved sessions. Press s to save current layout.",
            Style::default().fg(FG4),
        )));
    }

    for (i, s) in app.sessions.iter().enumerate() {
        let is_selected = i == app.selected;
        let marker = if is_selected { "● " } else { "  " };
        let sel = sel_style(app, is_selected);
        let dim = dim_style(app, is_selected);

        lines.push(Line::from(vec![
            Span::styled(marker, sel),
            Span::styled(format!("{:<14}", app.display_mnemonic_session(s)), sel.clone()),
            Span::styled(format!("{:<22}", s.name), sel),
            Span::styled(format!("{} windows", s.window_count), dim),
        ]));
    }

    f.render_widget(Paragraph::new(lines), inner);
}

// ── Jump tab ──────────────────────────────────────────────────────

fn render_jump(f: &mut Frame, app: &App, area: Rect) {
    let inner = inner_block(area);

    let entries = app.filtered_jump_entries();
    if entries.is_empty() {
        f.render_widget(
            Paragraph::new("  No directory history yet.").style(Style::default().fg(FG4)),
            inner,
        );
        return;
    }

    let visible = visible_range(inner.height as usize, entries.len(), app.selected);
    let mut lines: Vec<Line> = Vec::new();

    for i in visible.start..visible.end {
        if i >= entries.len() { break; }
        let e = &entries[i];
        let is_selected = i == app.selected;
        let marker = if is_selected { "● " } else { "  " };
        let sel = sel_style(app, is_selected);
        let dim = dim_style(app, is_selected);
        let path_str = e.path.to_string_lossy();

        lines.push(Line::from(vec![
            Span::styled(marker, sel),
            Span::styled(format!("{:<14}", app.display_mnemonic_jump(e)), sel.clone()),
            Span::styled(format!("{:<46}", path_str), sel),
            Span::styled(format!(" {}x", e.count), dim),
        ]));
    }

    f.render_widget(Paragraph::new(lines), inner);
}

// ── Hosts tab ─────────────────────────────────────────────────────

fn render_hosts(f: &mut Frame, app: &App, area: Rect) {
    let inner = inner_block(area);

    let hosts = app.filtered_hosts();
    if hosts.is_empty() {
        f.render_widget(
            Paragraph::new("  No SSH hosts found in ~/.ssh/config").style(Style::default().fg(FG4)),
            inner,
        );
        return;
    }

    let visible = visible_range(inner.height as usize, hosts.len(), app.selected);
    let mut lines: Vec<Line> = Vec::new();

    for i in visible.start..visible.end {
        if i >= hosts.len() { break; }
        let h = &hosts[i];
        let is_selected = i == app.selected;
        let marker = if is_selected { "● " } else { "  " };
        let sel = sel_style(app, is_selected);
        let dim = dim_style(app, is_selected);
        let user_str = h.user.as_deref().unwrap_or("-");
        let port_str = h.port.map(|p| p.to_string()).unwrap_or_else(|| "22".to_string());

        lines.push(Line::from(vec![
            Span::styled(marker, sel),
            Span::styled(format!("{:<14}", app.display_mnemonic_host(h)), sel.clone()),
            Span::styled(format!("{:<20}", h.hostname), sel),
            Span::styled(format!("{user_str}@{:<24} :{port_str}", h.host), dim),
        ]));
    }

    f.render_widget(Paragraph::new(lines), inner);
}

fn friendly_cmd(cmd: &str) -> String {
    if cmd.starts_with("pick:") {
        "→ select provider...".into()
    } else {
        cmd.to_string()
    }
}

// ── Info ticker (quotes, weather, HN) — slower ────────────────────

fn render_ticker_info(f: &mut Frame, app: &mut App, area: Rect) {
    // Rebuild info text every 60 frames
    if app.frame_count % 60 == 0 || app.ticker_text.is_empty() {
        // Location + weather + HN refresh every 3000 frames
        if app.frame_count < 60 && app.location.is_empty() {
            app.location = fetch_location();
        }
        if app.frame_count % 3000 == 0 || app.frame_count < 60 {
            app.weather = fetch_weather_detail(&app.location);
            app.hn_headline = fetch_hn_headline();
        }

        let quote = next_quote(app);

        let mut parts: Vec<String> = Vec::new();
        if !app.weather.is_empty() {
            parts.push(app.weather.clone());
        }
        parts.push(quote);
        if !app.hn_headline.is_empty() {
            parts.push(format!("HN: {}", app.hn_headline));
        }

        app.ticker_text = parts.join("  │  ");
    }

    // Scroll: 1 char per frame
    if !app.ticker_text.is_empty() {
        let text = format!("     {}     ", app.ticker_text);
        app.ticker_offset = (app.ticker_offset + 1) % text.len();
        let chars: Vec<char> = text.chars().collect();
        let w = area.width as usize;
        let mut visible = String::with_capacity(w);
        for i in 0..w {
            let idx = (app.ticker_offset + i) % chars.len();
            visible.push(chars[idx]);
        }
        let flip = (app.frame_count / 8) % 2 == 0;
        let style = if flip {
            Style::default().fg(FG0).bg(BLUE)
        } else {
            Style::default().fg(BLUE).bg(FG0)
        };
        f.render_widget(Paragraph::new(visible).style(style), area);
    }
}

// ── System ticker (time, battery, uptime, stats) — faster ──────────────

fn render_ticker_sys(f: &mut Frame, app: &mut App, area: Rect) {
    if app.frame_count % 30 == 0 || app.ticker_text2.is_empty() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let days_since_epoch = now / 86400;
        let day_names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let day_idx = ((days_since_epoch + 4) % 7) as usize;
        let h = ((now % 86400) / 3600) as u32;
        let m = ((now % 3600) / 60) as u32;
        let s = now % 60;

        let batt = battery();
        let up = uptime();

        // System metrics
        let load = sys_load();
        let mem = sys_mem();
        let disk = sys_disk();
        let procs = sys_procs();

        let mut parts = vec![format!("{} {h:02}:{m:02}:{s:02}", day_names[day_idx])];
        parts.push(format!("cpu:{load}"));
        if let Some(ref m) = mem { parts.push(format!("mem:{m}")); }
        if let Some(ref d) = disk { parts.push(format!("disk:{d}")); }
        if let Some(ref b) = batt { parts.push(format!("bat:{b}")); }
        if let Some(ref p) = procs { parts.push(format!("procs:{p}")); }
        parts.push(format!("up:{up}"));
        parts.push(format!("{} actions", app.actions.len()));
        parts.push(format!("{} projects", app.projects.len()));
        parts.push("yus".into());

        app.ticker_text2 = parts.join(" │ ");
    }

    // Scroll faster: 1 char per frame
    if !app.ticker_text2.is_empty() {
        let text = format!("     {}     ", app.ticker_text2);
        app.ticker_offset2 = (app.ticker_offset2 + 1) % text.len();
        let chars: Vec<char> = text.chars().collect();
        let w = area.width as usize;
        let mut visible = String::with_capacity(w);
        for i in 0..w {
            let idx = (app.ticker_offset2 + i) % chars.len();
            visible.push(chars[idx]);
        }
        let flip = (app.frame_count / 8) % 2 == 0;
        let style = if flip {
            Style::default().fg(BLUE).bg(FG0)
        } else {
            Style::default().fg(FG0).bg(BLUE)
        };
        f.render_widget(Paragraph::new(visible).style(style), area);
    }
}


fn battery() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("pmset")
            .args(["-g", "batt"])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout);
            for line in s.lines() {
                if line.contains('%') {
                    if let Some(pct) = line.split('%').next() {
                        let pct = pct.trim();
                        if let Some(num) = pct.split_whitespace().last() {
                            if !num.is_empty() {
                                return Some(format!("{num}%"));
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn uptime() -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("sysctl")
            .args(["-n", "kern.boottime"])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout);
            if let Some(sec_part) = s.strip_prefix("{ sec = ") {
                if let Some(sec_end) = sec_part.find(',') {
                    if let Ok(boot_secs) = sec_part[..sec_end].parse::<u64>() {
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs();
                        let up = now.saturating_sub(boot_secs);
                        let days = up / 86400;
                        let hrs = (up % 86400) / 3600;
                        if days > 0 { return format!("{days}d {hrs}h"); }
                        let mins = (up % 3600) / 60;
                        return format!("{hrs}h {mins}m");
                    }
                }
            }
        }
    }
    "—".into()
}

fn fetch_location() -> String {
    if let Ok(out) = std::process::Command::new("curl")
        .args(["-s", "--max-time", "2", "ipinfo.io/loc"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return s; // "37.3861,-122.0839"
            }
        }
    }
    String::new()
}

fn fetch_weather_detail(loc: &str) -> String {
    let coords = if loc.is_empty() { String::new() } else { loc.to_string() };
    if let Ok(out) = std::process::Command::new("curl")
        .args([
            "-s", "--max-time", "2",
            &format!("wttr.in/{coords}?format=%l:+%c+%t+(%C),+%h,+%w&m"),
        ])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() { return s; }
        }
    }
    // Fallback: no coordinates
    if let Ok(out) = std::process::Command::new("curl")
        .args(["-s", "--max-time", "2", "wttr.in?format=%l:+%c+%t+(%C),+%h,+%w&m"])
        .output()
    {
        if out.status.success() {
            return String::from_utf8_lossy(&out.stdout).trim().to_string();
        }
    }
    String::new()
}

fn fetch_hn_headline() -> String {
    // Get top story ID
    let ids = match std::process::Command::new("curl")
        .args(["-s", "--max-time", "3", "https://hacker-news.firebaseio.com/v0/topstories.json"])
        .output()
    {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => return String::new(),
    };
    // Extract first ID: [12345678, ...
    let first_id = ids.trim_start_matches('[').split(',').next().unwrap_or("").trim();
    if first_id.is_empty() { return String::new(); }

    // Get story title
    let url = format!("https://hacker-news.firebaseio.com/v0/item/{first_id}.json");
    match std::process::Command::new("curl")
        .args(["-s", "--max-time", "2", &url])
        .output()
    {
        Ok(o) if o.status.success() => {
            let json = String::from_utf8_lossy(&o.stdout);
            // Extract "title":"..."
            if let Some(start) = json.find(r#""title":""#) {
                let rest = &json[start + 9..];
                if let Some(end) = rest.find('"') {
                    return rest[..end].to_string();
                }
            }
            String::new()
        }
        _ => String::new(),
    }
}

fn next_quote(app: &mut App) -> String {
    let quotes = [
        "The best way to predict the future is to invent it.",
        "Simplicity is the ultimate sophistication.",
        "Make it work, make it right, make it fast.",
        "The only way to do great work is to love what you do.",
        "Less is more.",
        "First, solve the problem. Then write the code.",
        "Talk is cheap. Show me the code.",
        "Any sufficiently advanced technology is indistinguishable from magic.",
        "The computer was born to solve problems that did not exist before.",
        "Debugging is twice as hard as writing the code in the first place.",
        "Programs must be written for people to read, and only incidentally for machines to execute.",
        "Computers are good at following instructions, but not at reading your mind.",
        "The best error message is the one that never shows up.",
        "Walking on water and developing software from a specification are easy if both are frozen.",
        "It does not matter how slowly you go as long as you do not stop.",
        "In the middle of difficulty lies opportunity.",
        "What we do in life echoes in eternity.",
        "Code is like humor. When you have to explain it, it is bad.",
        "Perfection is achieved not when there is nothing more to add, but when there is nothing left to take away.",
        "The impediment to action advances action. What stands in the way becomes the way.",
        "We choose to go to the moon not because it is easy, but because it is hard.",
        "The secret of getting ahead is getting started.",
        "Do or do not. There is no try.",
        "If you are going through hell, keep going.",
        "The only limit to our realization of tomorrow is our doubts of today.",
    ];

    // Advance every 30 seconds (300 frames)
    let idx = (app.frame_count / 300) as usize;
    if idx != app.quote_idx {
        app.quote_idx = idx;
    }
    // Shuffle deterministically based on cycle number
    let cycle = app.quote_idx / quotes.len();
    let pos = app.quote_idx % quotes.len();
    let seed = (cycle as u64).wrapping_mul(31).wrapping_add(7);
    let mut indices: Vec<usize> = (0..quotes.len()).collect();
    for i in (1..indices.len()).rev() {
        let j = (seed.wrapping_add(i as u64).wrapping_mul(6364136223846793005) as usize) % (i + 1);
        indices.swap(i, j);
    }
    format!("\"{}\"", quotes[indices[pos]])
}

fn sys_load() -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("sysctl")
            .args(["-n", "vm.loadavg"])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout);
            if let Some(val) = s.trim().strip_prefix("{ ") {
                if let Some(end) = val.find(' ') {
                    return val[..end].to_string();
                }
            }
        }
    }
    "—".into()
}

fn sys_mem() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("vm_stat").output() {
            let s = String::from_utf8_lossy(&out.stdout);
            let mut free = 0u64;
            let mut active = 0u64;
            let mut wired = 0u64;
            let mut compressed = 0u64;
            for line in s.lines() {
                if line.starts_with("Pages free:")         { free = parse_vm(line); }
                else if line.starts_with("Pages active:")   { active = parse_vm(line); }
                else if line.starts_with("Pages wired down:"){ wired = parse_vm(line); }
                else if line.starts_with("Pages occupied by compressor:") { compressed = parse_vm(line); }
            }
            let used = active + wired + compressed;
            let total = free + used;
            if total > 0 {
                return Some(format!("{}%", (used * 100) / total));
            }
        }
    }
    None
}

fn parse_vm(line: &str) -> u64 {
    line.split_whitespace().last()
        .and_then(|s| s.trim_end_matches('.').parse().ok())
        .unwrap_or(0)
}

fn sys_disk() -> Option<String> {
    if let Ok(out) = std::process::Command::new("df").args(["-l", "/"]).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        if let Some(last) = s.lines().last() {
            for part in last.split_whitespace() {
                if part.ends_with('%') { return Some(part.to_string()); }
            }
        }
    }
    None
}

fn sys_procs() -> Option<String> {
    if let Ok(out) = std::process::Command::new("ps").args(["-A"]).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        let count = s.lines().count().saturating_sub(1);
        if count > 0 { return Some(count.to_string()); }
    }
    None
}

// ── Provider picker overlay ────────────────────────────────────────

fn render_picker(f: &mut Frame, app: &App, area: Rect) {
    let w = area.width.min(50);
    let h = (app.providers.len() + 4) as u16;
    let x = (area.width.saturating_sub(w)) / 2;
    let y = (area.height.saturating_sub(h)) / 2;
    let picker_area = Rect::new(area.x + x, area.y + y, w, h);

    let border = Block::bordered()
        .border_set(symbols::border::ROUNDED)
        .title(" Claude ")
        .style(Style::default().fg(BLUE));
    let inner = border.inner(picker_area);
    f.render_widget(border, picker_area);

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(""));

    for (i, p) in app.providers.iter().enumerate() {
        let is_selected = i == app.provider_idx;
        let marker = if is_selected { "● " } else { "  " };
        let sel = sel_style(app, is_selected);
        let dim = dim_style(app, is_selected);

        lines.push(Line::from(vec![
            Span::styled(format!("  {marker}"), sel.clone()),
            Span::styled(format!("{:<22}", p.label), sel),
            Span::styled(format!("{:<20}", p.name), dim),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  <CR> launch  <Esc> back",
        Style::default().fg(FG4),
    )));

    f.render_widget(Paragraph::new(lines), inner);
}

// ── helpers ───────────────────────────────────────────────────────

fn inner_block(area: Rect) -> Rect {
    Block::default().borders(Borders::NONE).inner(area)
}

fn format_git_info(p: &crate::projects::Project) -> String {
    let branch = p.git_branch.as_deref().unwrap_or("-");
    let status = if p.git_dirty { "~dirty" } else { "clean" };
    let mut tracker = String::new();
    if p.git_ahead > 0 { tracker.push_str(&format!(" ↑{}", p.git_ahead)); }
    if p.git_behind > 0 { tracker.push_str(&format!(" ↓{}", p.git_behind)); }
    format!("{:<22} {:<8}{}", branch, status, tracker)
}

fn git_style_for(p: &crate::projects::Project) -> Style {
    if p.git_branch.is_none() {
        Style::default().fg(FG4)
    } else if p.git_dirty {
        Style::default().fg(YELLOW)
    } else {
        Style::default().fg(GREEN)
    }
}

struct VisibleRange { start: usize, end: usize }

fn visible_range(height: usize, total: usize, selected: usize) -> VisibleRange {
    if total == 0 { return VisibleRange { start: 0, end: 0 }; }
    let half = height.saturating_sub(1) / 2;
    let start = selected.saturating_sub(half);
    let end = (start + height).min(total);
    VisibleRange { start, end }
}
