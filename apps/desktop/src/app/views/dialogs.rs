use crate::app::controllers::apply_lan_agent_option;
use crate::app::platform::*;
use crate::app::*;

pub(crate) fn render_notice_banner_box(
    ui: &mut egui::Ui,
    p: ThemePalette,
    msg: &str,
    is_err: bool,
) -> bool {
    let (dismiss, report) = render_notice_banner_with_report(ui, p, msg, is_err);
    if report {
        ui.ctx().data_mut(|d| {
            d.insert_temp(egui::Id::new("mcw_open_issue_report_req"), true);
        });
    }
    dismiss
}

pub(crate) fn render_notice_banner_with_report(
    ui: &mut egui::Ui,
    p: ThemePalette,
    msg: &str,
    is_err: bool,
) -> (bool, bool) {
    let mut dismiss = false;
    let mut report = false;
    Frame::new()
        .fill(if is_err {
            Color32::from_rgba_unmultiplied(p.danger.r(), p.danger.g(), p.danger.b(), 26)
        } else {
            Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 22)
        })
        .stroke(Stroke::new(
            1.0_f32,
            if is_err { p.danger } else { p.accent },
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let actions_w = if is_err { 132.0 } else { 70.0 };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - actions_w).max(120.0));
                    ui.add(
                        egui::Label::new(RichText::new(msg).size(12.0).color(if is_err {
                            p.danger
                        } else {
                            p.text
                        }))
                        .wrap(),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Dismiss").clicked() {
                        dismiss = true;
                    }
                    if is_err && ui.small_button("Report").clicked() {
                        report = true;
                    }
                });
            });
        });
    (dismiss, report)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_in_app_modal(
    ctx: &egui::Context,
    id_salt: &str,
    title: &str,
    preferred_size: [f32; 2],
    min_size: [f32; 2],
    p: ThemePalette,
    notice: Option<&(String, bool)>,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> (bool, bool) {
    let screen = ctx.screen_rect();
    let max_w = (screen.width() - 32.0).max(280.0);
    let max_h = (screen.height() - 28.0).max(240.0);
    let notice_bump = if notice.is_some() { 46.0 } else { 0.0 };
    let modal_w = preferred_size[0].clamp(min_size[0].min(max_w), max_w);
    let modal_h = (preferred_size[1] + notice_bump).clamp(min_size[1].min(max_h), max_h);

    let mut keep_open = true;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        keep_open = false;
    }

    let backdrop_id = egui::Id::new(id_salt).with("backdrop");
    let modal_id = egui::Id::new(id_salt);
    let mut dismiss_notice = false;

    egui::Area::new(backdrop_id)
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_black_alpha(150));
            if resp.clicked() {
                keep_open = false;
            }
        });

    egui::Window::new(title)
        .id(modal_id)
        .order(egui::Order::Foreground)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([modal_w, modal_h])
        .frame(
            Frame::new()
                .fill(p.canvas)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(egui::Margin::same(16)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).size(17.5).strong().color(p.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            Button::new(RichText::new("×").strong().size(16.0).color(p.text_muted))
                                .min_size(Vec2::splat(28.0))
                                .corner_radius(CornerRadius::same(8)),
                        )
                        .on_hover_text("Close")
                        .clicked()
                    {
                        keep_open = false;
                    }
                });
            });
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            if let Some((msg, is_err)) = notice {
                if render_notice_banner_box(ui, p, msg, *is_err) {
                    dismiss_notice = true;
                }
                ui.add_space(8.0);
            }

            add_contents(ui);
        });

    (keep_open, dismiss_notice)
}

