mod model;

use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Frame,
    Layout, RichText, ScrollArea, Stroke, TextEdit, Vec2,
};
use model::{extract_placeholders, QaSeverity, ReviewStatus, TranslationRow, TranslationStore};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

const JETBRAINS_MONO_TTF: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

// UI/UX Pro Max Dark Mode (OLED) tokens for developer localization workbench
const BG: Color32 = Color32::from_rgb(0x0F, 0x17, 0x2A);
const CARD: Color32 = Color32::from_rgb(0x1B, 0x23, 0x36);
const MUTED: Color32 = Color32::from_rgb(0x27, 0x2F, 0x42);
const BORDER: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);
const TEXT: Color32 = Color32::from_rgb(0xF8, 0xFA, 0xFC);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);
const ACCENT: Color32 = Color32::from_rgb(0x22, 0xC5, 0x5E);
const ACCENT_TEXT: Color32 = Color32::from_rgb(0x0F, 0x17, 0x2A);
const WARN: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
const DANGER: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
const INFO: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterMode {
    All,
    AiDraft,
    Unreviewed,
    Approved,
    Flagged,
    SameAsEn,
    QaIssues,
}

impl FilterMode {
    const ALL: [Self; 7] = [
        Self::All,
        Self::AiDraft,
        Self::Unreviewed,
        Self::Approved,
        Self::Flagged,
        Self::SameAsEn,
        Self::QaIssues,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::AiDraft => "AI Draft",
            Self::Unreviewed => "Unreviewed",
            Self::Approved => "Approved",
            Self::Flagged => "Flagged",
            Self::SameAsEn => "Same as EN",
            Self::QaIssues => "QA Issues",
        }
    }

    fn matches(self, row: &TranslationRow) -> bool {
        match self {
            Self::All => true,
            Self::AiDraft => row.status == ReviewStatus::AiDraft,
            Self::Unreviewed => row.status == ReviewStatus::Unreviewed,
            Self::Approved => row.status == ReviewStatus::Approved,
            Self::Flagged => row.status == ReviewStatus::Flagged,
            Self::SameAsEn => row.is_same_as_en(),
            Self::QaIssues => row.has_issue(),
        }
    }
}

struct TranslatorApp {
    store: TranslationStore,
    search: String,
    group_filter: String,
    filter_mode: FilterMode,
    filtered_indices: Vec<usize>,
    filter_dirty: bool,
    selected_row: usize,
    auto_sync: bool,
    dirty: bool,
    dirty_since: Option<Instant>,
    sync_status: String,
    sync_is_err: bool,
    show_glossary: bool,
}

impl TranslatorApp {
    fn new(cc: &eframe::CreationContext<'_>, lang_dir: PathBuf, locale: String) -> Self {
        configure_fonts(&cc.egui_ctx);
        apply_oled_style(&cc.egui_ctx);

        let store = TranslationStore::load(&lang_dir, &locale).unwrap_or_else(|e| {
            panic!(
                "Failed to load lang directory '{}': {e}",
                lang_dir.display()
            )
        });
        let initial_filter = if store.rows.iter().any(|r| r.status == ReviewStatus::AiDraft) {
            FilterMode::AiDraft
        } else {
            FilterMode::All
        };

        let mut app = Self {
            store,
            search: String::new(),
            group_filter: "All Groups".to_string(),
            filter_mode: initial_filter,
            filtered_indices: Vec::new(),
            filter_dirty: true,
            selected_row: 0,
            auto_sync: true,
            dirty: false,
            dirty_since: None,
            sync_status: "Synced".to_string(),
            sync_is_err: false,
            show_glossary: true,
        };
        app.rebuild_filter();
        if let Some(&first) = app.filtered_indices.first() {
            app.selected_row = first;
        }
        app
    }

