use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table, TableState, Wrap};
use ratatui::Frame;
use ratatui::Terminal;

use crate::controller::{Controller, Key, Mode};
use crate::deletion::DeletionTarget;
use crate::scan::ScanOptions;
use crate::util::{format_date, human_duration, human_size};
use unicode_width::UnicodeWidthChar;

struct Tui {
    controller: Controller,
    table_state: TableState,
}

fn map_key(key: KeyEvent) -> Option<Key> {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return if key.code == KeyCode::Char('c') || key.code == KeyCode::Char('q') {
            Some(Key::Quit)
        } else {
            None
        };
    }
    match key.code {
        KeyCode::Esc => Some(Key::Esc),
        KeyCode::Up => Some(Key::Up),
        KeyCode::Down => Some(Key::Down),
        KeyCode::PageUp => Some(Key::PageUp),
        KeyCode::PageDown => Some(Key::PageDown),
        KeyCode::Home => Some(Key::Home),
        KeyCode::End => Some(Key::End),
        KeyCode::Char(' ') => Some(Key::Space),
        KeyCode::Delete => Some(Key::Delete),
        KeyCode::Tab => Some(Key::Tab),
        KeyCode::Enter => Some(Key::Enter),
        KeyCode::Backspace => Some(Key::Backspace),
        KeyCode::Char(c) => Some(Key::Char(c)),
        _ => None,
    }
}

fn size_text(found: &crate::scan::Found) -> String {
    if found.shared_bytes > 0 {
        format!(
            "{} +{} shared",
            human_size(found.size),
            human_size(found.shared_bytes)
        )
    } else {
        human_size(found.size)
    }
}

