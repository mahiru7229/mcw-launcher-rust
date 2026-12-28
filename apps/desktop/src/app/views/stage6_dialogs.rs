use crate::app::platform::*;
use crate::app::*;

enum PreflightChoice {
    Once,
    AlwaysAllow,
    Cancel,
}

enum UnsavedChoice {
    SaveAndContinue,
    DiscardAndContinue,
    Cancel,
}

enum SecurityRpChoice {
    TrustAndContinue,
    LaunchAfterCleanup,
    Cancel,
}

impl McwApp {
    pub(crate) fn render_stage6_modals(&mut self, ctx: &egui::Context) {
        self.render_content_library_window(ctx);
        self.render_modpack_update_window(ctx);
        self.render_preflight_confirm_window(ctx);
        self.render_security_rp_confirm_window(ctx);
        self.render_issue_report_window(ctx);
        self.render_theme_issues_window(ctx);
        self.render_unsaved_changes_window(ctx);
        self.render_python_import_window(ctx);
    }

    pub(crate) fn render_content_library_window(&mut self, ctx: &egui::Context) {
        if !self.show_content_library_window {
            return;
        }
        let p = self.palette;
        let mut open = self.show_content_library_window;
        let mut refresh_clicked = false;
        let mut toggle_pin: Option<(String, String, bool)> = None;
        let mut jump_instance_id: Option<String> = None;

        let cl_title = self.t("content_library.title").to_string();
        let cl_subtitle = self.t("content_library.subtitle").to_string();
        let cl_refresh = self.t("content_library.refresh").to_string();
        let cl_filter_hint = self.t("content_library.search_hint").to_string();
        let cl_pinned_only = self.t("content_library.pinned_only").to_string();
        let cl_scanning = self.t("content_library.scanning").to_string();
        let cl_empty = self.t("content_library.empty").to_string();
        let instances_snapshot = self.instances.clone();
        let items_snapshot = self.content_library_items.clone();
        let notice = self.modal_notice_for("mcw_modal_content_library");

        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_content_library",
            &cl_title,
            [860.0, 560.0],
            [620.0, 420.0],
            p,
            notice.as_ref(),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&cl_subtitle).size(11.5).color(p.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(!self.content_library_loading, Button::new(&cl_refresh))
                            .clicked()
                        {
                            refresh_clicked = true;
                        }
                    });
                });

                ui.add_space(8.0);
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut self.content_library_search)
                                    .hint_text(&cl_filter_hint)
                                    .desired_width(220.0),
                            );

                            let kind_disp = match self.content_library_kind_filter.as_str() {
                                "mod" => "Mods",
                                "resourcepack" => "Resource packs",
                                "shaderpack" => "Shader packs",
                                "modpack" => "Modpacks",
                                _ => "All Kinds",
                            };
                            egui::ComboBox::from_id_salt("cl_kind_filter_combo")
                                .selected_text(kind_disp)
                                .width(auto_combo_width(ui, kind_disp, 110.0, 165.0))
                                .show_ui(ui, |ui| {
                                    for (val, lbl) in [
                                        ("all", "All Kinds"),
                                        ("mod", "Mods"),
                                        ("resourcepack", "Resource packs"),
                                        ("shaderpack", "Shader packs"),
                                        ("modpack", "Modpacks"),
                                    ] {
                                        ui.selectable_value(
                                            &mut self.content_library_kind_filter,
                                            val.to_string(),
                                            lbl,
                                        );
                                    }
                                });

                            let inst_disp = if self.content_library_inst_filter == "all" {
                                "All Instances".to_string()
                            } else {
                                instances_snapshot
                                    .iter()
                                    .find(|i| i.instance_id == self.content_library_inst_filter)
                                    .map(|i| i.name.clone())
                                    .unwrap_or_else(|| self.content_library_inst_filter.clone())
                            };
                            egui::ComboBox::from_id_salt("cl_inst_filter_combo")
                                .selected_text(&inst_disp)
                                .width(auto_combo_width(ui, &inst_disp, 130.0, 210.0))
                                .truncate()
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.content_library_inst_filter,
                                        "all".to_string(),
                                        "All Instances",
                                    );
                                    for inst in &instances_snapshot {
                                        ui.selectable_value(
                                            &mut self.content_library_inst_filter,
                                            inst.instance_id.clone(),
                                            &inst.name,
                                        );
                                    }
                                });

                            ui.checkbox(&mut self.content_library_pinned_only, &cl_pinned_only);
                        });
                    });

                ui.add_space(8.0);

                if self.content_library_loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(&cl_scanning).color(p.accent));
                    });
                    return;
                }

                let q = self.content_library_search.trim().to_ascii_lowercase();
                let filtered: Vec<&(String, String, InstalledContentItem)> = items_snapshot
                    .iter()
                    .filter(|(inst_id, inst_name, item)| {
                        if self.content_library_pinned_only && !item.pinned {
                            return false;
                        }
                        if self.content_library_kind_filter != "all"
                            && item.kind.as_str() != self.content_library_kind_filter
                        {
                            return false;
                        }
                        if self.content_library_inst_filter != "all"
                            && inst_id != &self.content_library_inst_filter
                        {
                            return false;
                        }
                        if q.is_empty() {
                            return true;
                        }
                        let hay = format!(
                            "{} {} {} {} {}",
                            item.name, item.file_name, item.provider, inst_name, item.version
                        )
                        .to_ascii_lowercase();
                        hay.contains(&q)
                    })
                    .collect();

                ui.label(
                    RichText::new(format!("{} item(s)", filtered.len()))
                        .monospace()
                        .size(11.0)
                        .color(p.text_muted),
                );
                ui.add_space(4.0);

                ScrollArea::vertical()
                    .id_salt("mcw_content_library_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let row_w = (ui.available_width() - 12.0).max(240.0);
                        if filtered.is_empty() {
                            ui.add_space(20.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new(&cl_empty).color(p.text_muted));
                            });
                        } else {
                            for (inst_id, inst_name, item) in filtered {
                                Frame::new()
                                    .fill(p.surface)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(row_w);
                                        ui.horizontal(|ui| {
                                            let max_left = (row_w - 190.0).max(160.0);
                                            ui.vertical(|ui| {
                                                ui.set_max_width(max_left);
                                                ui.horizontal_wrapped(|ui| {
                                                    let kind_badge = match item.kind.as_str() {
                                                        "mod" => "Mod",
                                                        "resourcepack" => "Resource Pack",
                                                        "shaderpack" => "Shader Pack",
                                                        "modpack" => "Modpack",
                                                        other => other,
                                                    };
                                                    ui.label(
                                                        RichText::new(kind_badge)
                                                            .monospace()
                                                            .size(10.5)
                                                            .color(p.accent),
                                                    );
                                                    ui.label(RichText::new(&item.name).strong());
                                                    if !item.version.is_empty() {
                                                        ui.label(
                                                            RichText::new(&item.version)
                                                                .monospace()
                                                                .size(11.0)
                                                                .color(p.text_muted),
                                                        );
                                                    }
                                                    if item.pinned {
                                                        ui.label(
                                                            RichText::new("[Pinned]")
                                                                .monospace()
                                                                .size(10.5)
                                                                .color(p.warning),
                                                        );
                                                    }
                                                });
                                                let sub = format!(
                                                    "{inst_name} - {} - {} - {} - {}",
                                                    item.file_name,
                                                    item.provider,
                                                    item.status,
                                                    format_bytes(item.size_bytes)
                                                );
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(sub)
                                                            .size(11.0)
                                                            .color(p.text_muted),
                                                    )
                                                    .truncate(),
                                                );
                                            });
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if ui.button("Open Instance").clicked() {
                                                        jump_instance_id = Some(inst_id.clone());
                                                    }
                                                    if ui.button("Open Folder").clicked() {
                                                        let full = self
                                                            .paths
                                                            .minecraft_dir(inst_id)
                                                            .join(&item.target_path);
                                                        let folder = full
                                                            .parent()
                                                            .unwrap_or(&full)
                                                            .to_path_buf();
                                                        let _ = std::fs::create_dir_all(&folder);
                                                        open_external(
                                                            &folder.display().to_string(),
                                                        );
                                                    }
                                                    let pin_lbl =
                                                        if item.pinned { "Unpin" } else { "Pin" };
                                                    if ui.button(pin_lbl).clicked() {
                                                        toggle_pin = Some((
                                                            inst_id.clone(),
                                                            item.item_id.clone(),
                                                            !item.pinned,
                                                        ));
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    });
            },
        );
        if !keep_open {
            open = false;
        }
        if dismiss_notice {
            self.notice_banner = None;
        }

        self.show_content_library_window = open;
        if let Some((inst_id, item_id, new_pin)) = toggle_pin {
            let inst_dir = self.paths.instance_dir(&inst_id);
            let _ = InstalledContentLibrary::set_flags(&inst_dir, &item_id, Some(new_pin), None);
            for (row_inst, _, row_item) in &mut self.content_library_items {
                if row_inst == &inst_id && row_item.item_id == item_id {
                    row_item.pinned = new_pin;
                }
            }
        }
        if let Some(target_id) = jump_instance_id {
            self.show_content_library_window = false;
            self.prefs.home_view_mode = "workspace".to_string();
            self.save_prefs();
            self.active_page = AppPage::Home;
            self.request_instance_switch(target_id, ctx);
        }
        if refresh_clicked {
            self.start_content_library_scan(ctx);
        }
    }

    pub(crate) fn render_modpack_update_window(&mut self, ctx: &egui::Context) {
        if !self.show_modpack_update_window {
            return;
        }
        let p = self.palette;
        let inst_id = self.modpack_update_instance_id.clone();
        let mut open = self.show_modpack_update_window;
        let mut recheck = false;
        let mut apply_candidate: Option<mcw_providers::ModpackUpdateCandidate> = None;

        let mpu_title = self.t("modpack_update.title").to_string();
        let mpu_subtitle = self.t("modpack_update.subtitle").to_string();
        let mpu_checking = self.t("modpack_update.checking").to_string();
        let mpu_apply = self.t("modpack_update.apply_button").to_string();
        let cancel_lbl = self.t("common.cancel").to_string();
        let mut prompt_confirm: Option<mcw_providers::ModpackUpdateCandidate> = None;
        let mut cancel_confirm = false;
        let mut backup_and_update: Option<mcw_providers::ModpackUpdateCandidate> = None;
        let notice = self.modal_notice_for("mcw_modal_modpack_update");

        let inst_display_name = self
            .instances
            .iter()
            .find(|i| i.instance_id == inst_id)
            .map(|i| i.name.clone())
            .unwrap_or_else(|| inst_id.clone());
        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_modpack_update",
            &format!("{mpu_title} - {inst_display_name}"),
            [680.0, 500.0],
            [500.0, 360.0],
            p,
            notice.as_ref(),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("modpack_update_body_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                RichText::new(&mpu_subtitle).size(11.5).color(p.text_muted),
                            )
                            .wrap(),
                        );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .checkbox(&mut self.modpack_update_include_beta, "Include Beta")
                        .changed()
                    {
                        recheck = true;
                    }
                    if ui
                        .checkbox(&mut self.modpack_update_include_alpha, "Include Alpha")
                        .changed()
                    {
                        recheck = true;
                    }
                    if ui
                        .add_enabled(!self.modpack_update_loading, Button::new("Refresh"))
                        .clicked()
                    {
                        recheck = true;
                    }
                });
                ui.add_space(8.0);

                if self.modpack_update_loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(&mpu_checking).color(p.accent));
                    });
                } else if let Some(ref err) = self.modpack_update_error {
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.warning))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(err).color(p.warning));
                        });
                } else if let Some(ref confirm_cand) = self.modpack_update_confirm_candidate {
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.2_f32, p.warning))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!(
                                    "Confirm Modpack Update -> {}",
                                    confirm_cand.version_number
                                ))
                                .strong()
                                .size(15.0)
                                .color(p.warning),
                            );
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Updating replaces managed modpack files and config overrides while preserving your saves/, screenshots/, options.txt, and servers.dat. Would you like MCW Launcher to create a backup before updating?",
                                    )
                                    .size(12.0)
                                    .color(p.text),
                                )
                                .wrap(),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "Package: {} ({})",
                                    confirm_cand.file_name,
                                    format_bytes(confirm_cand.file_size)
                                ))
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                            );
                            ui.add_space(12.0);
                            ui.horizontal_wrapped(|ui| {
                                let backup_btn = Button::new(
                                    RichText::new("Yes (Launcher Backup)")
                                        .color(p.accent_text)
                                        .strong(),
                                )
                                .fill(p.accent);
                                if ui
                                    .add_enabled(!self.backup_busy, backup_btn)
                                    .clicked()
                                {
                                    backup_and_update = Some(confirm_cand.clone());
                                }
                                let yolo_btn = Button::new(
                                    RichText::new("Update Without Backup")
                                        .color(Color32::BLACK)
                                        .strong(),
                                )
                                .fill(p.warning);
                                if ui.add(yolo_btn).clicked() {
                                    apply_candidate = Some(confirm_cand.clone());
                                }
                                if ui.button(&cancel_lbl).clicked() {
                                    cancel_confirm = true;
                                }
                            });
                        });
                } else if let Some(ref check) = self.modpack_update_check {
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let cur_ver = if check.current_version_number.is_empty() {
                                "unknown".to_string()
                            } else {
                                check.current_version_number.clone()
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{} (Current version: {cur_ver})",
                                    check.pack_name
                                ))
                                .strong(),
                            );
                            ui.add_space(8.0);
                            if check.versions.is_empty() {
                                ui.label(
                                    RichText::new(
                                        "No matching versions found for current filters.",
                                    )
                                    .color(p.warning),
                                );
                            } else {
                                let sel_cand = check
                                    .versions
                                    .iter()
                                    .find(|v| v.version_id == self.modpack_update_selected_version)
                                    .or_else(|| check.versions.first());
                                let fmt_cand = |v: &mcw_providers::ModpackUpdateCandidate| {
                                    let gvs = v
                                        .game_versions
                                        .iter()
                                        .take(3)
                                        .cloned()
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    if v.loaders.is_empty() {
                                        format!(
                                            "[{}] {} - MC {}",
                                            v.version_type.to_uppercase(),
                                            v.version_number,
                                            gvs
                                        )
                                    } else {
                                        format!(
                                            "[{}] {} - MC {} ({})",
                                            v.version_type.to_uppercase(),
                                            v.version_number,
                                            gvs,
                                            v.loaders.join(", ")
                                        )
                                    }
                                };
                                let sel_lbl = sel_cand
                                    .map(fmt_cand)
                                    .unwrap_or_else(|| "Select version...".to_string());
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Target Version:");
                                    egui::ComboBox::from_id_salt("mpu_target_ver_combo")
                                        .selected_text(&sel_lbl)
                                        .width(auto_combo_width(
                                            ui,
                                            &sel_lbl,
                                            240.0,
                                            (ui.available_width() - 16.0).clamp(240.0, 440.0),
                                        ))
                                        .truncate()
                                        .show_ui(ui, |ui| {
                                            for v in &check.versions {
                                                let lbl = fmt_cand(v);
                                                ui.selectable_value(
                                                    &mut self.modpack_update_selected_version,
                                                    v.version_id.clone(),
                                                    lbl,
                                                );
                                            }
                                        });
                                });

                                if let Some(cand) = sel_cand {
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "File: {} ({})",
                                            cand.file_name,
                                            format_bytes(cand.file_size)
                                        ))
                                        .monospace()
                                        .size(11.0)
                                        .color(p.text_muted),
                                    );
                                    ui.add_space(10.0);
                                    let btn = Button::new(
                                        RichText::new(&mpu_apply).color(p.accent_text).strong(),
                                    )
                                    .fill(p.accent);
                                    if ui.add(btn).clicked() {
                                        prompt_confirm = Some(cand.clone());
                                    }
                                }
                            }
                        });
                }
                    });
            },
        );
        if !keep_open {
            open = false;
        }
        if dismiss_notice {
            self.notice_banner = None;
        }

        self.show_modpack_update_window = open;
        if cancel_confirm {
            self.modpack_update_confirm_candidate = None;
        } else if let Some(cand) = prompt_confirm {
            self.modpack_update_confirm_candidate = Some(cand);
        } else if let Some(cand) = backup_and_update {
            self.modpack_update_confirm_candidate = None;
            self.show_modpack_update_window = false;
            self.pending_backup_before_modpack_update = Some((inst_id.clone(), cand));
            self.start_backup_create_for(inst_id, ctx);
        } else if recheck {
            self.start_modpack_update_check(inst_id, ctx);
        } else if let Some(cand) = apply_candidate {
            self.modpack_update_confirm_candidate = None;
            self.show_modpack_update_window = false;
            self.start_modpack_update_apply(inst_id, cand, ctx);
        }
    }

    pub(crate) fn render_preflight_confirm_window(&mut self, ctx: &egui::Context) {
        let Some(inst_id) = self.preflight_confirm_instance_id.clone() else {
            return;
        };
        let p = self.palette;
        let mut choice: Option<PreflightChoice> = None;
        let title = format!("{} - {inst_id}", self.t("compatibility.confirmation.title"));

        let msg_head = self.lang.tr_fmt(
            "compatibility.confirmation.message",
            &[("count", &self.preflight_confirm_issues.len().to_string())],
        );
        let once_lbl = self.t("compatibility.confirmation.launch_once").to_string();
        let always_lbl = self
            .t("compatibility.confirmation.always_allow")
            .to_string();
        let hint_lbl = self
            .t("compatibility.confirmation.settings_hint")
            .to_string();
        let cancel_lbl = self.t("common.cancel").to_string();
        let mut open = true;
        let notice = self.modal_notice_for("mcw_modal_preflight_confirm");

        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_preflight_confirm",
            &title,
            [620.0, 440.0],
            [480.0, 320.0],
            p,
            notice.as_ref(),
            |ui| {
                ui.add(egui::Label::new(RichText::new(&msg_head).size(12.0).color(p.text)).wrap());
                ui.add_space(8.0);

                egui::TopBottomPanel::bottom("preflight_confirm_footer")
                    .frame(
                        Frame::new()
                            .fill(p.canvas)
                            .inner_margin(egui::Margin::symmetric(0, 6)),
                    )
                    .show_inside(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&hint_lbl).size(11.0).color(p.text_muted),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            let once_btn =
                                Button::new(RichText::new(&once_lbl).color(p.accent_text).strong())
                                    .fill(p.accent);
                            if ui.add(once_btn).clicked() {
                                choice = Some(PreflightChoice::Once);
                            }
                            if ui.button(&always_lbl).clicked() {
                                choice = Some(PreflightChoice::AlwaysAllow);
                            }
                            if ui.button(&cancel_lbl).clicked() {
                                choice = Some(PreflightChoice::Cancel);
                            }
                        });
                    });

                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("preflight_confirm_issues_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for line in &self.preflight_confirm_issues {
                                    let col = if line.starts_with("[ERROR]") {
                                        p.danger
                                    } else if line.starts_with("[WARNING]") {
                                        p.warning
                                    } else {
                                        p.text_muted
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(line).monospace().size(11.5).color(col),
                                        )
                                        .wrap(),
                                    );
                                    ui.add_space(4.0);
                                }
                            });
                    });
            },
        );
        if !keep_open {
            open = false;
        }
        if dismiss_notice {
            self.notice_banner = None;
        }
        if !open && choice.is_none() {
            choice = Some(PreflightChoice::Cancel);
        }

        if let Some(chosen) = choice {
            self.preflight_confirm_instance_id = None;
            let world = self.preflight_confirm_world.take();
            let server = self.preflight_confirm_server.take();
            self.preflight_confirm_issues.clear();
            match chosen {
                PreflightChoice::Once => {
                    self.launch_with_preflight_bypass(inst_id, world, server, ctx);
                }
                PreflightChoice::AlwaysAllow => {
                    let store = InstanceStore::new(&self.paths);
                    if let Ok(mut settings) = store.load_settings(&inst_id) {
                        settings.forge_preflight_always_allow = true;
                        let _ = store.save_settings(&inst_id, &settings);
                        self.settings_cache
                            .insert(inst_id.clone(), settings.clone());
                        if self.selected_instance_id.as_deref() == Some(inst_id.as_str()) {
                            self.selected_settings = Some(settings);
                        }
                    }
                    self.launch_with_preflight_bypass(inst_id, world, server, ctx);
                }
                PreflightChoice::Cancel => {
                    self.notice_banner = Some((
                        self.t("compatibility.confirmation.cancelled").to_string(),
                        false,
                    ));
                }
            }
        }
    }

    pub(crate) fn render_security_rp_confirm_window(&mut self, ctx: &egui::Context) {
        let Some(inst_id) = self.security_rp_confirm_instance_id.clone() else {
            return;
        };
        let p = self.palette;
        let title = format!("{} - {inst_id}", self.t("security.server_rp.modal_title"));
        let trust_lbl = self.t("security.server_rp.trust_continue").to_string();
        let cancel_lbl = self.t("security.server_rp.cancel_launch").to_string();
        let launch_now_lbl = self.t("security.server_rp.launch_now").to_string();
        let delete_srv_lbl = self.t("security.server_rp.delete_server").to_string();
        let mitigation_on = self.security_rp_confirm_mitigation_enabled;
        let mc_dir = self.paths.minecraft_dir(&inst_id);
        let notice = self.modal_notice_for("mcw_modal_security_rp_confirm");

        let mut choice: Option<SecurityRpChoice> = None;
        let mut delete_index: Option<usize> = None;
        let mut open = true;
        let servers_snapshot = self.security_rp_confirm_servers.clone();

        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_security_rp_confirm",
            &title,
            [680.0, 490.0],
            [500.0, 350.0],
            p,
            notice.as_ref(),
            |ui| {
                // Direct RCE vulnerability warning card
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(p.danger.r(), p.danger.g(), p.danger.b(), 26))
                    .stroke(Stroke::new(1.0_f32, p.danger))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Security Warning: Server Auto-Accept Resource Packs")
                                .strong()
                                .size(13.0)
                                .color(p.danger),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "The server(s) below automatically download resource packs when you join. On Minecraft 1.20.5–1.21.11, an untrusted server can abuse a FreeType font bug to run code on your PC.",
                                )
                                .size(11.5)
                                .color(p.text),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        egui::CollapsingHeader::new("Technical details (FreeType RCE)")
                            .id_salt("security_rp_tech_details")
                            .default_open(false)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "bikini/minecraft2shell: crafted .ttf fonts exploit FreeType Ins_SHZ hinting bytecode when acceptTextures=1 (Server Resource Packs: Enabled in servers.dat).",
                                        )
                                        .size(11.0)
                                        .color(p.text_muted),
                                    )
                                    .wrap(),
                                );
                                if !self.security_rp_confirm_headline.trim().is_empty() {
                                    ui.label(
                                        RichText::new(&self.security_rp_confirm_headline)
                                            .strong()
                                            .size(11.5)
                                            .color(if mitigation_on { p.warning } else { p.danger }),
                                    );
                                }
                                if !self.security_rp_confirm_description.trim().is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&self.security_rp_confirm_description)
                                                .size(11.0)
                                                .color(p.text_muted),
                                        )
                                        .wrap(),
                                    );
                                } else {
                                    let (status_txt, status_col) = if mitigation_on {
                                        (
                                            "PARTIALLY PROTECTED: MCW Security Agent is ACTIVE (FT_LOAD_NO_HINTING forced).",
                                            p.accent,
                                        )
                                    } else {
                                        (
                                            "UNPROTECTED: MCW Security Agent is DISABLED in Launcher Settings -> Security.",
                                            p.danger,
                                        )
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(status_txt)
                                                .size(11.0)
                                                .strong()
                                                .color(status_col),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                    });

                ui.add_space(8.0);

                egui::TopBottomPanel::bottom("security_rp_confirm_footer")
                    .frame(
                        Frame::new()
                            .fill(p.canvas)
                            .inner_margin(egui::Margin::symmetric(0, 6)),
                    )
                    .show_inside(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if servers_snapshot.is_empty() {
                                let launch_btn = Button::new(
                                    RichText::new(&launch_now_lbl).color(p.accent_text).strong(),
                                )
                                .fill(p.accent);
                                if ui.add(launch_btn).clicked() {
                                    choice = Some(SecurityRpChoice::LaunchAfterCleanup);
                                }
                            } else {
                                let trust_btn = Button::new(
                                    RichText::new(&trust_lbl).color(p.accent_text).strong(),
                                )
                                .fill(p.accent);
                                if ui.add(trust_btn).clicked() {
                                    choice = Some(SecurityRpChoice::TrustAndContinue);
                                }
                            }
                            if ui.button(&cancel_lbl).clicked() {
                                choice = Some(SecurityRpChoice::Cancel);
                            }
                        });
                    });

                if servers_snapshot.is_empty() {
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.accent))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(
                                    "All auto-accept resource pack servers have been removed from servers.dat. You can launch the instance safely now.",
                                )
                                .color(p.text),
                            );
                        });
                } else {
                    ui.label(
                        RichText::new(format!(
                            "Servers in servers.dat with Auto-Accept Resource Packs ({}):",
                            servers_snapshot.len()
                        ))
                        .strong()
                        .size(12.0)
                        .color(p.text),
                    );
                    ui.add_space(4.0);
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ScrollArea::vertical()
                                .id_salt("security_rp_servers_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (srv_idx, srv_name, srv_ip) in &servers_snapshot {
                                        Frame::new()
                                            .fill(p.elevated)
                                            .stroke(Stroke::new(1.0_f32, p.border))
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(egui::Margin::symmetric(10, 8))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    ui.vertical(|ui| {
                                                        let display_name = if srv_name.trim().is_empty() {
                                                            srv_ip.as_str()
                                                        } else {
                                                            srv_name.as_str()
                                                        };
                                                        ui.label(
                                                            RichText::new(display_name)
                                                                .strong()
                                                                .color(p.text),
                                                        );
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "{srv_ip}  •  acceptTextures=1 (Auto-Accept)"
                                                            ))
                                                            .monospace()
                                                            .size(11.0)
                                                            .color(p.warning),
                                                        );
                                                    });
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            let del_btn = Button::new(
                                                                RichText::new(&delete_srv_lbl)
                                                                    .color(Color32::WHITE)
                                                                    .strong(),
                                                            )
                                                            .fill(p.danger);
                                                            if ui.add(del_btn).clicked() {
                                                                delete_index = Some(*srv_idx);
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                        ui.add_space(6.0);
                                    }
                                });
                        });
                }
            },
        );

        if !keep_open {
            open = false;
        }
        if dismiss_notice {
            self.notice_banner = None;
        }
        if !open && choice.is_none() {
            choice = Some(SecurityRpChoice::Cancel);
        }

        if let Some(idx) = delete_index {
            match ServerManager::remove_server(&mc_dir, idx) {
                Ok(updated) => {
                    self.servers_cache.insert(inst_id.clone(), updated.clone());
                    if self.selected_instance_id.as_deref() == Some(inst_id.as_str()) {
                        self.selected_servers = updated.clone();
                    }
                    let store = InstanceStore::new(&self.paths);
                    let trusted: HashSet<String> = store
                        .load_settings(&inst_id)
                        .map(|s| {
                            s.trusted_resource_pack_servers
                                .into_iter()
                                .map(|ip| ip.trim().to_ascii_lowercase())
                                .filter(|ip| !ip.is_empty())
                                .collect()
                        })
                        .unwrap_or_default();
                    self.security_rp_confirm_servers = updated
                        .into_iter()
                        .enumerate()
                        .filter_map(|(i, s)| {
                            if s.accept_textures == Some(1)
                                && !trusted.contains(&s.ip.trim().to_ascii_lowercase())
                            {
                                Some((i, s.name, s.ip))
                            } else {
                                None
                            }
                        })
                        .collect();
                    self.push_global_log(format!(
                        "[SECURITY] Removed auto-accept resource pack server entry #{idx} from '{inst_id}'."
                    ));
                }
                Err(e) => {
                    self.notice_banner = Some((
                        format!("Failed to delete server from servers.dat: {e}"),
                        true,
                    ));
                }
            }
        }

        if let Some(chosen) = choice {
            let flagged_ips: Vec<String> = self
                .security_rp_confirm_servers
                .iter()
                .map(|(_, _, ip)| ip.trim().to_ascii_lowercase())
                .filter(|ip| !ip.is_empty())
                .collect();
            self.security_rp_confirm_instance_id = None;
            let world = self.security_rp_confirm_world.take();
            let server = self.security_rp_confirm_server.take();
            self.security_rp_confirm_servers.clear();

            match chosen {
                SecurityRpChoice::TrustAndContinue => {
                    let store = InstanceStore::new(&self.paths);
                    if let Ok(mut settings) = store.load_settings(&inst_id) {
                        for ip in flagged_ips {
                            if !settings
                                .trusted_resource_pack_servers
                                .iter()
                                .any(|existing| existing.eq_ignore_ascii_case(&ip))
                            {
                                settings.trusted_resource_pack_servers.push(ip);
                            }
                        }
                        let _ = store.save_settings(&inst_id, &settings);
                        self.settings_cache
                            .insert(inst_id.clone(), settings.clone());
                        if self.selected_instance_id.as_deref() == Some(inst_id.as_str()) {
                            self.selected_settings = Some(settings);
                        }
                    }
                    self.push_global_log(format!(
                        "[SECURITY] User explicitly trusted auto-accept resource pack server(s) for '{inst_id}'; continuing launch."
                    ));
                    self.launch_with_security_rp_bypass(inst_id, world, server, ctx);
                }
                SecurityRpChoice::LaunchAfterCleanup => {
                    self.launch_with_security_rp_bypass(inst_id, world, server, ctx);
                }
                SecurityRpChoice::Cancel => {
                    self.push_global_log(format!(
                        "[SECURITY] Launch cancelled by user for '{inst_id}' due to server resource pack security warning."
                    ));
                    self.notice_banner = Some((
                        "Launch cancelled due to Server Resource Pack security warning."
                            .to_string(),
                        false,
                    ));
                }
            }
        }
    }

    pub(crate) fn render_issue_report_window(&mut self, ctx: &egui::Context) {
        if !self.show_issue_report_window {
            return;
        }
        let p = self.palette;
        let mut open = self.show_issue_report_window;
        let mut copy_md = false;
        let mut export_diag = false;
        let mut open_github = false;

        let ir_title = self.t("issue_report.title").to_string();
        let ir_subtitle = self.t("issue_report.subtitle").to_string();
        let ir_summary_lbl = self.t("issue_report.summary_label").to_string();
        let ir_summary_hint = self.t("issue_report.summary_hint").to_string();
        let ir_preview_lbl = self.t("issue_report.preview_label").to_string();
        let ir_github_btn = self.t("issue_report.open_github").to_string();
        let ir_copy_btn = self.t("issue_report.copy_markdown").to_string();
        let ir_export_btn = self.t("issue_report.export_zip").to_string();
        let notice = self.modal_notice_for("mcw_modal_issue_report");

        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_issue_report",
            &ir_title,
            [740.0, 560.0],
            [520.0, 400.0],
            p,
            notice.as_ref(),
            |ui| {
                let has_selected_inst = self.selected_instance().is_some();
                egui::TopBottomPanel::bottom("issue_report_footer")
                    .frame(
                        Frame::new()
                            .fill(p.canvas)
                            .inner_margin(egui::Margin::symmetric(0, 6)),
                    )
                    .show_inside(ui, |ui| {
                        ui.separator();
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            let gh_btn = Button::new(
                                RichText::new(&ir_github_btn).color(p.accent_text).strong(),
                            )
                            .fill(p.accent);
                            if ui.add(gh_btn).clicked() {
                                open_github = true;
                            }
                            if ui.button(&ir_copy_btn).clicked() {
                                copy_md = true;
                            }
                            let exp_resp =
                                ui.add_enabled(has_selected_inst, Button::new(&ir_export_btn));
                            if !has_selected_inst {
                                exp_resp.on_disabled_hover_text(
                                    "Select an instance first to export diagnostics .zip",
                                );
                            } else if exp_resp.clicked() {
                                export_diag = true;
                            }
                        });
                    });

                ui.add(
                    egui::Label::new(RichText::new(&ir_subtitle).size(11.5).color(p.text_muted))
                        .wrap(),
                );
                ui.add_space(8.0);
                ui.label(RichText::new(&ir_summary_lbl).strong());
                let resp = ui.add(
                    TextEdit::multiline(&mut self.issue_report_summary)
                        .desired_rows(3)
                        .desired_width(ui.available_width())
                        .hint_text(&ir_summary_hint),
                );
                if resp.changed() {
                    self.rebuild_issue_report_markdown();
                }

                ui.add_space(8.0);
                ui.label(RichText::new(&ir_preview_lbl).strong());
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_height(ui.available_height().max(120.0));
                        ScrollArea::vertical()
                            .id_salt("issue_report_preview_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.add(
                                    TextEdit::multiline(&mut self.issue_report_markdown.as_str())
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(ui.available_width()),
                                );
                            });
                    });
            },
        );
        if !keep_open {
            open = false;
        }
        if dismiss_notice {
            self.notice_banner = None;
        }

        self.show_issue_report_window = open;
        if copy_md {
            ctx.copy_text(self.issue_report_markdown.clone());
            self.notice_banner =
                Some(("Copied sanitized issue report Markdown.".to_string(), false));
        }
        if open_github {
            let input = self.current_issue_report_input();
            let url =
                IssueReportBuilder::build_github_issue_url(&input, "mahiru7229/mcw-launcher-rust");
            open_external(&url);
        }
        if export_diag {
            if let Some(inst) = self.selected_instance().cloned() {
                if let Some(dest) = save_file_dialog(
                    "Export Diagnostics Bundle",
                    "ZIP archive (*.zip)|*.zip|All Files (*.*)|*.*",
                    &format!("{}-diagnostics.zip", inst.instance_id),
                ) {
                    self.start_export_diagnostics_bundle(&inst, dest, ctx);
                }
            } else {
                self.notice_banner = Some((
                    "Select an instance first to export an instance diagnostics .zip.".to_string(),
                    true,
                ));
            }
        }
    }

    pub(crate) fn render_theme_issues_window(&mut self, ctx: &egui::Context) {
        if !self.show_theme_issues_window {
            return;
        }
        let p = self.palette;
        let mut open = self.show_theme_issues_window;
        let mut reload_clicked = false;
        let issues = self.theme_catalog.issues.clone();

        let ti_title = self.t("theme_issues.title").to_string();
        let ti_open_folder = self.t("theme_issues.open_folder").to_string();
        let ti_all_clean = self.t("theme_issues.all_clean").to_string();
        let notice = self.modal_notice_for("mcw_modal_theme_issues");

        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_theme_issues",
            &ti_title,
            [640.0, 440.0],
            [480.0, 320.0],
            p,
            notice.as_ref(),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(self.t("launcher_settings.theme.reload"))
                        .clicked()
                    {
                        reload_clicked = true;
                    }
                    if ui.button(&ti_open_folder).clicked() {
                        let _ = std::fs::create_dir_all(&self.paths.theme_root);
                        open_external(&self.paths.theme_root.display().to_string());
                    }
                });
                ui.add_space(8.0);
                ScrollArea::vertical()
                    .id_salt("theme_issues_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if issues.is_empty() {
                            ui.label(RichText::new(&ti_all_clean).color(p.accent));
                        } else {
                            for iss in &issues {
                                Frame::new()
                                    .fill(p.surface)
                                    .stroke(Stroke::new(1.0_f32, p.warning))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::same(10))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(&iss.file_name).strong().color(p.text),
                                        );
                                        ui.label(
                                            RichText::new(&iss.message).size(11.5).color(p.warning),
                                        );
                                        ui.label(
                                            RichText::new(iss.path.display().to_string())
                                                .monospace()
                                                .size(10.5)
                                                .color(p.text_muted),
                                        );
                                    });
                                ui.add_space(6.0);
                            }
                        }
                    });
            },
        );
        if !keep_open {
            open = false;
        }
        if dismiss_notice {
            self.notice_banner = None;
        }

        self.show_theme_issues_window = open;
        if reload_clicked {
            self.theme_catalog = ThemeCatalog::load(&self.paths.theme_root);
            self.apply_current_theme(ctx);
        }
    }

    pub(crate) fn render_unsaved_changes_window(&mut self, ctx: &egui::Context) {
        if !self.show_unsaved_changes_window {
            return;
        }
        let p = self.palette;
        let mut choice: Option<UnsavedChoice> = None;
        let uc_title = self.t("unsaved_changes.title").to_string();
        let uc_prompt = self.t("unsaved_changes.prompt").to_string();
        let uc_save = self.t("unsaved_changes.save_continue").to_string();
        let uc_discard = self.t("unsaved_changes.discard_continue").to_string();
        let mut open = true;
        let notice = self.modal_notice_for("mcw_modal_unsaved_changes");

        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_unsaved_changes",
            &uc_title,
            [480.0, 215.0],
            [380.0, 180.0],
            p,
            notice.as_ref(),
            |ui| {
                ui.add(
                    egui::Label::new(RichText::new(&uc_prompt).size(12.0).color(p.text_muted))
                        .wrap(),
                );
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    let save_btn =
                        Button::new(RichText::new(&uc_save).color(p.accent_text).strong())
                            .fill(p.accent);
                    if ui.add(save_btn).clicked() {
                        choice = Some(UnsavedChoice::SaveAndContinue);
                    }
                    if ui.button(&uc_discard).clicked() {
                        choice = Some(UnsavedChoice::DiscardAndContinue);
                    }
                    if ui.button(self.t("common.cancel")).clicked() {
                        choice = Some(UnsavedChoice::Cancel);
                    }
                });
            },
        );
        if !keep_open {
            open = false;
        }
        if dismiss_notice {
            self.notice_banner = None;
        }
        if !open && choice.is_none() {
            choice = Some(UnsavedChoice::Cancel);
        }

        if let Some(c) = choice {
            self.show_unsaved_changes_window = false;
            match c {
                UnsavedChoice::SaveAndContinue => {
                    if self.save_selected_instance_settings() {
                        self.apply_pending_unsaved_navigation(ctx);
                    }
                }
                UnsavedChoice::DiscardAndContinue => {
                    self.discard_selected_instance_settings();
                    self.apply_pending_unsaved_navigation(ctx);
                }
                UnsavedChoice::Cancel => {
                    self.pending_tab_switch = None;
                    self.pending_instance_switch = None;
                }
            }
        }
    }

    pub(crate) fn render_python_import_window(&mut self, ctx: &egui::Context) {
        if !self.show_python_import_window {
            return;
        }
        let p = self.palette;
        let mut open = self.show_python_import_window;
        let mut browse_clicked = false;
        let mut inspect_clicked = false;
        let mut import_clicked = false;

        let win_title = self.t("python_import.title").to_string();
        let subtitle = self.t("python_import.subtitle").to_string();
        let safety_badge = self.t("python_import.safety_badge").to_string();
        let folder_lbl = self.t("python_import.source_folder").to_string();
        let browse_lbl = self.t("instance_defaults.java.browse").to_string();
        let inspect_lbl = self.t("python_import.inspect_button").to_string();
        let instances_hdr = self.t("python_import.instances_header").to_string();
        let conflict_lbl = self.t("python_import.conflict_label").to_string();
        let conflict_skip_lbl = self.t("python_import.conflict_skip").to_string();
        let conflict_rename_lbl = self.t("python_import.conflict_rename").to_string();
        let opt_settings_lbl = self.t("python_import.opt_global_settings").to_string();
        let opt_runtimes_lbl = self.t("python_import.opt_runtimes").to_string();
        let opt_themes_lbl = self.t("python_import.opt_themes").to_string();
        let start_btn_lbl = self.t("python_import.start_button").to_string();
        let importing_lbl = self.t("python_import.importing").to_string();
        let close_lbl = self.t("common.close").to_string();

        let inspection_snap = self.python_import_inspection.clone();
        let result_snap = self.python_import_result.clone();
        let selected_count = self.python_import_selected.len();
        let can_start = inspection_snap.is_some()
            && !self.python_import_running
            && !self.python_import_inspecting
            && (selected_count > 0
                || self.python_import_global_settings
                || self.python_import_runtimes
                || self.python_import_themes);

        let notice = self.modal_notice_for("mcw_modal_python_import");
        let (keep_open, dismiss_notice) = super::dialogs::render_in_app_modal(
            ctx,
            "mcw_modal_python_import",
            &win_title,
            [780.0, 580.0],
            [560.0, 440.0],
            p,
            notice.as_ref(),
            |ui| {
                egui::TopBottomPanel::bottom("mcw_python_import_footer")
                    .frame(
                        Frame::new()
                            .fill(p.canvas)
                            .inner_margin(egui::Margin::symmetric(0, 8)),
                    )
                    .show_inside(ui, |ui| {
                        ui.separator();
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let primary_lbl = if self.python_import_running {
                                importing_lbl.as_str()
                            } else {
                                start_btn_lbl.as_str()
                            };
                            let btn = Button::new(
                                RichText::new(primary_lbl).color(p.accent_text).strong(),
                            )
                            .fill(p.accent);
                            if ui.add_enabled(can_start, btn).clicked() {
                                import_clicked = true;
                            }
                            if ui.button(&close_lbl).clicked() {
                                open = false;
                            }
                        });
                    });

                ui.add(
                    egui::Label::new(RichText::new(&subtitle).size(11.5).color(p.text_muted))
                        .wrap(),
                );
                ui.add_space(6.0);

                Frame::new()
                    .fill(p.elevated)
                    .stroke(Stroke::new(1.0_f32, p.accent))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                RichText::new(&safety_badge).size(11.5).color(p.accent),
                            )
                            .wrap(),
                        );
                    });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(&folder_lbl);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let insp_btn =
                            Button::new(RichText::new(&inspect_lbl).color(p.accent_text).strong())
                                .fill(p.accent);
                        if ui
                            .add_enabled(
                                !self.python_import_inspecting && !self.python_import_running,
                                insp_btn,
                            )
                            .clicked()
                        {
                            inspect_clicked = true;
                        }
                        if ui
                            .add_enabled(
                                !self.python_import_folder_picking && !self.python_import_running,
                                Button::new(&browse_lbl),
                            )
                            .clicked()
                        {
                            browse_clicked = true;
                        }
                        let edit_w = ui.available_width().max(150.0);
                        if submitted_on_enter(
                            &ui.add(
                                TextEdit::singleline(&mut self.python_import_path_input)
                                    .hint_text("Select folder...")
                                    .desired_width(edit_w),
                            ),
                        ) && !self.python_import_inspecting
                            && !self.python_import_running
                        {
                            inspect_clicked = true;
                        }
                    });
                });

                if let Some(ref err) = self.python_import_error {
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(err).color(p.danger)).wrap());
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                if self.python_import_inspecting {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Scanning Python launcher folder...").color(p.accent),
                        );
                    });
                    return;
                }

                if let Some(ref res) = result_snap {
                    Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(1.0_f32, p.accent))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(format!(
                                        "Import complete: {} instance(s) copied, {} skipped, {} Java runtime(s), {} theme(s), {} error(s).",
                                        res.imported_instances.len(),
                                        res.skipped_instances.len(),
                                        res.imported_runtimes.len(),
                                        res.imported_themes.len(),
                                        res.errors.len()
                                    ))
                                    .strong()
                                    .color(if res.errors.is_empty() { p.accent } else { p.warning }),
                                );
                                for e in res.errors.iter().take(5) {
                                    ui.label(RichText::new(e).size(11.0).color(p.danger));
                                }
                            });
                    ui.add_space(8.0);
                }

                let Some(ref insp) = inspection_snap else {
                    ui.label(
                            RichText::new("Select your MCW Launcher Python root folder (containing instances/, config/, runtimes/) and click 'Inspect Folder'.")
                                .color(p.text_muted),
                        );
                    return;
                };

                if !insp.warnings.is_empty() {
                    Frame::new()
                        .fill(p.elevated)
                        .stroke(Stroke::new(1.0_f32, p.warning))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for w in &insp.warnings {
                                ui.add(
                                    egui::Label::new(RichText::new(w).size(11.0).color(p.warning))
                                        .wrap(),
                                );
                            }
                        });
                    ui.add_space(8.0);
                }

                // Options card (Conflict Strategy + Global Settings + Runtimes + Themes)
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(&conflict_lbl);
                            let cur_c = match self.python_import_conflict {
                                ConflictStrategy::Skip => &conflict_skip_lbl,
                                ConflictStrategy::RenameImported => &conflict_rename_lbl,
                            };
                            egui::ComboBox::from_id_salt("py_import_conflict_combo")
                                .selected_text(cur_c)
                                .width(auto_combo_width(ui, cur_c, 180.0, 260.0))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.python_import_conflict,
                                        ConflictStrategy::Skip,
                                        &conflict_skip_lbl,
                                    );
                                    ui.selectable_value(
                                        &mut self.python_import_conflict,
                                        ConflictStrategy::RenameImported,
                                        &conflict_rename_lbl,
                                    );
                                });
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.add_enabled(
                                insp.has_launcher_settings,
                                egui::Checkbox::new(
                                    &mut self.python_import_global_settings,
                                    &opt_settings_lbl,
                                ),
                            );
                            let rt_txt =
                                format!("{opt_runtimes_lbl} ({})", insp.managed_runtimes.len());
                            ui.add_enabled(
                                !insp.managed_runtimes.is_empty(),
                                egui::Checkbox::new(&mut self.python_import_runtimes, rt_txt),
                            );
                            let th_txt = format!("{opt_themes_lbl} ({})", insp.custom_themes.len());
                            ui.add_enabled(
                                !insp.custom_themes.is_empty(),
                                egui::Checkbox::new(&mut self.python_import_themes, th_txt),
                            );
                        });
                    });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{instances_hdr} ({}/{})",
                            self.python_import_selected.len(),
                            insp.instances.len()
                        ))
                        .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Select None").clicked() {
                            self.python_import_selected.clear();
                        }
                        if ui.small_button("Select All").clicked() {
                            self.python_import_selected = insp
                                .instances
                                .iter()
                                .map(|i| i.folder_name.clone())
                                .collect();
                        }
                    });
                });
                ui.add_space(4.0);

                ScrollArea::vertical()
                    .id_salt("mcw_python_import_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let row_w = (ui.available_width() - 4.0).max(220.0);
                        for inst in &insp.instances {
                            let mut checked =
                                self.python_import_selected.contains(&inst.folder_name);
                            Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width(row_w);
                                    ui.horizontal(|ui| {
                                        if ui.checkbox(&mut checked, "").changed() {
                                            if checked {
                                                self.python_import_selected
                                                    .insert(inst.folder_name.clone());
                                            } else {
                                                self.python_import_selected
                                                    .remove(&inst.folder_name);
                                            }
                                        }
                                        ui.vertical(|ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(RichText::new(&inst.name).strong());
                                                ui.label(
                                                    RichText::new(format!(
                                                        "MC {} - {}",
                                                        inst.version_id,
                                                        display_loader_name(&inst.loader_name)
                                                    ))
                                                    .monospace()
                                                    .size(11.0)
                                                    .color(p.accent),
                                                );
                                                if inst.already_exists_in_dest {
                                                    ui.label(
                                                        RichText::new("[Exists in Rust]")
                                                            .monospace()
                                                            .size(10.5)
                                                            .color(p.warning),
                                                    );
                                                }
                                            });
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} - {} - {}",
                                                    inst.layout.label(),
                                                    format_bytes(inst.estimated_bytes),
                                                    if inst.has_mcw_meta {
                                                        ".mcw metadata"
                                                    } else {
                                                        "vanilla meta"
                                                    }
                                                ))
                                                .size(11.0)
                                                .color(p.text_muted),
                                            );
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
            },
        );
        if !keep_open {
            open = false;
        }
        if dismiss_notice {
            self.notice_banner = None;
        }

        self.show_python_import_window = open;
        if browse_clicked {
            self.python_import_folder_picking = true;
            let tx = self.tx.clone();
            let ctx_c = ctx.clone();
            pick_folder_dialog_async(folder_lbl, move |picked| {
                let _ = tx.send(AppEvent::PythonFolderPicked(picked));
                ctx_c.request_repaint();
            });
        } else if inspect_clicked {
            self.start_python_inspection(ctx);
        } else if import_clicked {
            self.start_python_migration(ctx);
        }
    }
}
