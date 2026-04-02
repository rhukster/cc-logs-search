#![allow(dead_code)]
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A parsed conversation message suitable for display
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: Role,
    pub text: String,
    pub timestamp: String,
    pub line_index: usize, // line number in the JSONL file
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    System,
    Tool,
}

impl Role {
    pub fn label(&self) -> &'static str {
        match self {
            Role::User => "You",
            Role::Assistant => "Claude",
            Role::System => "System",
            Role::Tool => "Tool",
        }
    }

    pub fn color(&self) -> ratatui::style::Color {
        use ratatui::style::Color;
        match self {
            Role::User => Color::Cyan,
            Role::Assistant => Color::Yellow,
            Role::System => Color::DarkGray,
            Role::Tool => Color::DarkGray,
        }
    }
}

/// Metadata about a project directory
#[derive(Debug, Clone)]
pub struct ProjectInfo {
    pub dir_name: String,
    pub original_path: String,
    pub sessions: Vec<SessionInfo>,
}

/// Metadata about a single session
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub session_id: String,
    pub file_path: PathBuf,
    pub first_prompt: String,
    pub summary: String,
    pub created: String,
    pub modified: String,
}

/// A group of matches within a project
#[derive(Debug, Clone)]
pub struct ProjectMatches {
    pub project_dir: String,
    pub original_path: String,
    pub sessions: Vec<SessionMatches>,
    pub latest_date: String,
}

/// A group of matches within a session
#[derive(Debug, Clone)]
pub struct SessionMatches {
    pub session_id: String,
    pub session_file: PathBuf,
    pub first_prompt: String,
    pub summary: String,
    pub created: String,
    pub match_count: usize,
    pub match_indices: Vec<usize>, // indices into the parsed messages that matched
}

/// Index entry from sessions-index.json
#[derive(Debug, Deserialize)]
pub struct SessionIndexEntry {
    #[serde(rename = "sessionId")]
    pub session_id: Option<String>,
    #[serde(rename = "fullPath")]
    pub full_path: Option<String>,
    #[serde(rename = "firstPrompt")]
    pub first_prompt: Option<String>,
    pub summary: Option<String>,
    pub created: Option<String>,
    pub modified: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SessionIndex {
    pub entries: Option<Vec<SessionIndexEntry>>,
    #[serde(rename = "originalPath")]
    pub original_path: Option<String>,
}

/// Parse a JSONL session file into ChatMessages for display
pub fn parse_session(path: &Path) -> Vec<ChatMessage> {
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return vec![],
    };

    let mut messages = Vec::new();

    for (line_idx, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let obj: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let msg_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let timestamp = obj
            .get("timestamp")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        match msg_type {
            "user" | "assistant" => {
                let msg = match obj.get("message") {
                    Some(m) => m,
                    None => continue,
                };
                let role_str = msg.get("role").and_then(|v| v.as_str()).unwrap_or("");
                let mut role = match role_str {
                    "user" => Role::User,
                    "assistant" => Role::Assistant,
                    _ => continue,
                };

                // Skip meta messages
                if obj.get("isMeta").and_then(|v| v.as_bool()).unwrap_or(false) {
                    continue;
                }

                let content = msg.get("content");

                // Detect if this "user" message is purely tool_result blocks
                // If so, label it as Tool, not You
                if role == Role::User {
                    if let Some(Value::Array(arr)) = content {
                        let has_tool_result = arr.iter().any(|b| {
                            b.get("type").and_then(|v| v.as_str()) == Some("tool_result")
                        });
                        let has_real_text = arr.iter().any(|b| {
                            b.get("type").and_then(|v| v.as_str()) == Some("text")
                                && b.get("text")
                                    .and_then(|v| v.as_str())
                                    .map_or(false, |t| !t.trim().is_empty())
                        });
                        if has_tool_result && !has_real_text {
                            role = Role::Tool;
                        }
                    }
                }

                let text = extract_text_content(content, role == Role::Tool);
                if text.trim().is_empty() {
                    continue;
                }

                // Skip command messages for cleaner output
                if text.starts_with("<command-name>") || text.starts_with("<local-command") {
                    continue;
                }

                messages.push(ChatMessage {
                    role,
                    text,
                    timestamp,
                    line_index: line_idx,
                });
            }
            "system" => {
                let content_str = obj
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !content_str.trim().is_empty() && content_str.len() > 5 {
                    // Skip very short system messages
                    messages.push(ChatMessage {
                        role: Role::System,
                        text: content_str.to_string(),
                        timestamp,
                        line_index: line_idx,
                    });
                }
            }
            _ => {}
        }
    }

    messages
}

