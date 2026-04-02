mod app;
mod search;
mod session;
mod ui;

use app::{App, Panel};
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::prelude::*;
use std::io;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Determine base directory
    let base_dir = dirs::home_dir()
        .map(|h| h.join(".claude").join("projects"))
        .unwrap_or_else(|| PathBuf::from("~/.claude/projects"));

    if !base_dir.exists() {
        eprintln!(
            "Claude Code projects directory not found at: {}",
            base_dir.display()
        );
        eprintln!("Make sure you have Claude Code installed and have used it at least once.");
        std::process::exit(1);
    }

    // Check for CLI arguments
    let args: Vec<String> = std::env::args().collect();

    // Handle --test mode for non-interactive verification
    if args.iter().any(|a| a == "--test") {
        let query = args.last().unwrap();
        if query == "--test" {
            eprintln!("Usage: cc-logs-search --test <query>");
            std::process::exit(1);
        }
        let projects = session::discover_projects(&base_dir);
        eprintln!("Discovered {} projects", projects.len());
        let total_sessions: usize = projects.iter().map(|p| p.sessions.len()).sum();
        eprintln!("Total sessions: {}", total_sessions);
        let results = search::search_all(&projects, query, true);
        eprintln!(
            "Found {} matches in {} projects",
            results.total_matches,
            results.projects.len()
        );
        for proj in &results.projects {
            eprintln!("  {} ({} sessions)", proj.original_path, proj.sessions.len());
            for sess in &proj.sessions {
                let label = if !sess.summary.is_empty() {
                    &sess.summary
                } else if !sess.first_prompt.is_empty() {
                    &sess.first_prompt
                } else {
                    &sess.session_id
                };
                eprintln!(
                    "    {} matches - {}",
                    sess.match_count,
                    &label[..label.len().min(80)]
                );
            }
        }
        return Ok(());
    }

    let initial_search = args.get(1).cloned();

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app
    let mut app = App::new(base_dir);

    // If search term provided via CLI, run search immediately
    if let Some(ref term) = initial_search {
        app.search_input = term.clone();
        app.cursor_position = term.len();
        app.do_search();
    }

    // Main loop
    let result = run_app(&mut terminal, &mut app);

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(err) = result {
        eprintln!("Error: {}", err);
        std::process::exit(1);
    }

    Ok(())
}

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        terminal.draw(|f| ui::draw(f, app))?;

        if app.should_quit {
            return Ok(());
        }

        if let Event::Key(key) = event::read()? {
            handle_key(app, key);
        }
    }
}

fn handle_key(app: &mut App, key: KeyEvent) {
    // Global shortcuts
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        app.should_quit = true;
        return;
    }

    match app.active_panel {
        Panel::Search => handle_search_key(app, key),
        Panel::Results => handle_results_key(app, key),
        Panel::Chat => handle_chat_key(app, key),
    }
}

fn handle_search_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Enter => {
            app.do_search();
        }
        KeyCode::Esc => {
            if app.results.is_some() {
                app.active_panel = Panel::Results;
            } else {
                app.should_quit = true;
            }
        }
        KeyCode::Char('i') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.case_insensitive = !app.case_insensitive;
            app.status_message = format!(
                "Case sensitivity: {}",
                if app.case_insensitive {
                    "insensitive"
                } else {
                    "sensitive"
                }
            );
        }
        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.search_input.clear();
            app.cursor_position = 0;
        }
        KeyCode::Backspace => app.delete_char(),
        KeyCode::Delete => app.delete_char_forward(),
        KeyCode::Left => app.move_cursor_left(),
        KeyCode::Right => app.move_cursor_right(),
        KeyCode::Home => app.move_cursor_home(),
        KeyCode::End => app.move_cursor_end(),
        KeyCode::Char(c) => app.enter_char(c),
        _ => {}
    }
}

fn handle_results_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc | KeyCode::Char('h') => {
            app.results_back();
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.results_move_up();
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.results_move_down();
        }
        KeyCode::Enter | KeyCode::Char('l') => {
            app.results_enter();
        }
        KeyCode::Char('s') => {
            app.toggle_sort();
        }
        KeyCode::Char('/') => {
            app.active_panel = Panel::Search;
        }
        KeyCode::Char('q') => {
            app.should_quit = true;
        }
        _ => {}
    }
}

fn handle_chat_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc | KeyCode::Char('h') => {
            app.active_panel = Panel::Results;
        }
        KeyCode::Char('n') => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                app.prev_match();
            } else {
                app.next_match();
            }
        }
        KeyCode::Char('N') => {
            app.prev_match();
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.chat_scroll_up(1);
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.chat_scroll_down(1);
        }
        KeyCode::PageUp => {
            app.chat_scroll_up(20);
        }
        KeyCode::PageDown => {
            app.chat_scroll_down(20);
        }
        KeyCode::Home | KeyCode::Char('g') => {
            app.chat_scroll = 0;
        }
        KeyCode::End | KeyCode::Char('G') => {
            app.chat_scroll = usize::MAX / 2;
        }
        KeyCode::Char('/') => {
            app.active_panel = Panel::Search;
        }
        KeyCode::Char('q') => {
            app.should_quit = true;
        }
        _ => {}
    }
}
