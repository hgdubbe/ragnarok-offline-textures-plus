//! Texture Pack Builder — GUI binary (`textures-plus-gui.exe`).
//!
//! One window over the same pipeline the CLI/TUI drive: choose a source
//! folder, tick the texture categories, build a verified GRF pair, review the
//! report. Sources auto-detect next to the executable (or cwd); the Browse
//! buttons let you point at any source folder and any output folder.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, TryRecvError},
        Arc,
    },
    time::Instant,
};

use eframe::egui;
use textures_plus_packager::build::{self, BuildReport, Options, Phase, SharedProgress};

const TITLE: &str = "Texture Pack Builder";

// ---- palette ---------------------------------------------------------------
fn c_bg() -> egui::Color32 {
    egui::Color32::from_rgb(19, 21, 26)
}
fn c_card() -> egui::Color32 {
    egui::Color32::from_rgb(28, 31, 39)
}
fn c_card_hover() -> egui::Color32 {
    egui::Color32::from_rgb(37, 41, 51)
}
fn c_line() -> egui::Color32 {
    egui::Color32::from_rgb(42, 46, 58)
}
fn c_accent() -> egui::Color32 {
    egui::Color32::from_rgb(64, 132, 255)
}
fn c_muted() -> egui::Color32 {
    egui::Color32::from_rgb(148, 156, 173)
}
fn c_ok() -> egui::Color32 {
    egui::Color32::from_rgb(74, 222, 128)
}
fn c_err() -> egui::Color32 {
    egui::Color32::from_rgb(248, 113, 113)
}

fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = c_bg();
    v.window_fill = c_bg();
    v.window_stroke = egui::Stroke::NONE;
    v.faint_bg_color = c_card();
    v.extreme_bg_color = egui::Color32::from_rgb(14, 16, 20);
    v.hyperlink_color = c_accent();
    v.selection.bg_fill = c_accent();
    v.selection.stroke = egui::Stroke::NONE;
    v.widgets.noninteractive.bg_fill = c_bg();
    v.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
    v.widgets.inactive.bg_fill = c_card();
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, c_line());
    v.widgets.hovered.bg_fill = c_card_hover();
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, c_line());
    v.widgets.active.bg_fill = c_accent();
    v.widgets.active.bg_stroke = egui::Stroke::NONE;
    ctx.set_visuals(v);

    // egui's built-in sizes (Body 12.5, Small 9, Mono 12) are too small to read
    // comfortably on a desktop; scale every text style up once.
    use egui::{FontFamily, FontId, TextStyle};
    ctx.style_mut(|style| {
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(16.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::new(12.5, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::new(15.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::new(22.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::new(14.0, FontFamily::Monospace));
    });
}

fn main() -> eframe::Result {
    eframe::run_native(
        TITLE,
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}

#[derive(PartialEq)]
enum Stage {
    Ready,
    Building,
    Done,
    Failed,
}

struct Category {
    name: String,
    count: usize,
    on: bool,
}

fn phase_name(p: &Phase) -> &'static str {
    match p {
        Phase::Loading => "opening archives",
        Phase::Planning => "planning",
        Phase::Writing => "writing",
        Phase::Verifying => "verifying",
        Phase::Done => "done",
        Phase::Failed => "failed",
    }
}

fn elapsed_str(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

/// Group thousands with commas for display (Rust's format! has no grouping spec).
fn commas(n: usize) -> String {
    let s = n.to_string();
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    for (i, &byte) in b.iter().enumerate() {
        if i > 0 && (b.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(byte as char);
    }
    out
}

struct App {
    stage: Stage,
    sources: [PathBuf; 2],
    categories: Vec<Category>,
    out_dir: PathBuf,
    verify: bool,
    source_hint: Option<String>,
    report: Option<BuildReport>,
    error: Option<String>,
    progress: SharedProgress,
    cancel: Arc<AtomicBool>,
    rx: Option<mpsc::Receiver<Result<BuildReport, String>>>,
    started: Instant,
    size_set: bool,
    themed: bool,
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            stage: Stage::Ready,
            sources: [PathBuf::new(), PathBuf::new()],
            categories: Vec::new(),
            out_dir: PathBuf::new(),
            verify: true,
            source_hint: None,
            report: None,
            error: None,
            progress: build::shared_progress(),
            cancel: Arc::new(AtomicBool::new(false)),
            rx: None,
            started: Instant::now(),
            size_set: false,
            themed: false,
        };
        app.setup();
        app
    }

    /// Best-effort startup: auto-detect the sources next to the executable. If
    /// that fails we stay on the Ready screen and let the user Browse.
    fn setup(&mut self) {
        match build::detect_sources() {
            Ok(sources) => self.load_from(sources),
            Err(e) => self.source_hint = Some(format!("{e:#}")),
        }
    }

    /// Adopt a source pair: reload categories and propose a fresh output dir.
    fn load_from(&mut self, sources: [PathBuf; 2]) {
        self.sources = sources;
        match build::load_categories(&self.sources) {
            Ok(rows) => {
                self.categories = rows
                    .into_iter()
                    .map(|r| Category {
                        name: r.name,
                        count: r.count,
                        on: true,
                    })
                    .collect();
                self.source_hint = None;
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                self.stage = Stage::Failed;
                return;
            }
        }
        let base = self
            .sources[0]
            .parent()
            .unwrap_or(Path::new("."))
            .join("output");
        self.out_dir = build::pick_out_dir(&base);
    }

    fn browse_source(&mut self) {
        let start = self
            .sources[0]
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        if let Some(dir) = rfd::FileDialog::new().set_directory(&start).pick_folder() {
            match build::detect_sources_in(&dir) {
                Ok(sources) => self.load_from(sources),
                Err(e) => self.source_hint = Some(format!("{e:#}")),
            }
        }
    }

    fn browse_output(&mut self) {
        let start = self
            .out_dir
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        if let Some(dir) = rfd::FileDialog::new().set_directory(&start).pick_folder() {
            self.out_dir = dir;
        }
    }

    fn start_build(&mut self) {
        let selected: HashSet<String> = self
            .categories
            .iter()
            .filter(|c| c.on)
            .map(|c| c.name.clone())
            .collect();
        if selected.is_empty() {
            self.error = Some("select at least one category".to_string());
            self.stage = Stage::Failed;
            return;
        }
        let opts = Options {
            sources: self.sources.clone(),
            output_dir: self.out_dir.clone(),
            selected,
            verify: self.verify,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = build::shared_progress();
        let (tx, rx) = mpsc::channel::<Result<BuildReport, String>>();
        let cancel_w = cancel.clone();
        let progress_w = progress.clone();
        std::thread::spawn(move || {
            let res = build::build(&opts, &cancel_w, progress_w).map_err(|e| format!("{e:#}"));
            if res.is_err() {
                build::cleanup_outputs(&opts.output_dir);
            }
            let _ = tx.send(res);
        });
        self.cancel = cancel;
        self.progress = progress;
        self.rx = Some(rx);
        self.report = None;
        self.error = None;
        self.started = Instant::now();
        self.stage = Stage::Building;
    }

    fn poll_worker(&mut self) {
        if self.stage != Stage::Building {
            return;
        }
        let outcome = self.rx.as_ref().map(|rx| rx.try_recv());
        let Some(outcome) = outcome else {
            return;
        };
        match outcome {
            Ok(Ok(report)) => {
                self.rx = None;
                self.report = Some(report);
                self.stage = Stage::Done;
            }
            Ok(Err(msg)) => {
                self.rx = None;
                self.error = Some(msg);
                self.stage = Stage::Failed;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.rx = None;
                self.error = Some("the build thread stopped unexpectedly".to_string());
                self.stage = Stage::Failed;
            }
        }
    }

    fn status_text(&self) -> String {
        match self.stage {
            Stage::Ready => format!("{} categories", self.categories.len()),
            Stage::Building => {
                let p = self.progress.lock().unwrap();
                phase_name(&p.phase).to_string()
            }
            Stage::Done => {
                let verified = self
                    .report
                    .as_ref()
                    .map(|r| r.archives.iter().all(|a| a.verified))
                    .unwrap_or(false);
                if verified {
                    "verified".to_string()
                } else {
                    "built".to_string()
                }
            }
            Stage::Failed => "failed".to_string(),
        }
    }

    fn status_color(&self) -> egui::Color32 {
        match self.stage {
            Stage::Done => c_ok(),
            Stage::Failed => c_err(),
            _ => c_muted(),
        }
    }

    /// A rounded, filled section card.
    fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::group(ui.style())
            .fill(c_card())
            .stroke(egui::Stroke::new(1.0_f32, c_line()))
            .inner_margin(16)
            .corner_radius(egui::CornerRadius::same(10))
            .show(ui, add);
    }

    fn ui_ready(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("action_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.verify, "Verify output");
                ui.add_space(16.0);
                let n = self.categories.iter().filter(|c| c.on).count();
                ui.label(
                    egui::RichText::new(format!(
                        "{} of {} categories selected",
                        n,
                        self.categories.len()
                    ))
                    .weak(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(n > 0, |ui| {
                        let btn = egui::Button::new(egui::RichText::new("Build GRF").strong())
                            .fill(c_accent())
                            .min_size(egui::vec2(150.0, 34.0));
                        if ui.add(btn).clicked() {
                            self.start_build();
                        }
                    });
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.set_max_width(680.0);
                ui.add_space(6.0);

                // ---- Source folder ----
                Self::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Source folder");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Browse…").clicked() {
                                self.browse_source();
                            }
                        });
                    });
                    ui.add_space(8.0);
                    if self.sources[0].as_os_str().is_empty() {
                        let hint = self.source_hint.clone().unwrap_or_else(|| {
                            "Choose the folder that holds the two source GRF files.".to_string()
                        });
                        ui.label(egui::RichText::new(hint).weak());
                    } else {
                        if let Some(dir) = self.sources[0].parent() {
                            ui.label(
                                egui::RichText::new(dir.display().to_string())
                                    .monospace()
                                    .size(13.5)
                                    .weak(),
                            );
                        }
                        let names: Vec<String> = self
                            .sources
                            .iter()
                            .map(|s| {
                                s.file_name()
                                    .map(|f| f.display().to_string())
                                    .unwrap_or_default()
                            })
                            .collect();
                        ui.label(
                            egui::RichText::new(names.join("   ·   "))
                                .monospace()
                                .size(13.5)
                                .weak(),
                            );
                        }
                });
                ui.add_space(16.0);

                // ---- Texture categories ----
                Self::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Texture categories");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Clear").clicked() {
                                for c in &mut self.categories {
                                    c.on = false;
                                }
                            }
                            if ui.small_button("Select all").clicked() {
                                for c in &mut self.categories {
                                    c.on = true;
                                }
                            }
                        });
                    });
                    ui.add_space(12.0);
                    if self.categories.is_empty() {
                        ui.label(
                            egui::RichText::new("No categories yet — choose a source folder first.")
                                .weak(),
                        );
                    } else {
                        let mut first = true;
                        for c in self.categories.iter_mut() {
                            if !first {
                                ui.add_space(8.0);
                            }
                            first = false;
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut c.on, &c.name);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let unit = if c.name == build::SPRITES_CATEGORY {
                                            "sprite/palette files"
                                        } else {
                                            "textures"
                                        };
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} {}",
                                                commas(c.count),
                                                unit
                                            ))
                                            .weak(),
                                        );
                                    },
                                );
                            });
                        }
                    }
                });
                ui.add_space(16.0);

                // ---- Output folder ----
                Self::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Output folder");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Browse…").clicked() {
                                self.browse_output();
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(self.out_dir.display().to_string())
                            .monospace()
                            .size(13.5)
                            .weak(),
                    );
                });
                ui.add_space(6.0);
            });
        });
    }

    fn ui_building(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("action_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        self.cancel.store(true, Ordering::Relaxed);
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.set_max_width(680.0);
                ui.add_space(28.0);
                let (phase, frac, detail) = {
                    let p = self.progress.lock().unwrap();
                    let frac = if p.bytes_total > 0 {
                        (p.bytes_done as f64 / p.bytes_total as f64) as f32
                    } else if p.units_total > 0 {
                        p.units_done as f32 / p.units_total as f32
                    } else {
                        0.0
                    };
                    let detail = match p.phase {
                        Phase::Writing => format!(
                            "{} / {} units   ·   {} / {}",
                            commas(p.units_done),
                            commas(p.units_total),
                            build::fmt_bytes(p.bytes_done),
                            build::fmt_bytes(p.bytes_total),
                        ),
                        _ => p.message.clone(),
                    };
                    (phase_name(&p.phase).to_string(), frac, detail)
                };
                ui.horizontal(|ui| {
                    ui.heading(&phase);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "elapsed {}",
                                elapsed_str(self.started.elapsed().as_secs())
                            ))
                            .weak(),
                        );
                    });
                });
                ui.add_space(16.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .text(format!("{:.1} %", frac * 100.0))
                        .fill(c_accent())
                        .desired_height(26.0)
                        .animate(true),
                );
                ui.add_space(14.0);
                ui.label(egui::RichText::new(detail).monospace().weak());
                ui.add_space(22.0);
                let note = if self.verify {
                    "Outputs are renamed into place only after every payload has been verified; canceling removes the half-written pair."
                } else {
                    "Verification is off — outputs are written but not re-checked; canceling removes the half-written pair."
                };
                ui.label(egui::RichText::new(note).weak());
            });
        });
    }

    fn ui_done(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("action_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Open output folder").clicked() {
                    if let Some(r) = &self.report {
                        build::open_folder(&r.output_dir);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Build again").clicked() {
                        self.report = None;
                        self.stage = Stage::Ready;
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.set_max_width(680.0);
                let Some(r) = &self.report else {
                    return;
                };
                ui.add_space(6.0);
                let verified = r.archives.iter().all(|a| a.verified);
                if verified {
                    ui.colored_label(c_ok(), "Build complete — every payload verified");
                } else {
                    ui.colored_label(c_ok(), "Build complete — verification skipped");
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Output").strong());
                ui.label(
                    egui::RichText::new(r.output_dir.display().to_string())
                        .monospace()
                        .size(13.5)
                        .weak(),
                );
                ui.add_space(14.0);

                for a in &r.archives {
                    Self::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&a.file);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(build::fmt_bytes(a.bytes));
                            });
                        });
                        ui.add_space(4.0);
                        if a.verified {
                            ui.label(format!(
                                "{} entries   ·   {} unique payloads   ·   {} re-verified",
                                commas(a.entries),
                                commas(a.unique_payloads),
                                a.payloads_verified
                            ));
                            ui.label(
                                egui::RichText::new(format!("sha256  {}", a.sha256))
                                    .monospace()
                                    .size(12.5)
                                    .weak(),
                            );
                        } else {
                            ui.label(format!(
                                "{} entries   ·   {} unique payloads   ·   verification skipped",
                                commas(a.entries),
                                commas(a.unique_payloads)
                            ));
                        }
                    });
                    ui.add_space(8.0);
                }

                ui.add_space(6.0);
                ui.label(egui::RichText::new("Selection").strong());
                let cats: Vec<String> = r
                    .selected
                    .iter()
                    .map(|c| {
                        let n = if c == build::SPRITES_CATEGORY {
                            r.sprites_kept
                        } else {
                            r.per_category.get(c).copied().unwrap_or(0)
                        };
                        format!("{} ({})", c, commas(n))
                    })
                    .collect();
                ui.label(cats.join(", "));
                ui.add_space(6.0);
                ui.label(format!(
                    "catalog: {} → {} entries",
                    commas(r.catalog_before),
                    commas(r.catalog_after)
                ));
                ui.label(format!(
                    "world textures: {} kept   ·   {} dropped   ·   {} uncategorized kept",
                    commas(r.world_kept),
                    commas(r.world_dropped),
                    r.uncategorized_kept
                ));
                ui.label(format!(
                    "height maps: {} kept   ·   {} dropped",
                    commas(r.height_kept),
                    commas(r.height_dropped)
                ));
                ui.label(format!(
                    "sprites: {} kept   ·   {} dropped",
                    commas(r.sprites_kept),
                    commas(r.sprites_dropped)
                ));
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(
                        "verification.json sits next to the archives; the client mounts the pair \
                         exactly like the full pack.",
                    )
                    .weak(),
                );
                ui.add_space(6.0);
            });
        });
    }

    fn ui_failed(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("action_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.categories.is_empty() {
                        if ui.button("Quit").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    } else if ui.button("Back").clicked() {
                        self.error = None;
                        self.stage = Stage::Ready;
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.set_max_width(680.0);
                ui.add_space(6.0);
                ui.colored_label(c_err(), "Build failed");
                ui.add_space(8.0);
                if let Some(e) = &self.error {
                    Self::card(ui, |ui| {
                        ui.label(egui::RichText::new(e).monospace().size(13.0));
                    });
                }
                if !self.categories.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new(
                            "No half-written archives were left behind — fix the problem and \
                             build again.",
                        )
                        .weak(),
                    );
                }
            });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.themed {
            apply_theme(ctx);
            self.themed = true;
        }
        if !self.size_set {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(720.0, 700.0)));
            self.size_set = true;
        }
        self.poll_worker();

        egui::TopBottomPanel::top("title_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(TITLE);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(self.status_text()).color(self.status_color()),
                    );
                });
            });
        });

        if self.stage == Stage::Ready {
            self.ui_ready(ctx);
        } else if self.stage == Stage::Building {
            self.ui_building(ctx);
        } else if self.stage == Stage::Done {
            self.ui_done(ctx);
        } else {
            self.ui_failed(ctx);
        }
    }
}