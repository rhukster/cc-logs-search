#![allow(dead_code)]
use crate::search::{self, SearchResults};
use crate::session::{self, ChatMessage, ProjectInfo, ProjectMatches, SessionMatches};
use regex::Regex;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Search,
    Results,
    Chat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultsLevel {
    Project,
    Session,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    Name,
    Date,
    Matches,
}

impl SortMode {
    pub fn label(&self) -> &'static str {
        match self {
            SortMode::Name => "name",
            SortMode::Date => "date",
            SortMode::Matches => "matches",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            SortMode::Name => SortMode::Date,
            SortMode::Date => SortMode::Matches,
            SortMode::Matches => SortMode::Name,
        }
    }
}

pub struct App {
    pub should_quit: bool,
    pub active_panel: Panel,

    // Search
    pub search_input: String,
    pub cursor_position: usize,
    pub case_insensitive: bool,
    pub searching: bool,

    // Projects data
    pub projects: Vec<ProjectInfo>,
    pub base_dir: PathBuf,

    // Results
    pub results: Option<SearchResults>,
    pub results_level: ResultsLevel,
    pub selected_project_idx: usize,
    pub selected_session_idx: usize,
    pub results_scroll: usize,

    // Chat view
    pub chat_messages: Vec<ChatMessage>,
    pub chat_scroll: usize,
    pub chat_match_indices: Vec<usize>,
    pub current_match_idx: usize,
    pub chat_session_label: String,
    pub chat_project_label: String,

    // Compiled regex for highlighting
    pub highlight_regex: Option<Regex>,

    // Sort mode
    pub sort_mode: SortMode,

    // Status message
    pub status_message: String,
}

impl App {
    pub fn new(base_dir: PathBuf) -> Self {
        let projects = session::discover_projects(&base_dir);
        let project_count = projects.len();
        let session_count: usize = projects.iter().map(|p| p.sessions.len()).sum();

        Self {
            should_quit: false,
            active_panel: Panel::Search,
            search_input: String::new(),
            cursor_position: 0,
            case_insensitive: true,
            searching: false,
            projects,
            base_dir,
            results: None,
            results_level: ResultsLevel::Project,
            selected_project_idx: 0,
            selected_session_idx: 0,
            results_scroll: 0,
            chat_messages: Vec::new(),
            chat_scroll: 0,
            chat_match_indices: Vec::new(),
            current_match_idx: 0,
            chat_session_label: String::new(),
            chat_project_label: String::new(),
            highlight_regex: None,
            sort_mode: SortMode::Date,
            status_message: format!(
                "Found {} projects, {} sessions. Type a search term and press Enter.",
                project_count, session_count
            ),
        }
    }

    pub fn do_search(&mut self) {
        let query = self.search_input.trim().to_string();
        if query.is_empty() {
            self.status_message = "Enter a search term".to_string();
            return;
        }

        self.searching = true;
        self.status_message = format!("Searching for \"{}\"...", query);

        let pattern = if self.case_insensitive {
            format!("(?i){}", regex::escape(&query))
        } else {
            regex::escape(&query)
        };
        self.highlight_regex = Regex::new(&pattern).ok();

        let results = search::search_all(&self.projects, &query, self.case_insensitive);
        let total = results.total_matches;
        let proj_count = results.projects.len();
        let session_count: usize = results.projects.iter().map(|p| p.sessions.len()).sum();

        self.status_message = format!(
            "\"{}\" — {} matches in {} sessions across {} projects",
            query, total, session_count, proj_count
        );

        self.results = Some(results);
        self.results_level = ResultsLevel::Project;
        self.selected_project_idx = 0;
        self.selected_session_idx = 0;
        self.results_scroll = 0;
        self.sort_results();
        self.searching = false;

        if proj_count > 0 {
            self.active_panel = Panel::Results;
        }
    }

    pub fn enter_char(&mut self, c: char) {
        self.search_input.insert(self.cursor_position, c);
        self.cursor_position += c.len_utf8();
    }

    pub fn delete_char(&mut self) {
        if self.cursor_position > 0 {
            let prev = self.search_input[..self.cursor_position]
                .chars()
                .last()
                .map_or(0, |c| c.len_utf8());
            self.search_input
                .drain((self.cursor_position - prev)..self.cursor_position);
            self.cursor_position -= prev;
        }
    }

    pub fn delete_char_forward(&mut self) {
        if self.cursor_position < self.search_input.len() {
            let next = self.search_input[self.cursor_position..]
                .chars()
                .next()
                .map_or(0, |c| c.len_utf8());
            self.search_input
                .drain(self.cursor_position..(self.cursor_position + next));
        }
    }

    pub fn move_cursor_left(&mut self) {
        if self.cursor_position > 0 {
            let prev = self.search_input[..self.cursor_position]
                .chars()
                .last()
                .map_or(0, |c| c.len_utf8());
            self.cursor_position -= prev;
        }
    }

    pub fn move_cursor_right(&mut self) {
        if self.cursor_position < self.search_input.len() {
            let next = self.search_input[self.cursor_position..]
                .chars()
                .next()
                .map_or(0, |c| c.len_utf8());
            self.cursor_position += next;
        }
    }

    pub fn move_cursor_home(&mut self) {
        self.cursor_position = 0;
    }

    pub fn move_cursor_end(&mut self) {
        self.cursor_position = self.search_input.len();
    }

    pub fn results_move_up(&mut self) {
        match self.results_level {
            ResultsLevel::Project => {
                if self.selected_project_idx > 0 {
                    self.selected_project_idx -= 1;
                }
            }
            ResultsLevel::Session => {
                if self.selected_session_idx > 0 {
                    self.selected_session_idx -= 1;
                }
            }
        }
    }