impl Tui {
    fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        if self.controller.is_scanning() {
            self.draw_scanning(frame, area);
            return;
        }
        let chunks = Layout::vertical([
            Constraint::Length(4),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(area);

        self.draw_header(frame, chunks[0]);
        self.draw_table(frame, chunks[1]);
        self.draw_footer(frame, chunks[2]);

        if let Mode::Confirm { targets, total } = self.controller.mode() {
            let targets = targets.clone();
            let total = *total;
            self.draw_confirm(frame, area, &targets, total);
        }
    }

    fn draw_header(&self, frame: &mut Frame, area: Rect) {
        let session = self.controller.session();
        let total = session.total_size();
        let marked = session.visible_marked_count();
        let hidden_marked = session.hidden_marked_count();
        let marked_text = if marked > 0 {
            format!(
                " total  ·  {marked} marked ({})",
                human_size(session.marked_size())
            )
        } else {
            format!(" total  ·  {marked} marked")
        };
        let marked_text = if hidden_marked > 0 {
            format!("{marked_text} · {hidden_marked} hidden")
        } else {
            marked_text
        };
        let title = Line::from(vec![
            Span::styled(
                " repo-prune ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                session.root().display().to_string(),
                Style::default().fg(Color::DarkGray),
            ),
        ]);
        let mut stats_spans = vec![
            Span::raw(format!(" {} artifact(s)", session.len())),
            Span::raw("  ·  "),
            Span::styled(human_size(total), Style::default().fg(Color::Yellow)),
            Span::raw(marked_text),
            Span::raw("  ·  "),
            Span::styled(
                format!("freed {}", human_size(session.freed())),
                Style::default().fg(Color::Green),
            ),
            Span::raw(format!(
                "  ·  sort: {} {}",
                session.sort().label(),
                if session.sort_desc() { "↓" } else { "↑" }
            )),
            Span::raw("  ·  "),
            Span::styled(
                if session.filter().is_empty() {
                    "no filter".to_string()
                } else {
                    format!("filter: {}", session.filter())
                },
                Style::default().fg(Color::DarkGray),
            ),
        ];
        if let Some(took) = self.controller.scan_took() {
            stats_spans.push(Span::raw("  ·  "));
            stats_spans.push(Span::styled(
                format!(
                    "scan {} ({} dirs)",
                    human_duration(took),
                    self.controller.scan_dirs()
                ),
                Style::default().fg(Color::DarkGray),
            ));
        }
        if self.controller.scan_warnings() > 0 {
            stats_spans.push(Span::raw("  ·  "));
            stats_spans.push(Span::styled(
                format!("{} warning(s)", self.controller.scan_warnings()),
                Style::default().fg(Color::LightRed),
            ));
        }
        if self.controller.scan_skipped_tracked() > 0 {
            stats_spans.push(Span::raw("  ·  "));
            stats_spans.push(Span::styled(
                format!(
                    "{} git-tracked skipped",
                    self.controller.scan_skipped_tracked()
                ),
                Style::default().fg(Color::DarkGray),
            ));
        }
        let stats = Line::from(stats_spans);
        let paragraph =
            Paragraph::new(vec![title, stats]).block(Block::default().borders(Borders::ALL));
        frame.render_widget(paragraph, area);
    }

    fn draw_scanning(&self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::vertical([
            Constraint::Length(4),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(area);

        self.draw_header(frame, chunks[0]);

        let snap = self.controller.scan_snapshot().unwrap_or_default();
        let elapsed = snap.elapsed;
        let spinner = ['|', '/', '-', '\\'];
        let idx = ((elapsed.as_millis() / 120) % spinner.len() as u128) as usize;
        let current = shorten_path(&snap.current, area.width.saturating_sub(14) as usize);

        let lines = vec![
            Line::from(vec![
                Span::styled(
                    format!("{} ", spinner[idx]),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "Scanning for artifacts…",
                    Style::default().add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::raw("Directories: "),
                Span::styled(snap.dirs.to_string(), Style::default().fg(Color::Yellow)),
                Span::raw("   Artifacts: "),
                Span::styled(
                    snap.artifacts.to_string(),
                    Style::default().fg(Color::Green),
                ),
                Span::raw("   Found: "),
                Span::styled(human_size(snap.bytes), Style::default().fg(Color::Yellow)),
                Span::raw("   Elapsed: "),
                Span::styled(human_duration(elapsed), Style::default().fg(Color::Cyan)),
            ]),
        ];
        let mut lines = lines;
        if snap.warnings > 0 {
            let sample = snap.warning_sample.clone().unwrap_or_default();
            let sample = shorten_path(&sample, area.width.saturating_sub(14) as usize);
            lines.push(Line::from(vec![
                Span::styled(
                    format!("Warnings: {}", snap.warnings),
                    Style::default().fg(Color::LightRed),
                ),
                Span::raw("   "),
                Span::styled(sample, Style::default().fg(Color::DarkGray)),
            ]));
        }
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("Current: {current}"),
            Style::default().fg(Color::DarkGray),
        )));
        let panel = Paragraph::new(lines)
            .block(Block::default().borders(Borders::ALL).title(" Scanning "))
            .wrap(Wrap { trim: true });
        frame.render_widget(panel, chunks[1]);

        let footer = Paragraph::new("Press q to quit").style(Style::default().fg(Color::DarkGray));
        frame.render_widget(footer, chunks[2]);
    }

    fn draw_table(&mut self, frame: &mut Frame, area: Rect) {
        let rows_visible = area.height.saturating_sub(3).max(1) as usize;
        self.controller.set_page_size(rows_visible);
        let visible = self.controller.session().visible();
        if visible.is_empty() {
            self.table_state.select(None);
        } else {
            self.table_state.select(Some(
                self.controller.session().cursor().min(visible.len() - 1),
            ));
        }

        let header = Row::new(vec![
            Cell::from("●"),
            Cell::from("TYPE"),
            Cell::from("SIZE"),
            Cell::from("MODIFIED"),
            Cell::from("PATH"),
        ])
        .style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );

        let session = self.controller.session();
        let root = session.root();
        let size_width = visible
            .iter()
            .filter_map(|&idx| session.entry(idx))
            .map(|item| size_text(&item.found).len())
            .max()
            .unwrap_or(10)
            .max(10) as u16;
        let rows: Vec<Row> = visible
            .iter()
            .filter_map(|&idx| session.entry(idx))
            .map(|item| {
                let mark = if item.marked {
                    Span::styled("●", Style::default().fg(Color::Green))
                } else {
                    Span::styled("○", Style::default().fg(Color::DarkGray))
                };
                let kind_style = Style::default().fg(kind_color(item.found.kind.category));
                let size_style = Style::default().fg(Color::Yellow);
                let path = display_path(root, &item.found.path);
                Row::new(vec![
                    Cell::from(mark),
                    Cell::from(item.found.kind.label).style(kind_style),
                    Cell::from(size_text(&item.found)).style(size_style),
                    Cell::from(format_date(item.found.modified))
                        .style(Style::default().fg(Color::Gray)),
                    Cell::from(path),
                ])
            })
            .collect();

        let widths = [
            Constraint::Length(1),
            Constraint::Length(16),
            Constraint::Length(size_width),
            Constraint::Length(10),
            Constraint::Min(10),
        ];

        let table = Table::new(rows, widths)
            .header(header)
            .column_spacing(2)
            .block(Block::default().borders(Borders::ALL).title(" Artifacts "))
            .row_highlight_style(
                Style::default()
                    .bg(Color::Rgb(40, 44, 58))
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("▌ ");

        frame.render_stateful_widget(table, area, &mut self.table_state);

        if visible.is_empty() {
            let msg = if session.is_empty() {
                "No removable artifacts found. Press r to rescan, q to quit."
            } else {
                "No artifacts match the current filter. Press / to change it."
            };
            let paragraph = Paragraph::new(msg)
                .style(Style::default().fg(Color::DarkGray))
                .alignment(Alignment::Center);
            let inner = Rect {
                x: area.x + 1,
                y: area.y + area.height / 2,
                width: area.width.saturating_sub(2),
                height: 1,
            };
            frame.render_widget(paragraph, inner);
        }
    }

    fn draw_footer(&self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).split(area);
        let help = match self.controller.mode() {
            Mode::Filter => Line::from(vec![
                Span::styled(" Filter: ", Style::default().fg(Color::Cyan)),
                Span::styled(
                    self.controller.filter_input().to_string(),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled("█", Style::default().fg(Color::Cyan)),
                Span::styled(
                    "   Enter apply · Esc cancel",
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
            _ => Line::from(vec![
                Span::styled(" ↑↓/jk", Style::default().fg(Color::Cyan)),
                Span::raw(" move  "),
                Span::styled("space", Style::default().fg(Color::Cyan)),
                Span::raw(" delete now  "),
                Span::styled("m", Style::default().fg(Color::Cyan)),
                Span::raw(" mark  "),
                Span::styled("a", Style::default().fg(Color::Cyan)),
                Span::raw(" mark all  "),
                Span::styled("/", Style::default().fg(Color::Cyan)),
                Span::raw(" filter  "),
                Span::styled("s", Style::default().fg(Color::Cyan)),
                Span::raw(" sort  "),
                Span::styled("S", Style::default().fg(Color::Cyan)),
                Span::raw(" asc/desc  "),
                Span::styled("r", Style::default().fg(Color::Cyan)),
                Span::raw(" rescan  "),
                Span::styled("q", Style::default().fg(Color::Cyan)),
                Span::raw(" quit"),
            ]),
        };
        frame.render_widget(help, chunks[0]);

        let session = self.controller.session();
        let status = if let Some(progress) = self.controller.deletion_progress() {
            let spinner = ['|', '/', '-', '\\'];
            let frame_idx = ((progress.elapsed.as_millis() / 120) % spinner.len() as u128) as usize;
            let current = shorten_path(&progress.current, area.width.saturating_sub(46) as usize);
            let failed = if progress.failures > 0 {
                format!(" · {} failed", progress.failures)
            } else {
                String::new()
            };
            format!(
                "{} Deleting {}/{} · freed {}{} · {}",
                spinner[frame_idx],
                progress.done,
                progress.total,
                human_size(progress.freed),
                failed,
                current
            )
        } else if self.controller.status().is_empty() {
            format!(
                "{} removed so far · {} freed",
                session.removed(),
                human_size(session.freed())
            )
        } else {
            self.controller.status().to_string()
        };
        let status_line = Paragraph::new(status).style(Style::default().fg(Color::DarkGray));
        frame.render_widget(status_line, chunks[1]);
    }

    fn draw_confirm(&self, frame: &mut Frame, area: Rect, targets: &[DeletionTarget], total: u64) {
        let width = (area.width.saturating_mul(7) / 10)
            .clamp(50, 100)
            .min(area.width);
        let max_paths = 5usize;
        let shown = targets.len().min(max_paths);
        let has_more = targets.len() > shown;
        let desired_height = 4 + shown as u16 + if has_more { 1 } else { 0 } + 2;
        let height = desired_height.min(area.height);
        let popup = Rect {
            x: area.x + (area.width.saturating_sub(width)) / 2,
            y: area.y + (area.height.saturating_sub(height)) / 2,
            width,
            height,
        };

        frame.render_widget(Clear, popup);
        frame.render_widget(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Red))
                .title(" Confirm deletion "),
            popup,
        );

        let inner = Rect {
            x: popup.x + 1,
            y: popup.y + 1,
            width: popup.width.saturating_sub(2),
            height: popup.height.saturating_sub(2),
        };
        let chunks = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).split(inner);
        let content = chunks[0];
        let action = chunks[1];

        let mut lines = vec![
            Line::from(vec![
                Span::styled(
                    "Delete ",
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(
                        "{} director{}",
                        targets.len(),
                        if targets.len() == 1 { "y" } else { "ies" }
                    ),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!(" and free {}?", human_size(total))),
            ]),
            Line::from(""),
        ];
        let root = self.controller.session().root();
        let max_path_chars = inner.width.saturating_sub(4) as usize;
        for target in targets.iter().take(shown) {
            let path = display_path(root, &target.path);
            let path = shorten_path(&path, max_path_chars);
            lines.push(Line::from(vec![
                Span::styled("  • ", Style::default().fg(Color::Red)),
                Span::raw(path),
            ]));
        }
        if has_more {
            lines.push(Line::from(format!(
                "  … and {} more",
                targets.len() - shown
            )));
        }
        lines.push(Line::from(""));
        frame.render_widget(Paragraph::new(lines), content);

        let action_line = Line::from(vec![
            Span::styled(
                "[y]",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" delete    "),
            Span::styled("[n]/[Esc]", Style::default().fg(Color::Cyan)),
            Span::raw(" cancel"),
        ]);
        frame.render_widget(Paragraph::new(action_line), action);
    }
}
fn shorten_path(path: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if unicode_width::UnicodeWidthStr::width(path) <= max {
        return path.to_string();
    }
    if max == 1 {
        return "…".to_string();
    }
    let mut tail = Vec::new();
    let mut width = 0usize;
    for ch in path.chars().rev() {
        let w = ch.width().unwrap_or(0);
        if width + w > max - 1 {
            break;
        }
        width += w;
        tail.push(ch);
    }
    let tail: String = tail.into_iter().rev().collect();
    format!("…{tail}")
}

fn display_path(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(rel) => format!("./{}", rel.display()),
        Err(_) => path.display().to_string(),
    }
}

