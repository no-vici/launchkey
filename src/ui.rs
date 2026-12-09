use crate::config::OverridesStore;
use crate::desktop::DesktopEntry;
use crate::frecency::FrecencyStore;
use crate::launcher::{copy_to_clipboard, spawn_detached};
use crate::modes::{eval_calc, parse_mode, PrefixMode};
use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::prelude::Backend;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ratatui::Terminal;
use std::fs::OpenOptions;
use unicode_width::UnicodeWidthStr;

pub enum AppOutcome {
    Quit,
    DmenuSelected(String),
    Launched,
}

pub struct EditState {
    pub entry_idx: usize,
    pub app_name: String,
    pub cmd: String,
    pub cursor: usize,
}

pub struct App {
    pub query: String,
    pub dmenu_mode: bool,
    pub entries: Vec<DesktopEntry>,
    pub dmenu_items: Vec<String>,
    pub frecency: FrecencyStore,
    pub overrides: OverridesStore,
    pub selected: usize,
    pub editing: Option<EditState>,
    matcher: Matcher,
}

impl App {
    pub fn new(
        entries: Vec<DesktopEntry>,
        dmenu_items: Vec<String>,
        dmenu_mode: bool,
        initial_query: String,
        frecency: FrecencyStore,
        overrides: OverridesStore,
    ) -> Self {
        Self {
            query: initial_query,
            dmenu_mode,
            entries,
            dmenu_items,
            frecency,
            overrides,
            selected: 0,
            editing: None,
            matcher: Matcher::new(Config::DEFAULT),
        }
    }

    fn filtered_apps(&mut self, query: &str) -> Vec<(usize, u32)> {
        if query.is_empty() {
            let mut ranked: Vec<(usize, u32)> = self
                .entries
                .iter()
                .enumerate()
                .map(|(i, e)| (i, self.frecency.bonus(&e.id)))
                .collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1));
            return ranked;
        }

        let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
        let mut buf = Vec::new();
        let mut scored = Vec::new();

        for (i, entry) in self.entries.iter().enumerate() {
            let name_score = pattern.score(Utf32Str::new(&entry.name, &mut buf), &mut self.matcher);
            let combined = format!(
                "{} {} {}",
                entry.name,
                entry.generic_name.as_deref().unwrap_or(""),
                entry.keywords.as_deref().unwrap_or("")
            );
            let full_score = pattern.score(Utf32Str::new(&combined, &mut buf), &mut self.matcher);

            if let Some(base) = name_score.or(full_score) {
                let name_bonus = if name_score.is_some() { 100 } else { 0 };
                let total = base
                    .saturating_add(name_bonus)
                    .saturating_add(self.frecency.bonus(&entry.id));
                scored.push((i, total));
            }
        }
        scored.sort_by(|a, b| b.1.cmp(&a.1));
        scored
    }

    fn filtered_dmenu(&mut self, query: &str) -> Vec<usize> {
        if query.is_empty() {
            return (0..self.dmenu_items.len()).collect();
        }
        let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
        let mut buf = Vec::new();
        let mut scored = Vec::new();

        for (i, item) in self.dmenu_items.iter().enumerate() {
            let haystack = Utf32Str::new(item, &mut buf);
            if let Some(score) = pattern.score(haystack, &mut self.matcher) {
                scored.push((i, score));
            }
        }
        scored.sort_by(|a, b| b.1.cmp(&a.1));
        scored.into_iter().map(|(i, _)| i).collect()
    }
}

