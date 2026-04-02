use crate::app::{App, Panel, ResultsLevel};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Frame,
};
use regex::Regex;

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Search bar
            Constraint::Min(10),  // Main content
            Constraint::Length(2), // Status bar + help
        ])
        .split(f.area());

    draw_search_bar(f, app, chunks[0]);
    draw_main_content(f, app, chunks[1]);
    draw_status_bar(f, app, chunks[2]);
}

fn draw_search_bar(f: &mut Frame, app: &App, area: Rect) {
    let style = if app.active_panel == Panel::Search {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let case_indicator = if app.case_insensitive { "Aa" } else { "AA" };

    let input = Paragraph::new(Line::from(vec![
        Span::styled(
            format!(" [{}] ", case_indicator),
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled(&app.search_input, Style::default().fg(Color::White)),
        if app.active_panel == Panel::Search {
            Span::styled("█", Style::default().fg(Color::Cyan))
        } else {
            Span::raw("")
        },
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(style)
            .title(" Search Claude Code Logs ")
            .title_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
    );

    f.render_widget(input, area);

    // Set cursor position when in search mode
    if app.active_panel == Panel::Search {
        let x = area.x + 6 + app.cursor_position as u16;
        let y = area.y + 1;
        f.set_cursor_position((x, y));
    }
}

fn draw_main_content(f: &mut Frame, app: &App, area: Rect) {
    match app.active_panel {
        Panel::Search => {
            draw_welcome(f, app, area);
        }
        Panel::Results => {
            draw_results(f, app, area);
        }
        Panel::Chat => {
            draw_chat(f, app, area);
        }
    }
}

fn draw_welcome(f: &mut Frame, _app: &App, area: Rect) {
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  cc-logs-search",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  Search through your Claude Code conversation history.",
            Style::default().fg(Color::Gray),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  Type a search term above and press Enter to search.",
            Style::default().fg(Color::Gray),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Ctrl+I", Style::default().fg(Color::Yellow)),
            Span::styled(
                "  Toggle case sensitivity",
                Style::default().fg(Color::Gray),
            ),
        ]),
        Line::from(vec![
            Span::styled("  Enter ", Style::default().fg(Color::Yellow)),
            Span::styled("  Search", Style::default().fg(Color::Gray)),
        ]),
        Line::from(vec![
            Span::styled("  Esc   ", Style::default().fg(Color::Yellow)),
            Span::styled("  Quit", Style::default().fg(Color::Gray)),
        ]),
    ];

    let paragraph = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray)),
    );
    f.render_widget(paragraph, area);
}

fn draw_results(f: &mut Frame, app: &App, area: Rect) {
    match app.results_level {
        ResultsLevel::Project => draw_project_list(f, app, area),
        ResultsLevel::Session => draw_session_list(f, app, area),
    }
}

fn draw_project_list(f: &mut Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = app
        .get_project_list()
        .iter()
        .map(|(proj, selected)| {
            let match_count: usize = proj.sessions.iter().map(|s| s.match_count).sum();
            let session_count = proj.sessions.len();

            let date = if proj.latest_date.len() >= 10 {
                &proj.latest_date[..10]
            } else {
                "          "
            };

            let style = if *selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            let count_style = if *selected {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::Yellow)
            };

            let date_style = if *selected {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::DarkGray)
            };

            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("  {:>3}m {}s  ", match_count, session_count),
                    count_style,
                ),
                Span::styled(format!("{} ", date), date_style),
                Span::styled(&proj.original_path, style),
            ]))
        })
        .collect();

    let title = format!(
        " Projects ({}) — sorted by {} (s to change) ",
        app.results.as_ref().map_or(0, |r| r.projects.len()),
        app.sort_mode.label(),
    );

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(title)
            .title_style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
    );

    f.render_widget(list, area);
}

fn draw_session_list(f: &mut Frame, app: &App, area: Rect) {
    let project_label = app
        .results
        .as_ref()
        .and_then(|r| r.projects.get(app.selected_project_idx))
        .map(|p| p.original_path.as_str())
        .unwrap_or("");

    let items: Vec<ListItem> = app
        .get_session_list()
        .iter()
        .map(|(session, selected)| {
            let label = if !session.summary.is_empty() {
                session.summary.clone()
            } else if !session.first_prompt.is_empty() {
                let max_len = (area.width as usize).saturating_sub(30);
                if session.first_prompt.len() > max_len {
                    format!("{}...", &session.first_prompt[..max_len])
                } else {
                    session.first_prompt.clone()
                }
            } else {
                session.session_id.clone()
            };

            let date = if session.created.len() >= 10 {
                &session.created[..10]
            } else {
                ""
            };

            let style = if *selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            let count_style = if *selected {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::Yellow)
            };

            let date_style = if *selected {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::DarkGray)
            };

            ListItem::new(Line::from(vec![
                Span::styled(format!("  {:>3} matches  ", session.match_count), count_style),
                Span::styled(format!("{} ", date), date_style),
                Span::styled(label, style),
            ]))
        })
        .collect();

    let title = format!(" Sessions in {} ", project_label);

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(title)
            .title_style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
    );

    f.render_widget(list, area);
}