fn kind_color(category: &str) -> Color {
    match category {
        "Node" => Color::Green,
        "Web" => Color::LightGreen,
        "Rust" => Color::Magenta,
        "Python" => Color::Blue,
        "JVM" => Color::LightRed,
        "Go" => Color::Cyan,
        "PHP" => Color::LightMagenta,
        "iOS" | "Swift" | "Dart" => Color::LightCyan,
        "Terraform" => Color::LightBlue,
        "C/C++" => Color::LightYellow,
        "Coverage" => Color::Gray,
        _ => Color::White,
    }
}

pub fn run_tui(root: PathBuf, opts: ScanOptions, dry_run: bool, yes: bool) -> Result<()> {
    let mut controller = Controller::new(root, opts, dry_run, yes);
    controller.start_scan();
    let mut tui = Tui {
        controller,
        table_state: TableState::default(),
    };
    // ratatui::init installs its own panic hook that restores the terminal.
    let mut terminal = ratatui::init();
    let result = run_loop(&mut terminal, &mut tui);
    ratatui::restore();
    result
}

fn run_loop(
    terminal: &mut Terminal<ratatui::backend::CrosstermBackend<std::io::Stdout>>,
    tui: &mut Tui,
) -> Result<()> {
    loop {
        tui.controller.poll_scan();
        tui.controller.poll_deletion();
        terminal.draw(|f| tui.draw(f))?;
        if event::poll(Duration::from_millis(80))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if let Some(mapped) = map_key(key) {
                    if tui.controller.handle_key(mapped) {
                        break;
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifacts::NODE_MODULES;
    use crate::controller::Mode;
    use crate::scan::Found;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn found(path: &str) -> Found {
        Found {
            path: PathBuf::from(path),
            kind: NODE_MODULES,
            size: 10,
            shared_bytes: 0,
            shared_inodes: Default::default(),
            modified: None,
            requires_confirm: false,
        }
    }

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        let buffer = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                out.push_str(buffer.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "));
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn map_key_maps_editing_and_ctrl_c() {
        assert_eq!(
            map_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            Some(Key::Quit)
        );
        assert_eq!(
            map_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE)),
            Some(Key::Space)
        );
        assert_eq!(
            map_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE)),
            Some(Key::Char('x'))
        );
        assert_eq!(
            map_key(KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE)),
            None
        );
    }

    #[test]
    fn shorten_path_respects_display_width() {
        assert_eq!(shorten_path("/very/long/path", 0), "");
        assert_eq!(shorten_path("short", 10), "short");
        let shortened = shorten_path("/very/long/path/to/artifact", 8);
        assert!(shortened.starts_with('…'));
        assert!(unicode_width::UnicodeWidthStr::width(shortened.as_str()) <= 8);
        assert_eq!(shorten_path("你好世界", 5), "…世界");
        assert!(unicode_width::UnicodeWidthStr::width(shorten_path("你好世界", 4).as_str()) <= 4);
    }

    #[test]
    fn confirm_popup_keeps_actions_visible_with_long_paths() {
        let long = format!(
            "/root/{}/node_modules",
            "very-long-directory-name/".repeat(6)
        );
        let mut controller = Controller::with_found(
            PathBuf::from("/root"),
            vec![found(&long), found("/root/b/node_modules")],
            ScanOptions::default(),
            false,
            false,
        );
        assert!(!controller.handle_key(Key::Delete));
        assert!(matches!(controller.mode(), Mode::Confirm { .. }));
        let mut tui = Tui {
            controller,
            table_state: TableState::default(),
        };
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains("[y]"), "action line missing:\n{text}");
        assert!(text.contains("[n]/[Esc]"), "cancel hint missing:\n{text}");
        assert!(text.contains("Confirm deletion"));
    }

    #[test]
    fn header_reports_marks_hidden_by_filter() {
        let mut controller = Controller::with_found(
            PathBuf::from("/root"),
            vec![found("/root/a/node_modules"), found("/root/b/target")],
            crate::scan::ScanOptions::default(),
            false,
            false,
        );
        controller.handle_key(Key::Char('m'));
        controller.handle_key(Key::Down);
        controller.handle_key(Key::Char('m'));
        controller.handle_key(Key::Char('/'));
        for ch in "a/".chars() {
            controller.handle_key(Key::Char(ch));
        }
        controller.handle_key(Key::Enter);
        let mut tui = Tui {
            controller,
            table_state: TableState::default(),
        };
        let backend = TestBackend::new(160, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let text = buffer_text(&terminal);
        assert!(
            text.contains("1 marked (10 B) · 1 hidden"),
            "hidden marks missing from header:\n{text}"
        );
    }

    #[test]
    fn shared_row_and_marked_total_render_in_full() {
        let shared = |path: &str| {
            let mut f = found(path);
            f.size = 1023 * 1024;
            f.shared_bytes = 1023 * 1024;
            f.shared_inodes.insert(
                (7, 42),
                crate::hardlinks::SharedInode {
                    bytes: 1023 * 1024,
                    nlink: 2,
                    links_here: 1,
                },
            );
            f
        };
        let mut controller = Controller::with_found(
            PathBuf::from("/root"),
            vec![
                shared("/root/a/node_modules"),
                shared("/root/b/node_modules"),
            ],
            crate::scan::ScanOptions::default(),
            false,
            false,
        );
        controller.handle_key(Key::Char('m'));
        controller.handle_key(Key::Down);
        controller.handle_key(Key::Char('m'));
        let mut tui = Tui {
            controller,
            table_state: TableState::default(),
        };
        let backend = TestBackend::new(120, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let text = buffer_text(&terminal);
        assert!(
            text.contains("1023 KB +1023 KB shared"),
            "shared size truncated:\n{text}"
        );
        assert!(
            text.contains("2 marked (3.0 MB)"),
            "header marked total missing:\n{text}"
        );
    }
}