    fn rebuild_filter(&mut self) {
        let q = self.search.trim().to_ascii_lowercase();
        let all_groups = self.group_filter == "All Groups";
        self.filtered_indices.clear();
        for (idx, row) in self.store.rows.iter().enumerate() {
            if !all_groups && row.group != self.group_filter {
                continue;
            }
            if !self.filter_mode.matches(row) {
                continue;
            }
            if !q.is_empty()
                && !row.key.to_ascii_lowercase().contains(&q)
                && !row.en.to_ascii_lowercase().contains(&q)
                && !row.vi.to_ascii_lowercase().contains(&q)
                && !row.note.to_ascii_lowercase().contains(&q)
            {
                continue;
            }
            self.filtered_indices.push(idx);
        }
        if !self.filtered_indices.is_empty() && !self.filtered_indices.contains(&self.selected_row)
        {
            self.selected_row = self.filtered_indices[0];
        }
        self.filter_dirty = false;
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.dirty_since = Some(Instant::now());
        self.sync_status = "Pending sync...".to_string();
        self.sync_is_err = false;
    }

    fn save_now(&mut self) {
        match self.store.save_all() {
            Ok(()) => {
                self.dirty = false;
                self.dirty_since = None;
                self.sync_status = "Synced live".to_string();
                self.sync_is_err = false;
            }
            Err(e) => {
                self.sync_status = format!("Save failed: {e}");
                self.sync_is_err = true;
            }
        }
    }

    fn step_selection(&mut self, delta: isize) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let pos = self
            .filtered_indices
            .iter()
            .position(|&i| i == self.selected_row)
            .unwrap_or(0) as isize;
        let max_pos = self.filtered_indices.len().saturating_sub(1) as isize;
        let next = (pos + delta).clamp(0, max_pos) as usize;
        self.selected_row = self.filtered_indices[next];
    }

    fn approve_and_next(&mut self) {
        if let Some(row) = self.store.rows.get_mut(self.selected_row) {
            row.status = ReviewStatus::Approved;
            row.refresh_qa();
        }
        self.mark_dirty();
        let current = self.selected_row;
        self.rebuild_filter();
        if let Some(&next) = self
            .filtered_indices
            .iter()
            .find(|&&i| i > current)
            .or_else(|| self.filtered_indices.first())
        {
            self.selected_row = next;
        }
    }

    fn launch_preview(&mut self) {
        let exe_name = if cfg!(windows) {
            "mcw-desktop.exe"
        } else {
            "mcw-desktop"
        };
        let mut candidates = Vec::new();
        if let Ok(cur) = std::env::current_exe() {
            if let Some(dir) = cur.parent() {
                candidates.push(dir.join(exe_name));
            }
        }
        if let Some(root) = self.store.lang_dir.parent() {
            candidates.push(root.join("target").join("debug").join(exe_name));
            candidates.push(root.join("target").join("release").join(exe_name));
        }

        let Some(desktop_bin) = candidates.into_iter().find(|p| p.is_file()) else {
            self.sync_status =
                "mcw-desktop binary not found. Run cargo build -p mcw-desktop.".to_string();
            self.sync_is_err = true;
            return;
        };

        let mut cmd = Command::new(&desktop_bin);
        cmd.arg("--lang-dir")
            .arg(&self.store.lang_dir)
            .arg("--locale")
            .arg(&self.store.locale);
        if let Some(root) = self.store.lang_dir.parent() {
            cmd.current_dir(root);
        }
        match cmd.spawn() {
            Ok(_) => {
                self.sync_status = "Launched MCW preview".to_string();
                self.sync_is_err = false;
            }
            Err(e) => {
                self.sync_status = format!("Preview launch error: {e}");
                self.sync_is_err = true;
            }
        }
    }
}

