//! Interactive TUI: pick texture categories, build the GRF pair, review the
//! report. This is the shipped default mode — no arguments, no text input;
//! everything works through keys and mouse.

use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use anyhow::Result;
use crossterm::{
    cursor::{Hide, Show},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent,
        KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, List, ListItem, Paragraph, Wrap},
    Frame, Terminal,
};

use crate::build::{self, Phase, SharedProgress};

// ---- palette ----------------------------------------------------------
const ACCENT: Color = Color::Rgb(96, 165, 250); // blue
const OK: Color = Color::Rgb(74, 222, 128); // green
const MUTED: Color = Color::Rgb(148, 163, 184); // slate
const PANEL_BG: Color = Color::Rgb(30, 41, 59); // dark slate
const ERR: Color = Color::Rgb(248, 113, 113); // red

#[derive(PartialEq, Clone, Copy)]
enum Screen {
    Loading,
    Select,
    Build,
    Done,
    Failed,
}

struct BuildState {
    start: Instant,
    handle: Option<JoinHandle<Result<build::BuildReport>>>,
    progress: SharedProgress,
    cancel: Arc<AtomicBool>,
    out_dir: PathBuf,
}

struct App {
    sources: [PathBuf; 2],
    output_base: PathBuf,
    screen: Screen,
    error: String,
    categories: Vec<build::CategoryRow>,
    selected: HashSet<String>,
    verify: bool,
    cursor: usize,
    build: Option<BuildState>,
    report: Option<build::BuildReport>,
    quit: bool,
    // hit areas, refreshed every draw
    cat_areas: Vec<Rect>,
    btn_areas: Vec<Rect>,
    cancel_area: Rect,
}

/// Buttons on the select screen, in focus order after the category rows.
const BUTTONS: [&str; 4] = ["Build GRF", "Select all", "Clear", "Quit"];

impl App {
    fn new(sources: [PathBuf; 2], output_base: PathBuf) -> Self {
        Self {
            sources,
            output_base,
            screen: Screen::Loading,
            error: String::new(),
            categories: Vec::new(),
            selected: HashSet::new(),
            verify: true,
            cursor: 0,
            build: None,
            report: None,
            quit: false,
            cat_areas: Vec::new(),
            btn_areas: Vec::new(),
            cancel_area: Rect::new(0, 0, 0, 0),
        }
    }

    fn n_items(&self) -> usize {
        self.categories.len() + BUTTONS.len()
    }

    /// Activate whatever the cursor sits on (category toggle or button).
    fn activate(&mut self) {
        let n = self.categories.len();
        if self.cursor < n {
            let name = self.categories[self.cursor].name.clone();
            if !self.selected.remove(&name) {
                self.selected.insert(name);
            }
            return;
        }
        match self.cursor - n {
            0 => self.start_build(),
            1 => self.selected = self.categories.iter().map(|c| c.name.clone()).collect(),
            2 => self.selected.clear(),
            3 => self.quit = true,
            _ => {}
        }
    }

    fn start_build(&mut self) {
        let out_dir = build::pick_out_dir(&self.output_base);
        if let Err(e) = std::fs::create_dir_all(&out_dir) {
            self.error = format!("cannot create {}: {e:#}", out_dir.display());
            self.screen = Screen::Failed;
            return;
        }
        let opts = build::Options {
            sources: self.sources.clone(),
            output_dir: out_dir.clone(),
            selected: self.selected.clone(),
            verify: self.verify,
        };
        let progress = build::shared_progress();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel2 = cancel.clone();
        let progress2 = progress.clone();
        let handle = thread_spawn(move || build::build(&opts, &cancel2, progress2));
        self.build = Some(BuildState {
            start: Instant::now(),
            handle: Some(handle),
            progress,
            cancel,
            out_dir,
        });
        self.screen = Screen::Build;
    }

    fn collect_build(&mut self) {
        let mut st = match self.build.take() {
            Some(st) => st,
            None => return,
        };
        let handle = st.handle.take().expect("build handle already taken");
        let res = handle
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("build thread panicked")));
        match res {
            Ok(report) => {
                self.report = Some(report);
                self.screen = Screen::Done;
            }
            Err(e) => {
                build::cleanup_outputs(&st.out_dir);
                self.error = format!("{e:#}");
                self.screen = Screen::Failed;
            }
        }
    }

    fn back(&mut self) {
        self.build = None;
        self.report = None;
        if self.categories.is_empty() {
            self.quit = true;
        } else {
            self.screen = Screen::Select;
            // Park the cursor on "Build GRF" for a quick rebuild.
            self.cursor = self.categories.len();
        }
    }
}

