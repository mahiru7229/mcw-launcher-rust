use crate::app::platform::*;
use crate::app::*;
use eframe::egui::Margin;

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn render_pill(ui: &mut egui::Ui, label: &str, fill: Color32, fg: Color32, border: Color32) {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.0).strong().color(fg));
        });
}

impl McwApp {
    pub(crate) fn render_tournament_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.palette;

        let mut do_refresh = false;
        let mut do_open_source = false;
        let mut do_sync_play = false;
        let mut do_sync_only = false;
        let mut do_stop_inst: Option<String> = None;
        let mut do_play_vanilla = false;
        let mut do_open_instance: Option<String> = None;
        let mut do_open_folder: Option<String> = None;
        let mut do_view_logs: Option<String> = None;
        let mut do_open_accounts = false;
        let mut toggle_opt_mod: Option<(String, bool)> = None;
        let mut toggle_opt_pack: Option<(String, bool)> = None;
        let mut hud_changed = false;
        let mut hud_reset = false;
        let mut new_ram_mb: Option<u32> = None;

        let loaded_opt = self.tournament_manifest.clone();
        let local_status = self.tournament_local_status.clone();
        let is_loading = self.tournament_manifest_loading;
        let is_syncing = self.tournament_syncing;
        let manifest_err = self.tournament_manifest_error.clone();
        let active_acc = self.active_account().cloned();