pub fn run_tui(mut app: App) -> Result<AppOutcome> {
    enable_raw_mode()?;
    // Open /dev/tty so --dmenu keeps stdout clean for the selected output.
    let mut tty_out = OpenOptions::new().write(true).open("/dev/tty")?;
    execute!(tty_out, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(tty_out);
    let mut terminal = Terminal::new(backend)?;

    let res = event_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    res
}

fn event_loop<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> Result<AppOutcome> {
    loop {
        let query = app.query.clone();
        let mode = parse_mode(&query, app.dmenu_mode);

        let app_matches = match mode {
            PrefixMode::Apps(q) => app.filtered_apps(q),
            _ => Vec::new(),
        };
        let dmenu_matches = match mode {
            PrefixMode::Dmenu(q) => app.filtered_dmenu(q),
            _ => Vec::new(),
        };
        let calc_result = match mode {
            PrefixMode::Calc(expr) => eval_calc(expr),
            _ => None,
        };

        let list_len = match mode {
            PrefixMode::Apps(_) => app_matches.len(),
            PrefixMode::Dmenu(_) => dmenu_matches.len(),
            _ => 0,
        };

        if list_len == 0 {
            app.selected = 0;
        } else if app.selected >= list_len {
            app.selected = list_len - 1;
        }

        terminal.draw(|f| {
            if let Some(edit) = &app.editing {
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Min(5), Constraint::Length(3)])
                    .split(f.area());

                let title = format!(" Edit Exec: {} (Enter: save, Esc: cancel) ", edit.app_name);
                let inner_w = chunks[0].width.saturating_sub(2).max(1) as usize;
                let prefix = "$ ";
                let full_text = format!("{prefix}{}", edit.cmd);
                let cursor_byte = prefix.len() + edit.cursor;

                let mut lines: Vec<Line> = Vec::new();
                let mut cur_line = String::new();
                let mut cur_w = 0usize;
                let mut cursor_pos: Option<(u16, u16)> = None;

                for (byte_idx, ch) in full_text.char_indices() {
                    if byte_idx == cursor_byte && cursor_pos.is_none() {
                        cursor_pos = Some((cur_w as u16, lines.len() as u16));
                    }
                    let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
                    if cur_w + cw > inner_w && !cur_line.is_empty() {
                        lines.push(Line::raw(std::mem::take(&mut cur_line)));
                        cur_w = 0;
                    }
                    cur_line.push(ch);
                    cur_w += cw;
                }
                if cursor_pos.is_none() {
                    cursor_pos = Some((cur_w as u16, lines.len() as u16));
                }
                lines.push(Line::raw(cur_line));

                let input = Paragraph::new(lines)
                    .block(Block::default().borders(Borders::ALL).title(title));
                f.render_widget(input, chunks[0]);

                if let Some((cx, cy)) = cursor_pos {
                    let cursor_x = chunks[0].x + 1 + cx;
                    let cursor_y = chunks[0].y + 1 + cy;
                    if cursor_y < chunks[0].y + chunks[0].height - 1 {
                        f.set_cursor_position((cursor_x, cursor_y));
                    }
                }

                let help = Paragraph::new("Saved permanently to ~/.config/launchkey/overrides.json")
                    .block(Block::default().borders(Borders::ALL));
                f.render_widget(help, chunks[1]);
                return;
            }

            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3), Constraint::Min(1)])
                .split(f.area());

            let prompt_title = match mode {
                PrefixMode::Apps(_) => " launchkey ",
                PrefixMode::Calc(_) => " launchkey [= calc] ",
                PrefixMode::Shell(_) => " launchkey [! shell] ",
                PrefixMode::Dmenu(_) => " launchkey [dmenu] ",
            };

            let input = Paragraph::new(Line::from(vec![
                Span::styled("> ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(&app.query),
            ]))
            .block(Block::default().borders(Borders::ALL).title(prompt_title));
            f.render_widget(input, chunks[0]);

            let cursor_x = chunks[0].x + 1 + 2 + UnicodeWidthStr::width(app.query.as_str()) as u16;
            let cursor_y = chunks[0].y + 1;
            if cursor_x < chunks[0].x + chunks[0].width - 1 {
                f.set_cursor_position((cursor_x, cursor_y));
            }

            match mode {
                PrefixMode::Calc(_) => {
                    let text = calc_result
                        .as_deref()
                        .map(|v| format!("= {v}  (Enter to copy)"))
                        .unwrap_or_else(|| "Type an expression, e.g. = 1250 * 1.08".to_string());
                    f.render_widget(
                        Paragraph::new(text).block(Block::default().borders(Borders::ALL)),
                        chunks[1],
                    );
                }
                PrefixMode::Shell(cmd) => {
                    let text = format!("Run detached: {cmd}");
                    f.render_widget(
                        Paragraph::new(text).block(Block::default().borders(Borders::ALL)),
                        chunks[1],
                    );
                }
                PrefixMode::Dmenu(_) => {
                    let items: Vec<ListItem> = dmenu_matches
                        .iter()
                        .map(|&i| ListItem::new(app.dmenu_items[i].as_str()))
                        .collect();
                    let list = List::new(items)
                        .block(Block::default().borders(Borders::ALL))
                        .highlight_style(
                            Style::default()
                                .bg(Color::DarkGray)
                                .fg(Color::White)
                                .add_modifier(Modifier::BOLD),
                        );
                    let mut state = ListState::default();
                    if !dmenu_matches.is_empty() {
                        state.select(Some(app.selected));
                    }
                    f.render_stateful_widget(list, chunks[1], &mut state);
                }
                PrefixMode::Apps(_) => {
                    let items: Vec<ListItem> = app_matches
                        .iter()
                        .map(|&(i, _)| {
                            let e = &app.entries[i];
                            let label = match &e.generic_name {
                                Some(g) if !g.is_empty() => format!("{}  {}  — {}", e.icon, e.name, g),
                                _ => format!("{}  {}", e.icon, e.name),
                            };
                            ListItem::new(label)
                        })
                        .collect();
                    let list = List::new(items)
                        .block(Block::default().borders(Borders::ALL))
                        .highlight_style(
                            Style::default()
                                .bg(Color::DarkGray)
                                .fg(Color::White)
                                .add_modifier(Modifier::BOLD),
                        );
                    let mut state = ListState::default();
                    if !app_matches.is_empty() {
                        state.select(Some(app.selected));
                    }
                    f.render_stateful_widget(list, chunks[1], &mut state);
                }
            }
        })?;

        if let Event::Key(key) = event::read()? {
            if let Some(outcome) = handle_key(
                key,
                app,
                &app_matches,
                &dmenu_matches,
                calc_result.as_deref(),
            )? {
                return Ok(outcome);
            }
        }
    }
}