fn thread_spawn<F: FnOnce() -> R + Send + 'static, R: Send + 'static>(f: F) -> JoinHandle<R> {
    std::thread::spawn(f)
}

// ---- entry point ------------------------------------------------------

pub fn run() -> Result<()> {
    let sources = build::detect_sources()?;
    let output_base = sources[0]
        .parent()
        .unwrap_or(Path::new("."))
        .join("output");

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture, Hide)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = event_loop(&mut terminal, sources, output_base);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        Show
    )?;
    terminal.show_cursor()?;
    res
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    sources: [PathBuf; 2],
    output_base: PathBuf,
) -> Result<()> {
    let mut app = App::new(sources, output_base);

    // Catalog load (about a second): drawn as a loading frame first.
    terminal.draw(|f| draw_loading(f))?;
    match build::load_categories(&app.sources) {
        Ok(cats) => {
            app.categories = cats;
            app.selected = app.categories.iter().map(|c| c.name.clone()).collect();
            app.screen = Screen::Select;
        }
        Err(e) => {
            app.error = format!("{e:#}");
            app.screen = Screen::Failed;
        }
    }

    while !app.quit {
        terminal.draw(|f| ui(f, &mut app))?;

        // Build completion polling.
        let finished = app
            .build
            .as_ref()
            .map(|b| b.handle.as_ref().unwrap().is_finished())
            .unwrap_or(false);
        if finished {
            app.collect_build();
        }

        if event::poll(Duration::from_millis(100))? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => on_key(&mut app, &k),
                Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => {
                    on_mouse(&mut app, &m)
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn on_key(app: &mut App, k: &KeyEvent) {
    // Ctrl-C: cancel a build, otherwise quit.
    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
        if app.screen == Screen::Build {
            cancel_build(app);
        } else {
            app.quit = true;
        }
        return;
    }
    match app.screen {
        Screen::Loading => {}
        Screen::Select => {
            let n = app.n_items();
            match k.code {
                KeyCode::Up | KeyCode::BackTab => app.cursor = (app.cursor + n - 1) % n,
                KeyCode::Down | KeyCode::Tab => app.cursor = (app.cursor + 1) % n,
                KeyCode::Char(' ') | KeyCode::Enter => app.activate(),
                KeyCode::Char('a') | KeyCode::Char('A') => {
                    app.selected = app.categories.iter().map(|c| c.name.clone()).collect()
                }
                KeyCode::Char('n') | KeyCode::Char('N') => app.selected.clear(),
                KeyCode::Char('v') | KeyCode::Char('V') => app.verify = !app.verify,
                KeyCode::Esc | KeyCode::Char('q') => app.quit = true,
                _ => {}
            }
        }
        Screen::Build => {
            if k.code == KeyCode::Esc {
                cancel_build(app);
            }
        }
        Screen::Done | Screen::Failed => match k.code {
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Char('b') => app.back(),
            KeyCode::Esc | KeyCode::Char('q') => app.quit = true,
            _ => {}
        },
    }
}

fn on_mouse(app: &mut App, m: &MouseEvent) {
    let pos = ratatui::layout::Position::new(m.column, m.row);
    let in_area = |areas: &[Rect]| areas.iter().position(|r| r.contains(pos));
    match app.screen {
        Screen::Select => {
            if let Some(i) = in_area(&app.cat_areas) {
                app.cursor = i;
                app.activate();
            } else if let Some(i) = in_area(&app.btn_areas) {
                app.cursor = app.categories.len() + i;
                app.activate();
            }
        }
        Screen::Build => {
            if app.cancel_area.contains(pos) {
                cancel_build(app);
            }
        }
        Screen::Done | Screen::Failed => {
            if let Some(i) = in_area(&app.btn_areas) {
                match (app.screen, i) {
                    (Screen::Done, 0) => {
                        if let Some(r) = &app.report {
                            build::open_folder(&r.output_dir);
                        }
                    }
                    _ => app.back(),
                }
            }
        }
        Screen::Loading => {}
    }
}

fn cancel_build(app: &mut App) {
    if let Some(b) = &app.build {
        b.cancel.store(true, Ordering::Relaxed);
    }
}

// ---- drawing ----------------------------------------------------------

fn ui(f: &mut Frame, app: &mut App) {
    match app.screen {
        Screen::Loading => draw_loading(f),
        Screen::Select => draw_select(f, app),
        Screen::Build => draw_build(f, app),
        Screen::Done => draw_done(f, app),
        Screen::Failed => draw_failed(f, app),
    }
}

fn header(f: &mut Frame, area: Rect, right: &str) {
    let line = Line::from(vec![
        Span::styled(
            " Texture Pack Builder ",
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::raw(" ".repeat(
            area.width.saturating_sub((right.chars().count() + 23) as u16) as usize,
        )),
        Span::styled(right, Style::new().fg(MUTED)),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn footer(f: &mut Frame, area: Rect, hints: &str) {
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(hints, Style::new().fg(MUTED)))),
        area,
    );
}

fn draw_loading(f: &mut Frame) {
    let area = centered_rect(f.area(), 40, 5);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(ACCENT));
    f.render_widget(block, area);
    f.render_widget(
        Paragraph::new("Loading material catalog…")
            .alignment(Alignment::Center)
            .style(Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)),
        inset(area, 1),
    );
}

fn draw_select(f: &mut Frame, app: &mut App) {
    let size = f.area();
    let outer = Layout::vertical([Constraint::Length(1), Constraint::Min(6), Constraint::Length(1)])
        .split(size);
    header(f, outer[0], "v1.0.0");

    // Body: category list (+ info panel when wide enough) over the button row.
    let body = Layout::vertical([Constraint::Min(4), Constraint::Length(3)]).split(outer[1]);
    let (left, right) = if size.width >= 80 {
        let c =
            Layout::horizontal([Constraint::Min(42), Constraint::Length(36)]).split(body[0]);
        (c[0], Some(c[1]))
    } else {
        (body[0], None)
    };

    // --- category list ---
    app.cat_areas.clear();
    let items: Vec<ListItem> = app
        .categories
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let checked = app.selected.contains(&c.name);
            let focused = app.cursor == i;
            let style = if focused {
                Style::new().bg(PANEL_BG).add_modifier(Modifier::BOLD)
            } else if checked {
                Style::new()
            } else {
                Style::new().fg(MUTED)
            };
            let mark = if checked { "[✓]" } else { "[ ]" };
            let unit = if c.name == build::SPRITES_CATEGORY {
                "files"
            } else {
                "textures"
            };
            let text = format!("  {mark}  {:<10} {:>7} {}", c.name, commas(c.count), unit);
            ListItem::new(Line::from(Span::styled(text, style)))
        })
        .collect();
    let list_block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(MUTED))
        .title(" Categories — height maps follow their texture ")
        .title_style(Style::new().fg(ACCENT));
    let list_area = left;
    let inner = inset(list_area, 1);
    f.render_widget(list_block, list_area);
    // Record one rect per row for mouse hit-testing.
    for (i, _) in app.categories.iter().enumerate() {
        if i < inner.height as usize {
            app.cat_areas.push(Rect::new(inner.x, inner.y + i as u16, inner.width, 1));
        }
    }
    f.render_widget(
        List::new(items).block(Block::new()),
        Rect::new(inner.x, inner.y, inner.width, app.categories.len() as u16 + 2),
    );

    // --- info panel ---
    if let Some(right_area) = right {
        let sel = app.selected.len();
        let tex: usize = app
            .categories
            .iter()
            .filter(|c| app.selected.contains(&c.name) && c.name != build::SPRITES_CATEGORY)
            .map(|c| c.count)
            .sum();
        let lines = vec![
            Line::from(vec![
                Span::styled(" Selected  ", Style::new().fg(MUTED)),
                Span::styled(
                    format!("{sel} of {}", app.categories.len()),
                    Style::new().add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(vec![
                Span::styled(" Textures ", Style::new().fg(MUTED)),
                Span::styled(commas(tex), Style::new().fg(OK).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(vec![
                Span::styled(" Verify  ", Style::new().fg(MUTED)),
                Span::styled(
                    if app.verify {
                        "on (re-hashes output)"
                    } else {
                        "off (fast)"
                    },
                    Style::new()
                        .fg(if app.verify { OK } else { MUTED })
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                " 4 uncategorized textures are\n always included.",
                Style::new().fg(MUTED),
            )),
            Line::from(Span::styled(
                " Height maps ride along with\n their category (5,400 total).",
                Style::new().fg(MUTED),
            )),
            Line::from(Span::styled(
                " Sprites off → the client falls\n back to base data.grf originals.",
                Style::new().fg(MUTED),
            )),
            Line::from(Span::styled(
                " Depth effects can be tuned\n in-game with the sliders.",
                Style::new().fg(MUTED),
            )),
            Line::from(""),
            Line::from(Span::styled(
                format!(" Output: {}", app.output_base.display()),
                Style::new().fg(MUTED),
            )),
        ];
        let panel = Block::new()
            .borders(Borders::ALL)
            .border_style(Style::new().fg(MUTED))
            .title(" What gets built ")
            .title_style(Style::new().fg(ACCENT));
        f.render_widget(panel, right_area);
        f.render_widget(
            Paragraph::new(lines).wrap(Wrap { trim: false }),
            inset(right_area, 1),
        );
    }

    // --- buttons ---
    app.btn_areas.clear();
    let btn_row = Layout::horizontal([
        Constraint::Length(13),
        Constraint::Length(13),
        Constraint::Length(9),
        Constraint::Length(8),
        Constraint::Min(0),
    ])
    .split(body[1]);
    for (i, label) in BUTTONS.iter().enumerate() {
        let focused = app.cursor == app.categories.len() + i;
        draw_button(f, btn_row[i], label, focused);
        app.btn_areas.push(btn_row[i]);
    }

    footer(
        f,
        outer[2],
        "↑↓ move · space/enter toggle & activate · a select all · n clear · v verify · q quit · mouse works too",
    );
}

fn draw_button(f: &mut Frame, area: Rect, label: &str, focused: bool) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(if focused {
            Style::new().fg(ACCENT)
        } else {
            Style::new().fg(Color::DarkGray)
        });
    f.render_widget(block, area);
    let style = if focused {
        Style::new()
            .fg(Color::Black)
            .bg(ACCENT)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(MUTED)
    };
    f.render_widget(
        Paragraph::new(Line::from(label)).alignment(Alignment::Center).style(style),
        inset(area, 1),
    );
}

fn draw_build(f: &mut Frame, app: &mut App) {
    let size = f.area();
    let outer =
        Layout::vertical([Constraint::Length(1), Constraint::Min(4), Constraint::Length(1)])
            .split(size);
    header(f, outer[0], "");

    let body = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(9),
        Constraint::Min(0),
        Constraint::Length(3),
    ])
    .split(outer[1]);

    let st = app.build.as_ref().expect("build screen without state");
    let (phase, units_done, units_total, bytes_done, bytes_total) = {
        let p = st.progress.lock().unwrap();
        (
            match p.phase {
                Phase::Loading => "Opening source archives…".to_string(),
                Phase::Planning => p.message.clone(),
                Phase::Writing => p.message.clone(),
                Phase::Verifying => "Verifying output archives…".to_string(),
                _ => String::new(),
            },
            p.units_done,
            p.units_total,
            p.bytes_done,
            p.bytes_total,
        )
    };

    // Centered content block.
    let mid = Layout::horizontal([Constraint::Min(0), Constraint::Length(64), Constraint::Min(0)])
        .split(body[1]);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(ACCENT))
        .title(" Building ")
        .title_style(Style::new().fg(ACCENT).add_modifier(Modifier::BOLD));
    f.render_widget(block, mid[1]);
    let inner = inset(mid[1], 1);

    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            phase,
            Style::new().add_modifier(Modifier::BOLD),
        )))
        .alignment(Alignment::Center),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    let ratio = if units_total > 0 {
        units_done as f64 / units_total as f64
    } else {
        0.0
    };
    let gauge = Gauge::default()
        .ratio(ratio.clamp(0.0, 1.0))
        .gauge_style(Style::new().fg(ACCENT));
    f.render_widget(gauge, Rect::new(inner.x, inner.y + 1, inner.width, 1));

    let elapsed = st.start.elapsed();
    let pct = if units_total > 0 {
        100.0 * units_done as f64 / units_total as f64
    } else {
        0.0
    };
    let sub = vec![
        Line::from(format!(
            "{}/{} units · {} / {} · {:.1}%",
            commas(units_done),
            commas(units_total),
            build::fmt_bytes(bytes_done),
            build::fmt_bytes(bytes_total),
            pct
        )),
        Line::from(format!(
            "elapsed {:02}:{:02} · writing to {}",
            elapsed.as_secs() / 60,
            elapsed.as_secs() % 60,
            st.out_dir.display()
        )),
    ];
    f.render_widget(
        Paragraph::new(sub).alignment(Alignment::Center),
        Rect::new(inner.x, inner.y + 3, inner.width, 2),
    );

    // Cancel button, centered.
    let cancel_row = Layout::horizontal([Constraint::Min(0), Constraint::Length(17), Constraint::Min(0)])
        .split(body[3]);
    draw_button(f, cancel_row[1], "Cancel", true);
    app.cancel_area = cancel_row[1];

    footer(f, outer[2], "esc cancels — the in-progress output is removed, nothing half-built stays");
}

