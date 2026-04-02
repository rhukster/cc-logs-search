#![allow(dead_code)]
use crate::session::{
    parse_session, ChatMessage, ProjectInfo, ProjectMatches, SessionMatches,
};
use rayon::prelude::*;
use regex::Regex;

/// Search results grouped by project
pub struct SearchResults {
    pub query: String,
    pub projects: Vec<ProjectMatches>,
    pub total_matches: usize,
}

/// Perform a parallel search across all projects for the given query
pub fn search_all(projects: &[ProjectInfo], query: &str, case_insensitive: bool) -> SearchResults {
    let pattern = if case_insensitive {
        format!("(?i){}", regex::escape(query))
    } else {
        regex::escape(query)
    };

    let re = match Regex::new(&pattern) {
        Ok(r) => r,
        Err(_) => {
            return SearchResults {
                query: query.to_string(),
                projects: vec![],
                total_matches: 0,
            }
        }
    };

    let project_matches: Vec<ProjectMatches> = projects
        .par_iter()
        .filter_map(|project| {
            let session_matches: Vec<SessionMatches> = project
                .sessions
                .par_iter()
                .filter_map(|session| {
                    // Quick check: read raw file and see if query exists at all
                    let raw = match std::fs::read_to_string(&session.file_path) {
                        Ok(r) => r,
                        Err(_) => return None,
                    };

                    if !re.is_match(&raw) {
                        return None;
                    }

                    // Parse into messages and find which ones match
                    let messages = parse_session(&session.file_path);
                    let match_indices: Vec<usize> = messages
                        .iter()
                        .enumerate()
                        .filter(|(_, msg)| re.is_match(&msg.text))
                        .map(|(i, _)| i)
                        .collect();

                    if match_indices.is_empty() {
                        return None;
                    }

                    Some(SessionMatches {
                        session_id: session.session_id.clone(),
                        session_file: session.file_path.clone(),
                        first_prompt: session.first_prompt.clone(),
                        summary: session.summary.clone(),
                        created: session.created.clone(),
                        match_count: match_indices.len(),
                        match_indices,
                    })
                })
                .collect();

            if session_matches.is_empty() {
                None
            } else {
                let latest_date = session_matches
                    .iter()
                    .map(|s| s.created.as_str())
                    .filter(|d| !d.is_empty())
                    .max()
                    .unwrap_or("")
                    .to_string();
                Some(ProjectMatches {
                    project_dir: project.dir_name.clone(),
                    original_path: project.original_path.clone(),
                    sessions: session_matches,
                    latest_date,
                })
            }
        })
        .collect();

    let total_matches: usize = project_matches
        .iter()
        .map(|p| {
            p.sessions
                .iter()
                .map(|s| s.match_count)
                .sum::<usize>()
        })
        .sum();

    SearchResults {
        query: query.to_string(),
        projects: project_matches,
        total_matches,
    }
}

/// Load and cache parsed messages for a session
pub fn load_session_messages(path: &std::path::Path) -> Vec<ChatMessage> {
    parse_session(path)
}