fn handle_key(
    key: KeyEvent,
    app: &mut App,
    app_matches: &[(usize, u32)],
    dmenu_matches: &[usize],
    calc_result: Option<&str>,
) -> Result<Option<AppOutcome>> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);

    if let Some(edit) = &mut app.editing {
        match key.code {
            KeyCode::Esc => {
                app.editing = None;
            }
            KeyCode::Char('c') if ctrl => {
                app.editing = None;
            }
            KeyCode::Char('u') if ctrl => {
                edit.cmd.clear();
                edit.cursor = 0;
            }
            KeyCode::Char('a') if ctrl => {
                edit.cursor = 0;
            }
            KeyCode::Char('e') if ctrl => {
                edit.cursor = edit.cmd.len();
            }
            KeyCode::Home => {
                edit.cursor = 0;
            }
            KeyCode::End => {
                edit.cursor = edit.cmd.len();
            }
            KeyCode::Left => {
                if edit.cursor > 0 {
                    let prev = edit.cmd[..edit.cursor]
                        .char_indices()
                        .next_back()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    edit.cursor = prev;
                }
            }
            KeyCode::Right => {
                if edit.cursor < edit.cmd.len() {
                    if let Some(ch) = edit.cmd[edit.cursor..].chars().next() {
                        edit.cursor += ch.len_utf8();
                    }
                }
            }
            KeyCode::Backspace => {
                if edit.cursor > 0 {
                    let prev = edit.cmd[..edit.cursor]
                        .char_indices()
                        .next_back()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    edit.cmd.remove(prev);
                    edit.cursor = prev;
                }
            }
            KeyCode::Delete => {
                if edit.cursor < edit.cmd.len() {
                    edit.cmd.remove(edit.cursor);
                }
            }
            KeyCode::Enter => {
                let new_cmd = edit.cmd.trim().to_string();
                let idx = edit.entry_idx;
                if !new_cmd.is_empty() {
                    let id = app.entries[idx].id.clone();
                    app.entries[idx].exec = new_cmd.clone();
                    app.overrides.set(&id, new_cmd);
                }
                app.editing = None;
            }
            KeyCode::Char(c) if !ctrl => {
                edit.cmd.insert(edit.cursor, c);
                edit.cursor += c.len_utf8();
            }
            _ => {}
        }
        return Ok(None);
    }

    let list_len = if app.dmenu_mode {
        dmenu_matches.len()
    } else {
        app_matches.len()
    };

    match key.code {
        KeyCode::Esc => return Ok(Some(AppOutcome::Quit)),
        KeyCode::Char('c') if ctrl => return Ok(Some(AppOutcome::Quit)),
        KeyCode::Char('u') if ctrl => {
            app.query.clear();
            app.selected = 0;
        }
        KeyCode::Char('e') if ctrl && !app.dmenu_mode => {
            if let Some(&(idx, _)) = app_matches.get(app.selected) {
                let entry = &app.entries[idx];
                app.editing = Some(EditState {
                    entry_idx: idx,
                    app_name: entry.name.clone(),
                    cmd: entry.exec.clone(),
                    cursor: entry.exec.len(),
                });
            }
        }
        KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('n')
            if key.code == KeyCode::Down || ctrl =>
        {
            if list_len > 0 {
                app.selected = (app.selected + 1) % list_len;
            }
        }
        KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('p')
            if key.code == KeyCode::Up || ctrl =>
        {
            if list_len > 0 {
                app.selected = if app.selected == 0 {
                    list_len - 1
                } else {
                    app.selected - 1
                };
            }
        }
        KeyCode::Backspace => {
            app.query.pop();
            app.selected = 0;
        }
        KeyCode::Enter => {
            let query = app.query.clone();
            match parse_mode(&query, app.dmenu_mode) {
                PrefixMode::Calc(_) => {
                    if let Some(val) = calc_result {
                        copy_to_clipboard(val)?;
                    }
                    return Ok(Some(AppOutcome::Launched));
                }
                PrefixMode::Shell(cmd) => {
                    if !cmd.is_empty() {
                        spawn_detached(cmd, false)?;
                    }
                    return Ok(Some(AppOutcome::Launched));
                }
                PrefixMode::Dmenu(_) => {
                    if let Some(&idx) = dmenu_matches.get(app.selected) {
                        return Ok(Some(AppOutcome::DmenuSelected(app.dmenu_items[idx].clone())));
                    }
                    return Ok(Some(AppOutcome::Quit));
                }
                PrefixMode::Apps(_) => {
                    if let Some(&(idx, _)) = app_matches.get(app.selected) {
                        let entry = app.entries[idx].clone();
                        app.frecency.record_launch(&entry.id);
                        spawn_detached(&entry.exec, entry.terminal || shift)?;
                        return Ok(Some(AppOutcome::Launched));
                    }
                }
            }
        }
        KeyCode::Char(c) if !ctrl => {
            app.query.push(c);
            app.selected = 0;
        }
        _ => {}
    }

    Ok(None)
}