impl eframe::App for TranslatorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Keyboard shortcuts: Ctrl+S save, Ctrl+Enter approve & next, Alt+Up/Down step rows
        let (ctrl_s, ctrl_enter, alt_up, alt_down) = ctx.input(|i| {
            (
                i.modifiers.ctrl && i.key_pressed(egui::Key::S),
                i.modifiers.ctrl && i.key_pressed(egui::Key::Enter),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowUp),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowDown),
            )
        });
        if ctrl_s {
            self.save_now();
        }
        if ctrl_enter {
            self.approve_and_next();
        }
        if alt_up {
            self.step_selection(-1);
        }
        if alt_down {
            self.step_selection(1);
        }

        // Debounced live auto-sync (250ms) so mcw-desktop picks up edits smoothly
        if self.auto_sync && self.dirty {
            if let Some(since) = self.dirty_since {
                let wait = Duration::from_millis(250);
                if since.elapsed() >= wait {
                    self.save_now();
                } else {
                    ctx.request_repaint_after(wait - since.elapsed());
                }
            }
        }

        if self.filter_dirty {
            self.rebuild_filter();
        }

        let stats = self.store.stats();

        egui::TopBottomPanel::top("translator_header")
            .frame(
                Frame::new()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("MCW Localization Studio")
                            .strong()
                            .size(16.0)
                            .color(TEXT),
                    );
                    badge(ui, "en-US -> vi-VN", INFO);
                    let status_col = if self.sync_is_err {
                        DANGER
                    } else if self.dirty {
                        WARN
                    } else {
                        ACCENT
                    };
                    badge(ui, &self.sync_status, status_col);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let preview_btn = Button::new(
                            RichText::new("Launch MCW Preview")
                                .color(ACCENT_TEXT)
                                .strong(),
                        )
                        .fill(ACCENT)
                        .corner_radius(CornerRadius::same(6));
                        if ui.add(preview_btn).clicked() {
                            self.launch_preview();
                        }
                        if ui.button("Save Now (Ctrl+S)").clicked() {
                            self.save_now();
                        }
                        ui.checkbox(&mut self.auto_sync, "Auto-Sync Live");
                    });
                });

                ui.add_space(6.0);
                let frac = if stats.total == 0 {
                    0.0
                } else {
                    stats.approved as f32 / stats.total as f32
                };
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .desired_width(180.0)
                            .fill(ACCENT)
                            .text(format!(
                                "Reviewed {}/{} ({:.0}%)",
                                stats.approved,
                                stats.total,
                                frac * 100.0
                            )),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Translated: {}  |  AI Draft: {}  |  Flagged: {}  |  QA Errors: {}  |  Warnings: {}",
                            stats.translated,
                            stats.ai_draft,
                            stats.flagged,
                            stats.qa_errors,
                            stats.qa_warnings
                        ))
                        .size(11.5)
                        .color(TEXT_MUTED),
                    );
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let search_resp = ui.add(
                        TextEdit::singleline(&mut self.search)
                            .hint_text("Search key, English, Vietnamese, or note...")
                            .desired_width(270.0),
                    );
                    if search_resp.changed() {
                        self.filter_dirty = true;
                    }
                    egui::ComboBox::from_id_salt("translator_group_filter")
                        .selected_text(&self.group_filter)
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_value(
                                    &mut self.group_filter,
                                    "All Groups".to_string(),
                                    "All Groups",
                                )
                                .changed()
                            {
                                self.filter_dirty = true;
                            }
                            for g in &self.store.groups {
                                if ui
                                    .selectable_value(&mut self.group_filter, g.clone(), g)
                                    .changed()
                                {
                                    self.filter_dirty = true;
                                }
                            }
                        });

                    for mode in FilterMode::ALL {
                        let active = self.filter_mode == mode;
                        let count = match mode {
                            FilterMode::All => stats.total,
                            FilterMode::AiDraft => stats.ai_draft,
                            FilterMode::Unreviewed => stats.unreviewed,
                            FilterMode::Approved => stats.approved,
                            FilterMode::Flagged => stats.flagged,
                            FilterMode::SameAsEn => stats.same_as_en,
                            FilterMode::QaIssues => stats.qa_errors + stats.qa_warnings,
                        };
                        let label = format!("{} ({count})", mode.label());
                        let btn = Button::new(
                            RichText::new(label)
                                .size(11.5)
                                .color(if active { ACCENT_TEXT } else { TEXT }),
                        )
                        .fill(if active { ACCENT } else { MUTED })
                        .corner_radius(CornerRadius::same(6));
                        if ui.add(btn).clicked() {
                            self.filter_mode = mode;
                            self.filter_dirty = true;
                        }
                    }
                });
            });

        egui::SidePanel::left("translator_key_list")
            .default_width(430.0)
            .min_width(300.0)
            .max_width(680.0)
            .resizable(true)
            .frame(
                Frame::new()
                    .fill(BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::same(8)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} matching key(s)  (Alt+Up / Alt+Down)",
                        self.filtered_indices.len()
                    ))
                    .size(11.0)
                    .color(TEXT_MUTED),
                );
                ui.add_space(4.0);
                let row_height = 46.0;
                let total_rows = self.filtered_indices.len();
                ScrollArea::vertical()
                    .id_salt("translator_rows_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, row_height, total_rows, |ui, range| {
                        for pos in range {
                            let idx = self.filtered_indices[pos];
                            let row = &self.store.rows[idx];
                            let selected = idx == self.selected_row;
                            let dot_color = status_color(row.status, row.has_error());
                            let preview = truncate_line(&row.vi, 58);

                            let fill = if selected { MUTED } else { CARD };
                            let stroke = if selected {
                                Stroke::new(1.5_f32, ACCENT)
                            } else {
                                Stroke::new(1.0_f32, Color32::from_rgb(0x2A, 0x33, 0x48))
                            };
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), row_height - 4.0),
                                egui::Sense::click(),
                            );
                            if resp.clicked() {
                                self.selected_row = idx;
                            }
                            let painter = ui.painter();
                            painter.rect(
                                rect,
                                CornerRadius::same(6),
                                fill,
                                stroke,
                                egui::StrokeKind::Inside,
                            );
                            painter.circle_filled(
                                egui::pos2(rect.left() + 12.0, rect.center().y),
                                4.0,
                                dot_color,
                            );
                            painter.text(
                                egui::pos2(rect.left() + 24.0, rect.top() + 12.0),
                                egui::Align2::LEFT_CENTER,
                                truncate_line(&row.key, 52),
                                egui::FontId::monospace(11.5),
                                if selected { ACCENT } else { TEXT },
                            );
                            painter.text(
                                egui::pos2(rect.left() + 24.0, rect.top() + 29.0),
                                egui::Align2::LEFT_CENTER,
                                preview,
                                egui::FontId::proportional(11.5),
                                TEXT_MUTED,
                            );
                            ui.add_space(4.0);
                        }
                    });
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| {
                if self.store.rows.is_empty() || self.filtered_indices.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(40.0);
                        ui.label(
                            RichText::new("No keys match the current filter.")
                                .size(15.0)
                                .color(TEXT_MUTED),
                        );
                    });
                    return;
                }

                let mut edited = false;
                let mut do_approve_next = false;
                let mut do_flag = false;
                let mut do_reset = false;
                let mut copy_key: Option<String> = None;

                ScrollArea::vertical()
                    .id_salt("translator_detail_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let row = &mut self.store.rows[self.selected_row];
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&row.key)
                                    .monospace()
                                    .strong()
                                    .size(14.0)
                                    .color(INFO),
                            );
                            if ui.small_button("Copy Key").clicked() {
                                copy_key = Some(row.key.clone());
                            }
                            badge(ui, row.status.label(), status_color(row.status, row.has_error()));
                        });
                        ui.add_space(8.0);

                        ui.horizontal_wrapped(|ui| {
                            let approve_btn = Button::new(
                                RichText::new("Approve & Next (Ctrl+Enter)")
                                    .color(ACCENT_TEXT)
                                    .strong(),
                            )
                            .fill(ACCENT)
                            .corner_radius(CornerRadius::same(6));
                            if ui.add(approve_btn).clicked() {
                                do_approve_next = true;
                            }
                            if ui
                                .add(
                                    Button::new(RichText::new("Flag for Review").color(WARN))
                                        .fill(MUTED)
                                        .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                do_flag = true;
                            }
                            if ui.button("Revert Edit").clicked() {
                                do_reset = true;
                            }
                        });
                        ui.add_space(12.0);

                        // English reference card
                        Frame::new()
                            .fill(CARD)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("English Source (en-US)")
                                            .strong()
                                            .size(12.0)
                                            .color(TEXT_MUTED),
                                    );
                                    ui.label(
                                        RichText::new(format!("{} chars", row.en.chars().count()))
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                });
                                ui.add_space(4.0);
                                let mut en_ro = row.en.as_str();
                                ui.add(
                                    TextEdit::multiline(&mut en_ro)
                                        .desired_rows(3)
                                        .desired_width(f32::INFINITY)
                                        .font(egui::TextStyle::Body),
                                );
                                let placeholders = extract_placeholders(&row.en);
                                if !placeholders.is_empty() {
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new("Keep placeholders exact:")
                                                .size(11.0)
                                                .color(TEXT_MUTED),
                                        );
                                        for ph in placeholders {
                                            badge(ui, &ph, WARN);
                                        }
                                    });
                                }
                            });

                        ui.add_space(10.0);

                        // Vietnamese editor card
                        Frame::new()
                            .fill(CARD)
                            .stroke(Stroke::new(1.5_f32, ACCENT))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Vietnamese Translation (vi-VN)")
                                            .strong()
                                            .size(12.0)
                                            .color(ACCENT),
                                    );
                                    ui.label(
                                        RichText::new(format!("{} chars", row.vi.chars().count()))
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                });
                                ui.add_space(4.0);
                                let resp = ui.add(
                                    TextEdit::multiline(&mut row.vi)
                                        .desired_rows(4)
                                        .desired_width(f32::INFINITY)
                                        .font(egui::TextStyle::Body),
                                );
                                if resp.changed() {
                                    row.refresh_qa();
                                    edited = true;
                                }
                            });

                        ui.add_space(10.0);

                        // Live QA checks
                        Frame::new()
                            .fill(CARD)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if row.issues.is_empty() {
                                    ui.label(
                                        RichText::new("QA Checks: All passed.")
                                            .size(12.0)
                                            .color(ACCENT),
                                    );
                                } else {
                                    for issue in &row.issues {
                                        let col = match issue.severity {
                                            QaSeverity::Error => DANGER,
                                            QaSeverity::Warning => WARN,
                                            QaSeverity::Info => INFO,
                                        };
                                        let tag = match issue.severity {
                                            QaSeverity::Error => "ERROR",
                                            QaSeverity::Warning => "WARN",
                                            QaSeverity::Info => "INFO",
                                        };
                                        ui.horizontal_wrapped(|ui| {
                                            badge(ui, tag, col);
                                            ui.label(
                                                RichText::new(&issue.message)
                                                    .size(12.0)
                                                    .color(TEXT),
                                            );
                                        });
                                    }
                                }
                            });

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Reviewer Note (local sidecar only, never written to vi-VN.json):")
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                        if ui
                            .add(
                                TextEdit::singleline(&mut row.note)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Optional note about tone or context..."),
                            )
                            .changed()
                        {
                            edited = true;
                        }

                        ui.add_space(14.0);
                        egui::CollapsingHeader::new(
                            RichText::new("Vietnamese Style & Glossary Reference")
                                .strong()
                                .color(TEXT),
                        )
                        .default_open(self.show_glossary)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(
                                    "Tone: concise, neutral, natural Vietnamese; avoid unnecessary 'bạn'; use hyphen (-) instead of en/em dash; keep placeholders exact.",
                                )
                                .size(11.5)
                                .color(TEXT_MUTED),
                            );
                            ui.add_space(4.0);
                            egui::Grid::new("glossary_grid")
                                .num_columns(2)
                                .spacing([18.0, 3.0])
                                .show(ui, |ui| {
                                    for (en, vi) in [
                                        ("Launcher", "Trình khởi chạy"),
                                        ("Launch", "Khởi chạy"),
                                        ("Runtime", "Môi trường chạy"),
                                        ("Resource pack", "Gói tài nguyên"),
                                        ("World / Save", "Thế giới / Dữ liệu lưu"),
                                        ("Mod / Modpack / Shader", "Giữ nguyên"),
                                        ("Cache", "Bộ nhớ đệm"),
                                        ("Log", "Nhật ký"),
                                        ("Dependency", "Thư viện phụ thuộc"),
                                        ("Restore defaults", "Khôi phục mặc định"),
                                    ] {
                                        ui.label(RichText::new(en).monospace().size(11.5).color(INFO));
                                        ui.label(RichText::new(vi).size(11.5).color(TEXT));
                                        ui.end_row();
                                    }
                                });
                        });
                    });

                if let Some(k) = copy_key {
                    ctx.copy_text(k);
                }
                if do_reset {
                    let row = &mut self.store.rows[self.selected_row];
                    row.vi = row.original_vi.clone();
                    row.refresh_qa();
                    edited = true;
                }
                if do_flag {
                    if let Some(row) = self.store.rows.get_mut(self.selected_row) {
                        row.status = ReviewStatus::Flagged;
                    }
                    edited = true;
                    self.filter_dirty = true;
                }
                if edited {
                    self.mark_dirty();
                }
                if do_approve_next {
                    self.approve_and_next();
                }
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty {
            let _ = self.store.save_all();
        }
    }
}

