mod actions;
mod app;
mod dsl;
mod edit;
mod frecency;
mod projects;
mod registry;
mod sessions;
mod ssh;
mod ui;

use ratatui::{
    style::{Color, Style},
    widgets::Paragraph,
};
use std::fs;
use std::io::{self, IsTerminal};

const OUTPUT_FILE: &str = ".cache/yus/output";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [] => run_tui(),
        [edit, rest @ ..] if edit == "edit" => edit::open(rest).map(|_| ()),
        [add, action] if add == "add" && action == "action" => {
            edit::add_action_template().map(|_| ())
        }
        query => run_mnemonic(query),
    };

    if let Err(e) = result {
        eprintln!("yus: {e}");
        std::process::exit(1);
    }
}

fn run_mnemonic(args: &[String]) -> io::Result<()> {
    let registry = registry::build();
    match registry.resolve(args) {
        Ok(entry) => {
            match registry.execute(&entry)? {
                Some(out) => write_output(&out),
                None => Ok(()),
            }
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

fn write_output(out: &str) -> io::Result<()> {
    let path = dirs::home_dir().unwrap_or_default().join(OUTPUT_FILE);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, out)
}

fn run_tui() -> io::Result<()> {
    if !io::stdin().is_terminal() {
        eprintln!("yus: not a terminal; try `yus <mnemonic>` or `yus edit`");
        std::process::exit(1);
    }

    let mut terminal = ratatui::init();

    let _ = terminal.draw(|f| {
        let msg = Paragraph::new(" Loading...")
            .style(Style::default().fg(Color::Rgb(69, 133, 136)));
        f.render_widget(msg, f.area());
    });

    let projects = projects::scan_projects();
    let sessions = sessions::list_sessions();
    let jump_entries = frecency::score_entries(&frecency::load_frecency());
    let hosts = ssh::parse_ssh_config();
    let mut actions = actions::load_actions();
    if let Ok(cwd) = std::env::current_dir() {
        actions.extend(actions::kitty_actions(&cwd.to_string_lossy()));
    }
    let reg = registry::build();

    let mut app = app::App::with_data(projects, sessions, jump_entries, hosts, actions, reg);

    let result = tui_loop(&mut terminal, &mut app);
    ratatui::restore();

    match result {
        Ok(()) => {
            if let Some(ref out) = app.output {
                write_output(out)?;
            }
        }
        Err(e) => return Err(e),
    }
    Ok(())
}

fn tui_loop(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut app::App,
) -> io::Result<()> {
    while !app.should_quit {
        terminal.draw(|f| crate::ui::render(f, app))?;
        app.handle_events()?;
    }
    Ok(())
}