        ScrollArea::vertical()
            .id_salt("tournament_page_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Retired tournament instance 3-day countdown warning banners
                let retired_list = self.tournament_retired_pending.clone();
                let keep_lbl = self.t("tournament.retired.keep").to_string();
                let del_lbl = self.t("tournament.retired.delete_now").to_string();
                let mut retired_keep_id: Option<String> = None;
                let mut retired_delete: Option<(String, String)> = None;
                for item in &retired_list {
                    let busy = self.is_instance_busy(&item.instance_id);
                    if let Some(keep) = render_retired_tournament_warning_card(
                        ui, p, item, busy, &keep_lbl, &del_lbl,
                    ) {
                        if keep {
                            retired_keep_id = Some(item.instance_id.clone());
                        } else {
                            retired_delete =
                                Some((item.instance_id.clone(), item.instance_name.clone()));
                        }
                    }
                    ui.add_space(8.0);
                }
                if let Some(id) = retired_keep_id {
                    self.keep_retired_tournament_instance(&id);
                } else if let Some(pair) = retired_delete {
                    self.tournament_retired_delete_confirm = Some(pair);
                }

                // Header / Hero Card
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        if let Some(ref loaded) = loaded_opt {
                            let m = &loaded.manifest;
                            let inst_id = m.effective_instance_id();
                            let is_running = matches!(
                                self.launch_states.get(&inst_id),
                                Some(LaunchState::Running { .. })
                            );
                            let is_busy = is_syncing || self.is_instance_busy(&inst_id);
                            let inst_exists = local_status
                                .as_ref()
                                .is_some_and(|s| s.instance_exists && s.instance_id == inst_id);
                            let up_to_date = local_status
                                .as_ref()
                                .is_some_and(|s| s.instance_id == inst_id && s.is_up_to_date(m));

                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(&m.event_name)
                                        .size(21.0)
                                        .strong()
                                        .color(p.text),
                                );
                                render_pill(
                                    ui,
                                    &format!("v{}", m.pack_version),
                                    with_alpha(p.accent, 45),
                                    p.accent,
                                    p.accent,
                                );
                                let (status_lbl, status_col) = if is_running {
                                    ("RUNNING", p.accent)
                                } else if is_syncing {
                                    ("SYNCING", p.warning)
                                } else if !inst_exists {
                                    ("NOT INSTALLED", p.warning)
                                } else if up_to_date {
                                    ("READY", p.accent)
                                } else {
                                    ("UPDATE AVAILABLE", p.warning)
                                };
                                render_pill(
                                    ui,
                                    status_lbl,
                                    with_alpha(status_col, 32),
                                    status_col,
                                    status_col,
                                );
                                let src_col = if loaded.from_offline_cache {
                                    p.warning
                                } else {
                                    p.text_muted
                                };
                                render_pill(
                                    ui,
                                    &loaded.source_label,
                                    p.elevated,
                                    src_col,
                                    p.border,
                                );
                            });

                            if !m.subtitle.trim().is_empty() {
                                ui.add_space(4.0);
                                ui.label(RichText::new(&m.subtitle).color(p.text_muted).size(13.0));
                            }
                            ui.add_space(8.0);

                            ui.horizontal_wrapped(|ui| {
                                render_pill(
                                    ui,
                                    &format!("MC {}", m.minecraft),
                                    p.elevated,
                                    p.text,
                                    p.border,
                                );
                                render_pill(
                                    ui,
                                    &format!("Fabric {}", m.fabric_loader),
                                    p.elevated,
                                    p.text,
                                    p.border,
                                );
                                render_pill(
                                    ui,
                                    &format!("Java {}", m.java_major),
                                    p.elevated,
                                    p.text,
                                    p.border,
                                );
                                if let Some(ref st) = local_status {
                                    if st.instance_exists
                                        && (st.missing_count > 0
                                            || st.outdated_count > 0
                                            || st.prune_count > 0)
                                    {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} missing · {} outdated · {} to clean",
                                                st.missing_count, st.outdated_count, st.prune_count
                                            ))
                                            .size(11.5)
                                            .color(p.warning),
                                        );
                                    }
                                }
                            });

                            if loaded.from_offline_cache {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(
                                        "Using cached manifest because remote CDN/GitHub sources could not be reached.",
                                    )
                                    .size(12.0)
                                    .color(p.warning),
                                );
                            }

                            ui.add_space(14.0);
                            ui.horizontal_wrapped(|ui| {
                                if is_running {
                                    let stop_btn = Button::new(
                                        RichText::new("Stop Game").color(Color32::WHITE).strong(),
                                    )
                                    .fill(p.danger)
                                    .min_size(Vec2::new(132.0, 36.0))
                                    .corner_radius(CornerRadius::same(10));
                                    if ui.add(stop_btn).clicked() {
                                        do_stop_inst = Some(inst_id.clone());
                                    }
                                } else {
                                    let primary_lbl = if is_syncing {
                                        "Syncing..."
                                    } else if !inst_exists {
                                        "Install & Play"
                                    } else if !up_to_date {
                                        "Sync & Play"
                                    } else {
                                        "Play"
                                    };
                                    let play_btn = Button::new(
                                        RichText::new(primary_lbl)
                                            .color(p.accent_text)
                                            .strong()
                                            .size(13.5),
                                    )
                                    .fill(p.accent)
                                    .min_size(Vec2::new(146.0, 36.0))
                                    .corner_radius(CornerRadius::same(10));
                                    if ui.add_enabled(!is_busy, play_btn).clicked() {
                                        do_sync_play = true;
                                    }
                                }

                                let sync_btn = Button::new("Sync Only")
                                    .min_size(Vec2::new(98.0, 36.0))
                                    .corner_radius(CornerRadius::same(10));
                                if ui.add_enabled(!is_busy, sync_btn).clicked() {
                                    do_sync_only = true;
                                }

                                if m.client_only_hints.vanilla_compatible || manifest_err.is_some()
                                {
                                    let van_btn = Button::new(format!("Play Vanilla {}", m.minecraft))
                                        .min_size(Vec2::new(0.0, 36.0))
                                        .corner_radius(CornerRadius::same(10));
                                    if ui.add_enabled(!is_syncing, van_btn).clicked() {
                                        do_play_vanilla = true;
                                    }
                                }

                                if inst_exists {
                                    let open_btn = Button::new("Open Instance")
                                        .min_size(Vec2::new(0.0, 36.0))
                                        .corner_radius(CornerRadius::same(10));
                                    if ui.add(open_btn).clicked() {
                                        do_open_instance = Some(inst_id.clone());
                                    }
                                }

                                let ref_btn = Button::new("Refresh Manifest")
                                    .min_size(Vec2::new(0.0, 36.0))
                                    .corner_radius(CornerRadius::same(10));
                                if ui.add_enabled(!is_loading && !is_syncing, ref_btn).clicked() {
                                    do_refresh = true;
                                }

                                let src_btn = Button::new("Configure Source...")
                                    .min_size(Vec2::new(0.0, 36.0))
                                    .corner_radius(CornerRadius::same(10));
                                if ui.add(src_btn).clicked() {
                                    do_open_source = true;
                                }
                            });
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new("Tournament")
                                        .size(21.0)
                                        .strong()
                                        .color(p.text),
                                );
                                render_pill(
                                    ui,
                                    "Cloudflare + GitHub",
                                    p.elevated,
                                    p.text_muted,
                                    p.border,
                                );
                            });
                            ui.add_space(6.0);
                            if is_loading {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new("Loading tournament manifest...")
                                            .color(p.text_muted),
                                    );
                                });
                            } else if let Some(ref err) = manifest_err {
                                ui.label(
                                    RichText::new(format!(
                                        "Could not load tournament manifest: {err}"
                                    ))
                                    .color(p.warning),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(
                                        "Make sure the /tournament/manifest.json channel is published on Cloudflare Pages / GitHub, or switch to Local File mode to test locally.",
                                    )
                                    .size(12.0)
                                    .color(p.text_muted),
                                );
                            } else {
                                ui.label(
                                    RichText::new(
                                        "Fetch the official tournament manifest to install and synchronize the isolated client.",
                                    )
                                    .color(p.text_muted),
                                );
                            }
                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                let retry = Button::new(
                                    RichText::new("Retry / Refresh")
                                        .color(p.accent_text)
                                        .strong(),
                                )
                                .fill(p.accent)
                                .min_size(Vec2::new(130.0, 34.0))
                                .corner_radius(CornerRadius::same(10));
                                if ui.add_enabled(!is_loading, retry).clicked() {
                                    do_refresh = true;
                                }
                                let src_btn = Button::new("Configure Source...")
                                    .min_size(Vec2::new(0.0, 34.0))
                                    .corner_radius(CornerRadius::same(10));
                                if ui.add(src_btn).clicked() {
                                    do_open_source = true;
                                }
                            });
                        }
                    });

                if let Some(ref loaded) = loaded_opt {
                    let m = &loaded.manifest;
                    let inst_id = m.effective_instance_id();
                    let installed_mods = local_status
                        .as_ref()
                        .map(|s| &s.installed_mod_files);
                    let installed_packs = local_status
                        .as_ref()
                        .map(|s| &s.installed_pack_files);

                    ui.add_space(12.0);
                    let avail_w = ui.available_width();
                    let two_col = avail_w >= 820.0;

                    let render_left = |ui: &mut egui::Ui,
                                       app: &mut McwApp,
                                       toggle_mod: &mut Option<(String, bool)>,
                                       toggle_pack: &mut Option<(String, bool)>,
                                       ram_out: &mut Option<u32>,
                                       open_acc: &mut bool| {
                        // Mods & Resource Packs Card
                        Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(format!("Mods ({})", m.mods.len()))
                                        .strong()
                                        .size(15.0)
                                        .color(p.text),
                                );
                                ui.add_space(6.0);
                                for entry in &m.mods {
                                    let enabled = entry.required
                                        || app
                                            .prefs
                                            .tournament_enabled_optional_mods
                                            .iter()
                                            .any(|id| id == &entry.id);
                                    let installed = is_entry_installed(entry, installed_mods);
                                    Frame::new()
                                        .fill(p.elevated)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal_wrapped(|ui| {
                                                if entry.required {
                                                    ui.label(
                                                        RichText::new("●")
                                                            .color(if installed {
                                                                p.accent
                                                            } else {
                                                                p.warning
                                                            })
                                                            .size(13.0),
                                                    );
                                                } else {
                                                    let mut checked = enabled;
                                                    if ui.checkbox(&mut checked, "").changed() {
                                                        *toggle_mod =
                                                            Some((entry.id.clone(), checked));
                                                    }
                                                }
                                                ui.label(
                                                    RichText::new(&entry.name)
                                                        .strong()
                                                        .color(p.text),
                                                );
                                                if !entry.version.is_empty() {
                                                    ui.label(
                                                        RichText::new(&entry.version)
                                                            .monospace()
                                                            .size(11.0)
                                                            .color(p.text_muted),
                                                    );
                                                }
                                                if entry.is_mcc_hud_mod() {
                                                    render_pill(
                                                        ui,
                                                        "HUD MOD",
                                                        with_alpha(p.accent, 38),
                                                        p.accent,
                                                        p.accent,
                                                    );
                                                }
                                                if entry.required {
                                                    render_pill(
                                                        ui,
                                                        "Required",
                                                        p.surface,
                                                        p.text_muted,
                                                        p.border,
                                                    );
                                                } else {
                                                    render_pill(
                                                        ui,
                                                        "Optional",
                                                        p.surface,
                                                        p.text_muted,
                                                        p.border,
                                                    );
                                                }
                                                let st_lbl = if installed {
                                                    ("Installed", p.accent)
                                                } else if enabled {
                                                    ("Pending Sync", p.warning)
                                                } else {
                                                    ("Disabled", p.text_muted)
                                                };
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(st_lbl.0)
                                                                .size(11.0)
                                                                .color(st_lbl.1),
                                                        );
                                                    },
                                                );
                                            });
                                            if !entry.description.trim().is_empty() {
                                                ui.label(
                                                    RichText::new(&entry.description)
                                                        .size(11.5)
                                                        .color(p.text_muted),
                                                );
                                            }
                                        });
                                    ui.add_space(4.0);
                                }

                                if !m.resource_packs.is_empty() {
                                    ui.add_space(10.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "Resource Packs ({})",
                                            m.resource_packs.len()
                                        ))
                                        .strong()
                                        .size(15.0)
                                        .color(p.text),
                                    );
                                    ui.add_space(6.0);
                                    for entry in &m.resource_packs {
                                        let enabled = entry.required
                                            || app
                                                .prefs
                                                .tournament_enabled_optional_packs
                                                .iter()
                                                .any(|id| id == &entry.id);
                                        let installed =
                                            is_entry_installed(entry, installed_packs);
                                        Frame::new()
                                            .fill(p.elevated)
                                            .stroke(Stroke::new(1.0_f32, p.border))
                                            .corner_radius(CornerRadius::same(10))
                                            .inner_margin(Margin::symmetric(10, 8))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal_wrapped(|ui| {
                                                    if entry.required {
                                                        ui.label(
                                                            RichText::new("●")
                                                                .color(if installed {
                                                                    p.accent
                                                                } else {
                                                                    p.warning
                                                                })
                                                                .size(13.0),
                                                        );
                                                    } else {
                                                        let mut checked = enabled;
                                                        if ui.checkbox(&mut checked, "").changed() {
                                                            *toggle_pack =
                                                                Some((entry.id.clone(), checked));
                                                        }
                                                    }
                                                    ui.label(
                                                        RichText::new(&entry.name)
                                                            .strong()
                                                            .color(p.text),
                                                    );
                                                    if !entry.version.is_empty() {
                                                        ui.label(
                                                            RichText::new(&entry.version)
                                                                .monospace()
                                                                .size(11.0)
                                                                .color(p.text_muted),
                                                        );
                                                    }
                                                    let st_lbl = if installed {
                                                        ("Installed", p.accent)
                                                    } else if enabled {
                                                        ("Pending Sync", p.warning)
                                                    } else {
                                                        ("Disabled", p.text_muted)
                                                    };
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new(st_lbl.0)
                                                                    .size(11.0)
                                                                    .color(st_lbl.1),
                                                            );
                                                        },
                                                    );
                                                });
                                                if !entry.description.trim().is_empty() {
                                                    ui.label(
                                                        RichText::new(&entry.description)
                                                            .size(11.5)
                                                            .color(p.text_muted),
                                                    );
                                                }
                                            });
                                        ui.add_space(4.0);
                                    }
                                }
                            });

                        ui.add_space(12.0);

                        // Memory & Account Card
                        Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Memory & Account")
                                        .strong()
                                        .size(15.0)
                                        .color(p.text),
                                );
                                ui.add_space(8.0);
                                let preset_label = match app.tournament_ram_mb {
                                    2048 => "2 GB",
                                    4096 => "4 GB (Recommended)",
                                    6144 => "6 GB",
                                    8192 => "8 GB",
                                    _ => "Custom",
                                };
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("RAM Preset:");
                                    egui::ComboBox::from_id_salt("tournament_ram_preset")
                                        .selected_text(preset_label)
                                        .width(180.0)
                                        .show_ui(ui, |ui| {
                                            for (mb, lbl) in [
                                                (2048u32, "2 GB"),
                                                (4096, "4 GB (Recommended)"),
                                                (6144, "6 GB"),
                                                (8192, "8 GB"),
                                            ] {
                                                if ui
                                                    .selectable_label(
                                                        app.tournament_ram_mb == mb,
                                                        lbl,
                                                    )
                                                    .clicked()
                                                {
                                                    *ram_out = Some(mb);
                                                }
                                            }
                                        });
                                });
                                let mut slider_val = app.tournament_ram_mb.clamp(2048, 16384);
                                let slider_resp = ui.add(
                                    egui::Slider::new(&mut slider_val, 2048..=16384)
                                        .step_by(256.0)
                                        .suffix(" MB"),
                                );
                                if slider_resp.changed() {
                                    app.tournament_ram_mb = slider_val;
                                }
                                if slider_resp.drag_stopped()
                                    || (slider_resp.lost_focus()
                                        && app.tournament_ram_mb == slider_val)
                                {
                                    *ram_out = Some(slider_val);
                                }
                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    if let Some(ref acc) = active_acc {
                                        let kind = match acc.account_type {
                                            AccountSource::Microsoft => "Microsoft",
                                            AccountSource::Offline => "Offline",
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "Account: {} ({kind})",
                                                acc.username
                                            ))
                                            .color(p.text),
                                        );
                                    } else {
                                        ui.label(
                                            RichText::new("No account selected").color(p.warning),
                                        );
                                    }
                                    if ui.button("Switch Account...").clicked() {
                                        *open_acc = true;
                                    }
                                });
                            });
                    };

                    let render_right = |ui: &mut egui::Ui,
                                        app: &mut McwApp,
                                        hud_mod: &mut bool,
                                        hud_rst: &mut bool,
                                        open_src: &mut bool,
                                        open_dir: &mut Option<String>,
                                        open_logs: &mut Option<String>| {
                        if m.has_mcc_hud_mod() {
                            Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::same(16))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new("MCC HUD Mod Config")
                                                .strong()
                                                .size(15.0)
                                                .color(p.text),
                                        );
                                        ui.label(
                                            RichText::new("config/mcc_hud.json")
                                                .monospace()
                                                .size(11.0)
                                                .color(p.text_muted),
                                        );
                                    });
                                    ui.add_space(6.0);
                                    let cfg = &mut app.tournament_hud_config;
                                    if ui
                                        .checkbox(&mut cfg.enabled, "Master HUD Enabled")
                                        .changed()
                                    {
                                        *hud_mod = true;
                                    }
                                    ui.separator();
                                    let inner_enabled = cfg.enabled;
                                    ui.add_enabled_ui(inner_enabled, |ui| {
                                        if ui
                                            .checkbox(
                                                &mut cfg.custom_bars_enabled,
                                                "Custom Health / Armor / Food Bars",
                                            )
                                            .changed()
                                        {
                                            *hud_mod = true;
                                        }
                                        if ui
                                            .checkbox(&mut cfg.kill_feed_enabled, "Kill Feed")
                                            .changed()
                                        {
                                            *hud_mod = true;
                                        }
                                        if ui
                                            .checkbox(&mut cfg.kill_banner_enabled, "Kill Banner")
                                            .changed()
                                        {
                                            *hud_mod = true;
                                        }
                                        if ui
                                            .checkbox(
                                                &mut cfg.game_badge_enabled,
                                                "Game & Team Pill",
                                            )
                                            .changed()
                                        {
                                            *hud_mod = true;
                                        }
                                        if ui
                                            .checkbox(
                                                &mut cfg.top_banner_enabled,
                                                "Top Banner (Countdown / Dodgebolt / Ace Race)",
                                            )
                                            .changed()
                                        {
                                            *hud_mod = true;
                                        }
                                        if ui
                                            .checkbox(&mut cfg.sidebar_enabled, "Sidebar")
                                            .changed()
                                        {
                                            *hud_mod = true;
                                        }
                                    });
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.button("Reset Defaults").clicked() {
                                            *hud_rst = true;
                                        }
                                        ui.label(
                                            RichText::new(format!(
                                                "In-game toggle: {} · /mcchud test",
                                                m.client_only_hints.key_toggle_hud
                                            ))
                                            .size(11.5)
                                            .color(p.text_muted),
                                        );
                                    });
                                });
                            ui.add_space(12.0);
                        }

                        // Manifest Source & Utilities Card
                        Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Manifest Source & Tools")
                                        .strong()
                                        .size(15.0)
                                        .color(p.text),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(format!("Active Source: {}", loaded.source_label))
                                        .size(12.5)
                                        .color(p.text),
                                );
                                if let Some(ref u) = loaded.resolved_url {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(u)
                                                .monospace()
                                                .size(11.0)
                                                .color(p.text_muted),
                                        )
                                        .wrap(),
                                    );
                                }
                                if let Some(ref st) = local_status {
                                    if let Some(ref ver) = st.installed_pack_version {
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(format!("Installed Pack: v{ver}"))
                                                .size(12.0)
                                                .color(p.text_muted),
                                        );
                                    }
                                }
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(
                                        "Server address is not hardcoded — enter the host IP provided for each match inside Minecraft Multiplayer.",
                                    )
                                    .size(11.5)
                                    .color(p.text_muted),
                                );
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Configure Source...").clicked() {
                                        *open_src = true;
                                    }
                                    if ui.button("Open Instance Folder").clicked() {
                                        *open_dir = Some(inst_id.clone());
                                    }
                                    if ui.button("View Logs").clicked() {
                                        *open_logs = Some(inst_id.clone());
                                    }
                                });
                            });
                    };

                    if two_col {
                        ui.columns(2, |cols| {
                            render_left(
                                &mut cols[0],
                                self,
                                &mut toggle_opt_mod,
                                &mut toggle_opt_pack,
                                &mut new_ram_mb,
                                &mut do_open_accounts,
                            );
                            render_right(
                                &mut cols[1],
                                self,
                                &mut hud_changed,
                                &mut hud_reset,
                                &mut do_open_source,
                                &mut do_open_folder,
                                &mut do_view_logs,
                            );
                        });
                    } else {
                        render_left(
                            ui,
                            self,
                            &mut toggle_opt_mod,
                            &mut toggle_opt_pack,
                            &mut new_ram_mb,
                            &mut do_open_accounts,
                        );
                        ui.add_space(12.0);
                        render_right(
                            ui,
                            self,
                            &mut hud_changed,
                            &mut hud_reset,
                            &mut do_open_source,
                            &mut do_open_folder,
                            &mut do_view_logs,
                        );
                    }
                }
            });

        if do_refresh {
            self.start_tournament_manifest_refresh(ctx, true);
        }
        if do_open_source {
            self.open_tournament_source_modal();
        }
        if do_sync_play {
            self.start_tournament_sync(true, ctx);
        }
        if do_sync_only {
            self.start_tournament_sync(false, ctx);
        }
        if let Some(inst_id) = do_stop_inst {
            if let Some(LaunchState::Running { control, .. }) = self.launch_states.get(&inst_id) {
                control.request_stop();
            }
        }
        if do_play_vanilla {
            self.start_tournament_vanilla_launch(ctx);
        }
        if let Some(inst_id) = do_open_instance {
            if self.instances.iter().any(|i| i.instance_id == inst_id) {
                self.selected_instance_id = Some(inst_id);
                self.sync_selected_from_cache();
                self.navigate_to_page(AppPage::Home, ctx);
            }
        }
        if let Some(inst_id) = do_open_folder {
            let dir = self.paths.minecraft_dir(&inst_id);
            let _ = std::fs::create_dir_all(&dir);
            open_external(&dir.display().to_string());
        }
        if let Some(inst_id) = do_view_logs {
            if self.instances.iter().any(|i| i.instance_id == inst_id) {
                self.selected_instance_id = Some(inst_id);
                self.sync_selected_from_cache();
            }
            self.navigate_to_page(AppPage::Logs, ctx);
        }
        if do_open_accounts {
            self.open_accounts_window(ctx);
        }
        if let Some((id, enabled)) = toggle_opt_mod {
            if enabled {
                if !self.prefs.tournament_enabled_optional_mods.contains(&id) {
                    self.prefs.tournament_enabled_optional_mods.push(id);
                }
            } else {
                self.prefs
                    .tournament_enabled_optional_mods
                    .retain(|x| x != &id);
            }
            self.save_prefs();
            self.refresh_tournament_local_status_async(ctx);
        }
        if let Some((id, enabled)) = toggle_opt_pack {
            if enabled {
                if !self.prefs.tournament_enabled_optional_packs.contains(&id) {
                    self.prefs.tournament_enabled_optional_packs.push(id);
                }
            } else {
                self.prefs
                    .tournament_enabled_optional_packs
                    .retain(|x| x != &id);
            }
            self.save_prefs();
            self.refresh_tournament_local_status_async(ctx);
        }
        if hud_reset {
            self.tournament_hud_config = MccHudConfig::default();
            self.save_tournament_hud_config();
        } else if hud_changed {
            self.save_tournament_hud_config();
        }
        if let Some(mb) = new_ram_mb {
            self.save_tournament_ram_mb(mb);
        }
    }

    pub(crate) fn render_tournament_source_modal(&mut self, ctx: &egui::Context) {
        if !self.show_tournament_source_modal {
            return;
        }
        let p = self.palette;
        let notice = self.modal_notice_for("mcw_modal_tournament_source");
        let mut close = false;
        let mut save_and_reload = false;
        let mut browse_local = false;

        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_tournament_source",
            "Configure Tournament Manifest Source",
            [560.0, 380.0],
            [400.0, 280.0],
            p,
            notice.as_ref(),
            |ui| {
                let mode_label = match self.tournament_mode_draft.as_str() {
                    "custom_url" => "Custom HTTPS URL",
                    "local_file" => "Local Manifest File (Testing)",
                    _ => "Official CDN (Cloudflare + GitHub Fallback)",
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label("Source Mode:");
                    egui::ComboBox::from_id_salt("tournament_source_mode_combo")
                        .selected_text(mode_label)
                        .width(310.0)
                        .show_ui(ui, |ui| {
                            for (key, lbl) in [
                                ("official", "Official CDN (Cloudflare + GitHub Fallback)"),
                                ("custom_url", "Custom HTTPS URL"),
                                ("local_file", "Local Manifest File (Testing)"),
                            ] {
                                if ui
                                    .selectable_label(self.tournament_mode_draft == key, lbl)
                                    .clicked()
                                {
                                    self.tournament_mode_draft = key.to_string();
                                    self.tournament_source_error = None;
                                }
                            }
                        });
                });

                ui.add_space(10.0);
                match self.tournament_mode_draft.as_str() {
                    "custom_url" => {
                        ui.label("Primary URL (HTTPS):");
                        if submitted_on_enter(
                            &ui.add(
                                TextEdit::singleline(&mut self.tournament_url_draft)
                                    .hint_text("https://cdn.example.com/tournament/manifest.json")
                                    .desired_width(f32::INFINITY),
                            ),
                        ) {
                            save_and_reload = true;
                        }
                        ui.add_space(8.0);
                        ui.label("Fallback URL (Optional HTTPS):");
                        if submitted_on_enter(
                            &ui.add(
                                TextEdit::singleline(&mut self.tournament_fallback_url_draft)
                                    .hint_text(
                                        "https://raw.githubusercontent.com/.../manifest.json",
                                    )
                                    .desired_width(f32::INFINITY),
                            ),
                        ) {
                            save_and_reload = true;
                        }
                    }
                    "local_file" => {
                        ui.label("Local Manifest Path (.json):");
                        ui.horizontal(|ui| {
                            if submitted_on_enter(
                                &ui.add(
                                    TextEdit::singleline(&mut self.tournament_local_path_draft)
                                        .hint_text("D:\\WORKBASE\\mcw-download\\public\\tournament\\manifest.json")
                                        .desired_width((ui.available_width() - 96.0).max(160.0)),
                                ),
                            ) {
                                save_and_reload = true;
                            }
                            if ui.button("Browse...").clicked() {
                                browse_local = true;
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Relative file paths inside local manifests resolve relative to the manifest's folder.",
                            )
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    }
                    _ => {
                        ui.label(RichText::new("Tier 1 — Cloudflare Pages (Primary):").strong());
                        ui.label(
                            RichText::new(DEFAULT_TOURNAMENT_MANIFEST_URL)
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("Tier 2 — GitHub Raw (Fallback):").strong());
                        ui.label(
                            RichText::new(DEFAULT_TOURNAMENT_FALLBACK_URL)
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Tier 3 automatically falls back to the cached manifest when offline.",
                            )
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    }
                }

                if let Some(ref err) = self.tournament_source_error {
                    ui.add_space(8.0);
                    ui.label(RichText::new(err).color(p.danger).size(12.0));
                }

                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    let save_btn =
                        Button::new(RichText::new("Save & Reload").color(p.accent_text).strong())
                            .fill(p.accent)
                            .min_size(Vec2::new(124.0, 32.0));
                    if ui.add(save_btn).clicked() {
                        save_and_reload = true;
                    }
                    if ui
                        .add(Button::new("Cancel").min_size(Vec2::new(82.0, 32.0)))
                        .clicked()
                    {
                        close = true;
                    }
                });
            },
        );

        if dismiss_notice {
            self.notice_banner = None;
        }
        if browse_local {
            if let Some(path) =
                pick_file_dialog("Select Tournament Manifest", "JSON Files (*.json)|*.json")
            {
                self.tournament_local_path_draft = path.display().to_string();
                self.tournament_source_error = None;
            }
        }
        if save_and_reload {
            match self.tournament_mode_draft.as_str() {
                "custom_url" => {
                    let u = self.tournament_url_draft.trim();
                    let fb = self.tournament_fallback_url_draft.trim();
                    if !u.to_ascii_lowercase().starts_with("https://") {
                        self.tournament_source_error =
                            Some("Primary URL must start with https://".to_string());
                    } else if !fb.is_empty() && !fb.to_ascii_lowercase().starts_with("https://") {
                        self.tournament_source_error =
                            Some("Fallback URL must start with https://".to_string());
                    } else {
                        self.prefs.tournament_manifest_mode = "custom_url".to_string();
                        self.prefs.tournament_manifest_url = u.to_string();
                        self.prefs.tournament_manifest_fallback_url = fb.to_string();
                        self.save_prefs();
                        self.show_tournament_source_modal = false;
                        self.start_tournament_manifest_refresh(ctx, true);
                    }
                }
                "local_file" => {
                    let p_str = self.tournament_local_path_draft.trim();
                    if p_str.is_empty() || !std::path::Path::new(p_str).is_file() {
                        self.tournament_source_error =
                            Some("Please select an existing manifest .json file.".to_string());
                    } else {
                        self.prefs.tournament_manifest_mode = "local_file".to_string();
                        self.prefs.tournament_manifest_local_path = p_str.to_string();
                        self.save_prefs();
                        self.show_tournament_source_modal = false;
                        self.start_tournament_manifest_refresh(ctx, true);
                    }
                }
                _ => {
                    self.prefs.tournament_manifest_mode = "official".to_string();
                    self.save_prefs();
                    self.show_tournament_source_modal = false;
                    self.start_tournament_manifest_refresh(ctx, true);
                }
            }
        } else if !keep_open || close {
            self.show_tournament_source_modal = false;
        }
    }

    pub(crate) fn render_tournament_retirement_modals(&mut self, ctx: &egui::Context) {
        let p = self.palette;

        // 1. Delete-now confirmation modal
        if let Some((inst_id, inst_name)) = self.tournament_retired_delete_confirm.clone() {
            let notice = self.modal_notice_for("mcw_modal_tournament_retired_confirm");
            let mut confirm_del = false;
            let mut cancel = false;
            let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
                ctx,
                "mcw_modal_tournament_retired_confirm",
                "Delete Retired Tournament Instance",
                [460.0, 215.0],
                [360.0, 190.0],
                p,
                notice.as_ref(),
                |ui| {
                    ui.label(
                        RichText::new(format!("Permanently delete '{inst_name}'?"))
                            .strong()
                            .color(p.danger),
                    );
                    ui.add(
                        egui::Label::new(
                            "This instance is no longer listed in the active tournament manifest. Deleting removes its folder, saves, mods, and configs.",
                        )
                        .wrap(),
                    );
                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        let del_btn = Button::new(
                            RichText::new("Delete Permanently")
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(p.danger);
                        if ui.add(del_btn).clicked() {
                            confirm_del = true;
                        }
                        if ui.button(self.t("common.cancel")).clicked() {
                            cancel = true;
                        }
                    });
                },
            );
            if dismiss_notice {
                self.notice_banner = None;
            }
            if confirm_del {
                self.tournament_retired_delete_confirm = None;
                self.delete_retired_tournament_instance_now(&inst_id);
            } else if !keep_open || cancel {
                self.tournament_retired_delete_confirm = None;
            }
            return;
        }

        // 2. First-detection 3-day grace period modal (only after splash finishes)
        if !self.startup_splash_done {
            return;
        }
        let Some(item) = self
            .tournament_retired_pending
            .iter()
            .find(|r| !self.tournament_retired_modal_seen.contains(&r.instance_id))
            .cloned()
        else {
            return;
        };
        let busy = self.is_instance_busy(&item.instance_id);
        let notice = self.modal_notice_for("mcw_modal_tournament_retired");
        let remaining = format_retirement_remaining(item.remaining_secs);
        let mut keep_clicked = false;
        let mut delete_clicked = false;
        let mut later_clicked = false;

        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_tournament_retired",
            "Tournament Instance Retired",
            [500.0, 240.0],
            [380.0, 200.0],
            p,
            notice.as_ref(),
            |ui| {
                ui.label(
                    RichText::new(format!(
                        "'{}' is no longer in the tournament manifest",
                        item.instance_name
                    ))
                    .strong()
                    .color(p.warning),
                );
                ui.add_space(4.0);
                let msg = if item.remaining_secs == 0 {
                    "The 3-day grace period has ended. It will be auto-deleted once closed unless you keep it.".to_string()
                } else {
                    format!(
                        "It will be automatically deleted in {remaining} unless you keep it as a normal instance."
                    )
                };
                ui.add(egui::Label::new(msg).wrap());
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    let keep_btn = Button::new(
                        RichText::new(self.t("tournament.retired.keep"))
                            .color(p.accent_text)
                            .strong(),
                    )
                    .fill(p.accent);
                    if ui.add(keep_btn).clicked() {
                        keep_clicked = true;
                    }
                    let del_btn = Button::new(
                        RichText::new(self.t("tournament.retired.delete_now")).color(p.danger),
                    )
                    .stroke(Stroke::new(1.0_f32, p.danger));
                    if ui
                        .add_enabled(!busy, del_btn)
                        .on_disabled_hover_text("Stop the instance before deleting")
                        .clicked()
                    {
                        delete_clicked = true;
                    }
                    if ui.button("Remind Later").clicked() {
                        later_clicked = true;
                    }
                });
            },
        );
        if dismiss_notice {
            self.notice_banner = None;
        }
        if keep_clicked {
            self.tournament_retired_modal_seen
                .insert(item.instance_id.clone());
            self.keep_retired_tournament_instance(&item.instance_id);
        } else if delete_clicked {
            self.tournament_retired_modal_seen
                .insert(item.instance_id.clone());
            self.tournament_retired_delete_confirm = Some((item.instance_id, item.instance_name));
        } else if !keep_open || later_clicked {
            self.tournament_retired_modal_seen.insert(item.instance_id);
        }
    }
}