fn status_color(status: ReviewStatus, has_error: bool) -> Color32 {
    if has_error {
        return DANGER;
    }
    match status {
        ReviewStatus::Approved => ACCENT,
        ReviewStatus::AiDraft => INFO,
        ReviewStatus::Flagged => WARN,
        ReviewStatus::Unreviewed => TEXT_MUTED,
    }
}

fn badge(ui: &mut egui::Ui, label: &str, color: Color32) {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            36,
        ))
        .stroke(Stroke::new(1.0_f32, color))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(label).monospace().size(11.0).color(color));
        });
}

fn truncate_line(text: &str, max_chars: usize) -> String {
    let single = text.replace(['\n', '\r'], " ");
    let mut out = String::new();
    for (i, ch) in single.chars().enumerate() {
        if i >= max_chars {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "mcw_jetbrains_mono".to_owned(),
        Arc::new(FontData::from_static(JETBRAINS_MONO_TTF)),
    );
    #[cfg(windows)]
    let ui_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];
    #[cfg(target_os = "macos")]
    let ui_candidates = [
        "/System/Library/Fonts/SFNS.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
    ];
    #[cfg(all(unix, not(target_os = "macos")))]
    let ui_candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for path in ui_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("ui_font".to_owned(), Arc::new(FontData::from_owned(bytes)));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "ui_font".to_owned());
            break;
        }
    }
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "mcw_jetbrains_mono".to_owned());
    ctx.set_fonts(fonts);
}