    pub fn results_move_down(&mut self) {
        if let Some(ref results) = self.results {
            match self.results_level {
                ResultsLevel::Project => {
                    if self.selected_project_idx + 1 < results.projects.len() {
                        self.selected_project_idx += 1;
                    }
                }
                ResultsLevel::Session => {
                    if let Some(proj) = results.projects.get(self.selected_project_idx) {
                        if self.selected_session_idx + 1 < proj.sessions.len() {
                            self.selected_session_idx += 1;
                        }
                    }
                }
            }
        }
    }

    pub fn results_enter(&mut self) {
        if let Some(ref results) = self.results {
            match self.results_level {
                ResultsLevel::Project => {
                    if results
                        .projects
                        .get(self.selected_project_idx)
                        .is_some()
                    {
                        self.results_level = ResultsLevel::Session;
                        self.selected_session_idx = 0;
                    }
                }
                ResultsLevel::Session => {
                    self.open_chat_view();
                }
            }
        }
    }

    pub fn results_back(&mut self) {
        match self.results_level {
            ResultsLevel::Session => {
                self.results_level = ResultsLevel::Project;
            }
            ResultsLevel::Project => {
                self.active_panel = Panel::Search;
            }
        }
    }

    pub fn open_chat_view(&mut self) {
        if let Some(ref results) = self.results {
            if let Some(proj) = results.projects.get(self.selected_project_idx) {
                if let Some(session) = proj.sessions.get(self.selected_session_idx) {
                    self.chat_project_label = proj.original_path.clone();
                    self.chat_session_label = if !session.summary.is_empty() {
                        session.summary.clone()
                    } else if !session.first_prompt.is_empty() {
                        truncate(&session.first_prompt, 80)
                    } else {
                        session.session_id.clone()
                    };

                    // Load and parse session
                    self.chat_messages = search::load_session_messages(&session.session_file);
                    self.chat_match_indices = session.match_indices.clone();
                    self.current_match_idx = 0;
                    self.active_panel = Panel::Chat;

                    // Scroll to first match
                    self.jump_to_current_match();
                }
            }
        }
    }

    pub fn jump_to_current_match(&mut self) {
        if let Some(&msg_idx) = self.chat_match_indices.get(self.current_match_idx) {
            // Calculate the line position for this message
            // Each message takes: 1 header line + wrapped text lines + 1 blank line
            let mut line = 0usize;
            for (i, msg) in self.chat_messages.iter().enumerate() {
                if i == msg_idx {
                    break;
                }
                line += 1; // header
                line += msg.text.lines().count().max(1); // content
                line += 1; // blank separator
            }
            self.chat_scroll = line.saturating_sub(2);
        }
    }

    pub fn next_match(&mut self) {
        if !self.chat_match_indices.is_empty() {
            self.current_match_idx =
                (self.current_match_idx + 1) % self.chat_match_indices.len();
            self.jump_to_current_match();
        }
    }

    pub fn prev_match(&mut self) {
        if !self.chat_match_indices.is_empty() {
            if self.current_match_idx == 0 {
                self.current_match_idx = self.chat_match_indices.len() - 1;
            } else {
                self.current_match_idx -= 1;
            }
            self.jump_to_current_match();
        }
    }

    pub fn toggle_sort(&mut self) {
        self.sort_mode = self.sort_mode.next();
        self.sort_results();
        self.selected_project_idx = 0;
        self.selected_session_idx = 0;
        self.status_message = format!("Sorted by {}", self.sort_mode.label());
    }

    pub fn sort_results(&mut self) {
        if let Some(ref mut results) = self.results {
            match self.sort_mode {
                SortMode::Name => {
                    results.projects.sort_by(|a, b| a.original_path.cmp(&b.original_path));
                    for proj in &mut results.projects {
                        proj.sessions.sort_by(|a, b| a.created.cmp(&b.created));
                    }
                }
                SortMode::Date => {
                    results.projects.sort_by(|a, b| b.latest_date.cmp(&a.latest_date));
                    for proj in &mut results.projects {
                        proj.sessions.sort_by(|a, b| b.created.cmp(&a.created));
                    }
                }
                SortMode::Matches => {
                    results.projects.sort_by(|a, b| {
                        let a_count: usize = a.sessions.iter().map(|s| s.match_count).sum();
                        let b_count: usize = b.sessions.iter().map(|s| s.match_count).sum();
                        b_count.cmp(&a_count)
                    });
                    for proj in &mut results.projects {
                        proj.sessions.sort_by(|a, b| b.match_count.cmp(&a.match_count));
                    }
                }
            }
        }
    }

    pub fn chat_scroll_up(&mut self, amount: usize) {
        self.chat_scroll = self.chat_scroll.saturating_sub(amount);
    }

    pub fn chat_scroll_down(&mut self, amount: usize) {
        self.chat_scroll += amount;
    }

    /// Get the currently visible project list items
    pub fn get_project_list(&self) -> Vec<(&ProjectMatches, bool)> {
        if let Some(ref results) = self.results {
            results
                .projects
                .iter()
                .enumerate()
                .map(|(i, p)| (p, i == self.selected_project_idx))
                .collect()
        } else {
            vec![]
        }
    }

    /// Get the currently visible session list items
    pub fn get_session_list(&self) -> Vec<(&SessionMatches, bool)> {
        if let Some(ref results) = self.results {
            if let Some(proj) = results.projects.get(self.selected_project_idx) {
                return proj
                    .sessions
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (s, i == self.selected_session_idx))
                    .collect();
            }
        }
        vec![]
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max])
    }
}