impl McwApp {
    pub(crate) fn render_modals(&mut self, ctx: &egui::Context) {
        let p = self.palette;

        // 1. Create Instance (3 tabs: Custom | Modpacks | Import) In-App Centered Modal
        if self.show_create_modal {
            let mut open = self.show_create_modal;
            let mut browse_modpacks_clicked = false;
            let mut open_py_import = false;
            let mut open_universal_import = false;
            let mut do_create_custom = false;
            let mut do_import_archive = false;
            let notice = self.modal_notice_for("mcw_modal_create_instance");
            let (keep_open, dismiss_notice) = render_in_app_modal(
                ctx,
                "mcw_modal_create_instance",
                "Create Instance",
                [600.0, 520.0],
                [460.0, 380.0],
                p,
                notice.as_ref(),
                |ui| {
                    let active_tab = self.create_tab;
                    egui::TopBottomPanel::bottom("create_instance_footer")
                        .frame(
                            Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(10, 8)),
                        )
                        .show_inside(ui, |ui| {
                            ui.horizontal_wrapped(|ui| match active_tab {
                                CreateInstanceTab::Custom => {
                                    let create_btn = Button::new(
                                        RichText::new(self.t("instance.create.title"))
                                            .color(p.accent_text)
                                            .strong(),
                                    )
                                    .fill(p.accent);
                                    if ui.add(create_btn).clicked() {
                                        do_create_custom = true;
                                    }
                                    if ui.button(self.t("common.cancel")).clicked() {
                                        open = false;
                                    }
                                }
                                CreateInstanceTab::Modpacks => {
                                    if ui.button(self.t("common.close")).clicked() {
                                        open = false;
                                    }
                                }
                                CreateInstanceTab::ImportArchive => {
                                    let import_btn = Button::new(
                                        RichText::new(if self.installing_archive_count > 0 {
                                            "Import Another Modpack"
                                        } else {
                                            "Import Archive"
                                        })
                                        .color(p.accent_text)
                                        .strong(),
                                    )
                                    .fill(p.accent);
                                    if ui.add(import_btn).clicked() {
                                        do_import_archive = true;
                                    }
                                    if ui.button(self.t("common.close")).clicked() {
                                        open = false;
                                    }
                                }
                            });
                        });

                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(egui::Margin::symmetric(5, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (tab_val, lbl) in [
                                    (CreateInstanceTab::Custom, "Custom"),
                                    (CreateInstanceTab::Modpacks, "Modpacks"),
                                    (CreateInstanceTab::ImportArchive, "Import"),
                                ] {
                                    let active = self.create_tab == tab_val;
                                    let pill = Button::new(
                                        RichText::new(lbl).strong().size(12.5).color(if active {
                                            p.text
                                        } else {
                                            p.text_muted
                                        }),
                                    )
                                    .fill(if active {
                                        p.accent.gamma_multiply(0.32)
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(if active {
                                        Stroke::new(1.0_f32, p.accent)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .corner_radius(CornerRadius::same(8));
                                    if ui.add(pill).clicked() {
                                        self.create_tab = tab_val;
                                    }
                                }
                            });
                        });
                    ui.add_space(10.0);

                    ScrollArea::vertical()
                        .id_salt("create_instance_body_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match self.create_tab {
                                CreateInstanceTab::Custom => {
                                    ui.label(self.t("common.name"));
                                    if submitted_on_enter(
                                        &ui.text_edit_singleline(&mut self.create_name),
                                    ) {
                                        do_create_custom = true;
                                    }
                                    ui.add_space(6.0);

                                    ui.label(self.t("instance.minecraft_version"));
                                    let snap_label =
                                        self.t("instance.create.show_non_release").to_string();
                                    ui.horizontal_wrapped(|ui| {
                                        ui.checkbox(&mut self.create_show_snapshots, snap_label);
                                        ui.add(
                                            TextEdit::singleline(&mut self.create_version_search)
                                                .hint_text("Filter versions...")
                                                .desired_width(170.0),
                                        );
                                    });
                                    let ver_q =
                                        self.create_version_search.trim().to_ascii_lowercase();
                                    egui::ComboBox::from_id_salt("create_mc_version")
                                        .selected_text(&self.create_version)
                                        .width(260.0)
                                        .show_ui(ui, |ui| {
                                            for (ver_id, ver_type) in &self.available_versions {
                                                if !self.create_show_snapshots
                                                    && ver_type != "release"
                                                {
                                                    continue;
                                                }
                                                if !ver_q.is_empty()
                                                    && !ver_id
                                                        .to_ascii_lowercase()
                                                        .contains(&ver_q)
                                                {
                                                    continue;
                                                }
                                                let label = if ver_type == "release" {
                                                    ver_id.clone()
                                                } else {
                                                    format!(
                                                        "{ver_id} ({})",
                                                        display_version_type(ver_type)
                                                    )
                                                };
                                                ui.selectable_value(
                                                    &mut self.create_version,
                                                    ver_id.clone(),
                                                    label,
                                                );
                                            }
                                        });
                                    ui.add_space(6.0);

                                    ui.label(self.t("instance.mod_loader"));
                                    let create_loader_disp =
                                        display_loader_name(&self.create_loader);
                                    egui::ComboBox::from_id_salt("create_mod_loader_combo")
                                        .selected_text(&create_loader_disp)
                                        .width(200.0)
                                        .show_ui(ui, |ui| {
                                            for loader in [
                                                "vanilla",
                                                "fabric",
                                                "quilt",
                                                "babric",
                                                "ornithe",
                                                "legacyfabric",
                                                "forge",
                                                "neoforge",
                                            ] {
                                                let item_label = match loader {
                                                    "babric" => "Babric (Beta 1.7.3)".to_string(),
                                                    "ornithe" => "OrnitheMC (Legacy)".to_string(),
                                                    "legacyfabric" => {
                                                        "Legacy Fabric (1.3-1.13)".to_string()
                                                    }
                                                    _ => display_loader_name(loader),
                                                };
                                                ui.selectable_value(
                                                    &mut self.create_loader,
                                                    loader.to_string(),
                                                    item_label,
                                                );
                                            }
                                        });

                                    ui.add_space(6.0);
                                    let lan_lbl =
                                        self.t("instance.create.enable_lan_agent").to_string();
                                    ui.checkbox(&mut self.create_enable_lan_agent, &lan_lbl);

                                    if let Some(ref err) = self.create_error {
                                        ui.add_space(4.0);
                                        ui.label(RichText::new(err).color(p.danger));
                                    }
                                }
                                CreateInstanceTab::Modpacks => {
                                    Frame::new()
                                        .fill(p.surface)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(CornerRadius::same(12))
                                        .inner_margin(egui::Margin::same(12))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                RichText::new("Browse Online Modpacks")
                                                    .strong()
                                                    .color(p.text),
                                            );
                                            ui.label(
                                                RichText::new(
                                                    "Open the Mod & Modpacks -> Modpacks page to browse Modrinth, CurseForge, FTB, ATLauncher, and Technic modpacks.",
                                                )
                                                .size(11.5)
                                                .color(p.text_muted),
                                            );
                                            ui.add_space(8.0);
                                            let browse_btn = Button::new(
                                                RichText::new("Browse Modpacks...")
                                                    .color(p.accent_text)
                                                    .strong(),
                                            )
                                            .fill(p.accent);
                                            if ui.add(browse_btn).clicked() {
                                                browse_modpacks_clicked = true;
                                                open = false;
                                            }
                                        });
                                }
                                CreateInstanceTab::ImportArchive => {
                                    Frame::new()
                                        .fill(p.surface)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(CornerRadius::same(12))
                                        .inner_margin(egui::Margin::same(12))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                RichText::new(
                                                    "Import Local Archive (.mcwpack, .mrpack, or CurseForge .zip)",
                                                )
                                                .strong()
                                                .color(p.text),
                                            );
                                            ui.add_space(6.0);
                                            ui.horizontal_wrapped(|ui| {
                                                let te_w = (ui.available_width() - 96.0)
                                                    .clamp(180.0, 390.0);
                                                let path_resp = ui.add(
                                                    TextEdit::singleline(
                                                        &mut self.modpack_path_input,
                                                    )
                                                    .hint_text(
                                                        "Select or paste path to .mcwpack / .mrpack / .zip...",
                                                    )
                                                    .desired_width(te_w),
                                                );
                                                if path_resp.changed() {
                                                    self.inspect_local_archive_optional_files();
                                                }
                                                if submitted_on_enter(&path_resp) {
                                                    do_import_archive = true;
                                                }
                                                if ui
                                                    .button(self.t("instance_defaults.java.browse"))
                                                    .clicked()
                                                {
                                                    if let Some(p) = pick_file_dialog(
                                                        "Select Modpack / Instance Package",
                                                        "MCW & Modpack Archives (*.mcwpack;*.mrpack;*.zip)|*.mcwpack;*.mrpack;*.zip|All Files (*.*)|*.*",
                                                    ) {
                                                        self.modpack_path_input =
                                                            p.display().to_string();
                                                        self.modpack_name_input.clear();
                                                        self.inspect_local_archive_optional_files();
                                                    }
                                                }
                                            });
                                            ui.add_space(6.0);
                                            ui.label("Instance Name Override (optional):");
                                            if submitted_on_enter(
                                                &ui.add(
                                                    TextEdit::singleline(
                                                        &mut self.modpack_name_input,
                                                    )
                                                    .hint_text("Leave blank to use modpack name")
                                                    .desired_width(300.0),
                                                ),
                                            ) {
                                                do_import_archive = true;
                                            }
                                            ui.add_space(6.0);
                                            let lan_lbl = self
                                                .t("instance.create.enable_lan_agent")
                                                .to_string();
                                            ui.checkbox(
                                                &mut self.archive_enable_lan_agent,
                                                &lan_lbl,
                                            );
                                            if !self.archive_optional_files.is_empty() {
                                                ui.add_space(6.0);
                                                let opt_hdr = self
                                                    .t("modrinth.modpack.optional_files")
                                                    .to_string();
                                                ui.checkbox(
                                                    &mut self.archive_include_optional,
                                                    &opt_hdr,
                                                );
                                                if self.archive_include_optional {
                                                    ui.horizontal(|ui| {
                                                        if ui.small_button("Select All").clicked() {
                                                            self.archive_selected_optional_ids =
                                                                self.archive_optional_files
                                                                    .iter()
                                                                    .map(|f| f.id.clone())
                                                                    .collect();
                                                        }
                                                        if ui.small_button("Select None").clicked()
                                                        {
                                                            self.archive_selected_optional_ids
                                                                .clear();
                                                        }
                                                    });
                                                    ScrollArea::vertical()
                                                        .id_salt("archive_optional_files_scroll")
                                                        .max_height(110.0)
                                                        .auto_shrink([false, false])
                                                        .show(ui, |ui| {
                                                            for opt in &self.archive_optional_files
                                                            {
                                                                let mut checked = self
                                                                    .archive_selected_optional_ids
                                                                    .contains(&opt.id);
                                                                if ui
                                                                    .checkbox(
                                                                        &mut checked,
                                                                        &opt.name,
                                                                    )
                                                                    .changed()
                                                                {
                                                                    if checked {
                                                                        self.archive_selected_optional_ids
                                                                            .insert(opt.id.clone());
                                                                    } else {
                                                                        self.archive_selected_optional_ids
                                                                            .remove(&opt.id);
                                                                    }
                                                                }
                                                            }
                                                        });
                                                }
                                            }

                                            if !self.modpack_manual_downloads.is_empty() {
                                                ui.add_space(8.0);
                                                Frame::new()
                                                    .fill(p.elevated)
                                                    .stroke(Stroke::new(1.0_f32, p.warning))
                                                    .corner_radius(CornerRadius::same(10))
                                                    .inner_margin(egui::Margin::same(10))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "Manual downloads required ({} files):",
                                                                self.modpack_manual_downloads.len()
                                                            ))
                                                            .strong()
                                                            .color(p.warning),
                                                        );
                                                        ScrollArea::vertical()
                                                            .max_height(130.0)
                                                            .auto_shrink([false, false])
                                                            .show(ui, |ui| {
                                                                for item in
                                                                    &self.modpack_manual_downloads
                                                                {
                                                                    ui.with_layout(
                                                                        Layout::right_to_left(
                                                                            Align::Center,
                                                                        ),
                                                                        |ui| {
                                                                            if ui
                                                                                .button("Open URL")
                                                                                .clicked()
                                                                            {
                                                                                open_external(
                                                                                    &item.website_url,
                                                                                );
                                                                            }
                                                                            ui.with_layout(
                                                                                Layout::top_down(
                                                                                    Align::LEFT,
                                                                                ),
                                                                                |ui| {
                                                                                    ui.set_width(
                                                                                        ui.available_width(),
                                                                                    );
                                                                                    ui.add(
                                                                                        egui::Label::new(
                                                                                            RichText::new(
                                                                                                &item.file_name,
                                                                                            )
                                                                                            .monospace()
                                                                                            .size(11.0),
                                                                                        )
                                                                                        .wrap(),
                                                                                    );
                                                                                },
                                                                            );
                                                                        },
                                                                    );
                                                                    ui.add_space(2.0);
                                                                }
                                                            });
                                                    });
                                            }
                                        });

                                    ui.add_space(10.0);
                                    Frame::new()
                                        .fill(p.surface)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(CornerRadius::same(12))
                                        .inner_margin(egui::Margin::same(12))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                RichText::new("Import from Another Launcher")
                                                    .strong()
                                                    .color(p.text),
                                            );
                                            ui.add_space(6.0);
                                            ui.horizontal_wrapped(|ui| {
                                                if ui
                                                    .button("Import from Other Launchers...")
                                                    .clicked()
                                                {
                                                    open_universal_import = true;
                                                    open = false;
                                                }
                                                if ui
                                                    .button(self.t("python_import.open_button"))
                                                    .clicked()
                                                {
                                                    open_py_import = true;
                                                    open = false;
                                                }
                                            });
                                        });
                                }
                            }
                        });
                },
            );
            if do_create_custom {
                let store = InstanceStore::new(&self.paths);
                let mod_loader = ModLoader {
                    name: self.create_loader.clone(),
                    version: if self.create_loader == "vanilla" {
                        "-1".to_string()
                    } else {
                        "latest".to_string()
                    },
                };
                match store.create_instance(&self.create_name, &self.create_version, mod_loader) {
                    Ok((created, mut inst_settings)) => {
                        inst_settings.min_memory = self.prefs.default_min_memory;
                        inst_settings.max_memory = self.prefs.default_max_memory;
                        inst_settings.width = self.prefs.default_width;
                        inst_settings.height = self.prefs.default_height;
                        inst_settings.fullscreen = self.prefs.default_fullscreen;
                        if !self.prefs.default_java_path.trim().is_empty() {
                            inst_settings.java_path =
                                Some(PathBuf::from(self.prefs.default_java_path.trim()));
                        }
                        apply_lan_agent_option(&mut inst_settings, self.create_enable_lan_agent);
                        let _ = store.save_settings(&created.instance_id, &inst_settings);
                        open = false;
                        self.selected_instance_id = Some(created.instance_id);
                        self.reload_instances();
                        self.notice_banner =
                            Some((format!("Created instance '{}'.", created.name), false));
                    }
                    Err(e) => {
                        self.create_error = Some(e.to_string());
                    }
                }
            }
            if do_import_archive {
                self.start_modpack_install(ctx);
            }
            if !keep_open {
                open = false;
            }
            if dismiss_notice {
                self.notice_banner = None;
            }
            if browse_modpacks_clicked {
                self.show_create_modal = false;
                self.open_content_browser_mode(BrowserCategory::Modpacks, None, true, ctx);
            } else if open_py_import {
                self.show_create_modal = false;
                self.open_python_import_window(ctx);
            } else if open_universal_import {
                self.show_create_modal = false;
                self.open_universal_import_modal(ctx);
            } else if !open {
                self.show_create_modal = false;
            }
        }

        // 1a-0. Dedicated In-App Modals & Log OS Windows
        self.render_update_dialog(ctx);
        if !self.show_python_import_window {
            self.render_first_run_wizard(ctx);
        }
        self.render_repair_center_window(ctx);
        self.render_global_logs_window(ctx);
        self.render_about_window(ctx);
        self.render_lan_agent_log_window(ctx);
        self.render_java_manager_window(ctx);
        self.render_stage6_modals(ctx);

        // 1a. Modpack Install Configuration In-App Modal (Version + Beta/Alpha + RAM + Java + Open Web)
        self.render_modpack_install_dialog(ctx);

        // 1b. 3-Mode Export Modpack In-App Modal
        if self.show_export_modal {
            if let Some(inst) = self.selected_instance().cloned() {
                let title = self.t("modpack_package.export.title").to_string();
                let mut trigger_export: Option<ModpackExportOptions> = None;
                let mut open = self.show_export_modal;
                let notice = self.modal_notice_for("mcw_modal_export_modpack");
                let (keep_open, dismiss_notice) = render_in_app_modal(
                    ctx,
                    "mcw_modal_export_modpack",
                    &format!("{title} - {}", inst.name),
                    [620.0, 560.0],
                    [460.0, 400.0],
                    p,
                    notice.as_ref(),
                    |ui| {
                        ScrollArea::vertical().show(ui, |ui| {
                                ui.label(
                                    RichText::new(self.t("modpack_package.export.heading"))
                                        .strong()
                                        .size(14.5),
                                );
                                ui.label(
                                    RichText::new(self.t("modpack_package.export.description"))
                                        .size(11.5)
                                        .color(p.text_muted),
                                );
                                ui.add_space(10.0);

                                let origin = self.cached_export_origin(&inst);
                                let allow_mrpack = origin == InstanceExportOrigin::Modrinth;
                                let allow_provider = matches!(
                                    origin,
                                    InstanceExportOrigin::CurseForge
                                        | InstanceExportOrigin::OtherProvider
                                );

                                let mrpack_lbl =
                                    self.t("modpack_package.export.mrpack").to_string();
                                let provider_lbl = if origin == InstanceExportOrigin::CurseForge {
                                    "CurseForge Modpack (.zip)".to_string()
                                } else {
                                    self.t("modpack_package.export.provider_profile")
                                        .to_string()
                                };
                                let provider_help = if origin == InstanceExportOrigin::CurseForge {
                                    "Exports a CurseForge-compatible manifest archive (.zip) referencing CurseForge project and file IDs plus overrides."
                                        .to_string()
                                } else {
                                    self.t("modpack_package.export.provider_profile_help")
                                        .to_string()
                                };
                                let portable_lbl =
                                    self.t("modpack_package.export.portable").to_string();

                                // Coerce invalid mode for this instance origin
                                match self.export_mode {
                                    ModpackExportMode::Mrpack if !allow_mrpack => {
                                        self.export_mode = if allow_provider {
                                            ModpackExportMode::ProviderProfile
                                        } else {
                                            ModpackExportMode::Portable {
                                                full: self.export_portable_full,
                                            }
                                        };
                                    }
                                    ModpackExportMode::ProviderProfile if !allow_provider => {
                                        self.export_mode = if allow_mrpack {
                                            ModpackExportMode::Mrpack
                                        } else {
                                            ModpackExportMode::Portable {
                                                full: self.export_portable_full,
                                            }
                                        };
                                    }
                                    _ => {}
                                }

                                let is_mrpack =
                                    matches!(self.export_mode, ModpackExportMode::Mrpack);
                                let is_provider =
                                    matches!(self.export_mode, ModpackExportMode::ProviderProfile);
                                let is_portable =
                                    matches!(self.export_mode, ModpackExportMode::Portable { .. });

                                let current_mode_label = if is_mrpack {
                                    &mrpack_lbl
                                } else if is_provider {
                                    &provider_lbl
                                } else {
                                    &portable_lbl
                                };

                                ui.label(RichText::new("Export Format:").strong());
                                egui::ComboBox::from_id_salt("export_modpack_format_combo")
                                    .selected_text(current_mode_label)
                                    .width(360.0)
                                    .show_ui(ui, |ui| {
                                        if allow_mrpack
                                            && ui.selectable_label(is_mrpack, &mrpack_lbl).clicked()
                                        {
                                            self.export_mode = ModpackExportMode::Mrpack;
                                        }
                                        if allow_provider
                                            && ui
                                                .selectable_label(is_provider, &provider_lbl)
                                                .clicked()
                                        {
                                            self.export_mode = ModpackExportMode::ProviderProfile;
                                        }
                                        if ui.selectable_label(is_portable, &portable_lbl).clicked()
                                        {
                                            self.export_mode = ModpackExportMode::Portable {
                                                full: self.export_portable_full,
                                            };
                                        }
                                    });

                                let help_text = if is_mrpack {
                                    self.t("modpack_package.export.mrpack_help").to_string()
                                } else if is_provider {
                                    provider_help
                                } else {
                                    self.t("modpack_package.export.portable_help").to_string()
                                };
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(help_text)
                                        .size(11.0)
                                        .color(p.text_muted),
                                );

                                if is_portable {
                                    ui.add_space(8.0);
                                    let smart_lbl =
                                        self.t("modpack_package.export.smart").to_string();
                                    let full_lbl =
                                        self.t("modpack_package.export.full").to_string();
                                    let cur_portable = if self.export_portable_full {
                                        &full_lbl
                                    } else {
                                        &smart_lbl
                                    };
                                    ui.label(RichText::new("Portable Mode:").strong());
                                    egui::ComboBox::from_id_salt("export_portable_mode_combo")
                                        .selected_text(cur_portable)
                                        .width(280.0)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_value(
                                                    &mut self.export_portable_full,
                                                    false,
                                                    &smart_lbl,
                                                )
                                                .changed()
                                            {
                                                self.export_mode =
                                                    ModpackExportMode::Portable { full: false };
                                            }
                                            if ui
                                                .selectable_value(
                                                    &mut self.export_portable_full,
                                                    true,
                                                    &full_lbl,
                                                )
                                                .changed()
                                            {
                                                self.export_mode =
                                                    ModpackExportMode::Portable { full: true };
                                            }
                                        });
                                }

                                ui.add_space(10.0);
                                let saves_enabled = is_mrpack || is_portable;
                                let saves_lbl =
                                    self.t("workspace.export.include_saves").to_string();
                                ui.add_enabled(
                                    saves_enabled,
                                    egui::Checkbox::new(&mut self.export_include_saves, saves_lbl),
                                );
                                if is_portable {
                                    ui.add_space(4.0);
                                    ui.checkbox(
                                        &mut self.export_disable_repair_and_updates,
                                        "Disable Mod Repair & Mod Updates (Recommended for modpacks)",
                                    )
                                    .on_hover_text(
                                        "When imported from .mcwpack, per-mod updates and dependency repair checks default to disabled so curated mods stay intact.",
                                    );
                                    ui.checkbox(
                                        &mut self.export_disable_launch_checking,
                                        "Disable pre-launch dependency checking (Recommended for modpacks)",
                                    )
                                    .on_hover_text(
                                        "When imported from .mcwpack, skips pre-launch dependency warning dialogs across all modloaders (findings remain logged silently).",
                                    );
                                }

                                let effective_mode = match self.export_mode {
                                    ModpackExportMode::Portable { .. } => {
                                        ModpackExportMode::Portable {
                                            full: self.export_portable_full,
                                        }
                                    }
                                    other => other,
                                };
                                let effective_saves = saves_enabled && self.export_include_saves;
                                let mode_key = match effective_mode {
                                    ModpackExportMode::Mrpack => "mrpack",
                                    ModpackExportMode::ProviderProfile => "provider",
                                    ModpackExportMode::Portable { full: false } => "portable_smart",
                                    ModpackExportMode::Portable { full: true } => "portable_full",
                                };
                                let expected_tree_key = (
                                    inst.instance_id.clone(),
                                    mode_key.to_string(),
                                    effective_saves,
                                );
                                let export_tree_loading = self.export_tree_key.as_ref()
                                    != Some(&expected_tree_key)
                                    && {
                                        if self.export_tree_loading_key.as_ref()
                                            != Some(&expected_tree_key)
                                        {
                                            self.export_tree_loading_key =
                                                Some(expected_tree_key.clone());
                                            self.export_tree_entries.clear();
                                            self.export_checked_paths.clear();
                                            let paths = self.paths.clone();
                                            let inst_id = inst.instance_id.clone();
                                            let scan_key = expected_tree_key.clone();
                                            let tx = self.tx.clone();
                                            let ctx_c = ctx.clone();
                                            self.runtime.spawn_blocking(move || {
                                                let entries =
                                                    ModpackInstaller::scan_export_candidates(
                                                        &paths,
                                                        &inst_id,
                                                        effective_mode,
                                                        effective_saves,
                                                    );
                                                let _ = tx.send(AppEvent::ExportCandidatesScanned {
                                                    key: scan_key,
                                                    entries,
                                                });
                                                ctx_c.request_repaint();
                                            });
                                        }
                                        true
                                    };

                                let top_entries: Vec<ExportTreeEntry> = self
                                    .export_tree_entries
                                    .iter()
                                    .filter(|e| e.parent_dir.is_none())
                                    .cloned()
                                    .collect();
                                let mut children_by_parent: std::collections::HashMap<
                                    String,
                                    Vec<ExportTreeEntry>,
                                > = std::collections::HashMap::new();
                                for entry in &self.export_tree_entries {
                                    if let Some(ref parent) = entry.parent_dir {
                                        children_by_parent
                                            .entry(parent.clone())
                                            .or_default()
                                            .push(entry.clone());
                                    }
                                }
                                let checked_top_count = top_entries
                                    .iter()
                                    .filter(|e| {
                                        self.export_checked_paths.contains(&e.rel_path)
                                            || children_by_parent.get(&e.rel_path).is_some_and(
                                                |kids| {
                                                    kids.iter().any(|c| {
                                                        self.export_checked_paths
                                                            .contains(&c.rel_path)
                                                    })
                                                },
                                            )
                                    })
                                    .count();

                                ui.add_space(8.0);
                                egui::CollapsingHeader::new(format!(
                                    "Customize Files to Export ({checked_top_count}/{} top-level items)",
                                    top_entries.len()
                                ))
                                .id_salt("export_selective_tree_hdr")
                                .default_open(false)
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.small_button("Select Defaults").clicked() {
                                            self.export_checked_paths = self
                                                .export_tree_entries
                                                .iter()
                                                .filter(|e| e.default_included)
                                                .map(|e| e.rel_path.clone())
                                                .collect();
                                        }
                                        if ui.small_button("Uncheck All").clicked() {
                                            self.export_checked_paths.clear();
                                        }
                                    });
                                    ui.add_space(4.0);
                                    if export_tree_loading && top_entries.is_empty() {
                                        ui.label(
                                            RichText::new("Scanning instance files...")
                                                .size(11.0)
                                                .color(p.text_muted),
                                        );
                                    } else if top_entries.is_empty() {
                                        ui.label(
                                            RichText::new("No files found in .minecraft/.")
                                                .size(11.0)
                                                .color(p.text_muted),
                                        );
                                    } else {
                                        ScrollArea::vertical()
                                            .id_salt("export_selective_tree_scroll")
                                            .max_height(180.0)
                                            .auto_shrink([false, true])
                                            .show(ui, |ui| {
                                                for entry in &top_entries {
                                                    let kids = children_by_parent
                                                        .get(&entry.rel_path)
                                                        .cloned()
                                                        .unwrap_or_default();
                                                    let expanded = self
                                                        .export_tree_expanded_dirs
                                                        .contains(&entry.rel_path);
                                                    ui.horizontal(|ui| {
                                                        if entry.is_dir && !kids.is_empty() {
                                                            let arrow =
                                                                if expanded { "▾" } else { "▸" };
                                                            if ui.small_button(arrow).clicked() {
                                                                if expanded {
                                                                    self.export_tree_expanded_dirs
                                                                        .remove(&entry.rel_path);
                                                                } else {
                                                                    self.export_tree_expanded_dirs
                                                                        .insert(
                                                                            entry.rel_path.clone(),
                                                                        );
                                                                }
                                                            }
                                                        } else {
                                                            ui.add_space(22.0);
                                                        }

                                                        let mut checked = self
                                                            .export_checked_paths
                                                            .contains(&entry.rel_path);
                                                        if ui
                                                            .checkbox(&mut checked, &entry.rel_path)
                                                            .changed()
                                                        {
                                                            if checked {
                                                                self.export_checked_paths
                                                                    .insert(entry.rel_path.clone());
                                                                for c in &kids {
                                                                    self.export_checked_paths
                                                                        .insert(c.rel_path.clone());
                                                                }
                                                            } else {
                                                                self.export_checked_paths
                                                                    .remove(&entry.rel_path);
                                                                for c in &kids {
                                                                    self.export_checked_paths
                                                                        .remove(&c.rel_path);
                                                                }
                                                            }
                                                        }

                                                        let meta_txt = if entry.is_dir {
                                                            format!(
                                                                "({} files · {})",
                                                                entry.file_count,
                                                                format_bytes(entry.size_bytes)
                                                            )
                                                        } else {
                                                            format!(
                                                                "({})",
                                                                format_bytes(entry.size_bytes)
                                                            )
                                                        };
                                                        ui.label(
                                                            RichText::new(meta_txt)
                                                                .monospace()
                                                                .size(10.5)
                                                                .color(p.text_muted),
                                                        );
                                                    });

                                                    if entry.is_dir && expanded {
                                                        for child in &kids {
                                                            ui.horizontal(|ui| {
                                                                ui.add_space(26.0);
                                                                let mut c_chk = self
                                                                    .export_checked_paths
                                                                    .contains(&child.rel_path);
                                                                let disp_name = child
                                                                    .rel_path
                                                                    .strip_prefix(&format!(
                                                                        "{}/",
                                                                        entry.rel_path
                                                                    ))
                                                                    .unwrap_or(&child.rel_path);
                                                                if ui
                                                                    .checkbox(&mut c_chk, disp_name)
                                                                    .changed()
                                                                {
                                                                    if c_chk {
                                                                        self.export_checked_paths
                                                                            .insert(
                                                                                child
                                                                                    .rel_path
                                                                                    .clone(),
                                                                            );
                                                                    } else {
                                                                        self.export_checked_paths
                                                                            .remove(
                                                                                &child.rel_path,
                                                                            );
                                                                    }
                                                                    let all_kids =
                                                                        kids.iter().all(|k| {
                                                                            self.export_checked_paths
                                                                                .contains(
                                                                                    &k.rel_path,
                                                                                )
                                                                        });
                                                                    if all_kids {
                                                                        self.export_checked_paths
                                                                            .insert(
                                                                                entry
                                                                                    .rel_path
                                                                                    .clone(),
                                                                            );
                                                                    } else {
                                                                        self.export_checked_paths
                                                                            .remove(
                                                                                &entry.rel_path,
                                                                            );
                                                                    }
                                                                }
                                                                let c_meta = if child.is_dir {
                                                                    format!(
                                                                        "({} files · {})",
                                                                        child.file_count,
                                                                        format_bytes(
                                                                            child.size_bytes
                                                                        )
                                                                    )
                                                                } else {
                                                                    format!(
                                                                        "({})",
                                                                        format_bytes(
                                                                            child.size_bytes
                                                                        )
                                                                    )
                                                                };
                                                                ui.label(
                                                                    RichText::new(c_meta)
                                                                        .monospace()
                                                                        .size(10.5)
                                                                        .color(p.text_muted),
                                                                );
                                                            });
                                                        }
                                                    }
                                                }
                                            });
                                    }
                                });

                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(self.t("modpack_package.export.warning"))
                                        .size(11.0)
                                        .color(p.warning),
                                );
                                ui.add_space(12.0);

                                ui.horizontal(|ui| {
                                    let act_btn = Button::new(
                                        RichText::new(self.t("modpack_package.export.action"))
                                            .color(p.accent_text)
                                            .strong(),
                                    )
                                    .fill(p.accent);
                                    if ui.add(act_btn).clicked() {
                                        let mut excluded_paths = Vec::new();
                                        let mut extra_included_paths = Vec::new();
                                        for entry in &top_entries {
                                            let kids = children_by_parent.get(&entry.rel_path);
                                            if entry.is_dir {
                                                let parent_checked = self
                                                    .export_checked_paths
                                                    .contains(&entry.rel_path);
                                                if entry.default_included {
                                                    let any_kid_checked = kids.is_some_and(|list| {
                                                        list.iter().any(|c| {
                                                            self.export_checked_paths
                                                                .contains(&c.rel_path)
                                                        })
                                                    });
                                                    if !parent_checked && !any_kid_checked {
                                                        excluded_paths.push(entry.rel_path.clone());
                                                    } else if let Some(list) = kids {
                                                        for c in list {
                                                            if !self
                                                                .export_checked_paths
                                                                .contains(&c.rel_path)
                                                            {
                                                                excluded_paths
                                                                    .push(c.rel_path.clone());
                                                            }
                                                        }
                                                    }
                                                } else if parent_checked {
                                                    extra_included_paths
                                                        .push(entry.rel_path.clone());
                                                } else if let Some(list) = kids {
                                                    for c in list {
                                                        if self
                                                            .export_checked_paths
                                                            .contains(&c.rel_path)
                                                        {
                                                            extra_included_paths
                                                                .push(c.rel_path.clone());
                                                        }
                                                    }
                                                }
                                            } else if entry.default_included {
                                                if !self
                                                    .export_checked_paths
                                                    .contains(&entry.rel_path)
                                                {
                                                    excluded_paths.push(entry.rel_path.clone());
                                                }
                                            } else if self
                                                .export_checked_paths
                                                .contains(&entry.rel_path)
                                            {
                                                extra_included_paths.push(entry.rel_path.clone());
                                            }
                                        }
                                        trigger_export = Some(ModpackExportOptions {
                                            mode: effective_mode,
                                            include_saves: effective_saves,
                                            disable_mod_repair_and_updates: if is_portable {
                                                self.export_disable_repair_and_updates
                                            } else {
                                                true
                                            },
                                            disable_launch_checking: if is_portable {
                                                self.export_disable_launch_checking
                                            } else {
                                                true
                                            },
                                            excluded_paths,
                                            extra_included_paths,
                                        });
                                    }
                                    if ui.button(self.t("common.cancel")).clicked() {
                                        open = false;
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
                if !open || trigger_export.is_some() {
                    self.export_tree_key = None;
                }
                self.show_export_modal = open;
                if let Some(opts) = trigger_export {
                    self.show_export_modal = false;
                    self.start_instance_export(inst.instance_id, opts, ctx);
                }
            }
        }

        // 1c. Mod / Content / Modpack Version Picker In-App Modal (Step 1: select file version)
        if self.version_picker_open {
            let mut open = self.version_picker_open;
            let mut chosen: Option<ModVersionChoice> = None;
            let mut filter_changed = false;
            let title = format!("Select Version - {}", self.version_picker_title);

            let beta_lbl = self.t("content.channel.beta").to_string();
            let alpha_lbl = self.t("content.channel.alpha").to_string();
            let open_web_lbl = self.t("content.open_web").to_string();
            let cancel_lbl = self.t("common.cancel").to_string();

            let mut all_mc_versions: Vec<String> = vec!["all".to_string()];
            if let Some(inst) = self.selected_instance() {
                if !all_mc_versions.contains(&inst.version_id) {
                    all_mc_versions.push(inst.version_id.clone());
                }
            }
            for item in &self.version_picker_items {
                for gv in &item.game_versions {
                    if !all_mc_versions.contains(gv) {
                        all_mc_versions.push(gv.clone());
                    }
                }
            }

            let filtered_items: Vec<ModVersionChoice> =
                self.filtered_mod_versions().into_iter().cloned().collect();

            let notice = self.modal_notice_for("mcw_modal_version_picker");
            let (keep_open, dismiss_notice) = render_in_app_modal(
                ctx,
                "mcw_modal_version_picker",
                &title,
                [760.0, 560.0],
                [520.0, 380.0],
                p,
                notice.as_ref(),
                |ui| {
                    // Header: Thumbnail + Mod Title + Open on Web
                    ui.horizontal(|ui| {
                        self.render_thumbnail(ui, self.version_picker_icon.as_deref(), 44.0);
                        ui.add_space(8.0);
                        let web_reserve = if self.version_picker_website_url.is_some() {
                            126.0
                        } else {
                            12.0
                        };
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - web_reserve).max(160.0));
                            ui.label(
                                RichText::new(&self.version_picker_title)
                                    .strong()
                                    .size(15.5)
                                    .color(p.text),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(if self.version_picker_is_pack {
                                        "Choose a modpack version to download and install."
                                    } else if self.version_picker_global_mode {
                                        "Select a file version first, then click Install to pick or create a matching instance."
                                    } else {
                                        "Filter and select a compatible file version to install."
                                    })
                                    .size(11.5)
                                    .color(p.text_muted),
                                )
                                .wrap(),
                            );
                        });
                        if let Some(ref web_url) = self.version_picker_website_url {
                            let url_clone = web_url.clone();
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button(&open_web_lbl).clicked() {
                                    open_external(&url_clone);
                                }
                            });
                        }
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);

                    // Row 1: Release channels + auto-sized MC Version & Loader dropdowns (wrapped safely)
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .checkbox(&mut self.version_picker_include_beta, &beta_lbl)
                            .changed()
                        {
                            filter_changed = true;
                        }
                        if ui
                            .checkbox(&mut self.version_picker_include_alpha, &alpha_lbl)
                            .changed()
                        {
                            filter_changed = true;
                        }
                        ui.separator();
                        ui.label("MC Version:");
                        let mc_disp = if self.version_picker_mc_filter == "all" {
                            "All Versions".to_string()
                        } else {
                            self.version_picker_mc_filter.clone()
                        };
                        let mc_w = auto_combo_width(ui, &mc_disp, 80.0, 145.0);
                        egui::ComboBox::from_id_salt("mod_vp_mc_filter_combo")
                            .selected_text(&mc_disp)
                            .width(mc_w)
                            .truncate()
                            .show_ui(ui, |ui| {
                                for gv in &all_mc_versions {
                                    let disp = if gv == "all" {
                                        "All Versions".to_string()
                                    } else {
                                        gv.clone()
                                    };
                                    if ui
                                        .selectable_value(
                                            &mut self.version_picker_mc_filter,
                                            gv.clone(),
                                            disp,
                                        )
                                        .changed()
                                    {
                                        filter_changed = true;
                                    }
                                }
                            });
                        ui.label("Loader:");
                        let loader_disp = display_loader_name(&self.version_picker_loader_filter);
                        let loader_w = auto_combo_width(ui, &loader_disp, 84.0, 130.0);
                        egui::ComboBox::from_id_salt("mod_vp_loader_filter_combo")
                            .selected_text(&loader_disp)
                            .width(loader_w)
                            .truncate()
                            .show_ui(ui, |ui| {
                                for l in ["all", "fabric", "forge", "neoforge", "quilt"] {
                                    if ui
                                        .selectable_value(
                                            &mut self.version_picker_loader_filter,
                                            l.to_string(),
                                            display_loader_name(l),
                                        )
                                        .changed()
                                    {
                                        filter_changed = true;
                                    }
                                }
                            });
                        ui.label(
                            RichText::new(format!("({} available)", filtered_items.len()))
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    });

                    ui.add_space(6.0);

                    if self.version_picker_loading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new("Loading versions...").color(p.accent));
                        });
                    } else if let Some(ref err) = self.version_picker_error {
                        ui.label(RichText::new(format!("Error: {err}")).color(p.danger));
                    } else if filtered_items.is_empty() {
                        ui.label(
                            RichText::new(
                                "No versions match the current filters. Try enabling Beta/Alpha or switching MC Version / Loader to 'all'.",
                            )
                            .color(p.warning),
                        );
                    } else {
                        // Row 2: Responsive Auto-Sized Selected Version Dropdown (bounded within modal width)
                        let selected_item = filtered_items
                            .iter()
                            .find(|v| v.id == self.version_picker_selected_id)
                            .or_else(|| filtered_items.first());
                        let selected_label = selected_item
                            .map(|item| {
                                let badge = match item.channel {
                                    ModpackChannel::Release => "[R]",
                                    ModpackChannel::Beta => "[B]",
                                    ModpackChannel::Alpha => "[A]",
                                };
                                let gvs = item
                                    .game_versions
                                    .iter()
                                    .take(3)
                                    .cloned()
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                let loaders = item
                                    .loaders
                                    .iter()
                                    .map(|l| display_loader_name(l))
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                if loaders.is_empty() {
                                    format!(
                                        "{badge} {} ({}) · MC {} · {}",
                                        item.title,
                                        item.version_number,
                                        gvs,
                                        format_bytes(item.file_size)
                                    )
                                } else {
                                    format!(
                                        "{badge} {} ({}) · {} · MC {} · {}",
                                        item.title,
                                        item.version_number,
                                        loaders,
                                        gvs,
                                        format_bytes(item.file_size)
                                    )
                                }
                            })
                            .unwrap_or_else(|| "Select version...".to_string());

                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Selected Version:").strong());
                            let max_combo_w = (ui.available_width() - 12.0).clamp(160.0, 560.0);
                            let combo_w = auto_combo_width(ui, &selected_label, 180.0, max_combo_w);
                            egui::ComboBox::from_id_salt("mod_version_picker_combo")
                                .selected_text(&selected_label)
                                .width(combo_w)
                                .truncate()
                                .show_ui(ui, |ui| {
                                    for item in &filtered_items {
                                        let badge = match item.channel {
                                            ModpackChannel::Release => "[R]",
                                            ModpackChannel::Beta => "[B]",
                                            ModpackChannel::Alpha => "[A]",
                                        };
                                        let gvs = item
                                            .game_versions
                                            .iter()
                                            .take(3)
                                            .cloned()
                                            .collect::<Vec<_>>()
                                            .join(", ");
                                        let loaders = item
                                            .loaders
                                            .iter()
                                            .map(|l| display_loader_name(l))
                                            .collect::<Vec<_>>()
                                            .join(", ");
                                        let text = if loaders.is_empty() {
                                            format!(
                                                "{badge} {} ({}) · MC {} · {}",
                                                item.title,
                                                item.version_number,
                                                gvs,
                                                format_bytes(item.file_size)
                                            )
                                        } else {
                                            format!(
                                                "{badge} {} ({}) · {} · MC {} · {}",
                                                item.title,
                                                item.version_number,
                                                loaders,
                                                gvs,
                                                format_bytes(item.file_size)
                                            )
                                        };
                                        ui.selectable_value(
                                            &mut self.version_picker_selected_id,
                                            item.id.clone(),
                                            text,
                                        );
                                    }
                                });
                        });

                        ui.add_space(6.0);

                        // Footer Buttons + Scrollable list of versions
                        egui::TopBottomPanel::bottom("mod_vp_footer_panel")
                            .frame(
                                Frame::new()
                                    .fill(p.canvas)
                                    .inner_margin(egui::Margin::symmetric(0, 6)),
                            )
                            .show_inside(ui, |ui| {
                                ui.separator();
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    let install_btn = Button::new(
                                        RichText::new("Install Selected Version")
                                            .color(p.accent_text)
                                            .strong(),
                                    )
                                    .fill(p.accent);
                                    if ui
                                        .add_enabled(selected_item.is_some(), install_btn)
                                        .clicked()
                                    {
                                        if let Some(sel) = selected_item {
                                            chosen = Some(sel.clone());
                                        }
                                    }
                                    if ui.button(&cancel_lbl).clicked() {
                                        open = false;
                                    }
                                });
                            });

                        ScrollArea::vertical()
                            .id_salt("version_picker_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let inner_card_w = (ui.available_width() - 14.0).max(220.0);
                                for item in &filtered_items {
                                    let is_selected = item.id == self.version_picker_selected_id;
                                    let badge = match item.channel {
                                        ModpackChannel::Release => "[R]",
                                        ModpackChannel::Beta => "[B]",
                                        ModpackChannel::Alpha => "[A]",
                                    };
                                    let badge_col = match item.channel {
                                        ModpackChannel::Release => p.accent,
                                        ModpackChannel::Beta => p.warning,
                                        ModpackChannel::Alpha => p.danger,
                                    };
                                    Frame::new()
                                        .fill(p.elevated)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if is_selected { p.accent } else { p.border },
                                        ))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(egui::Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(inner_card_w);
                                            ui.horizontal(|ui| {
                                                let text_max_w = (inner_card_w - 104.0).max(140.0);
                                                ui.vertical(|ui| {
                                                    ui.set_max_width(text_max_w);
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.label(
                                                            RichText::new(badge)
                                                                .monospace()
                                                                .strong()
                                                                .size(11.0)
                                                                .color(badge_col),
                                                        );
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&item.title).strong(),
                                                            )
                                                            .wrap(),
                                                        );
                                                    });
                                                    let gvs = item
                                                        .game_versions
                                                        .iter()
                                                        .take(4)
                                                        .cloned()
                                                        .collect::<Vec<_>>()
                                                        .join(", ");
                                                    let loaders = item
                                                        .loaders
                                                        .iter()
                                                        .map(|l| display_loader_name(l))
                                                        .collect::<Vec<_>>()
                                                        .join(", ");
                                                    let meta = if loaders.is_empty() {
                                                        format!(
                                                            "{} · MC {} · {}",
                                                            item.version_number,
                                                            gvs,
                                                            format_bytes(item.file_size)
                                                        )
                                                    } else {
                                                        format!(
                                                            "{} · {} · MC {} · {}",
                                                            item.version_number,
                                                            loaders,
                                                            gvs,
                                                            format_bytes(item.file_size)
                                                        )
                                                    };
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(meta)
                                                                .monospace()
                                                                .size(10.5)
                                                                .color(p.text_muted),
                                                        )
                                                        .wrap(),
                                                    );
                                                });
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        let btn = Button::new(
                                                            RichText::new("Install")
                                                                .color(p.accent_text)
                                                                .strong(),
                                                        )
                                                        .fill(p.accent);
                                                        if ui.add(btn).clicked() {
                                                            chosen = Some(item.clone());
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                    ui.add_space(4.0);
                                }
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
            self.version_picker_open = open;
            if filter_changed {
                self.sync_mod_version_picker_selection();
            }
            if let Some(choice) = chosen {
                self.version_picker_open = false;
                if self.version_picker_is_pack {
                    let slug = self
                        .version_picker_key
                        .strip_prefix("mr:")
                        .unwrap_or(&self.version_picker_key)
                        .to_string();
                    let title = self.version_picker_title.clone();
                    self.start_modrinth_pack_install(slug, title, Some(choice.id), ctx);
                } else if self.version_picker_global_mode {
                    self.open_install_target_dialog(choice, ctx);
                } else {
                    self.start_direct_mod_file_install(choice, ctx);
                }
            } else if !self.version_picker_open {
                self.clear_remote_thumbs_if_idle();
            }
        }

        // 2. Rename Instance In-App Modal (Centered)
        if self.show_rename_modal {
            if let Some(inst) = self.selected_instance().cloned() {
                let mut open = self.show_rename_modal;
                let notice = self.modal_notice_for("mcw_modal_rename_instance");
                let (keep_open, dismiss_notice) = render_in_app_modal(
                    ctx,
                    "mcw_modal_rename_instance",
                    &format!("Rename Instance - {}", inst.name),
                    [440.0, 200.0],
                    [360.0, 170.0],
                    p,
                    notice.as_ref(),
                    |ui| {
                        ui.label(format!("New name for '{}':", inst.name));
                        let enter =
                            submitted_on_enter(&ui.text_edit_singleline(&mut self.rename_input));
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let ren_btn = Button::new(
                                RichText::new(self.t("instance.rename"))
                                    .color(p.accent_text)
                                    .strong(),
                            )
                            .fill(p.accent);
                            if ui.add(ren_btn).clicked() || enter {
                                let store = InstanceStore::new(&self.paths);
                                match store.rename_instance(&inst.instance_id, &self.rename_input) {
                                    Ok(updated) => {
                                        self.selected_instance_id = Some(updated.instance_id);
                                        open = false;
                                        self.reload_instances();
                                        self.notice_banner = Some((
                                            format!("Renamed instance to '{}'.", updated.name),
                                            false,
                                        ));
                                    }
                                    Err(e) => {
                                        self.notice_banner =
                                            Some((format!("Rename failed: {e}"), true));
                                    }
                                }
                            }
                            if ui.button(self.t("common.cancel")).clicked() {
                                open = false;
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
                self.show_rename_modal = open;
            }
        }

        // 2a. Edit Group & Tags In-App Modal (Centered, opened from Actions -> Edit Group & Tags...)
        if self.show_group_tags_modal {
            if let Some(inst) = self.selected_instance().cloned() {
                let mut open = self.show_group_tags_modal;
                let notice = self.modal_notice_for("mcw_modal_edit_group_tags");
                let (keep_open, dismiss_notice) = render_in_app_modal(
                    ctx,
                    "mcw_modal_edit_group_tags",
                    &format!("Edit Group & Tags - {}", inst.name),
                    [480.0, 260.0],
                    [380.0, 220.0],
                    p,
                    notice.as_ref(),
                    |ui| {
                        ui.label(
                            RichText::new(format!("Group & Tags for '{}'", inst.name))
                                .strong()
                                .size(14.0),
                        );
                        ui.add_space(8.0);
                        ui.label(RichText::new("Group:").color(p.text_muted));
                        let enter_group = submitted_on_enter(
                            &ui.add(
                                TextEdit::singleline(&mut self.edit_group_input)
                                    .hint_text("e.g. Survival, Modded")
                                    .desired_width(ui.available_width()),
                            ),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("Tags (comma-separated):").color(p.text_muted));
                        let enter_tags = submitted_on_enter(
                            &ui.add(
                                TextEdit::singleline(&mut self.edit_tags_input)
                                    .hint_text("e.g. RPG, Tech, 1.21")
                                    .desired_width(ui.available_width()),
                            ),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            let save_btn = Button::new(
                                RichText::new("Save Group & Tags")
                                    .color(p.accent_text)
                                    .strong(),
                            )
                            .fill(p.accent);
                            if ui.add(save_btn).clicked() || enter_group || enter_tags {
                                let store = InstanceStore::new(&self.paths);
                                match store.set_library_metadata(
                                    &inst.instance_id,
                                    None,
                                    Some(&self.edit_group_input),
                                    Some(&self.edit_tags_input),
                                ) {
                                    Ok(_) => {
                                        open = false;
                                        self.reload_instances();
                                        self.notice_banner = Some((
                                            "Updated instance group and tags.".to_string(),
                                            false,
                                        ));
                                    }
                                    Err(e) => {
                                        self.notice_banner =
                                            Some((format!("Failed to update tags: {e}"), true));
                                    }
                                }
                            }
                            if ui.button(self.t("common.cancel")).clicked() {
                                open = false;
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
                self.show_group_tags_modal = open;
            }
        }

        // 2b. Clone / Duplicate Instance In-App Modal (Centered)
        if self.show_clone_modal {
            if let Some(inst) = self.selected_instance().cloned() {
                let mut open = self.show_clone_modal;
                let clone_title = self.t("workspace.clone.title").to_string();
                let include_saves_lbl = self.t("workspace.clone.include_saves").to_string();
                let clone_act_lbl = self.t("workspace.clone.action").to_string();
                let cancel_lbl = self.t("common.cancel").to_string();
                let notice = self.modal_notice_for("mcw_modal_clone_instance");
                let (keep_open, dismiss_notice) = render_in_app_modal(
                    ctx,
                    "mcw_modal_clone_instance",
                    &format!("{clone_title} - {}", inst.name),
                    [460.0, 235.0],
                    [360.0, 200.0],
                    p,
                    notice.as_ref(),
                    |ui| {
                        ui.label(format!("New cloned instance name (from '{}'):", inst.name));
                        let enter = submitted_on_enter(
                            &ui.text_edit_singleline(&mut self.clone_name_input),
                        );
                        ui.add_space(6.0);
                        ui.checkbox(&mut self.clone_include_saves, &include_saves_lbl);
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let act_btn = Button::new(
                                RichText::new(&clone_act_lbl).color(p.accent_text).strong(),
                            )
                            .fill(p.accent);
                            if ui.add(act_btn).clicked() || enter {
                                let store = InstanceStore::new(&self.paths);
                                match store.clone_instance(
                                    &inst.instance_id,
                                    &self.clone_name_input,
                                    self.clone_include_saves,
                                ) {
                                    Ok(cloned) => {
                                        self.selected_instance_id = Some(cloned.instance_id);
                                        open = false;
                                        self.reload_instances();
                                        self.notice_banner = Some((
                                            format!("Cloned instance to '{}'.", cloned.name),
                                            false,
                                        ));
                                    }
                                    Err(e) => {
                                        self.notice_banner =
                                            Some((format!("Clone failed: {e}"), true));
                                    }
                                }
                            }
                            if ui.button(&cancel_lbl).clicked() {
                                open = false;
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
                self.show_clone_modal = open;
            }
        }

        // 3. Delete Instance Confirmation In-App Modal (Centered, Data Safety Gate)
        if self.show_delete_modal {
            if let Some(inst) = self.selected_instance().cloned() {
                let mut open = self.show_delete_modal;
                let notice = self.modal_notice_for("mcw_modal_delete_instance");
                let (keep_open, dismiss_notice) = render_in_app_modal(
                    ctx,
                    "mcw_modal_delete_instance",
                    &format!("Delete Instance - {}", inst.name),
                    [480.0, 225.0],
                    [380.0, 190.0],
                    p,
                    notice.as_ref(),
                    |ui| {
                        ui.label(
                            RichText::new(format!("Permanently delete '{}'?", inst.name))
                                .strong()
                                .color(p.danger),
                        );
                        ui.add(
                            egui::Label::new(
                                "This will permanently delete the instance folder including all saves, mods, and configs inside .minecraft/.",
                            )
                            .wrap(),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            let confirm_btn = Button::new(
                                RichText::new("Delete Permanently")
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(p.danger);
                            if ui.add(confirm_btn).clicked() {
                                let store = InstanceStore::new(&self.paths);
                                match store.delete_instance(&inst.instance_id) {
                                    Ok(()) => {
                                        open = false;
                                        self.selected_instance_id = None;
                                        self.reload_instances();
                                        self.notice_banner = Some((
                                            format!("Deleted instance '{}'.", inst.name),
                                            false,
                                        ));
                                    }
                                    Err(e) => {
                                        open = false;
                                        self.notice_banner =
                                            Some((format!("Delete failed: {e}"), true));
                                    }
                                }
                            }
                            if ui.button(self.t("common.cancel")).clicked() {
                                open = false;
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
                self.show_delete_modal = open;
            }
        }

        // 4. Account Manager In-App Modal (Centered)
        if self.show_account_modal {
            let mut open = self.show_account_modal;
            let notice = self.modal_notice_for("mcw_modal_accounts");
            let (keep_open, dismiss_notice) = render_in_app_modal(
                ctx,
                "mcw_modal_accounts",
                "Accounts",
                [560.0, 480.0],
                [400.0, 340.0],
                p,
                notice.as_ref(),
                |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        ui.label(RichText::new("Saved Accounts").strong());
                        ui.add_space(4.0);

                        if self.accounts.is_empty() {
                            ui.label(RichText::new("No accounts added yet.").color(p.text_muted));
                        } else {
                            let mut set_active: Option<StoredAccount> = None;
                            let mut remove_uuid: Option<String> = None;
                            let mut next_pending_remove = self.pending_remove_account_uuid.clone();
                            for acc in &self.accounts {
                                ui.horizontal(|ui| {
                                    self.render_account_avatar(ui, &acc.uuid, 22.0);
                                    let badge = if acc.account_type == AccountSource::Microsoft {
                                        "MSA"
                                    } else {
                                        "Offline"
                                    };
                                    let prefix = if acc.active { "● " } else { "○ " };
                                    if ui
                                        .selectable_label(
                                            acc.active,
                                            format!("{prefix}{} ({badge})", acc.username),
                                        )
                                        .clicked()
                                    {
                                        set_active = Some(acc.clone());
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if next_pending_remove.as_deref()
                                            == Some(acc.uuid.as_str())
                                        {
                                            if ui.small_button("Cancel").clicked() {
                                                next_pending_remove = None;
                                            }
                                            if ui
                                                .add(
                                                    Button::new(
                                                        RichText::new(
                                                            self.t("accounts.confirm_remove"),
                                                        )
                                                        .color(Color32::WHITE)
                                                        .strong(),
                                                    )
                                                    .fill(p.danger)
                                                    .small(),
                                                )
                                                .clicked()
                                            {
                                                remove_uuid = Some(acc.uuid.clone());
                                                next_pending_remove = None;
                                            }
                                        } else if ui
                                            .button(RichText::new("Remove").color(p.danger))
                                            .clicked()
                                        {
                                            next_pending_remove = Some(acc.uuid.clone());
                                        }
                                    });
                                });
                            }
                            self.pending_remove_account_uuid = next_pending_remove;
                            if let Some(acc) = set_active {
                                let _ = AccountStore::new(&self.paths).upsert(acc, true);
                                self.reload_accounts();
                            }
                            if let Some(uuid) = remove_uuid {
                                let _ = AccountStore::new(&self.paths).remove(&uuid);
                                self.reload_accounts();
                            }
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.label(RichText::new("Microsoft Account").strong());
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Browser (PKCE) always asks which Microsoft account to use.",
                                )
                                .size(11.5)
                                .color(p.text_muted),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            let pkce_btn = Button::new(
                                RichText::new(self.t("accounts.sign_in_browser"))
                                    .color(p.accent_text)
                                    .strong(),
                            )
                            .fill(p.accent);
                            if ui
                                .add_enabled(!self.ms_login_in_progress, pkce_btn)
                                .on_hover_text("Opens your browser with Microsoft OAuth (PKCE)")
                                .clicked()
                            {
                                self.start_microsoft_login(true, ctx);
                            }
                            if self.ms_login_in_progress && self.ms_login_mode == Some("pkce") {
                                let cancel_btn =
                                    Button::new(RichText::new("Cancel").color(p.danger))
                                        .stroke(Stroke::new(1.0_f32, p.danger));
                                if ui.add(cancel_btn).clicked() {
                                    self.cancel_microsoft_login();
                                }
                            }

                            if ui
                                .add_enabled(
                                    !self.ms_login_in_progress,
                                    Button::new(self.t("accounts.sign_in_code")),
                                )
                                .on_hover_text("Uses Microsoft Device Code flow + QR code")
                                .clicked()
                            {
                                self.start_microsoft_login(false, ctx);
                            }
                            if self.ms_login_in_progress
                                && self.ms_login_mode == Some("device_code")
                            {
                                let cancel_btn =
                                    Button::new(RichText::new("Cancel").color(p.danger))
                                        .stroke(Stroke::new(1.0_f32, p.danger));
                                if ui.add(cancel_btn).clicked() {
                                    self.cancel_microsoft_login();
                                }
                            }
                        });

                        if self.ms_login_in_progress && self.ms_login_mode == Some("pkce") {
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Waiting for Microsoft sign-in in your browser (listening on localhost:8400)...",
                                    )
                                    .size(11.5)
                                    .color(p.accent),
                                )
                                .wrap(),
                            );
                        }

                        if let Some(dc) = self.ms_device_code.clone() {
                            let qr_tex = self.ms_qr_texture_handle(&dc.verification_uri, ctx);
                            ui.add_space(6.0);
                            Frame::new()
                                .fill(p.elevated)
                                .stroke(Stroke::new(1.0_f32, p.accent))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(egui::Margin::same(12))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        if let Some(ref tex) = qr_tex {
                                            ui.vertical(|ui| {
                                                ui.add(
                                                    egui::Image::new(tex)
                                                        .fit_to_exact_size(Vec2::splat(108.0))
                                                        .corner_radius(CornerRadius::same(6)),
                                                );
                                                ui.label(
                                                    RichText::new("Scan with phone")
                                                        .size(10.5)
                                                        .color(p.text_muted),
                                                );
                                            });
                                            ui.add_space(10.0);
                                        }
                                        ui.vertical(|ui| {
                                            ui.label("Enter this code in your browser:");
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    RichText::new(&dc.user_code)
                                                        .monospace()
                                                        .size(18.0)
                                                        .strong()
                                                        .color(p.accent),
                                                );
                                                if ui.button("Copy Code").clicked() {
                                                    ui.ctx().copy_text(dc.user_code.clone());
                                                }
                                                if ui.button("Copy URL (for InPrivate)").clicked() {
                                                    ui.ctx()
                                                        .copy_text(dc.verification_uri.clone());
                                                }
                                            });
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&dc.verification_uri)
                                                        .monospace()
                                                        .size(11.0)
                                                        .color(p.text_muted),
                                                )
                                                .wrap(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(
                                                        "Tip: Microsoft Device Login reuses your active browser session. To pick a different account, paste the URL into an InPrivate/Incognito window or use Browser (PKCE).",
                                                    )
                                                    .size(11.0)
                                                    .color(p.text_muted),
                                                )
                                                .wrap(),
                                            );
                                        });
                                    });
                                });
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.label(RichText::new("Add Offline Account").strong());
                        ui.horizontal_wrapped(|ui| {
                            let te = ui.add(
                                TextEdit::singleline(&mut self.offline_username_input)
                                    .hint_text("Username")
                                    .desired_width(220.0),
                            );
                            let enter = submitted_on_enter(&te);
                            if ui.button(self.t("accounts.add_offline")).clicked() || enter {
                                match OfflineAuth::authenticate(&self.offline_username_input) {
                                    Ok(auth) => {
                                        let stored = StoredAccount {
                                            uuid: auth.uuid,
                                            username: auth.player_name,
                                            account_type: AccountSource::Offline,
                                            skin_url: None,
                                            active: true,
                                        };
                                        let _ = AccountStore::new(&self.paths).upsert(stored, true);
                                        self.offline_username_input.clear();
                                        self.reload_accounts();
                                    }
                                    Err(e) => {
                                        self.notice_banner = Some((e.to_string(), true));
                                    }
                                }
                            }
                        });

                        ui.add_space(10.0);
                        let mut open_skins_clicked = false;
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Manage Skins & Capes...").clicked() {
                                open_skins_clicked = true;
                            }
                            if ui.button(self.t("common.close")).clicked() {
                                open = false;
                            }
                        });
                        if open_skins_clicked {
                            self.open_skin_manager(ctx);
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
            if !open {
                if self.ms_login_in_progress {
                    self.cancel_microsoft_login();
                }
                if self.notice_banner_scope == Some("mcw_modal_accounts") {
                    self.notice_banner = None;
                    self.notice_banner_scope = None;
                }
                self.pending_remove_account_uuid = None;
                self.show_account_modal = false;
            }
        }

        // 4b. 3D Skin & Cape Manager In-App Modal (Centered)
        if self.show_skin_manager_modal {
            self.refresh_skin_preview_texture(ctx);
            let mut open = self.show_skin_manager_modal;
            let notice = self.modal_notice_for("mcw_modal_skin_manager");
            let active_account = self.active_account().cloned();
            let active_is_msa = active_account
                .as_ref()
                .is_some_and(|a| a.account_type == AccountSource::Microsoft);
            let active_label = active_account
                .as_ref()
                .map(|a| {
                    let kind = if a.account_type == AccountSource::Microsoft {
                        "Microsoft"
                    } else {
                        "Offline"
                    };
                    format!("{} ({kind})", a.username)
                })
                .unwrap_or_else(|| "None".to_string());

            let mut do_import = false;
            let mut do_refresh = false;
            let mut do_apply = false;
            let mut select_local: Option<std::path::PathBuf> = None;
            let mut delete_local: Option<String> = None;
            let mut reset_to_active = false;
            let mut cape_changed_to: Option<String> = None;

            let (keep_open, dismiss_notice) = render_in_app_modal(
                ctx,
                "mcw_modal_skin_manager",
                "3D Skin & Cape Manager",
                [760.0, 540.0],
                [520.0, 400.0],
                p,
                notice.as_ref(),
                |ui| {
                    ui.columns(2, |cols| {
                        // Left Column: Interactive 3D Character Viewport
                        let left = &mut cols[0];
                        left.vertical_centered(|ui| {
                            Frame::new()
                                .fill(p.elevated)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    let preview_sz = Vec2::new(220.0, 310.0);
                                    if let Some(ref tex) = self.skin_preview_texture {
                                        let resp = ui.add(
                                            egui::Image::new(tex)
                                                .fit_to_exact_size(preview_sz)
                                                .sense(egui::Sense::drag()),
                                        );
                                        if resp.dragged() {
                                            let delta = resp.drag_delta();
                                            self.skin_yaw += delta.x * 0.015;
                                            self.skin_pitch =
                                                (self.skin_pitch + delta.y * 0.012)
                                                    .clamp(-1.2, 1.2);
                                            self.skin_preview_dirty = true;
                                        }
                                    } else {
                                        ui.allocate_space(preview_sz);
                                    }
                                });
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Drag preview to rotate 3D model")
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .checkbox(&mut self.skin_show_overlay, "Show Outer Layer")
                                    .changed()
                                {
                                    self.skin_preview_dirty = true;
                                }
                                if ui.button("Reset View").clicked() {
                                    self.skin_yaw = 0.38;
                                    self.skin_pitch = 0.12;
                                    self.skin_preview_dirty = true;
                                }
                            });
                        });

                        // Right Column: Model Variant, Capes & Local Skins Library
                        let right = &mut cols[1];
                        right.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Active Account:").strong());
                                ui.label(RichText::new(&active_label).color(p.accent));
                            });
                            if !active_is_msa {
                                ui.label(
                                    RichText::new(
                                        "Offline accounts can manage & preview local skins. Sign in with Microsoft to upload skins and equip Mojang capes.",
                                    )
                                    .size(11.0)
                                    .color(p.text_muted),
                                );
                            }

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Model Variant:").strong());
                                let cur_model = if self.skin_variant_slim {
                                    "Slim (Alex - 3px)"
                                } else {
                                    "Classic (Steve - 4px)"
                                };
                                egui::ComboBox::from_id_salt("skin_mgr_variant_combo")
                                    .selected_text(cur_model)
                                    .width(200.0)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                !self.skin_variant_slim,
                                                "Classic (Steve - 4px)",
                                            )
                                            .clicked()
                                        {
                                            self.skin_variant_slim = false;
                                            self.skin_preview_dirty = true;
                                        }
                                        if ui
                                            .selectable_label(
                                                self.skin_variant_slim,
                                                "Slim (Alex - 3px)",
                                            )
                                            .clicked()
                                        {
                                            self.skin_variant_slim = true;
                                            self.skin_preview_dirty = true;
                                        }
                                    });
                            });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Mojang Cape:").strong());
                                let selected_cape_label = if self.selected_cape_id.is_empty() {
                                    "None (Hidden)".to_string()
                                } else {
                                    self.skin_profile_capes
                                        .iter()
                                        .find(|c| c.id == self.selected_cape_id)
                                        .map(|c| {
                                            if c.alias.is_empty() {
                                                c.id.clone()
                                            } else {
                                                c.alias.clone()
                                            }
                                        })
                                        .unwrap_or_else(|| self.selected_cape_id.clone())
                                };
                                ui.add_enabled_ui(active_is_msa && !self.skin_busy, |ui| {
                                    egui::ComboBox::from_id_salt("skin_mgr_cape_combo")
                                        .selected_text(selected_cape_label)
                                        .width(200.0)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_label(
                                                    self.selected_cape_id.is_empty(),
                                                    "None (Hidden)",
                                                )
                                                .clicked()
                                                && !self.selected_cape_id.is_empty()
                                            {
                                                self.selected_cape_id.clear();
                                                cape_changed_to = Some(String::new());
                                            }
                                            for cape in &self.skin_profile_capes {
                                                let lbl = if cape.alias.is_empty() {
                                                    cape.id.clone()
                                                } else {
                                                    cape.alias.clone()
                                                };
                                                let sel = self.selected_cape_id == cape.id;
                                                if ui.selectable_label(sel, lbl).clicked() && !sel {
                                                    self.selected_cape_id = cape.id.clone();
                                                    cape_changed_to = Some(cape.id.clone());
                                                }
                                            }
                                        });
                                });
                            });

                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Local Skins Library").strong());
                                if ui.button("Import Skin (.png)...").clicked() {
                                    do_import = true;
                                }
                                if active_is_msa
                                    && ui
                                        .add_enabled(!self.skin_busy, Button::new("Refresh Profile"))
                                        .clicked()
                                {
                                    do_refresh = true;
                                }
                            });
                            ui.add_space(4.0);

                            Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_min_height(185.0);
                                    ScrollArea::vertical()
                                        .id_salt("skin_library_scroll")
                                        .max_height(185.0)
                                        .show(ui, |ui| {
                                            if ui
                                                .selectable_label(
                                                    self.selected_skin_path.is_none(),
                                                    "Active / Default Account Skin",
                                                )
                                                .clicked()
                                            {
                                                reset_to_active = true;
                                            }
                                            if self.skin_library.is_empty() {
                                                ui.add_space(6.0);
                                                ui.label(
                                                    RichText::new(
                                                        "No saved PNGs in skins/ yet. Click Import or drag & drop a 64x64 / 64x32 PNG.",
                                                    )
                                                    .size(11.0)
                                                    .color(p.text_muted),
                                                );
                                            } else {
                                                for entry in &self.skin_library {
                                                    let is_sel = self.selected_skin_path.as_ref()
                                                        == Some(&entry.path);
                                                    ui.horizontal(|ui| {
                                                        if ui
                                                            .selectable_label(
                                                                is_sel,
                                                                &entry.display_name,
                                                            )
                                                            .clicked()
                                                        {
                                                            select_local = Some(entry.path.clone());
                                                        }
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if ui
                                                                    .small_button(
                                                                        RichText::new("Delete")
                                                                            .color(p.danger),
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    delete_local = Some(
                                                                        entry.file_name.clone(),
                                                                    );
                                                                }
                                                            },
                                                        );
                                                    });
                                                }
                                            }
                                        });
                                });

                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                let can_apply = active_is_msa
                                    && !self.skin_busy
                                    && self.skin_preview_png.is_some();
                                let apply_btn = Button::new(
                                    RichText::new("Apply to Microsoft Account")
                                        .color(p.accent_text)
                                        .strong(),
                                )
                                .fill(p.accent);
                                if ui.add_enabled(can_apply, apply_btn).clicked() {
                                    do_apply = true;
                                }
                                if self.skin_busy {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new("Syncing with Mojang...")
                                            .size(11.5)
                                            .color(p.accent),
                                    );
                                }
                                if ui.button(self.t("common.close")).clicked() {
                                    open = false;
                                }
                            });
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
            if let Some(cid) = cape_changed_to {
                self.preview_selected_cape_async(&cid, ctx);
            }
            if reset_to_active {
                self.open_skin_manager(ctx);
            }
            if let Some(path) = select_local {
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        self.selected_skin_path = Some(path);
                        self.skin_preview_png = Some(bytes);
                        self.skin_preview_dirty = true;
                    }
                    Err(e) => {
                        self.notice_banner = Some((format!("Failed to read skin PNG: {e}"), true));
                    }
                }
            }
            if let Some(fname) = delete_local {
                match AccountSkinManager::delete_library_skin(&self.paths.project_root, &fname) {
                    Ok(()) => {
                        if self
                            .selected_skin_path
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .and_then(|n| n.to_str())
                            == Some(fname.as_str())
                        {
                            self.selected_skin_path = None;
                        }
                        self.skin_library =
                            AccountSkinManager::list_library_skins(&self.paths.project_root);
                    }
                    Err(e) => {
                        self.notice_banner = Some((format!("Failed to delete skin: {e}"), true));
                    }
                }
            }
            if do_import {
                if let Some(chosen) = pick_file_dialog(
                    "Import Minecraft Skin (.png)",
                    "PNG Skin (*.png)|*.png|All Files (*.*)|*.*",
                ) {
                    match AccountSkinManager::import_library_skin(&self.paths.project_root, &chosen)
                    {
                        Ok(entry) => {
                            self.skin_library =
                                AccountSkinManager::list_library_skins(&self.paths.project_root);
                            if let Ok(bytes) = std::fs::read(&entry.path) {
                                self.selected_skin_path = Some(entry.path);
                                self.skin_preview_png = Some(bytes);
                                self.skin_preview_dirty = true;
                            }
                            self.notice_banner =
                                Some((format!("Imported skin '{}'.", entry.display_name), false));
                        }
                        Err(e) => {
                            self.notice_banner = Some((e.to_string(), true));
                        }
                    }
                }
            }
            if do_refresh {
                self.refresh_skin_profile_async(ctx);
            }
            if do_apply {
                self.apply_skin_and_cape_async(ctx);
            }
            if !open {
                self.show_skin_manager_modal = false;
            }
        }

        // 5. Restore Backup Confirmation In-App Modal (Centered)
        if let Some(backup_id) = self.pending_restore_backup_id.clone() {
            let mut open = true;
            let mut confirm_restore = false;
            let notice = self.modal_notice_for("mcw_modal_restore_backup");
            let (keep_open, dismiss_notice) = render_in_app_modal(
                ctx,
                "mcw_modal_restore_backup",
                &format!("Restore Backup - {backup_id}"),
                [480.0, 225.0],
                [380.0, 190.0],
                p,
                notice.as_ref(),
                |ui| {
                    ui.label(
                        RichText::new(format!("Restore backup '{backup_id}'?"))
                            .strong()
                            .color(p.warning),
                    );
                    ui.add(
                        egui::Label::new(
                            "Current .minecraft/ contents will be replaced using a safe staging & rollback swap (original data is preserved on rollback if restore fails).",
                        )
                        .wrap(),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let btn = Button::new(
                            RichText::new("Confirm Restore")
                                .color(p.accent_text)
                                .strong(),
                        )
                        .fill(p.accent);
                        if ui.add(btn).clicked() {
                            confirm_restore = true;
                            open = false;
                        }
                        if ui.button(self.t("common.cancel")).clicked() {
                            open = false;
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
            if !open {
                self.pending_restore_backup_id = None;
            }
            if confirm_restore {
                self.start_backup_restore(backup_id, ctx);
            }
        }

        // 5b. Delete World Confirmation In-App Modal (Centered, Data Safety Gate)
        if let Some((inst_id, folder_name)) = self.pending_delete_world.clone() {
            let mut open = true;
            let mut confirm_delete = false;
            let notice = self.modal_notice_for("mcw_modal_delete_world");
            let (keep_open, dismiss_notice) = render_in_app_modal(
                ctx,
                "mcw_modal_delete_world",
                &format!("Delete World - {folder_name}"),
                [460.0, 210.0],
                [360.0, 175.0],
                p,
                notice.as_ref(),
                |ui| {
                    ui.label(
                        RichText::new(format!("Permanently delete world '{folder_name}'?"))
                            .strong()
                            .color(p.danger),
                    );
                    ui.add(
                        egui::Label::new(
                            "This will permanently remove the world save folder from saves/.",
                        )
                        .wrap(),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let confirm_btn = Button::new(
                            RichText::new("Delete World").color(Color32::WHITE).strong(),
                        )
                        .fill(p.danger);
                        if ui.add(confirm_btn).clicked() {
                            confirm_delete = true;
                            open = false;
                        }
                        if ui.button(self.t("common.cancel")).clicked() {
                            open = false;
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
            if !open {
                self.pending_delete_world = None;
            }
            if confirm_delete {
                let mc_dir = self.paths.minecraft_dir(&inst_id);
                match WorldManager::delete_world(&mc_dir, &folder_name) {
                    Ok(()) => {
                        self.worlds_cache.remove(&inst_id);
                        self.load_worlds_async(&inst_id, ctx, true);
                        self.notice_banner =
                            Some((format!("Deleted world '{folder_name}'."), false));
                    }
                    Err(e) => {
                        self.notice_banner = Some((format!("Delete world failed: {e}"), true));
                    }
                }
            }
        }

        // 6. Launcher Settings In-App Centered Modal (moved to settings_modal.rs)
        self.render_launcher_settings_modal(ctx);

        // 7. Dedicated Per-Instance Manual Downloads Isolated OS Windows (CurseForge opt-out mods)
        let open_ids = self.open_manual_modals.clone();
        let open_manual_count = open_ids.len();
        let mut to_close: Vec<String> = Vec::new();
        let mut to_scan: Vec<String> = Vec::new();
        let mut launch_anyway_id: Option<String> = None;

        for (manual_idx, inst_id) in open_ids.into_iter().enumerate() {
            let inst_name = self
                .instances
                .iter()
                .find(|i| i.instance_id == inst_id)
                .map(|i| i.name.clone())
                .unwrap_or_else(|| inst_id.clone());
            let items = self
                .manual_downloads_cache
                .get(&inst_id)
                .cloned()
                .unwrap_or_default();
            let status_text = self.manual_scan_status.get(&inst_id).cloned();

            let mut win_open = true;
            let win_title = self.lang.tr_fmt(
                "manual_downloads.window_title",
                &[("name", &inst_name), ("count", &items.len().to_string())],
            );
            let inst_hdr = self
                .lang
                .tr_fmt("manual_downloads.instance_label", &[("name", &inst_name)]);
            let disabled_warn = self.t("manual_downloads.author_disabled").to_string();
            let instructions_lbl = self.t("manual_downloads.instructions").to_string();
            let folder_lbl = self.t("manual_downloads.folder_label").to_string();
            let browse_lbl = self.t("instance_defaults.java.browse").to_string();
            let scan_lbl = self.t("manual_downloads.scan_now").to_string();
            let auto_scan_lbl = self.t("manual_downloads.auto_scan").to_string();
            let watching_lbl = self.t("manual_downloads.watching").to_string();
            let open_next_5_lbl = self.t("manual_downloads.open_next_5").to_string();
            let open_mods_lbl = self.t("manual_downloads.open_mods_folder").to_string();
            let all_imported_lbl = self.t("manual_downloads.all_imported").to_string();
            let open_page_lbl = self.t("manual_downloads.open_page").to_string();
            let close_lbl = self.t("common.close").to_string();
            let launch_anyway_lbl = self.t("manual_downloads.launch_anyway").to_string();
            let launch_anyway_hint = self.t("manual_downloads.launch_anyway_hint").to_string();
            let notice = if manual_idx + 1 == open_manual_count {
                self.modal_notice_for("mcw_modal_manual_downloads")
            } else {
                None
            };

            let (keep_open, dismiss_notice) = render_in_app_modal(
                ctx,
                &format!("mcw_modal_manual_dl_{inst_id}"),
                &win_title,
                [700.0, 560.0],
                [480.0, 380.0],
                p,
                notice.as_ref(),
                |ui| {
                    egui::TopBottomPanel::bottom(egui::Id::new((
                        "manual_downloads_footer",
                        &inst_id,
                    )))
                    .frame(
                        Frame::new()
                            .fill(p.canvas)
                            .inner_margin(egui::Margin::symmetric(0, 8)),
                    )
                    .show_inside(ui, |ui| {
                        ui.separator();
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button(&close_lbl).clicked() {
                                to_close.push(inst_id.clone());
                                win_open = false;
                            }
                            if !items.is_empty() {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .button(RichText::new(&launch_anyway_lbl).color(p.warning))
                                        .on_hover_text(&launch_anyway_hint)
                                        .clicked()
                                    {
                                        launch_anyway_id = Some(inst_id.clone());
                                    }
                                });
                            }
                        });
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&inst_hdr).strong().size(13.5).color(p.accent));
                        ui.label(
                            RichText::new(format!("({inst_id})"))
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    });
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(RichText::new(&disabled_warn).strong().color(p.warning))
                            .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&instructions_lbl)
                                .size(11.5)
                                .color(p.text_muted),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(&folder_lbl);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let scan_btn =
                                Button::new(RichText::new(&scan_lbl).color(p.accent_text).strong())
                                    .fill(p.accent);
                            if ui.add(scan_btn).clicked() {
                                to_scan.push(inst_id.clone());
                            }
                            if ui.button(&browse_lbl).clicked() {
                                if let Some(dir) = pick_folder_dialog(&folder_lbl) {
                                    self.manual_downloads_dir_input = dir.display().to_string();
                                    to_scan.push(inst_id.clone());
                                }
                            }
                            let edit_w = ui.available_width().max(120.0);
                            if submitted_on_enter(
                                &ui.add(
                                    TextEdit::singleline(&mut self.manual_downloads_dir_input)
                                        .desired_width(edit_w),
                                ),
                            ) {
                                to_scan.push(inst_id.clone());
                            }
                        });
                    });

                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut self.manual_auto_scan, &auto_scan_lbl);
                        if self.manual_auto_scan && !items.is_empty() {
                            ui.label(
                                RichText::new(format!("- {watching_lbl}"))
                                    .size(11.0)
                                    .color(p.accent),
                            );
                        }
                    });
                    if let Some(ref status) = status_text {
                        ui.add(
                            egui::Label::new(RichText::new(status).size(11.5).color(p.text_muted))
                                .wrap(),
                        );
                    }

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(!items.is_empty(), Button::new(&open_next_5_lbl))
                            .clicked()
                        {
                            for item in items.iter().take(5) {
                                open_external(&item.website_url);
                            }
                        }
                        if ui.button(&open_mods_lbl).clicked() {
                            let mods_dir = self.paths.minecraft_dir(&inst_id).join("mods");
                            let _ = std::fs::create_dir_all(&mods_dir);
                            open_external(&mods_dir.display().to_string());
                        }
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);

                    if items.is_empty() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&all_imported_lbl).strong().color(p.accent),
                            )
                            .wrap(),
                        );
                    } else {
                        ScrollArea::vertical()
                            .id_salt(("manual_downloads_modal_scroll", &inst_id))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let row_w = (ui.available_width() - 4.0).max(200.0);
                                for item in &items {
                                    Frame::new()
                                        .fill(p.elevated)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(egui::Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(row_w);
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if ui.button(&open_page_lbl).clicked() {
                                                        open_external(&item.website_url);
                                                    }
                                                    ui.with_layout(
                                                        Layout::top_down(Align::LEFT),
                                                        |ui| {
                                                            ui.set_width(ui.available_width());
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(&item.file_name)
                                                                        .monospace()
                                                                        .strong(),
                                                                )
                                                                .wrap(),
                                                            );
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(format!(
                                                                        "Mod #{} - File #{}",
                                                                        item.mod_id, item.file_id
                                                                    ))
                                                                    .size(11.0)
                                                                    .color(p.text_muted),
                                                                )
                                                                .wrap(),
                                                            );
                                                        },
                                                    );
                                                },
                                            );
                                        });
                                    ui.add_space(4.0);
                                }
                            });
                    }
                },
            );
            if !keep_open {
                win_open = false;
            }
            if dismiss_notice {
                self.notice_banner = None;
            }

            if !win_open {
                to_close.push(inst_id);
            }
        }

        for id in to_scan {
            self.run_manual_downloads_scan(&id, true, ctx);
        }
        for id in to_close {
            self.open_manual_modals.retain(|open_id| open_id != &id);
        }
        if let Some(id) = launch_anyway_id {
            self.open_manual_modals.retain(|open_id| open_id != &id);
            self.selected_instance_id = Some(id);
            self.sync_selected_from_cache();
            self.start_launch(ctx);
        }

        self.render_install_target_dialog(ctx);
        self.render_duplicate_mod_modal(ctx);
        self.render_junk_cleanup_modal(ctx);
        self.render_storage_relocated_modal(ctx);
        self.render_screenshot_preview_modal(ctx);
        self.render_mod_cart_modal(ctx);
        self.render_universal_import_modal(ctx);
        self.render_color_picker_modal(ctx);
        self.render_gallery_preview_modal(ctx);
        self.render_tournament_source_modal(ctx);
        self.render_tournament_retirement_modals(ctx);
    }

    pub(crate) fn render_color_picker_modal(&mut self, ctx: &egui::Context) {
        if !self.show_color_picker_modal {
            return;
        }
        let p = self.palette;
        let mut open = self.show_color_picker_modal;
        let mut apply_clicked = false;
        let notice = self.modal_notice_for("mcw_modal_color_picker");

        let (keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_color_picker",
            "Pick Accent Color",
            [420.0, 490.0],
            [340.0, 390.0],
            p,
            notice.as_ref(),
            |ui| {
                let mut col = Color32::from_rgb(
                    self.color_picker_rgb[0],
                    self.color_picker_rgb[1],
                    self.color_picker_rgb[2],
                );
                if egui::color_picker::color_picker_color32(
                    ui,
                    &mut col,
                    egui::color_picker::Alpha::Opaque,
                ) {
                    self.color_picker_rgb = [col.r(), col.g(), col.b()];
                    self.color_picker_hex_input = format_hex_color(col);
                }

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let (swatch, _) =
                        ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
                    ui.painter().rect_filled(swatch, CornerRadius::same(6), col);
                    ui.painter().rect_stroke(
                        swatch,
                        CornerRadius::same(6),
                        Stroke::new(1.0_f32, p.border),
                        egui::StrokeKind::Middle,
                    );
                    ui.label(RichText::new("Hex (#RRGGBB):").strong());
                    let hex_resp = ui.add(
                        TextEdit::singleline(&mut self.color_picker_hex_input).desired_width(110.0),
                    );
                    if hex_resp.changed() {
                        if let Some(parsed) = parse_hex_color(&self.color_picker_hex_input) {
                            self.color_picker_rgb = [parsed.r(), parsed.g(), parsed.b()];
                        }
                    }
                    if submitted_on_enter(&hex_resp)
                        && parse_hex_color(&self.color_picker_hex_input).is_some()
                    {
                        apply_clicked = true;
                        open = false;
                    }
                });

                ui.add_space(8.0);
                ui.label(
                    RichText::new("Quick Presets:")
                        .size(11.5)
                        .color(p.text_muted),
                );
                ui.horizontal_wrapped(|ui| {
                    const PRESETS: &[(&str, [u8; 3])] = &[
                        ("#8B5CF6", [0x8B, 0x5C, 0xF6]),
                        ("#EC4899", [0xEC, 0x48, 0x99]),
                        ("#F97316", [0xF9, 0x73, 0x16]),
                        ("#EAB308", [0xEA, 0xB3, 0x08]),
                        ("#10B981", [0x10, 0xB9, 0x81]),
                        ("#06B6D4", [0x06, 0xB6, 0xD4]),
                        ("#3B82F6", [0x3B, 0x82, 0xF6]),
                        ("#EF4444", [0xEF, 0x44, 0x44]),
                    ];
                    for &(label, rgb) in PRESETS {
                        let pc = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::click());
                        ui.painter().rect_filled(r, CornerRadius::same(6), pc);
                        if resp
                            .on_hover_text(label)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.color_picker_rgb = rgb;
                            self.color_picker_hex_input = label.to_string();
                        }
                    }
                });

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let apply_btn =
                        Button::new(RichText::new("Apply").color(p.accent_text).strong())
                            .fill(p.accent);
                    if ui.add(apply_btn).clicked() {
                        apply_clicked = true;
                        open = false;
                    }
                    if ui.button(self.t("common.cancel")).clicked() {
                        open = false;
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
        self.show_color_picker_modal = open;

        if apply_clicked {
            let final_col = parse_hex_color(&self.color_picker_hex_input).unwrap_or_else(|| {
                Color32::from_rgb(
                    self.color_picker_rgb[0],
                    self.color_picker_rgb[1],
                    self.color_picker_rgb[2],
                )
            });
            let hex = format_hex_color(final_col);
            self.custom_accent_input = hex.clone();
            self.prefs.custom_accent_hex = hex;
            self.apply_current_theme(ctx);
            self.save_prefs();
        }
    }

    pub(crate) fn render_universal_import_modal(&mut self, ctx: &egui::Context) {
        if !self.show_universal_import_modal {
            return;
        }
        let p = self.palette;
        let mut open = self.show_universal_import_modal;
        let mut switched_kind: Option<ExternalLauncherKind> = None;
        let mut browse_clicked = false;
        let mut scan_clicked = false;
        let mut import_clicked = false;

        let selected_count = self
            .universal_import_items
            .iter()
            .filter(|i| self.universal_import_selected.contains(&i.id_key))
            .count();
        let can_import = selected_count > 0
            && !self.universal_import_scanning
            && !self.universal_import_importing;
        let notice = self.modal_notice_for("mcw_modal_universal_import");

        let (keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_universal_import",
            "Import from Other Launchers",
            [660.0, 520.0],
            [480.0, 380.0],
            p,
            notice.as_ref(),
            |ui| {
                egui::TopBottomPanel::bottom("mcw_universal_import_footer")
                    .frame(
                        Frame::new()
                            .fill(p.canvas)
                            .inner_margin(egui::Margin::symmetric(0, 8)),
                    )
                    .show_inside(ui, |ui| {
                        ui.separator();
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            let primary_lbl = if self.universal_import_importing {
                                "Importing...".to_string()
                            } else {
                                format!("Import Selected ({selected_count})")
                            };
                            let btn = Button::new(
                                RichText::new(primary_lbl).color(p.accent_text).strong(),
                            )
                            .fill(p.accent);
                            if ui.add_enabled(can_import, btn).clicked() {
                                import_clicked = true;
                            }
                            if ui.button(self.t("common.close")).clicked() {
                                open = false;
                            }
                        });
                    });

                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Safely copy instances, mods, worlds, resource packs, shaders, and notes into MCW Launcher without modifying the source launcher.",
                        )
                        .size(11.5)
                        .color(p.text_muted),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Source Launcher:").strong());
                    let mut picked_kind = self.universal_import_kind;
                    egui::ComboBox::from_id_salt("cb_universal_import_kind")
                        .selected_text(self.universal_import_kind.label())
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for kind in ExternalLauncherKind::ALL {
                                ui.selectable_value(&mut picked_kind, kind, kind.label());
                            }
                        });
                    if picked_kind != self.universal_import_kind {
                        switched_kind = Some(picked_kind);
                    }
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Folder:").strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let scan_btn = Button::new(
                            RichText::new(if self.universal_import_scanning {
                                "Scanning..."
                            } else {
                                "Scan"
                            })
                            .color(p.accent_text)
                            .strong(),
                        )
                        .fill(p.accent);
                        if ui
                            .add_enabled(
                                !self.universal_import_scanning && !self.universal_import_importing,
                                scan_btn,
                            )
                            .clicked()
                        {
                            scan_clicked = true;
                        }
                        if ui
                            .add_enabled(
                                !self.universal_import_folder_picking
                                    && !self.universal_import_importing,
                                Button::new("Browse..."),
                            )
                            .clicked()
                        {
                            browse_clicked = true;
                        }
                        let edit_w = ui.available_width().max(160.0);
                        if submitted_on_enter(
                            &ui.add(
                                TextEdit::singleline(&mut self.universal_import_path)
                                    .hint_text("Select launcher root or .minecraft folder...")
                                    .desired_width(edit_w),
                            ),
                        ) && !self.universal_import_scanning
                            && !self.universal_import_importing
                        {
                            scan_clicked = true;
                        }
                    });
                });

                if let Some(ref err) = self.universal_import_error {
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(err).color(p.danger)).wrap());
                }

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Discovered Instances ({})",
                            self.universal_import_items.len()
                        ))
                        .strong(),
                    );
                    if !self.universal_import_items.is_empty() {
                        if ui.small_button("Select All").clicked() {
                            self.universal_import_selected = self
                                .universal_import_items
                                .iter()
                                .map(|i| i.id_key.clone())
                                .collect();
                        }
                        if ui.small_button("Clear").clicked() {
                            self.universal_import_selected.clear();
                        }
                    }
                });
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .id_salt("universal_import_list_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.universal_import_scanning {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Scanning launcher directory...");
                            });
                            return;
                        }
                        if self.universal_import_items.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "No instances found yet. Choose a source launcher and click Scan (or Browse to its instances/profiles/.minecraft directory).",
                                    )
                                    .size(12.0)
                                    .color(p.text_muted),
                                )
                                .wrap(),
                            );
                            return;
                        }

                        for item in &self.universal_import_items {
                            let mut checked = self.universal_import_selected.contains(&item.id_key);
                            Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if checked { p.accent } else { p.border },
                                ))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.checkbox(&mut checked, "").changed() {
                                            if checked {
                                                self.universal_import_selected
                                                    .insert(item.id_key.clone());
                                            } else {
                                                self.universal_import_selected.remove(&item.id_key);
                                            }
                                        }
                                        ui.vertical(|ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(RichText::new(&item.name).strong());
                                                ui.label(
                                                    RichText::new(format!(
                                                        "MC {} - {}",
                                                        item.version_id,
                                                        display_loader_name(&item.loader_name)
                                                    ))
                                                    .size(11.5)
                                                    .color(p.accent),
                                                );
                                            });
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} mod(s) - {} world(s) - {}",
                                                    item.mod_count,
                                                    item.world_count,
                                                    item.mc_dir.display()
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
        self.show_universal_import_modal = open;

        if let Some(kind) = switched_kind {
            self.switch_universal_import_kind(kind, ctx);
        } else if browse_clicked {
            self.universal_import_folder_picking = true;
            let tx = self.tx.clone();
            let ctx_c = ctx.clone();
            pick_folder_dialog_async("Select Launcher Folder".to_string(), move |picked| {
                let _ = tx.send(AppEvent::UniversalFolderPicked(picked));
                ctx_c.request_repaint();
            });
        } else if scan_clicked {
            self.start_universal_import_scan(ctx);
        } else if import_clicked {
            self.start_universal_import(ctx);
        }
    }

    pub(crate) fn render_mod_cart_modal(&mut self, ctx: &egui::Context) {
        if !self.show_mod_cart_modal {
            return;
        }
        let p = self.palette;
        let eligible_instances: Vec<Instance> = self
            .instances
            .iter()
            .filter(|i| !i.mod_loader.is_vanilla())
            .cloned()
            .collect();

        if let Some(ref cur_id) = self.mod_cart_target_instance_id {
            if !eligible_instances.iter().any(|i| &i.instance_id == cur_id) {
                self.mod_cart_target_instance_id =
                    eligible_instances.first().map(|i| i.instance_id.clone());
            }
        } else {
            self.mod_cart_target_instance_id =
                eligible_instances.first().map(|i| i.instance_id.clone());
        }

        let target_inst = self
            .mod_cart_target_instance_id
            .as_deref()
            .and_then(|id| eligible_instances.iter().find(|i| i.instance_id == id))
            .cloned();
        let is_offline = self.connectivity_status == ConnectivityStatus::Offline;

        let mut open = self.show_mod_cart_modal;
        let mut recheck = false;
        let mut clear_all = false;
        let mut start_install = false;
        let mut remove_provider: Option<CartModProvider> = None;
        let mut new_target_id: Option<String> = None;
        let title = format!("Review & Confirm Mod Downloads ({})", self.mod_cart.len());
        let notice = self.modal_notice_for("mcw_modal_mod_cart");

        let (keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_mod_cart",
            &title,
            [640.0, 500.0],
            [460.0, 360.0],
            p,
            notice.as_ref(),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Target Instance:").strong());
                    if eligible_instances.is_empty() {
                        ui.label(
                            RichText::new(
                                "No modded instances (Fabric / Quilt / Forge / NeoForge) found.",
                            )
                            .color(p.warning),
                        );
                    } else {
                        let cur_lbl = target_inst
                            .as_ref()
                            .map(|i| {
                                format!(
                                    "{} (MC {} - {})",
                                    i.name,
                                    i.version_id,
                                    display_loader_name(&i.mod_loader.name)
                                )
                            })
                            .unwrap_or_else(|| "Select instance...".to_string());
                        let mut picked =
                            self.mod_cart_target_instance_id.clone().unwrap_or_default();
                        egui::ComboBox::from_id_salt("cb_mod_cart_target_inst")
                            .selected_text(&cur_lbl)
                            .width(340.0)
                            .truncate()
                            .show_ui(ui, |ui| {
                                for inst in &eligible_instances {
                                    let lbl = format!(
                                        "{} (MC {} - {})",
                                        inst.name,
                                        inst.version_id,
                                        display_loader_name(&inst.mod_loader.name)
                                    );
                                    ui.selectable_value(&mut picked, inst.instance_id.clone(), lbl);
                                }
                            });
                        if !picked.is_empty()
                            && self.mod_cart_target_instance_id.as_deref() != Some(picked.as_str())
                        {
                            new_target_id = Some(picked);
                        }
                    }
                });

                if is_offline {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Offline mode: connect to the internet to resolve dependencies and download mods.",
                        )
                        .size(11.5)
                        .color(p.warning),
                    );
                }

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if self.mod_cart_resolving {
                        ui.spinner();
                        ui.label(
                            RichText::new(
                                "Resolving compatible versions and required dependencies...",
                            )
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    } else {
                        let dep_count = self
                            .mod_cart_preview
                            .iter()
                            .filter(|e| e.is_dependency)
                            .count();
                        let err_count = self
                            .mod_cart_preview
                            .iter()
                            .filter(|e| e.error.is_some())
                            .count();
                        let mut summary = format!(
                            "{} selected mod(s) · {} required dependency(ies)",
                            self.mod_cart.len(),
                            dep_count
                        );
                        if err_count > 0 {
                            summary.push_str(&format!(" · {err_count} issue(s)"));
                        }
                        ui.label(RichText::new(summary).size(11.5).color(if err_count > 0 {
                            p.warning
                        } else {
                            p.text_muted
                        }));
                    }
                });

                ui.add_space(6.0);
                let show_preview = !self.mod_cart_resolving && !self.mod_cart_preview.is_empty();
                let preview_snapshot = self.mod_cart_preview.clone();
                let cart_snapshot = self.mod_cart.clone();

                ScrollArea::vertical()
                    .id_salt("mod_cart_review_scroll")
                    .max_height(280.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if cart_snapshot.is_empty() {
                            ui.label(
                                RichText::new("Your download cart is empty.").color(p.text_muted),
                            );
                        } else if show_preview {
                            for entry in &preview_snapshot {
                                let stroke_col = if entry.error.is_some() {
                                    p.danger
                                } else if entry.is_dependency {
                                    p.warning
                                } else {
                                    p.border
                                };
                                Frame::new()
                                    .fill(p.surface)
                                    .stroke(Stroke::new(1.0_f32, stroke_col))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(egui::Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(RichText::new(&entry.title).strong());
                                                    ui.label(
                                                        RichText::new(
                                                            entry.provider.provider_label(),
                                                        )
                                                        .size(10.5)
                                                        .color(p.text_muted),
                                                    );
                                                    if entry.is_dependency {
                                                        ui.label(
                                                            RichText::new("Required Dependency")
                                                                .strong()
                                                                .size(10.5)
                                                                .color(p.warning),
                                                        );
                                                        if let Some(ref by) = entry.required_by {
                                                            ui.label(
                                                                RichText::new(format!("for {by}"))
                                                                    .size(10.5)
                                                                    .color(p.text_muted),
                                                            );
                                                        }
                                                    }
                                                });
                                                if let (Some(ver), Some(fname)) = (
                                                    entry.resolved_version.as_deref(),
                                                    entry.resolved_file_name.as_deref(),
                                                ) {
                                                    ui.label(
                                                        RichText::new(format!("{ver} · {fname}"))
                                                            .monospace()
                                                            .size(11.0)
                                                            .color(p.text_muted),
                                                    );
                                                }
                                                if let Some(ref err) = entry.error {
                                                    ui.label(
                                                        RichText::new(err)
                                                            .size(11.0)
                                                            .color(p.danger),
                                                    );
                                                }
                                            });
                                            if !entry.is_dependency {
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if ui
                                                            .button(
                                                                RichText::new("Remove")
                                                                    .size(11.0)
                                                                    .color(p.danger),
                                                            )
                                                            .clicked()
                                                        {
                                                            remove_provider =
                                                                Some(entry.provider.clone());
                                                        }
                                                    },
                                                );
                                            }
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        } else {
                            for item in &cart_snapshot {
                                Frame::new()
                                    .fill(p.surface)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(egui::Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(&item.title).strong());
                                            ui.label(
                                                RichText::new(item.provider.provider_label())
                                                    .size(11.0)
                                                    .color(p.text_muted),
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if ui
                                                        .button(
                                                            RichText::new("Remove")
                                                                .size(11.0)
                                                                .color(p.danger),
                                                        )
                                                        .clicked()
                                                    {
                                                        remove_provider =
                                                            Some(item.provider.clone());
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    });

                ui.add_space(10.0);
                let has_any_installable = !self.mod_cart.is_empty()
                    && (self.mod_cart_preview.is_empty()
                        || self
                            .mod_cart_preview
                            .iter()
                            .any(|e| !e.is_dependency && e.error.is_none()));
                let can_install = has_any_installable
                    && !self.mod_cart_resolving
                    && target_inst.is_some()
                    && !is_offline;

                ui.horizontal_wrapped(|ui| {
                    let install_btn = Button::new(
                        RichText::new(format!("Install All ({})", self.mod_cart.len()))
                            .color(p.accent_text)
                            .strong(),
                    )
                    .fill(p.accent)
                    .corner_radius(CornerRadius::same(8));
                    if ui.add_enabled(can_install, install_btn).clicked() {
                        start_install = true;
                    }
                    if ui
                        .add_enabled(
                            !self.mod_cart.is_empty()
                                && !self.mod_cart_resolving
                                && target_inst.is_some()
                                && !is_offline,
                            Button::new("Re-check Dependencies"),
                        )
                        .clicked()
                    {
                        recheck = true;
                    }
                    if ui
                        .add_enabled(!self.mod_cart.is_empty(), Button::new("Clear Cart"))
                        .clicked()
                    {
                        clear_all = true;
                    }
                    if ui.button(self.t("common.close")).clicked() {
                        open = false;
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
        if let Some(tid) = new_target_id {
            self.mod_cart_target_instance_id = Some(tid);
            self.mod_cart_preview.clear();
            recheck = true;
        }
        if let Some(prov) = remove_provider {
            self.mod_cart.retain(|x| x.provider != prov);
            self.mod_cart_preview.clear();
            if !self.mod_cart.is_empty() {
                recheck = true;
            }
        }
        if clear_all {
            self.mod_cart.clear();
            self.mod_cart_preview.clear();
            open = false;
        }
        self.show_mod_cart_modal = open;
        if start_install {
            self.show_mod_cart_modal = false;
            self.start_install_mod_cart(ctx);
        } else if recheck && open {
            self.start_resolve_mod_cart_preview(ctx);
        }
    }

    pub(crate) fn render_modpack_install_dialog(&mut self, ctx: &egui::Context) {
        if !self.modpack_dialog.open {
            return;
        }
        let p = self.palette;
        let mut open = self.modpack_dialog.open;
        let mut trigger_install = false;
        let mut filter_changed = false;
        let mut selected_changed = false;
        let mut browse_java = false;

        let title = format!(
            "{} ({})",
            self.modpack_dialog.pack_title, self.modpack_dialog.provider_label
        );

        let filtered_options: Vec<ModpackVersionOption> = self
            .filtered_modpack_versions()
            .into_iter()
            .cloned()
            .collect();

        let beta_lbl = self.t("content.channel.beta").to_string();
        let alpha_lbl = self.t("content.channel.alpha").to_string();
        let open_web_lbl = self.t("content.open_web").to_string();
        let inst_name_lbl = self.t("modrinth.modpack.instance_name").to_string();
        let min_ram_lbl = self.t("instance_defaults.memory.minimum").to_string();
        let max_ram_lbl = self.t("instance_defaults.memory.maximum").to_string();
        let java_mode_lbl = self.t("java.selection.mode_label").to_string();
        let java_auto_lbl = self.t("java.selection.mode.auto").to_string();
        let java_custom_lbl = self.t("java.selection.mode.custom").to_string();
        let java_browse_lbl = self.t("java.selection.browse").to_string();
        let cancel_lbl = self.t("common.cancel").to_string();
        let notice = self.modal_notice_for("mcw_modal_modpack_install");

        let (keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_modpack_install",
            &title,
            [600.0, 590.0],
            [440.0, 420.0],
            p,
            notice.as_ref(),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("modpack_install_dialog_scroll")
                    .show(ui, |ui| {
                        // Header: Icon + Pack Name + Provider + Open on Web
                        ui.horizontal(|ui| {
                            self.render_thumbnail(
                                ui,
                                self.modpack_dialog.icon_url.as_deref(),
                                48.0,
                            );
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&self.modpack_dialog.pack_title)
                                        .strong()
                                        .size(16.0)
                                        .color(p.text),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} Modpack",
                                        self.modpack_dialog.provider_label
                                    ))
                                    .size(11.5)
                                    .color(p.text_muted),
                                );
                            });
                            if let Some(ref web_url) = self.modpack_dialog.website_url {
                                let url_clone = web_url.clone();
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button(&open_web_lbl).clicked() {
                                        open_external(&url_clone);
                                    }
                                });
                            }
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        // 1. TOP PRIORITY: Version selector + Beta & Alpha checkboxes
                        ui.label(RichText::new("Version").strong().size(13.0).color(p.accent));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .checkbox(&mut self.modpack_dialog.include_beta, &beta_lbl)
                                .changed()
                            {
                                filter_changed = true;
                            }
                            if ui
                                .checkbox(&mut self.modpack_dialog.include_alpha, &alpha_lbl)
                                .changed()
                            {
                                filter_changed = true;
                            }
                            ui.label(
                                RichText::new(format!("({} available)", filtered_options.len()))
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                        });
                        ui.add_space(4.0);

                        if self.modpack_dialog.loading_versions {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Loading modpack versions...")
                                        .color(p.text_muted),
                                );
                            });
                        } else if let Some(ref err) = self.modpack_dialog.error {
                            ui.label(RichText::new(err).color(p.danger));
                        } else if filtered_options.is_empty() {
                            ui.label(
                                RichText::new("No downloadable versions found.").color(p.warning),
                            );
                        } else {
                            let selected_label = filtered_options
                                .iter()
                                .find(|v| v.id == self.modpack_dialog.selected_version_id)
                                .map(|v| v.label.as_str())
                                .unwrap_or("Select version...");
                            let max_w = (ui.available_width() - 8.0).max(200.0);
                            let combo_w = auto_combo_width(ui, selected_label, 220.0, max_w);
                            egui::ComboBox::from_id_salt("modpack_install_version_combo")
                                .selected_text(selected_label)
                                .width(combo_w)
                                .truncate()
                                .show_ui(ui, |ui| {
                                    for opt in &filtered_options {
                                        let badge = match opt.channel {
                                            ModpackChannel::Release => "[R]",
                                            ModpackChannel::Beta => "[B]",
                                            ModpackChannel::Alpha => "[A]",
                                        };
                                        let text = format!("{badge} {}", opt.label);
                                        if ui
                                            .selectable_value(
                                                &mut self.modpack_dialog.selected_version_id,
                                                opt.id.clone(),
                                                text,
                                            )
                                            .changed()
                                        {
                                            selected_changed = true;
                                        }
                                    }
                                });
                        }

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        // 2. Instance Name
                        ui.label(RichText::new(&inst_name_lbl).strong().size(12.5));
                        let mp_name_enter = submitted_on_enter(
                            &ui.add(
                                TextEdit::singleline(&mut self.modpack_dialog.instance_name)
                                    .desired_width((ui.available_width() - 8.0).max(240.0)),
                            ),
                        );

                        ui.add_space(10.0);

                        // 3. RAM Settings (Forge/NeoForge: min(PC_RAM, 8192); general: min(PC_RAM, 4096))
                        let active_loader = filtered_options
                            .iter()
                            .find(|v| v.id == self.modpack_dialog.selected_version_id)
                            .map(|v| v.loader.as_str())
                            .filter(|l| !l.is_empty())
                            .unwrap_or(&self.modpack_dialog.default_loader);
                        let ram_cap = self.pc_ram_mb.max(1024);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("RAM (MB)").strong().size(12.5));
                            ui.label(
                                RichText::new(format!(
                                    "(PC RAM: {} MB - Loader: {})",
                                    self.pc_ram_mb,
                                    display_loader_name(active_loader)
                                ))
                                .size(11.0)
                                .color(p.text_muted),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(&min_ram_lbl);
                            if ui
                                .add(
                                    egui::DragValue::new(&mut self.modpack_dialog.min_ram_mb)
                                        .speed(128)
                                        .range(256..=ram_cap)
                                        .suffix(" MB"),
                                )
                                .changed()
                            {
                                self.modpack_dialog.ram_user_edited = true;
                                if self.modpack_dialog.max_ram_mb < self.modpack_dialog.min_ram_mb {
                                    self.modpack_dialog.max_ram_mb = self.modpack_dialog.min_ram_mb;
                                }
                            }
                            ui.add_space(8.0);
                            ui.label(&max_ram_lbl);
                            if ui
                                .add(
                                    egui::DragValue::new(&mut self.modpack_dialog.max_ram_mb)
                                        .speed(128)
                                        .range(512..=ram_cap)
                                        .suffix(" MB"),
                                )
                                .changed()
                            {
                                self.modpack_dialog.ram_user_edited = true;
                                if self.modpack_dialog.min_ram_mb > self.modpack_dialog.max_ram_mb {
                                    self.modpack_dialog.min_ram_mb = self.modpack_dialog.max_ram_mb;
                                }
                            }
                        });

                        ui.add_space(8.0);

                        // 3b. JVM Preset (Default, Aikar, ZGC, Shenandoah)
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("JVM Preset:").strong().size(12.5));
                            let cur_preset_lbl = self
                                .t(self.modpack_dialog.jvm_preset.i18n_key())
                                .to_string();
                            let pw = auto_combo_width(ui, &cur_preset_lbl, 160.0, 260.0);
                            egui::ComboBox::from_id_salt("modpack_install_jvm_preset_combo")
                                .selected_text(&cur_preset_lbl)
                                .width(pw)
                                .truncate()
                                .show_ui(ui, |ui| {
                                    for preset in [
                                        JvmPresetId::Default,
                                        JvmPresetId::Aikar,
                                        JvmPresetId::Zgc,
                                        JvmPresetId::Shenandoah,
                                    ] {
                                        let lbl = self.t(preset.i18n_key()).to_string();
                                        ui.selectable_value(
                                            &mut self.modpack_dialog.jvm_preset,
                                            preset,
                                            lbl,
                                        );
                                    }
                                });
                        });

                        ui.add_space(10.0);

                        // 4. Java Selection (Dropdown)
                        ui.label(RichText::new(&java_mode_lbl).strong().size(12.5));
                        let cur_java_mode = if self.modpack_dialog.java_custom {
                            &java_custom_lbl
                        } else {
                            &java_auto_lbl
                        };
                        egui::ComboBox::from_id_salt("modpack_install_java_mode_combo")
                            .selected_text(cur_java_mode)
                            .width(280.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.modpack_dialog.java_custom,
                                    false,
                                    &java_auto_lbl,
                                );
                                ui.selectable_value(
                                    &mut self.modpack_dialog.java_custom,
                                    true,
                                    &java_custom_lbl,
                                );
                            });
                        if self.modpack_dialog.java_custom {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    TextEdit::singleline(&mut self.modpack_dialog.java_path)
                                        .hint_text("Path to javaw.exe / java.exe")
                                        .desired_width((ui.available_width() - 120.0).max(160.0)),
                                );
                                if ui.button(&java_browse_lbl).clicked() {
                                    browse_java = true;
                                }
                            });
                            if !self.java_installations.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    for j in &self.java_installations {
                                        let lbl = format!("Java {}", j.major);
                                        if ui.small_button(lbl).clicked() {
                                            self.modpack_dialog.java_path =
                                                j.path.display().to_string();
                                        }
                                    }
                                });
                            }
                        }

                        ui.add_space(10.0);

                        // 5. LAN Agent & Optional Modpack Files Picker
                        let lan_lbl = self.t("instance.create.enable_lan_agent").to_string();
                        ui.checkbox(&mut self.modpack_dialog.enable_lan_agent, &lan_lbl);
                        ui.add_space(6.0);

                        let opt_lbl = self.t("modrinth.modpack.optional_files").to_string();
                        ui.checkbox(&mut self.modpack_dialog.include_optional_files, &opt_lbl);
                        if self.modpack_dialog.loading_optional_files {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Inspecting optional files...")
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                            });
                        } else if self.modpack_dialog.include_optional_files
                            && !self.modpack_dialog.optional_files.is_empty()
                        {
                            ui.horizontal(|ui| {
                                if ui.small_button("Select All").clicked() {
                                    self.modpack_dialog.selected_optional_ids = self
                                        .modpack_dialog
                                        .optional_files
                                        .iter()
                                        .map(|f| f.id.clone())
                                        .collect();
                                }
                                if ui.small_button("Select None").clicked() {
                                    self.modpack_dialog.selected_optional_ids.clear();
                                }
                            });
                            ScrollArea::vertical()
                                .id_salt("modpack_dialog_optional_files_scroll")
                                .max_height(130.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for opt in &self.modpack_dialog.optional_files {
                                        let mut checked = self
                                            .modpack_dialog
                                            .selected_optional_ids
                                            .contains(&opt.id);
                                        if ui.checkbox(&mut checked, &opt.name).changed() {
                                            if checked {
                                                self.modpack_dialog
                                                    .selected_optional_ids
                                                    .insert(opt.id.clone());
                                            } else {
                                                self.modpack_dialog
                                                    .selected_optional_ids
                                                    .remove(&opt.id);
                                            }
                                        }
                                    }
                                });
                        }

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);

                        // Footer: Install + Cancel
                        let can_install = !self.modpack_dialog.loading_versions
                            && !filtered_options.is_empty()
                            && !self.modpack_dialog.selected_version_id.is_empty();
                        ui.horizontal(|ui| {
                            let install_btn = Button::new(
                                RichText::new("Install Modpack")
                                    .color(p.accent_text)
                                    .strong(),
                            )
                            .fill(p.accent);
                            if ui.add_enabled(can_install, install_btn).clicked()
                                || (mp_name_enter && can_install)
                            {
                                trigger_install = true;
                            }
                            if ui.button(&cancel_lbl).clicked() {
                                open = false;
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

        self.modpack_dialog.open = open;
        if filter_changed || selected_changed {
            self.sync_modpack_dialog_selection();
            if selected_changed {
                self.load_atlauncher_optional_files(ctx);
            }
        }
        if browse_java {
            if let Some(p) = pick_file_dialog(
                &java_browse_lbl,
                "Java Executable (javaw.exe;java.exe)|javaw.exe;java.exe|All Files (*.*)|*.*",
            ) {
                self.modpack_dialog.java_path = p.display().to_string();
            }
        }
        if trigger_install {
            self.confirm_modpack_install_dialog(ctx);
        } else if !self.modpack_dialog.open {
            self.clear_remote_thumbs_if_idle();
        }
    }

    /// Step-2 In-App Modal for Content Browser installs:
    /// pick an exact-compatible existing instance or create a new matching instance.
    pub(crate) fn render_install_target_dialog(&mut self, ctx: &egui::Context) {
        if !self.install_target_open {
            return;
        }
        let Some(choice) = self.install_target_choice.clone() else {
            self.install_target_open = false;
            return;
        };

        let p = self.palette;
        let mut open = self.install_target_open;
        let mut trigger_install = false;
        let mut go_back = false;
        let mut load_worlds_for: Option<String> = None;

        let title = format!("Install Destination - {}", self.install_target_title);

        let compat =
            self.exact_compatible_instances_for_choice(&choice, self.install_target_content_kind);
        let active_existing = compat
            .iter()
            .find(|i| i.instance_id == self.install_target_instance_id)
            .or_else(|| compat.first())
            .cloned();
        let active_existing_id = active_existing.as_ref().map(|i| i.instance_id.clone());

        let target_worlds: Vec<WorldInfo> = if !self.install_target_create_new
            && self.install_target_content_kind == Some(ContentKind::DataPack)
        {
            active_existing_id
                .as_ref()
                .and_then(|id| self.worlds_cache.get(id))
                .cloned()
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        // Available MC versions & Loaders for Create New Instance mode
        let mut mc_options: Vec<String> = choice
            .game_versions
            .iter()
            .filter(|v| !v.trim().is_empty())
            .cloned()
            .collect();
        if mc_options.is_empty() {
            mc_options = self
                .available_versions
                .iter()
                .filter(|(_, vt)| vt == "release")
                .take(40)
                .map(|(vid, _)| vid.clone())
                .collect();
        }
        if !mc_options.is_empty()
            && !mc_options
                .iter()
                .any(|v| v.eq_ignore_ascii_case(&self.install_target_new_mc_version))
        {
            self.install_target_new_mc_version = mc_options[0].clone();
        }

        let allowed_loaders: Vec<&'static str> = if self.install_target_content_kind.is_some() {
            vec!["vanilla", "fabric", "quilt", "forge", "neoforge"]
        } else {
            let matching: Vec<&'static str> = ["fabric", "quilt", "forge", "neoforge"]
                .into_iter()
                .filter(|l| choice.loaders.iter().any(|cl| cl.eq_ignore_ascii_case(l)))
                .collect();
            if matching.is_empty() {
                vec!["fabric", "quilt", "forge", "neoforge"]
            } else {
                matching
            }
        };
        if !allowed_loaders
            .iter()
            .any(|l| l.eq_ignore_ascii_case(&self.install_target_new_loader))
        {
            self.install_target_new_loader = allowed_loaders[0].to_string();
        }

        let can_install = if self.install_target_create_new {
            !self.install_target_new_name.trim().is_empty()
                && !self.install_target_new_mc_version.trim().is_empty()
        } else {
            active_existing_id.is_some()
        };

        let cancel_lbl = self.t("common.cancel").to_string();
        let badge = match choice.channel {
            ModpackChannel::Release => "[R]",
            ModpackChannel::Beta => "[B]",
            ModpackChannel::Alpha => "[A]",
        };
        let loaders_text = if choice.loaders.is_empty() {
            String::new()
        } else {
            choice
                .loaders
                .iter()
                .map(|l| display_loader_name(l))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let gvs_text = choice
            .game_versions
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let version_summary = if loaders_text.is_empty() {
            format!(
                "{badge} {} ({}) - MC {} - {}",
                choice.title,
                choice.version_number,
                gvs_text,
                format_bytes(choice.file_size)
            )
        } else {
            format!(
                "{badge} {} ({}) - {} - MC {} - {}",
                choice.title,
                choice.version_number,
                loaders_text,
                gvs_text,
                format_bytes(choice.file_size)
            )
        };

        let notice = self.modal_notice_for("mcw_modal_install_target");
        let (keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_install_target",
            &title,
            [620.0, 490.0],
            [460.0, 360.0],
            p,
            notice.as_ref(),
            |ui| {
                // Header
                ui.horizontal(|ui| {
                    self.render_thumbnail(ui, self.install_target_icon.as_deref(), 40.0);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 8.0).max(160.0));
                        ui.label(
                            RichText::new(&self.install_target_title)
                                .strong()
                                .size(15.5)
                                .color(p.text),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&version_summary)
                                    .monospace()
                                    .size(11.0)
                                    .color(p.accent),
                            )
                            .wrap(),
                        );
                    });
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                let mut it_name_enter = false;
                egui::TopBottomPanel::bottom("install_target_footer_panel")
                    .frame(
                        Frame::new()
                            .fill(p.canvas)
                            .inner_margin(egui::Margin::symmetric(0, 6)),
                    )
                    .show_inside(ui, |ui| {
                        ui.separator();
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let action_lbl = if self.install_target_create_new {
                                "Create & Install"
                            } else {
                                "Install to Instance"
                            };
                            let btn = Button::new(
                                RichText::new(action_lbl).color(p.accent_text).strong(),
                            )
                            .fill(p.accent);
                            if ui.add_enabled(can_install, btn).clicked() {
                                trigger_install = true;
                            }
                            if ui.button("Back").clicked() {
                                open = false;
                                go_back = true;
                            }
                            if ui.button(&cancel_lbl).clicked() {
                                open = false;
                            }
                        });
                    });

                ScrollArea::vertical()
                        .id_salt("install_target_body_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(egui::Margin::same(12))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new("Install Mode:").strong());
                                        let mode_lbl = if self.install_target_create_new {
                                            "Create New Instance"
                                        } else {
                                            "Existing Instance"
                                        };
                                        let mw = auto_combo_width(ui, mode_lbl, 160.0, 230.0);
                                        egui::ComboBox::from_id_salt("it_dest_mode_combo")
                                            .selected_text(mode_lbl)
                                            .width(mw)
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(
                                                    &mut self.install_target_create_new,
                                                    false,
                                                    "Existing Instance",
                                                );
                                                ui.selectable_value(
                                                    &mut self.install_target_create_new,
                                                    true,
                                                    "Create New Instance",
                                                );
                                            });
                                    });

                                    ui.add_space(10.0);

                                    if !self.install_target_create_new {
                                        if compat.is_empty() {
                                            let msg = if self.install_target_content_kind.is_none() {
                                                "No existing instance matches this file's exact Minecraft version and mod loader."
                                            } else {
                                                "No existing instance matches this file's exact Minecraft version."
                                            };
                                            ui.label(RichText::new(msg).color(p.warning));
                                            ui.add_space(6.0);
                                            if ui.button("Switch to Create New Instance").clicked() {
                                                self.install_target_create_new = true;
                                            }
                                        } else {
                                            let cur_inst_lbl = active_existing
                                                .as_ref()
                                                .map(|i| {
                                                    format!(
                                                        "{} (MC {} - {})",
                                                        i.name,
                                                        i.version_id,
                                                        display_loader_name(&i.mod_loader.name)
                                                    )
                                                })
                                                .unwrap_or_else(|| "Select instance...".to_string());
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label("Target Instance:");
                                                let iw = auto_combo_width(
                                                    ui,
                                                    &cur_inst_lbl,
                                                    210.0,
                                                    380.0,
                                                );
                                                egui::ComboBox::from_id_salt(
                                                    "it_target_inst_combo",
                                                )
                                                .selected_text(&cur_inst_lbl)
                                                .width(iw)
                                                .truncate()
                                                .show_ui(ui, |ui| {
                                                    for inst in &compat {
                                                        let sel = active_existing_id.as_deref()
                                                            == Some(inst.instance_id.as_str());
                                                        let lbl = format!(
                                                            "{} (MC {} - {})",
                                                            inst.name,
                                                            inst.version_id,
                                                            display_loader_name(
                                                                &inst.mod_loader.name
                                                            )
                                                        );
                                                        if ui.selectable_label(sel, lbl).clicked()
                                                            && !sel
                                                        {
                                                            self.install_target_instance_id =
                                                                inst.instance_id.clone();
                                                            self.install_target_datapack_world
                                                                .clear();
                                                            if self.install_target_content_kind
                                                                == Some(ContentKind::DataPack)
                                                            {
                                                                load_worlds_for = Some(
                                                                    inst.instance_id.clone(),
                                                                );
                                                            }
                                                        }
                                                    }
                                                });
                                            });

                                            if self.install_target_content_kind
                                                == Some(ContentKind::DataPack)
                                                && active_existing_id.is_some()
                                            {
                                                ui.add_space(6.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label("Data Pack Target:");
                                                    let w_lbl = if self
                                                        .install_target_datapack_world
                                                        .trim()
                                                        .is_empty()
                                                    {
                                                        "Global (.minecraft/datapacks)"
                                                            .to_string()
                                                    } else {
                                                        format!(
                                                            "World: {}",
                                                            self.install_target_datapack_world
                                                        )
                                                    };
                                                    let ww =
                                                        auto_combo_width(ui, &w_lbl, 200.0, 340.0);
                                                    egui::ComboBox::from_id_salt(
                                                        "it_datapack_world_combo",
                                                    )
                                                    .selected_text(&w_lbl)
                                                    .width(ww)
                                                    .truncate()
                                                    .show_ui(ui, |ui| {
                                                        ui.selectable_value(
                                                            &mut self
                                                                .install_target_datapack_world,
                                                            String::new(),
                                                            "Global (.minecraft/datapacks)",
                                                        );
                                                        for w in &target_worlds {
                                                            let lbl = format!(
                                                                "{} ({})",
                                                                w.display_name, w.folder_name
                                                            );
                                                            ui.selectable_value(
                                                                &mut self
                                                                    .install_target_datapack_world,
                                                                w.folder_name.clone(),
                                                                lbl,
                                                            );
                                                        }
                                                    });
                                                });
                                            }
                                        }
                                    } else {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label("Instance Name:");
                                            it_name_enter = submitted_on_enter(
                                                &ui.add(
                                                    TextEdit::singleline(
                                                        &mut self.install_target_new_name,
                                                    )
                                                    .hint_text("Instance name")
                                                    .desired_width(250.0),
                                                ),
                                            );
                                        });
                                        ui.add_space(6.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label("MC Version:");
                                            let mc_disp = if self
                                                .install_target_new_mc_version
                                                .trim()
                                                .is_empty()
                                            {
                                                "Select version...".to_string()
                                            } else {
                                                self.install_target_new_mc_version.clone()
                                            };
                                            let mw = auto_combo_width(ui, &mc_disp, 110.0, 175.0);
                                            egui::ComboBox::from_id_salt("it_new_mc_ver_combo")
                                                .selected_text(&mc_disp)
                                                .width(mw)
                                                .show_ui(ui, |ui| {
                                                    for gv in &mc_options {
                                                        ui.selectable_value(
                                                            &mut self.install_target_new_mc_version,
                                                            gv.clone(),
                                                            gv,
                                                        );
                                                    }
                                                });

                                            ui.label("Loader:");
                                            let l_disp = display_loader_name(
                                                &self.install_target_new_loader,
                                            );
                                            let lw = auto_combo_width(ui, &l_disp, 100.0, 155.0);
                                            egui::ComboBox::from_id_salt("it_new_loader_combo")
                                                .selected_text(&l_disp)
                                                .width(lw)
                                                .show_ui(ui, |ui| {
                                                    for &l in &allowed_loaders {
                                                        ui.selectable_value(
                                                            &mut self.install_target_new_loader,
                                                            l.to_string(),
                                                            display_loader_name(l),
                                                        );
                                                    }
                                                });
                                        });
                                        ui.add_space(6.0);
                                        let lan_lbl = self
                                            .t("instance.create.enable_lan_agent")
                                            .to_string();
                                        ui.checkbox(
                                            &mut self.install_target_enable_lan_agent,
                                            &lan_lbl,
                                        );
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(
                                                "Uses default Launcher Settings (RAM & Java)",
                                            )
                                            .size(11.0)
                                            .color(p.text_muted),
                                        );
                                    }
                                });
                        });
                if it_name_enter && can_install {
                    trigger_install = true;
                }
            },
        );
        if !keep_open {
            open = false;
        }
        if dismiss_notice {
            self.notice_banner = None;
        }

        self.install_target_open = open;
        if let Some(wid) = load_worlds_for {
            self.load_worlds_async(&wid, ctx, false);
        }
        if go_back {
            self.install_target_choice = None;
            self.version_picker_open = true;
            return;
        }
        if trigger_install {
            self.install_target_open = false;
            if let Some(choice_to_install) = self.install_target_choice.take() {
                let effective_id =
                    active_existing_id.unwrap_or_else(|| self.install_target_instance_id.clone());
                let dp_world = (!self.install_target_datapack_world.trim().is_empty())
                    .then(|| self.install_target_datapack_world.clone());
                self.install_content_choice_to_target(
                    choice_to_install,
                    self.install_target_create_new,
                    effective_id,
                    self.install_target_new_name.clone(),
                    self.install_target_new_mc_version.clone(),
                    self.install_target_new_loader.clone(),
                    dp_world,
                    ctx,
                );
            }
        } else if !self.install_target_open {
            self.install_target_choice = None;
            self.clear_remote_thumbs_if_idle();
        }
    }

    pub(crate) fn render_duplicate_mod_modal(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.pending_duplicate_mod_prompts.first().cloned() else {
            return;
        };
        let p = self.palette;
        let mut open = true;
        let mut chosen_action: Option<u8> = None;
        let notice = self.modal_notice_for("mcw_modal_duplicate_mod");

        let (keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_duplicate_mod",
            "Duplicate Mod Detected",
            [510.0, 290.0],
            [400.0, 240.0],
            p,
            notice.as_ref(),
            |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&prompt.match_reason)
                            .strong()
                            .size(13.5)
                            .color(p.warning),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(format!("Target Instance: {}", prompt.instance_name))
                                .size(12.0)
                                .color(p.text),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Existing file: {}",
                                    prompt.existing_file_name
                                ))
                                .monospace()
                                .size(11.5)
                                .color(p.text_muted),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "New file:      {}",
                                    prompt.incoming_file_name
                                ))
                                .monospace()
                                .size(11.5)
                                .color(p.accent),
                            )
                            .wrap(),
                        );
                    });
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    let overwrite_btn = Button::new(
                        RichText::new("Overwrite Existing")
                            .color(Color32::BLACK)
                            .strong(),
                    )
                    .fill(p.warning);
                    if ui.add(overwrite_btn).clicked() {
                        chosen_action = Some(1);
                    }
                    let keep_btn = Button::new(
                        RichText::new("Keep Both (Rename Copy)")
                            .color(p.accent_text)
                            .strong(),
                    )
                    .fill(p.accent);
                    if ui.add(keep_btn).clicked() {
                        chosen_action = Some(2);
                    }
                    if ui.button(self.t("common.cancel")).clicked() {
                        chosen_action = Some(0);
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

        if let Some(act) = chosen_action {
            self.confirm_duplicate_mod_action(act, ctx);
        } else if !open {
            self.confirm_duplicate_mod_action(0, ctx);
        }
    }

    pub(crate) fn render_junk_cleanup_modal(&mut self, ctx: &egui::Context) {
        if !self.show_junk_cleanup_modal {
            return;
        }
        let Some(report) = self.junk_scan_report.clone() else {
            return;
        };
        let p = self.palette;
        let mut open = self.show_junk_cleanup_modal;
        let mut clean_now = false;
        let mut snooze_later = false;
        let mut dont_show = !self.prefs.auto_cleanup_reminders;
        let mut selected_bytes = 0u64;
        if self.junk_clean_temp {
            selected_bytes += report.temp_staging.total_bytes;
        }
        if self.junk_clean_logs {
            selected_bytes += report.old_logs.total_bytes;
        }
        if self.junk_clean_caches {
            selected_bytes += report.disposable_and_unused.total_bytes;
        }

        let retention_days = self.prefs.junk_retention_days;
        let notice = self.modal_notice_for("mcw_modal_junk_cleanup");
        let (keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_junk_cleanup",
            "Junk Files & Cache Cleanup",
            [520.0, 390.0],
            [400.0, 300.0],
            p,
            notice.as_ref(),
            |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Detected {} across temporary downloads, aged logs (>{} days), and expired caches. Worlds, saves, mods, configs, accounts, backups, and Java runtimes are never touched.",
                            format_bytes(report.total_bytes),
                            retention_days
                        ))
                        .size(12.0)
                        .color(p.text_muted),
                    )
                    .wrap(),
                );
                ui.add_space(10.0);

                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.checkbox(
                            &mut self.junk_clean_temp,
                            format!(
                                "Temp & incomplete downloads — {} item(s) ({})",
                                report.temp_staging.file_count,
                                format_bytes(report.temp_staging.total_bytes)
                            ),
                        );
                        ui.checkbox(
                            &mut self.junk_clean_logs,
                            format!(
                                "Old logs & crash reports — {} item(s) ({})",
                                report.old_logs.file_count,
                                format_bytes(report.old_logs.total_bytes)
                            ),
                        );
                        ui.checkbox(
                            &mut self.junk_clean_caches,
                            format!(
                                "Expired cache & unused versions — {} item(s) ({})",
                                report.disposable_and_unused.file_count,
                                format_bytes(report.disposable_and_unused.total_bytes)
                            ),
                        );
                    });

                ui.add_space(8.0);
                if ui
                    .checkbox(
                        &mut dont_show,
                        "Don't show automatic cleanup reminders (can re-enable in Settings → Storage)",
                    )
                    .changed()
                {
                    self.prefs.auto_cleanup_reminders = !dont_show;
                    self.save_prefs();
                }

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let can_clean = selected_bytes > 0
                        && !self.junk_cleaning
                        && (self.junk_clean_temp || self.junk_clean_logs || self.junk_clean_caches);
                    let clean_lbl = if self.junk_cleaning {
                        "Cleaning...".to_string()
                    } else {
                        format!("Clean Selected ({})", format_bytes(selected_bytes))
                    };
                    let clean_btn =
                        Button::new(RichText::new(clean_lbl).color(p.accent_text).strong())
                            .fill(p.accent);
                    if ui.add_enabled(can_clean, clean_btn).clicked() {
                        clean_now = true;
                    }
                    if ui
                        .add_enabled(!self.junk_cleaning, Button::new("Later (Remind in 3 days)"))
                        .clicked()
                    {
                        snooze_later = true;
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
        if clean_now {
            self.start_junk_clean(
                self.junk_clean_temp,
                self.junk_clean_logs,
                self.junk_clean_caches,
                ctx,
            );
        } else if snooze_later || !open {
            self.prefs.junk_reminder_snooze_until = unix_now_secs().saturating_add(3 * 86_400);
            self.save_prefs();
            self.show_junk_cleanup_modal = false;
        }
    }

    pub(crate) fn render_storage_relocated_modal(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.relocated_storage_prompt.clone() else {
            return;
        };
        let p = self.palette;
        let notice = self.modal_notice_for("mcw_modal_storage_relocated");
        let elapsed = prompt.opened_at.elapsed().as_secs_f32();
        let remaining_secs = (5.0 - elapsed).ceil().max(0.0) as u32;
        if remaining_secs > 0 {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let buttons_unlocked = remaining_secs == 0 && !self.relocating_storage_busy;

        let mut action: Option<u8> = None; // 0 = Backup&Move, 1 = DirectMove, 2 = Cancel/Manual, 3 = Empty OK
        let (_keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_storage_relocated",
            "Install Location Not Writable (Safe Storage Active)",
            [620.0, 410.0],
            [460.0, 310.0],
            p,
            notice.as_ref(),
            |ui| {
                ui.label(
                    RichText::new(
                        "The launch folder does not allow writing files (Windows permission / C: protection, os error 5).",
                    )
                    .color(p.text),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Previous folder: {}", prompt.old_root.display()))
                        .monospace()
                        .size(11.0)
                        .color(p.text_muted),
                );
                ui.label(
                    RichText::new(format!("New safe folder: {}", prompt.new_root.display()))
                        .monospace()
                        .size(11.0)
                        .color(p.accent),
                );
                ui.add_space(8.0);
                if prompt.has_user_data {
                    ui.label(
                        RichText::new(
                            "Existing instances, saves/worlds, accounts, and config were found in the previous folder. Choose how to migrate your worlds and data:",
                        )
                        .color(p.warning),
                    );
                } else {
                    ui.label(
                        RichText::new(
                            "No existing data was found in the previous folder. Future downloads and instances will be stored in the new safe folder.",
                        )
                        .color(p.text_muted),
                    );
                }
                if let Some(ref err) = prompt.error {
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Error: {err}")).color(p.danger));
                }
                if self.relocating_storage_busy {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Backing up / moving data and worlds...").color(p.accent),
                        );
                    });
                } else if remaining_secs > 0 {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "Actions unlock in {remaining_secs}s so you can verify paths safely..."
                        ))
                        .size(11.5)
                        .color(p.warning),
                    );
                }

                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if prompt.has_user_data {
                        let rec_btn = Button::new(
                            RichText::new("Backup & Move (Recommended)")
                                .strong()
                                .color(p.accent_text),
                        )
                        .fill(p.accent);
                        if ui.add_enabled(buttons_unlocked, rec_btn).clicked() {
                            action = Some(0);
                        }
                        if ui
                            .add_enabled(
                                buttons_unlocked,
                                Button::new("Move Directly (Faster, risky)"),
                            )
                            .clicked()
                        {
                            action = Some(1);
                        }
                        if ui
                            .add_enabled(buttons_unlocked, Button::new("Cancel (Move Manually)"))
                            .clicked()
                        {
                            action = Some(2);
                        }
                        if ui.button("Open Old Folder").clicked() {
                            open_external(&prompt.old_root.display().to_string());
                        }
                        if ui.button("Open New Folder").clicked() {
                            open_external(&prompt.new_root.display().to_string());
                        }
                    } else {
                        let ok_btn = Button::new(RichText::new("OK").strong().color(p.accent_text))
                            .fill(p.accent);
                        if ui.add_enabled(buttons_unlocked, ok_btn).clicked() {
                            action = Some(3);
                        }
                    }
                });
            },
        );
        if dismiss_notice {
            self.notice_banner = None;
        }
        match action {
            Some(0) => self.start_desktop_storage_relocation(true, ctx),
            Some(1) => self.start_desktop_storage_relocation(false, ctx),
            Some(2) => {
                open_external(&prompt.old_root.display().to_string());
                open_external(&prompt.new_root.display().to_string());
                self.relocated_storage_prompt = None;
                self.notice_banner = Some((
                    format!(
                        "Using safe folder {}. Move your instances/saves manually if needed.",
                        prompt.new_root.display()
                    ),
                    false,
                ));
            }
            Some(3) => {
                self.relocated_storage_prompt = None;
            }
            _ => {}
        }
    }

    pub(crate) fn render_screenshot_preview_modal(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot_preview_path.clone() else {
            return;
        };
        let has_tex = self
            .screenshot_preview_texture
            .as_ref()
            .is_some_and(|(p, _)| p == &path);
        let is_failed = self.screenshot_preview_failed.as_ref() == Some(&path);
        if !has_tex && !is_failed && self.screenshot_preview_loading.as_ref() != Some(&path) {
            self.screenshot_preview_loading = Some(path.clone());
            let path_owned = path.clone();
            let tx = self.tx.clone();
            let ctx_c = ctx.clone();
            self.runtime.spawn_blocking(move || {
                let decoded = crate::app::controllers::decode_image_file_rgba(&path_owned, None);
                let _ = tx.send(AppEvent::ScreenshotPreviewLoaded {
                    path: path_owned,
                    decoded,
                });
                ctx_c.request_repaint();
            });
        }
        let is_loading = !has_tex && self.screenshot_preview_loading.as_ref() == Some(&path);

        let p = self.palette;
        let notice = self.modal_notice_for("mcw_modal_screenshot_preview");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Screenshot")
            .to_string();
        let mut close = false;
        let mut rename_clicked = false;
        let mut delete_clicked = false;

        let (keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_screenshot_preview",
            &format!("Screenshot Preview - {file_name}"),
            [780.0, 580.0],
            [520.0, 400.0],
            p,
            notice.as_ref(),
            |ui| {
                let preview_h = (ui.available_height() - 56.0).clamp(160.0, 420.0);
                let max_size = Vec2::new(ui.available_width().max(260.0), preview_h);
                if let Some((_, ref tex)) = self.screenshot_preview_texture {
                    ui.allocate_ui_with_layout(
                        max_size,
                        Layout::centered_and_justified(egui::Direction::TopDown),
                        |ui| {
                            ui.add(
                                egui::Image::new(tex)
                                    .fit_to_exact_size(max_size)
                                    .corner_radius(CornerRadius::same(8)),
                            );
                        },
                    );
                } else if is_loading {
                    ui.label(RichText::new("Loading preview...").color(p.text_muted));
                } else {
                    ui.label(RichText::new("Unable to decode image preview.").color(p.warning));
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Rename:");
                    let enter = submitted_on_enter(
                        &ui.add(
                            TextEdit::singleline(&mut self.screenshot_preview_rename_input)
                                .desired_width(220.0),
                        ),
                    );
                    if ui.button("Apply Name").clicked() || enter {
                        rename_clicked = true;
                    }
                    if ui.button("Open File").clicked() {
                        open_external(&path.display().to_string());
                    }
                    if ui.button("Copy Path").clicked() {
                        ctx.copy_text(path.display().to_string());
                        self.notice_banner = Some(("Copied screenshot path.".to_string(), false));
                    }
                    if ui.button(RichText::new("Delete").color(p.danger)).clicked() {
                        delete_clicked = true;
                    }
                    if ui.button(self.t("common.close")).clicked() {
                        close = true;
                    }
                });
            },
        );
        if dismiss_notice {
            self.notice_banner = None;
        }
        if !keep_open || close {
            self.screenshot_preview_path = None;
            self.screenshot_preview_loading = None;
            self.screenshot_preview_failed = None;
            self.screenshot_preview_texture = None;
            return;
        }
        if rename_clicked {
            let candidate = self.screenshot_preview_rename_input.clone();
            match ScreenshotManager::rename_screenshot(&path, &candidate) {
                Ok(new_path) => {
                    self.screenshot_preview_path = Some(new_path.clone());
                    self.screenshot_preview_loading = None;
                    self.screenshot_preview_failed = None;
                    self.screenshot_preview_texture = None;
                    if let Some(inst_id) = self.selected_instance_id.clone() {
                        self.screenshots_cache.remove(&inst_id);
                        self.load_screenshots_async(&inst_id, ctx, true);
                    }
                    self.notice_banner = Some((
                        format!(
                            "Renamed screenshot to {}.",
                            new_path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("file")
                        ),
                        false,
                    ));
                }
                Err(e) => {
                    self.notice_banner = Some((format!("Rename failed: {e}"), true));
                }
            }
        } else if delete_clicked {
            match ScreenshotManager::delete_screenshot(&path) {
                Ok(()) => {
                    self.screenshot_preview_path = None;
                    self.screenshot_preview_loading = None;
                    self.screenshot_preview_failed = None;
                    self.screenshot_preview_texture = None;
                    if let Some(inst_id) = self.selected_instance_id.clone() {
                        self.screenshots_cache.remove(&inst_id);
                        self.load_screenshots_async(&inst_id, ctx, true);
                    }
                    self.notice_banner = Some(("Deleted screenshot.".to_string(), false));
                }
                Err(e) => {
                    self.notice_banner = Some((format!("Delete failed: {e}"), true));
                }
            }
        }
    }

    pub(crate) fn render_gallery_preview_modal(&mut self, ctx: &egui::Context) {
        let Some(url) = self.gallery_preview_url.clone() else {
            return;
        };
        let p = self.palette;
        let notice = self.modal_notice_for("mcw_modal_gallery_preview");
        let mut close = false;

        let (keep_open, dismiss_notice) = render_in_app_modal(
            ctx,
            "mcw_modal_gallery_preview",
            "Image Preview",
            [780.0, 580.0],
            [520.0, 400.0],
            p,
            notice.as_ref(),
            |ui| {
                let preview_h = 420.0_f32.min((ui.available_height() - 48.0).max(200.0));
                let max_size = Vec2::new(ui.available_width().max(300.0), preview_h);
                if self.gallery_preview_loading {
                    ui.allocate_ui_with_layout(
                        max_size,
                        Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Loading full image preview...")
                                        .color(p.text_muted),
                                );
                            });
                        },
                    );
                } else if let Some((_, ref tex)) = self.gallery_preview_texture {
                    ui.centered_and_justified(|ui| {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(max_size)
                                .corner_radius(CornerRadius::same(8)),
                        );
                    });
                } else if let Some(ref err) = self.gallery_preview_error {
                    ui.label(
                        RichText::new(format!("Unable to load image preview: {err}"))
                            .color(p.warning),
                    );
                } else {
                    ui.label(RichText::new("No preview loaded.").color(p.text_muted));
                }

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let open_btn = Button::new(
                        RichText::new("Open in Browser")
                            .color(p.accent_text)
                            .strong(),
                    )
                    .fill(p.accent);
                    if ui.add(open_btn).clicked() {
                        open_external(&url);
                    }
                    if ui.button("Copy Image URL").clicked() {
                        ctx.copy_text(url.clone());
                        self.notice_banner = Some(("Copied image URL.".to_string(), false));
                    }
                    if ui.button(self.t("common.close")).clicked() {
                        close = true;
                    }
                });
            },
        );
        if dismiss_notice {
            self.notice_banner = None;
        }
        if !keep_open || close {
            self.gallery_preview_url = None;
            self.gallery_preview_loading = false;
            self.gallery_preview_error = None;
            self.gallery_preview_texture = None;
        }
    }
}