/// Extract readable text from message content (string or array of content blocks)
/// When `is_tool_msg` is true, tool_result content is kept in full (for searchability)
/// but tool_use blocks are kept compact.
fn extract_text_content(content: Option<&Value>, _is_tool_msg: bool) -> String {
    match content {
        None => String::new(),
        Some(Value::String(s)) => {
            strip_xml_tags(s)
        }
        Some(Value::Array(arr)) => {
            let mut parts = Vec::new();
            for block in arr {
                match block.get("type").and_then(|v| v.as_str()) {
                    Some("text") => {
                        if let Some(text) = block.get("text").and_then(|v| v.as_str()) {
                            parts.push(strip_xml_tags(text));
                        }
                    }
                    Some("thinking") => {
                        if let Some(text) = block.get("thinking").and_then(|v| v.as_str()) {
                            if !text.trim().is_empty() {
                                parts.push(format!("[thinking] {}", truncate_str(text, 200)));
                            }
                        }
                    }
                    Some("tool_use") => {
                        let name = block
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("unknown");
                        parts.push(format!("[tool: {}]", name));
                    }
                    Some("tool_result") => {
                        if let Some(content_val) = block.get("content") {
                            let text = extract_text_content(Some(content_val), true);
                            if !text.trim().is_empty() {
                                // Keep full content for tool results so search terms
                                // are findable, but prefix to identify
                                parts.push(text);
                            }
                        }
                    }
                    _ => {}
                }
            }
            parts.join("\n")
        }
        _ => String::new(),
    }
}

fn strip_xml_tags(s: &str) -> String {
    // Remove common wrapper tags but keep the content
    let mut result = s.to_string();
    // Simple tag removal - just strip <tag> and </tag> patterns
    let tag_re = regex::Regex::new(r"</?[a-zA-Z][a-zA-Z0-9_-]*(?:\s[^>]*)?>").unwrap();
    result = tag_re.replace_all(&result, "").to_string();
    result
}

fn truncate_str(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(max).collect();
        format!("{}...", truncated)
    }
}

/// Scan all projects and build an index for searching
pub fn discover_projects(base_dir: &Path) -> Vec<ProjectInfo> {
    let mut projects = Vec::new();

    let entries = match std::fs::read_dir(base_dir) {
        Ok(e) => e,
        Err(_) => return projects,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let dir_name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        // Read session index if available
        let index_path = path.join("sessions-index.json");
        let (original_path, mut sessions) = if index_path.exists() {
            match std::fs::read_to_string(&index_path) {
                Ok(content) => match serde_json::from_str::<SessionIndex>(&content) {
                    Ok(idx) => {
                        let orig = idx.original_path.unwrap_or_default();
                        let sessions: Vec<SessionInfo> = idx
                            .entries
                            .unwrap_or_default()
                            .into_iter()
                            .filter_map(|e| {
                                let sid = e.session_id?;
                                let fp = e.full_path.map(PathBuf::from).unwrap_or_else(|| {
                                    path.join(format!("{}.jsonl", sid))
                                });
                                Some(SessionInfo {
                                    session_id: sid,
                                    file_path: fp,
                                    first_prompt: e.first_prompt.unwrap_or_default(),
                                    summary: e.summary.unwrap_or_default(),
                                    created: e.created.unwrap_or_default(),
                                    modified: e.modified.unwrap_or_default(),
                                })
                            })
                            .collect();
                        (orig, sessions)
                    }
                    Err(_) => (String::new(), vec![]),
                },
                Err(_) => (String::new(), vec![]),
            }
        } else {
            (String::new(), vec![])
        };

        // Also discover JSONL files not in the index
        if let Ok(dir_entries) = std::fs::read_dir(&path) {
            for de in dir_entries.flatten() {
                let fp = de.path();
                if fp.extension().map_or(false, |e| e == "jsonl") {
                    let sid = fp
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    if !sessions.iter().any(|s| s.session_id == sid) {
                        let mtime_date = file_mtime_date(&fp);
                        sessions.push(SessionInfo {
                            session_id: sid,
                            file_path: fp.clone(),
                            first_prompt: String::new(),
                            summary: String::new(),
                            created: mtime_date.clone(),
                            modified: mtime_date,
                        });
                    }
                }

                // Discover subagent sessions in <session_id>/subagents/
                if fp.is_dir() {
                    let subagents_dir = fp.join("subagents");
                    if subagents_dir.is_dir() {
                        if let Ok(sub_entries) = std::fs::read_dir(&subagents_dir) {
                            for sub_de in sub_entries.flatten() {
                                let sub_fp = sub_de.path();
                                if sub_fp.extension().map_or(false, |e| e == "jsonl") {
                                    let sub_sid = sub_fp
                                        .file_stem()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_string();
                                    let mtime_date = file_mtime_date(&sub_fp);
                                    sessions.push(SessionInfo {
                                        session_id: format!("sub:{}", sub_sid),
                                        file_path: sub_fp,
                                        first_prompt: String::new(),
                                        summary: format!("[subagent]"),
                                        created: mtime_date.clone(),
                                        modified: mtime_date,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        if !sessions.is_empty() {
            let orig = if original_path.is_empty() {
                // Derive from dir name
                dir_name.replace('-', "/")
            } else {
                original_path
            };
            projects.push(ProjectInfo {
                dir_name: dir_name.clone(),
                original_path: orig,
                sessions,
            });
        }
    }

    projects.sort_by(|a, b| a.original_path.cmp(&b.original_path));
    projects
}

/// Get an ISO date string from file modification time
fn file_mtime_date(path: &Path) -> String {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .map(|t| {
            let datetime: chrono::DateTime<chrono::Local> = t.into();
            datetime.format("%Y-%m-%dT%H:%M:%S").to_string()
        })
        .unwrap_or_default()
}
