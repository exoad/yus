use crate::actions::{self, Action, Provider};
use crate::edit;
use crate::frecency::JumpEntry;
use crate::projects::Project;
use crate::registry::{self, Registry};
use crate::sessions::{self, Session};
use crate::ssh::SshHost;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::collections::HashMap;
use std::time::Duration;

pub enum Tab {
    Actions,
    Projects,
    Sessions,
    Jump,
    Hosts,
}

pub enum Mode {
    Normal,
    PickingProvider,
}

const PAGE_SIZE: usize = 12;

pub struct App {
    pub tab: Tab,
    pub mode: Mode,
    pub selected: usize,
    pub projects: Vec<Project>,
    pub sessions: Vec<Session>,
    pub jump_entries: Vec<JumpEntry>,
    pub hosts: Vec<SshHost>,
    pub actions: Vec<Action>,
    pub registry: Registry,
    pub hotkey_map: HashMap<char, String>,
    pub should_quit: bool,
    pub output: Option<String>,
    pub message: Option<String>,
    pub term_height: u16,
    pub composer: String,
    pub composer_pos: usize,
    pub providers: Vec<Provider>,
    pub provider_idx: usize,
    pub frame_count: u64,
    pub ticker_offset: usize,
    pub ticker_text: String,
    pub ticker_offset2: usize,
    pub ticker_text2: String,
    pub weather: String,
    pub hn_headline: String,
    pub location: String,
    pub quote_idx: usize,
    pending_g: bool,
}

impl App {
    pub fn with_data(
        projects: Vec<Project>,
        sessions: Vec<Session>,
        jump_entries: Vec<JumpEntry>,
        hosts: Vec<SshHost>,
        actions: Vec<Action>,
        registry: Registry,
    ) -> Self {
        let hotkey_map: HashMap<char, String> = actions
            .iter()
            .filter_map(|a| a.hotkey.map(|k| (k, a.command.clone())))
            .collect();

        Self {
            tab: Tab::Actions,
            mode: Mode::Normal,
            selected: 0,
            projects,
            sessions,
            jump_entries,
            hosts,
            actions,
            registry,
            hotkey_map,
            should_quit: false,
            output: None,
            message: None,
            term_height: 24,
            composer: String::new(),
            composer_pos: 0,
            providers: actions::providers(),
            provider_idx: 0,
            frame_count: 0,
            ticker_offset: 0,
            ticker_text: String::new(),
            ticker_offset2: 0,
            ticker_text2: String::new(),
            weather: String::new(),
            hn_headline: String::new(),
            location: String::new(),
            quote_idx: 0,
            pending_g: false,
        }
    }

    pub fn handle_events(&mut self) -> std::io::Result<()> {
        if !event::poll(Duration::from_millis(100))? {
            return Ok(()); // no event — ticker keeps animating
        }
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                // Ctrl+C always quits
                if key.code == KeyCode::Char('c')
                    && key.modifiers.contains(KeyModifiers::CONTROL)
                {
                    if matches!(self.mode, Mode::PickingProvider) {
                        self.mode = Mode::Normal;
                        return Ok(());
                    }
                    self.should_quit = true;
                    return Ok(());
                }

                // Ctrl+D / Ctrl+U page movement
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    match key.code {
                        KeyCode::Char('d') => {
                            self.page_down();
                            return Ok(());
                        }
                        KeyCode::Char('u') => {
                            self.page_up();
                            return Ok(());
                        }
                        _ => {}
                    }
                }