pub(crate) fn render_retired_tournament_warning_card(
    ui: &mut egui::Ui,
    p: ThemePalette,
    item: &RetiredTournamentInstance,
    busy: bool,
    keep_lbl: &str,
    delete_lbl: &str,
) -> Option<bool> {
    let mut action = None;
    let remaining = format_retirement_remaining(item.remaining_secs);
    let body = if item.remaining_secs == 0 {
        format!(
            "Tournament instance '{}' is no longer in the manifest. Auto-deletion is pending once closed.",
            item.instance_name
        )
    } else {
        format!(
            "Tournament instance '{}' is no longer in the manifest. Auto-deleting in {remaining}.",
            item.instance_name
        )
    };
    Frame::new()
        .fill(with_alpha(p.warning, 26))
        .stroke(Stroke::new(1.0_f32, p.warning))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("RETIRED TOURNAMENT")
                        .strong()
                        .monospace()
                        .size(11.0)
                        .color(p.warning),
                );
                ui.label(RichText::new(body).size(12.0).color(p.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let del_btn = Button::new(RichText::new(delete_lbl).color(p.danger))
                        .stroke(Stroke::new(1.0_f32, p.danger));
                    if ui
                        .add_enabled(!busy, del_btn)
                        .on_disabled_hover_text("Stop the instance before deleting")
                        .clicked()
                    {
                        action = Some(false);
                    }
                    let keep_btn =
                        Button::new(RichText::new(keep_lbl).color(p.accent_text).strong())
                            .fill(p.accent);
                    if ui.add(keep_btn).clicked() {
                        action = Some(true);
                    }
                });
            });
        });
    action
}

fn is_entry_installed(entry: &TournamentContentEntry, installed: Option<&HashSet<String>>) -> bool {
    let Some(files) = installed else {
        return false;
    };
    let fname = entry.file_name.trim();
    if !fname.is_empty() && files.contains(fname) {
        return true;
    }
    !entry.managed_prefix.is_empty() && files.iter().any(|f| f.starts_with(&entry.managed_prefix))
}