fn draw_done(f: &mut Frame, app: &mut App) {
    let size = f.area();
    let outer =
        Layout::vertical([Constraint::Length(1), Constraint::Min(6), Constraint::Length(3), Constraint::Length(1)])
            .split(size);
    header(f, outer[0], "");

    let report = app.report.as_ref().expect("done screen without report");
    let mut lines = vec![Line::from(vec![
        Span::styled(" ✔ Build complete\n\n", Style::new().fg(OK).add_modifier(Modifier::BOLD)),
    ])];
    lines.push(Line::from(vec![
        Span::styled(" Output: ", Style::new().fg(MUTED)),
        Span::styled(
            report.output_dir.display().to_string(),
            Style::new().add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(""));
    for a in &report.archives {
        lines.push(Line::from(Span::styled(
            a.file.clone(),
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(format!(
            "   {} · {} entries ({} copied + {} added)",
            build::fmt_bytes(a.bytes),
            commas(a.entries),
            commas(a.unchanged_entries),
            commas(a.added_entries)
        )));
        if a.verified {
            lines.push(Line::from(format!(
                "   sha256 {}… · {} payloads re-hashed ✓",
                &a.sha256[..12.min(a.sha256.len())],
                commas(a.payloads_verified)
            )));
        } else {
            lines.push(Line::from(format!(
                "   {} unique payloads · verification skipped",
                commas(a.unique_payloads)
            )));
        }
        lines.push(Line::from(""));
    }
    lines.push(Line::from(format!(
        "Catalog: {} → {} entries",
        commas(report.catalog_before),
        commas(report.catalog_after)
    )));
    lines.push(Line::from(format!(
        "Kept: {} world textures ({} uncategorized) · {} height maps · {} sprite/palette files",
        commas(report.world_kept + report.uncategorized_kept),
        report.uncategorized_kept,
        commas(report.height_kept),
        commas(report.sprites_kept)
    )));
    lines.push(Line::from(format!(
        "Dropped: {} world textures · {} height maps · {} sprite/palette files",
        commas(report.world_dropped),
        commas(report.height_dropped),
        commas(report.sprites_dropped)
    )));

    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(OK))
        .title(" Report ");
    f.render_widget(block, outer[1]);
    f.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }),
        inset(outer[1], 1),
    );

    // Buttons: Open folder | Back
    let btn_row =
        Layout::horizontal([Constraint::Length(15), Constraint::Length(9), Constraint::Min(0)])
            .split(outer[2]);
    draw_button(f, btn_row[0], "Open folder", false);
    draw_button(f, btn_row[1], "Back", false);
    app.btn_areas = vec![btn_row[0], btn_row[1]];

    footer(f, outer[3], "enter back · q quit");
}

fn draw_failed(f: &mut Frame, app: &mut App) {
    let size = f.area();
    let outer =
        Layout::vertical([Constraint::Length(1), Constraint::Min(6), Constraint::Length(3), Constraint::Length(1)])
            .split(size);
    header(f, outer[0], "");

    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(ERR))
        .title(" Build failed ");
    f.render_widget(block, outer[1]);
    f.render_widget(
        Paragraph::new(app.error.clone())
            .wrap(Wrap { trim: false })
            .style(Style::new().fg(ERR)),
        inset(outer[1], 1),
    );

    let btn_row =
        Layout::horizontal([Constraint::Length(9), Constraint::Min(0)]).split(outer[2]);
    draw_button(f, btn_row[0], "Back", false);
    app.btn_areas = vec![btn_row[0]];

    footer(f, outer[3], "enter/q back · any half-written output was removed");
}

// ---- small helpers ----------------------------------------------------

fn inset(area: Rect, n: u16) -> Rect {
    Rect::new(
        area.x.saturating_add(n),
        area.y.saturating_add(n),
        area.width.saturating_sub(2 * n),
        area.height.saturating_sub(2 * n),
    )
}

fn centered_rect(area: Rect, w: u16, h: u16) -> Rect {
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(
        area.x + area.width.saturating_sub(w) / 2,
        y,
        w.min(area.width),
        h.min(area.height),
    )
}

fn commas(n: usize) -> String {
    let s = n.to_string();
    let bytes: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, c) in bytes.iter().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(*c);
    }
    out.chars().rev().collect()
}