                match self.mode {
                    Mode::PickingProvider => self.handle_picker_key(key.code),
                    Mode::Normal => self.handle_normal_key(key.code),
                }
            }
        }
        Ok(())
    }

    fn handle_picker_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
            }
            KeyCode::Enter => {
                if let Some(p) = self.providers.get(self.provider_idx) {
                    self.output = Some(p.command.clone());
                    self.should_quit = true;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.provider_idx > 0 {
                    self.provider_idx -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.provider_idx + 1 < self.providers.len() {
                    self.provider_idx += 1;
                }
            }
            _ => {}
        }
    }

    fn handle_normal_key(&mut self, code: KeyCode) {
        // Safety: clamp cursor to valid range
        self.composer_pos = self.composer_pos.min(self.composer.len());

        // Shared across all tabs
        match code {
            KeyCode::Char('q') => { self.should_quit = true; return; }
            KeyCode::Esc => { self.go_back(); return; }
            KeyCode::Char('1') => { self.switch_tab(Tab::Actions); return; }
            KeyCode::Char('2') => { self.switch_tab(Tab::Projects); return; }
            KeyCode::Char('3') => { self.switch_tab(Tab::Sessions); return; }
            KeyCode::Char('4') => { self.switch_tab(Tab::Jump); return; }
            KeyCode::Char('5') => { self.switch_tab(Tab::Hosts); return; }
            KeyCode::Tab => { self.next_tab(); return; }
            KeyCode::Up | KeyCode::Char('k') => { self.move_up(); return; }
            KeyCode::Down | KeyCode::Char('j') => { self.move_down(); return; }
            KeyCode::Char('G') => { self.move_bottom(); return; }
            _ => {}
        }

        // Composer editing
        match code {
            KeyCode::Enter => {
                if self.composer.is_empty() {
                    self.select();
                }
                return;
            }
            KeyCode::Backspace => {
                if self.composer_pos > 0 {
                    self.composer_pos -= 1;
                    self.composer.remove(self.composer_pos);
                    self.selected = 0;
                }
                return;
            }
            KeyCode::Delete => {
                if self.composer_pos < self.composer.len() {
                    self.composer.remove(self.composer_pos);
                    self.selected = 0;
                }
                return;
            }
            KeyCode::Left => {
                if self.composer_pos > 0 {
                    self.composer_pos -= 1;
                }
                return;
            }
            KeyCode::Right => {
                if self.composer_pos < self.composer.len() {
                    self.composer_pos += 1;
                }
                return;
            }
            KeyCode::Home => {
                self.composer_pos = 0;
                return;
            }
            KeyCode::End => {
                self.composer_pos = self.composer.len();
                return;
            }
            _ => {}
        }

        // Actions tab: hotkeys + edit keys
        if matches!(self.tab, Tab::Actions) {
            match code {
                KeyCode::Char('e') => {
                    self.edit_current();
                    return;
                }
                KeyCode::Char('n') => {
                    self.add_action();
                    return;
                }
                KeyCode::Char('d') => {
                    self.delete_current_action();
                    return;
                }
                _ => {}
            }
            if let KeyCode::Char(c) = code {
                if let Some(cmd) = self.hotkey_map.get(&c).cloned() {
                    if let Some(idx) = cmd.strip_prefix("pick:") {
                        if let Ok(i) = idx.parse::<usize>() {
                            self.provider_idx = i.min(self.providers.len().saturating_sub(1));
                            self.mode = Mode::PickingProvider;
                            return;
                        }
                    }
                    self.output = Some(cmd);
                    self.should_quit = true;
                } else {
                    self.composer.insert(self.composer_pos, c);
                    self.composer_pos += 1;
                    self.selected = 0;
                }
            }
            return;
        }

        // Other tabs: special keys handled first, rest go to composer
        match code {
            KeyCode::Char('g') => {
                if self.pending_g {
                    self.pending_g = false;
                    self.move_top();
                } else {
                    self.pending_g = true;
                }
            }
            KeyCode::Char('e') => {
                self.edit_current();
            }
            KeyCode::Char('s') => {
                self.save_current();
            }
            KeyCode::Char('l') => { self.load_current(); }
            KeyCode::Char('d') => { self.delete_current(); }
            KeyCode::Char(c) => {
                self.composer.insert(self.composer_pos, c);
                self.composer_pos += 1;
                self.selected = 0;
            }
            _ => {
                if self.pending_g {
                    self.pending_g = false;
                }
            }
        }
    }

    fn edit_current(&mut self) {
        match self.tab {
            Tab::Actions => {
                if edit::edit_all_actions().is_ok() {
                    self.reload_actions();
                    self.message = Some("reloaded actions".into());
                }
            }
            Tab::Projects => {
                let path = registry::projects_list_path();
                if edit::edit_action_file(&path).is_ok() {
                    self.projects = crate::projects::scan_projects();
                    self.registry = registry::build();
                    self.message = Some("reloaded projects".into());
                }
            }
            Tab::Hosts => {
                let path = dirs::home_dir().unwrap_or_default().join(".ssh/config");
                if path.is_file() {
                    let _ = edit::edit_action_file(&path);
                    self.hosts = crate::ssh::parse_ssh_config();
                    self.registry = registry::build();
                }
            }
            Tab::Jump => {
                self.message = Some("jump entries come from directory history".into());
            }
            Tab::Sessions => {}
        }
    }

    fn add_action(&mut self) {
        match edit::add_action_template() {
            Ok(()) => {
                self.reload_actions();
                self.message = Some("action added".into());
            }
            Err(e) => self.message = Some(format!("Error: {e}")),
        }
    }

    fn delete_current_action(&mut self) {
        if !matches!(self.tab, Tab::Actions) {
            return;
        }
        let actions = self.filtered_actions();
        let Some(a) = actions.get(self.selected) else {
            return;
        };
        if a.command.starts_with("kitty:") {
            self.message = Some("cannot delete session-specific kitty action".into());
            return;
        }
        let category = a.category.clone();
        let name = a.name.clone();
        match actions::delete_entry(&category, &name) {
            Ok(true) => {
                self.reload_actions();
                self.message = Some(format!("Deleted '{name}'"));
            }
            Ok(false) => self.message = Some(format!("'{name}' not found in config")),
            Err(e) => self.message = Some(format!("Error: {e}")),
        }
    }

    fn reload_actions(&mut self) {
        let mut acts = actions::load_actions();
        if let Ok(cwd) = std::env::current_dir() {
            acts.extend(actions::kitty_actions(&cwd.to_string_lossy()));
        }
        self.hotkey_map = acts
            .iter()
            .filter_map(|a| a.hotkey.map(|k| (k, a.command.clone())))
            .collect();
        self.actions = acts;
        self.registry = registry::build();
        if self.selected >= self.list_len() {
            self.selected = self.list_len().saturating_sub(1);
        }
    }

    fn go_back(&mut self) {
        if !self.composer.is_empty() {
            self.composer.clear();
            self.composer_pos = 0;
            self.message = None;
        } else if !matches!(self.tab, Tab::Actions) {
            self.switch_tab(Tab::Actions);
        }
    }

    fn switch_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.selected = 0;
        self.composer.clear();
        self.composer_pos = 0;
        self.message = None;
        self.pending_g = false;
    }

    fn next_tab(&mut self) {
        let next = match self.tab {
            Tab::Actions => Tab::Projects,
            Tab::Projects => Tab::Sessions,
            Tab::Sessions => Tab::Jump,
            Tab::Jump => Tab::Hosts,
            Tab::Hosts => Tab::Actions,
        };
        self.switch_tab(next);
    }

    fn move_up(&mut self) {
        let len = self.list_len();
        if len > 0 {
            if self.selected > 0 {
                self.selected -= 1;
            } else {
                self.selected = len.saturating_sub(1);
            }
        }
    }

    fn move_down(&mut self) {
        let len = self.list_len();
        if len > 0 {
            if self.selected + 1 < len {
                self.selected += 1;
            } else {
                self.selected = 0;
            }
        }
    }

    fn move_top(&mut self) {
        self.selected = 0;
    }

    fn move_bottom(&mut self) {
        let len = self.list_len();
        if len > 0 {
            self.selected = len.saturating_sub(1);
        }
    }

    fn page_down(&mut self) {
        let len = self.list_len();
        if len > 0 {
            let page = (self.term_height.saturating_sub(4) / 2).max(PAGE_SIZE as u16) as usize;
            self.selected = (self.selected + page).min(len.saturating_sub(1));
        }
    }

    fn page_up(&mut self) {
        let page = (self.term_height.saturating_sub(4) / 2).max(PAGE_SIZE as u16) as usize;
        self.selected = self.selected.saturating_sub(page);
    }

    fn list_len(&self) -> usize {
        match self.tab {
            Tab::Actions => self.filtered_actions().len(),
            Tab::Projects => self.filtered_projects().len(),
            Tab::Sessions => self.sessions.len(),
            Tab::Jump => self.filtered_jump_entries().len(),
            Tab::Hosts => self.filtered_hosts().len(),
        }
    }

    fn select(&mut self) {
        match self.tab {
            Tab::Actions => {
                let actions = self.filtered_actions();
                if let Some(a) = actions.get(self.selected).cloned() {
                    if let Some(idx) = a.command.strip_prefix("pick:") {
                        if let Ok(i) = idx.parse::<usize>() {
                            self.provider_idx = i.min(self.providers.len().saturating_sub(1));
                            self.mode = Mode::PickingProvider;
                            return;
                        }
                    }
                    self.output = Some(a.command.clone());
                    self.should_quit = true;
                }
            }
            Tab::Projects => {
                let projects = self.filtered_projects();
                if let Some(p) = projects.get(self.selected) {
                    self.output = Some(p.path.to_string_lossy().to_string());
                    self.should_quit = true;
                }
            }
            Tab::Sessions => {
                if let Some(s) = self.sessions.get(self.selected) {
                    let name = s.name.clone();
                    match sessions::load_session(&name) {
                        Ok(()) => {
                            self.message = Some(format!("Loaded session: {name}"));
                        }
                        Err(e) => {
                            self.message = Some(format!("Error: {e}"));
                        }
                    }
                }
            }
            Tab::Jump => {
                let entries = self.filtered_jump_entries();
                if let Some(e) = entries.get(self.selected) {
                    self.output = Some(e.path.to_string_lossy().to_string());
                    self.should_quit = true;
                }
            }
            Tab::Hosts => {
                let hosts = self.filtered_hosts();
                if let Some(h) = hosts.get(self.selected) {
                    let user_flag = h
                        .user
                        .as_ref()
                        .map(|u| format!(" -l {u}"))
                        .unwrap_or_default();
                    let port_flag = h
                        .port
                        .map(|p| format!(" -p {p}"))
                        .unwrap_or_default();
                    self.output = Some(format!("ssh{port_flag}{user_flag} {}", h.host));
                    self.should_quit = true;
                }
            }
        }
    }

    fn save_current(&mut self) {
        match self.tab {
            Tab::Projects => {
                let name = self
                    .filtered_projects()
                    .get(self.selected)
                    .map(|p| p.name.clone());
                if let Some(name) = name {
                    match sessions::save_session(&name) {
                        Ok(count) => {
                            self.message =
                                Some(format!("Saved '{name}' ({count} windows)"));
                            self.sessions = sessions::list_sessions();
                        }
                        Err(e) => {
                            self.message = Some(format!("Error: {e}"));
                        }
                    }
                }
            }
            Tab::Sessions => {
                match sessions::save_session("default") {
                    Ok(count) => {
                        self.message =
                            Some(format!("Saved 'default' ({count} windows)"));
                        self.sessions = sessions::list_sessions();
                    }
                    Err(e) => {
                        self.message = Some(format!("Error: {e}"));
                    }
                }
            }
            _ => {}
        }
    }

    fn load_current(&mut self) {
        if matches!(self.tab, Tab::Projects) {
            let name = self
                .filtered_projects()
                .get(self.selected)
                .map(|p| p.name.clone());
            if let Some(name) = name {
                let file = sessions::sessions_dir().join(&name);
                if file.is_file() {
                    match sessions::load_session(&name) {
                        Ok(()) => self.message = Some(format!("Loaded '{name}'")),
                        Err(e) => self.message = Some(format!("Error: {e}")),
                    }
                } else {
                    self.message = Some(format!("No session '{name}'"));
                }
            }
        }
    }

    fn delete_current(&mut self) {
        if matches!(self.tab, Tab::Sessions) {
            let name = self
                .sessions
                .get(self.selected)
                .map(|s| s.name.clone());
            if let Some(name) = name {
                if let Err(e) = sessions::delete_session(&name) {
                    self.message = Some(format!("Error: {e}"));
                } else {
                    self.message = Some(format!("Deleted '{name}'"));
                    self.sessions = sessions::list_sessions();
                    if self.selected >= self.sessions.len() {
                        self.selected = self.sessions.len().saturating_sub(1);
                    }
                }
            }
        }
    }

    pub fn filtered_actions(&self) -> Vec<&Action> {
        if self.composer.is_empty() {
            self.actions.iter().collect()
        } else {
            let q = self.composer.to_lowercase();
            self.actions
                .iter()
                .filter(|a| {
                    a.name.to_lowercase().contains(&q)
                        || a.category.to_lowercase().contains(&q)
                        || self.registry.mnemonic_for_action(a).to_lowercase().contains(&q)
                })
                .collect()
        }
    }

    pub fn filtered_projects(&self) -> Vec<&Project> {
        if self.composer.is_empty() {
            self.projects.iter().collect()
        } else {
            let q = self.composer.to_lowercase();
            self.projects
                .iter()
                .filter(|p| {
                    p.name.to_lowercase().contains(&q)
                        || self.registry.mnemonic_for_project(p).to_lowercase().contains(&q)
                })
                .collect()
        }
    }

    pub fn filtered_jump_entries(&self) -> Vec<&JumpEntry> {
        if self.composer.is_empty() {
            self.jump_entries.iter().collect()
        } else {
            let q = self.composer.to_lowercase();
            self.jump_entries
                .iter()
                .filter(|e| {
                    e.path.to_string_lossy().to_lowercase().contains(&q)
                        || self
                            .registry
                            .mnemonic_for_jump(e)
                            .to_lowercase()
                            .contains(&q)
                })
                .collect()
        }
    }

    pub fn filtered_hosts(&self) -> Vec<&SshHost> {
        if self.composer.is_empty() {
            self.hosts.iter().collect()
        } else {
            let q = self.composer.to_lowercase();
            self.hosts
                .iter()
                .filter(|h| {
                    h.hostname.to_lowercase().contains(&q)
                        || h.host.to_lowercase().contains(&q)
                        || self.registry.mnemonic_for_host(h).to_lowercase().contains(&q)
                })
                .collect()
        }
    }

    pub fn display_mnemonic_action(&self, a: &Action) -> String {
        format!("a:{}", self.registry.mnemonic_for_action(a))
    }

    pub fn display_mnemonic_project(&self, p: &Project) -> String {
        format!("p:{}", self.registry.mnemonic_for_project(p))
    }

    pub fn display_mnemonic_host(&self, h: &SshHost) -> String {
        format!("h:{}", self.registry.mnemonic_for_host(h))
    }

    pub fn display_mnemonic_jump(&self, e: &JumpEntry) -> String {
        format!("j:{}", self.registry.mnemonic_for_jump(e))
    }

    pub fn display_mnemonic_session(&self, s: &Session) -> String {
        format!("s:{}", self.registry.mnemonic_for_session(s))
    }
}