fn apply_oled_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG;
    visuals.panel_fill = BG;
    visuals.extreme_bg_color = Color32::from_rgb(0x09, 0x0E, 0x1A);
    visuals.widgets.inactive.bg_fill = MUTED;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x33, 0x41, 0x55);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x22, 0xC5, 0x5E, 90);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    ctx.set_visuals(visuals);
}

fn parse_cli() -> (PathBuf, String) {
    let mut args = std::env::args().skip(1);
    let mut lang_dir = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("lang");
    let mut locale = "vi-VN".to_string();

    while let Some(arg) = args.next() {
        if let Some(v) = arg.strip_prefix("--lang-dir=") {
            lang_dir = PathBuf::from(v);
        } else if arg == "--lang-dir" {
            if let Some(v) = args.next() {
                lang_dir = PathBuf::from(v);
            }
        } else if let Some(v) = arg.strip_prefix("--locale=") {
            locale = v.to_string();
        } else if arg == "--locale" {
            if let Some(v) = args.next() {
                locale = v;
            }
        }
    }

    if !Path::new(&lang_dir).join("en-US.json").is_file() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(root) = exe.ancestors().nth(3) {
                let candidate = root.join("lang");
                if candidate.join("en-US.json").is_file() {
                    lang_dir = candidate;
                }
            }
        }
    }

    (lang_dir, locale)
}

fn main() -> eframe::Result {
    let (lang_dir, locale) = parse_cli();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MCW Localization Studio (Live Sync)")
            .with_inner_size([1240.0, 760.0])
            .with_min_inner_size([920.0, 560.0]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "MCW Localization Studio",
        options,
        Box::new(move |cc| Ok(Box::new(TranslatorApp::new(cc, lang_dir, locale)))),
    )
}