fn draw_chat(f: &mut Frame, app: &App, area: Rect) {
    // Build all display lines with styles
    let mut lines: Vec<Line> = Vec::new();

    let current_match_msg_idx = app
        .chat_match_indices
        .get(app.current_match_idx)
        .copied();

    for (msg_idx, msg) in app.chat_messages.iter().enumerate() {
        let is_match = app.chat_match_indices.contains(&msg_idx);
        let is_current_match = current_match_msg_idx == Some(msg_idx);

        // Message header
        let role_style = Style::default()
            .fg(msg.role.color())
            .add_modifier(Modifier::BOLD);

        let time_str = if msg.timestamp.len() >= 16 {
            &msg.timestamp[11..16] // HH:MM
        } else {
            ""
        };

        let marker = if is_current_match {
            Span::styled("▶ ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))
        } else if is_match {
            Span::styled("● ", Style::default().fg(Color::Yellow))
        } else {
            Span::raw("  ")
        };

        lines.push(Line::from(vec![
            marker,
            Span::styled(
                format!("── {} ", msg.role.label()),
                role_style,
            ),
            Span::styled(
                time_str,
                Style::default().fg(Color::DarkGray),
            ),
            Span::styled(
                " ──────────────────────────────────────────────────────",
                Style::default().fg(Color::DarkGray),
            ),
        ]));

        // Message content with highlighting
        for text_line in msg.text.lines() {
            let styled_line = if let Some(ref re) = app.highlight_regex {
                highlight_line(text_line, re, is_current_match)
            } else {
                Line::from(Span::styled(
                    format!("  {}", text_line),
                    Style::default().fg(Color::White),
                ))
            };
            lines.push(styled_line);
        }

        // Blank separator
        lines.push(Line::from(""));
    }

    // Apply scroll
    let visible_height = area.height.saturating_sub(2) as usize;
    let total_lines = lines.len();
    let max_scroll = total_lines.saturating_sub(visible_height);
    let scroll = app.chat_scroll.min(max_scroll);

    let visible_lines: Vec<Line> = lines
        .into_iter()
        .skip(scroll)
        .take(visible_height)
        .collect();

    let match_info = if !app.chat_match_indices.is_empty() {
        format!(
            " Match {}/{} ",
            app.current_match_idx + 1,
            app.chat_match_indices.len()
        )
    } else {
        String::new()
    };

    let title = format!(
        " {} | {} {}",
        app.chat_project_label, app.chat_session_label, match_info
    );

    let paragraph = Paragraph::new(visible_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(title)
                .title_style(
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(paragraph, area);
}

fn highlight_line<'a>(text: &'a str, re: &Regex, is_current: bool) -> Line<'a> {
    let mut spans = Vec::new();
    spans.push(Span::raw("  ")); // indent

    let highlight_style = if is_current {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Red)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    };

    let normal_style = Style::default().fg(Color::White);

    let mut last_end: usize = 0;
    for mat in re.find_iter(text) {
        if mat.start() > last_end {
            spans.push(Span::styled(
                text[last_end..mat.start()].to_string(),
                normal_style,
            ));
        }
        spans.push(Span::styled(
            text[mat.start()..mat.end()].to_string(),
            highlight_style,
        ));
        last_end = mat.end();
    }
    if last_end < text.len() {
        spans.push(Span::styled(
            text[last_end..].to_string(),
            normal_style,
        ));
    }
    if last_end == 0 && spans.len() == 1 {
        spans.push(Span::styled(text.to_string(), normal_style));
    }

    Line::from(spans)
}

fn draw_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    // Status message
    let status = Paragraph::new(Line::from(Span::styled(
        format!(" {}", app.status_message),
        Style::default().fg(Color::Gray),
    )));
    f.render_widget(status, chunks[0]);

    // Help bar
    let help_spans = match app.active_panel {
        Panel::Search => vec![
            Span::styled(" Enter", Style::default().fg(Color::Yellow)),
            Span::styled(" Search  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Ctrl+I", Style::default().fg(Color::Yellow)),
            Span::styled(" Case  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Esc", Style::default().fg(Color::Yellow)),
            Span::styled(" Quit", Style::default().fg(Color::DarkGray)),
        ],
        Panel::Results => vec![
            Span::styled(" ↑↓/jk", Style::default().fg(Color::Yellow)),
            Span::styled(" Navigate  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Enter", Style::default().fg(Color::Yellow)),
            Span::styled(" Open  ", Style::default().fg(Color::DarkGray)),
            Span::styled("s", Style::default().fg(Color::Yellow)),
            Span::styled(" Sort  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Esc/h", Style::default().fg(Color::Yellow)),
            Span::styled(" Back  ", Style::default().fg(Color::DarkGray)),
            Span::styled("/", Style::default().fg(Color::Yellow)),
            Span::styled(" New Search", Style::default().fg(Color::DarkGray)),
        ],
        Panel::Chat => vec![
            Span::styled(" n/N", Style::default().fg(Color::Yellow)),
            Span::styled(" Next/Prev Match  ", Style::default().fg(Color::DarkGray)),
            Span::styled("↑↓/jk", Style::default().fg(Color::Yellow)),
            Span::styled(" Scroll  ", Style::default().fg(Color::DarkGray)),
            Span::styled("PgUp/PgDn", Style::default().fg(Color::Yellow)),
            Span::styled(" Page  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Esc/h", Style::default().fg(Color::Yellow)),
            Span::styled(" Back  ", Style::default().fg(Color::DarkGray)),
            Span::styled("/", Style::default().fg(Color::Yellow)),
            Span::styled(" New Search", Style::default().fg(Color::DarkGray)),
        ],
    };

    let help = Paragraph::new(Line::from(help_spans))
        .style(Style::default().bg(Color::DarkGray));
    f.render_widget(help, chunks[1]);
}
