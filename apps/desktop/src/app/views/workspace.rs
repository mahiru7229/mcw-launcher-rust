use crate::app::platform::*;
use crate::app::*;

impl McwApp {
    pub(crate) fn render_backups_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        inst: &Instance,
        busy: bool,
    ) {
        let p = self.palette;
        let disabled = busy || self.backup_busy;

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Backup Note:").strong());
            let backup_enter = submitted_on_enter(
                &ui.add(
                    TextEdit::singleline(&mut self.backup_note_input)
                        .hint_text("Optional note (e.g. before installing mods)...")
                        .desired_width(260.0),
                ),
            );
            let create_btn = Button::new(
                RichText::new(if self.backup_busy {
                    "Working..."
                } else {
                    "Create Backup"
                })
                .color(p.accent_text)
                .strong(),
            )
            .fill(p.accent);
            let resp = ui.add_enabled(!disabled, create_btn);
            if busy {
                resp.on_disabled_hover_text("Stop the instance before creating a backup");
            } else if resp.clicked() || backup_enter {
                self.start_backup_create(ctx);
            }
            if ui.button("Refresh").clicked() {
                self.load_backups_async(&inst.instance_id, ctx, true);
            }
        });

        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("Saved Backups ({})", self.selected_backups.len()))
                .strong()
                .color(p.text),
        );
        ui.add_space(4.0);

        if self.selected_backups.is_empty() {
            let msg = if self.loading_backups.contains(&inst.instance_id) {
                "Loading backups..."
            } else {
                "No backups created for this instance yet."
            };
            ui.label(RichText::new(msg).color(p.text_muted));
            return;
        }

        let mut delete_id: Option<String> = None;
        ScrollArea::vertical()
            .id_salt("backups_list_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for b in &self.selected_backups {
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&b.id).monospace().strong());
                                    let note_str = if b.note.is_empty() {
                                        "No note".to_string()
                                    } else {
                                        b.note.clone()
                                    };
                                    ui.label(
                                        RichText::new(format!(
                                            "{}  ·  {}",
                                            format_bytes(b.size_bytes),
                                            note_str
                                        ))
                                        .size(11.5)
                                        .color(p.text_muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let confirm_key = format!("backup:{}", b.id);
                                    if inline_danger_confirm_button(
                                        ui,
                                        p,
                                        &mut self.pending_inline_confirm,
                                        &confirm_key,
                                        "Delete",
                                        "Confirm Delete",
                                        !disabled,
                                        false,
                                    ) {
                                        delete_id = Some(b.id.clone());
                                    }
                                    if ui.add_enabled(!disabled, Button::new("Restore")).clicked() {
                                        self.pending_restore_backup_id = Some(b.id.clone());
                                    }
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(id) = delete_id {
            match BackupManager::new(&self.paths).delete_backup(&inst.instance_id, &id) {
                Ok(()) => {
                    self.backups_cache.remove(&inst.instance_id);
                    self.load_backups_async(&inst.instance_id, ctx, true);
                    self.notice_banner = Some((format!("Deleted backup '{id}'."), false));
                }
                Err(e) => {
                    self.notice_banner = Some((format!("Failed to delete backup: {e}"), true));
                }
            }
        }
    }

    pub(crate) fn render_mods_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        inst: &Instance,
    ) {
        if self.instance_inline_browser == Some(BrowserCategory::Mods) {
            self.render_inline_instance_browser(ui, ctx);
            return;
        }
        let p = self.palette;
        let mods_dir = self.paths.minecraft_dir(&inst.instance_id).join("mods");
        let inst_dir = self.paths.instance_dir(&inst.instance_id);
        self.ensure_provenance_cached(&inst.instance_id);
        let modpack_protected = self.is_instance_modpack_protected(inst);
        let has_official_pack = self.cached_installed_pack(&inst.instance_id).is_some();
        let unlocked_updates = self
            .mod_update_candidates
            .iter()
            .filter(|c| c.update_available && !c.locked)
            .count();

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("Installed Mods ({})", self.selected_mods.len()))
                    .strong()
                    .color(p.text),
            );
            let can_install = !inst.mod_loader.is_vanilla();
            let add_btn = Button::new(RichText::new("+ Add Mod").color(p.accent_text).strong())
                .fill(p.accent)
                .corner_radius(CornerRadius::same(8));
            let add_resp = ui.add_enabled(can_install, add_btn);
            if !can_install {
                add_resp.on_disabled_hover_text("Vanilla instances cannot install mods");
            } else if add_resp.clicked() {
                self.open_content_browser(BrowserCategory::Mods, None, ctx);
            }

            if has_official_pack {
                let busy = self.is_instance_busy(&inst.instance_id);
                if ui
                    .add_enabled(!busy, Button::new("Check Modpack Update"))
                    .on_disabled_hover_text("Stop the instance before updating")
                    .clicked()
                {
                    self.open_modpack_update_window(inst.instance_id.clone(), ctx);
                }
            }
            if !modpack_protected {
                let check_lbl = if self.checking_mod_updates {
                    "Checking Updates..."
                } else {
                    "Check Mod Updates"
                };
                if ui
                    .add_enabled(!self.checking_mod_updates, Button::new(check_lbl))
                    .clicked()
                {
                    self.start_check_mod_updates(ctx);
                }
                if unlocked_updates > 0 {
                    let upd_btn = Button::new(
                        RichText::new(format!("Update Unlocked ({unlocked_updates})"))
                            .color(p.accent_text)
                            .strong(),
                    )
                    .fill(p.accent);
                    if ui.add(upd_btn).clicked() {
                        self.start_apply_mod_updates(ctx);
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("More ▾", |ui| {
                    ui.set_min_width(180.0);
                    if ui
                        .add_enabled(can_install, Button::new("Import Local .jar..."))
                        .clicked()
                    {
                        if let Some(chosen) = pick_file_dialog(
                            "Import Mod JAR",
                            "Mod JAR (*.jar;*.jar.disabled)|*.jar;*.jar.disabled|All Files (*.*)|*.*",
                        ) {
                            self.import_local_mod_files(&inst.instance_id, &[chosen], ctx);
                        }
                        ui.close_menu();
                    }
                    if ui.button("Export Modlist...").clicked() {
                        let default_name = format!("{}-modlist.md", inst.instance_id);
                        if let Some(dest_path) = save_file_dialog(
                            "Export Modlist",
                            "Markdown (*.md)|*.md|Text File (*.txt)|*.txt|All Files (*.*)|*.*",
                            &default_name,
                        ) {
                            let as_md = !dest_path
                                .extension()
                                .and_then(|e| e.to_str())
                                .is_some_and(|e| e.eq_ignore_ascii_case("txt"));
                            let body = format_modlist_export(
                                &inst.name,
                                &inst.version_id,
                                &inst.mod_loader.name,
                                &self.selected_mods,
                                as_md,
                            );
                            match std::fs::write(&dest_path, body) {
                                Ok(()) => {
                                    self.notice_banner = Some((
                                        format!("Exported modlist to {}", dest_path.display()),
                                        false,
                                    ));
                                }
                                Err(e) => {
                                    self.notice_banner =
                                        Some((format!("Failed to export modlist: {e}"), true));
                                }
                            }
                        }
                        ui.close_menu();
                    }
                    if ui.button("Add JarMod (.jar/.zip)...").clicked() {
                        if let Some(chosen) = pick_file_dialog(
                            "Add JarMod",
                            "JarMod (*.jar;*.zip)|*.jar;*.zip|All Files (*.*)|*.*",
                        ) {
                            match add_instance_jarmod(&inst_dir, &chosen) {
                                Ok(name) => {
                                    self.cached_jarmods_for.clear();
                                    self.notice_banner =
                                        Some((format!("Added JarMod '{name}'."), false));
                                }
                                Err(e) => {
                                    self.notice_banner =
                                        Some((format!("Failed to add JarMod: {e}"), true));
                                }
                            }
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Open mods/ Folder").clicked() {
                        let _ = std::fs::create_dir_all(&mods_dir);
                        open_external(&mods_dir.display().to_string());
                        ui.close_menu();
                    }
                    if ui.button("Refresh Local").clicked() {
                        self.cached_jarmods_for.clear();
                        self.load_mods_async(&inst.instance_id, ctx, true);
                        ui.close_menu();
                    }
                });
            });
        });
        let mut open_compat_repair = false;
        if !modpack_protected {
            if let Some(ref compat_rep) = self.mod_compat_report {
                if !compat_rep.issues.is_empty() {
                    ui.add_space(4.0);
                    let frame_col = if compat_rep.error_count > 0 {
                        p.danger
                    } else {
                        p.warning
                    };
                    Frame::new()
                        .fill(p.elevated)
                        .stroke(Stroke::new(1.0_f32, frame_col))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Compatibility Check: {} error(s), {} warning(s)",
                                        compat_rep.error_count, compat_rep.warning_count
                                    ))
                                    .strong()
                                    .size(11.5)
                                    .color(frame_col),
                                );
                                if ui.button("Open Repair Center...").clicked() {
                                    open_compat_repair = true;
                                }
                            });
                            for issue in compat_rep.issues.iter().take(2) {
                                ui.label(
                                    RichText::new(format!("• {}", issue.message))
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                            }
                        });
                }
            }
        }
        if open_compat_repair {
            self.open_repair_center(&inst.instance_id, ctx);
        }

        if self.cached_jarmods_for != inst.instance_id {
            self.cached_patches = list_instance_patches(&inst_dir);
            self.cached_jarmods = list_instance_jarmods(&inst_dir);
            self.cached_jarmods_for = inst.instance_id.clone();
        }
        let is_legacy_inst = matches!(
            inst.mod_loader.name.to_ascii_lowercase().as_str(),
            "babric" | "ornithe" | "legacyfabric"
        ) || inst.version_id.starts_with("b1.")
            || inst.version_id.starts_with("a1.")
            || inst.version_id.starts_with("c0.")
            || inst.version_id.starts_with("rd-");
        if !self.cached_patches.is_empty() || !self.cached_jarmods.is_empty() || is_legacy_inst {
            let busy = self.is_instance_busy(&inst.instance_id);
            let default_open = !self.cached_patches.is_empty() || !self.cached_jarmods.is_empty();
            ui.add_space(4.0);
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let hdr = format!(
                        "Patches ({}) & JarMods ({})",
                        self.cached_patches.len(),
                        self.cached_jarmods.len()
                    );
                    egui::CollapsingHeader::new(RichText::new(hdr).strong().color(p.text))
                        .id_salt(("jarmods_patches_hdr", &inst.instance_id))
                        .default_open(default_open)
                        .show(ui, |ui| {
                            if !self.cached_patches.is_empty() {
                                ui.label(
                                    RichText::new("Prism Patches (from mmc-pack.json / patches/):")
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                                for patch in &self.cached_patches {
                                    let mark = if patch.has_patch_file { "patch" } else { "meta" };
                                    ui.label(
                                        RichText::new(format!(
                                            "• {}  {}  [{}]",
                                            patch.name, patch.version, mark
                                        ))
                                        .size(11.5)
                                        .monospace()
                                        .color(p.text),
                                    );
                                }
                                ui.add_space(4.0);
                            }

                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(!busy, Button::new("+ Add JarMod (.jar/.zip)"))
                                    .clicked()
                                {
                                    if let Some(chosen) = pick_file_dialog(
                                        "Add JarMod",
                                        "JarMod (*.jar;*.zip)|*.jar;*.zip|All Files (*.*)|*.*",
                                    ) {
                                        match add_instance_jarmod(&inst_dir, &chosen) {
                                            Ok(name) => {
                                                self.cached_jarmods_for.clear();
                                                self.notice_banner = Some((
                                                    format!("Added JarMod '{name}'."),
                                                    false,
                                                ));
                                            }
                                            Err(e) => {
                                                self.notice_banner = Some((
                                                    format!("Failed to add JarMod: {e}"),
                                                    true,
                                                ));
                                            }
                                        }
                                    }
                                }
                                if ui.button("Open jarmods/ Folder").clicked() {
                                    let jm_dir = inst_dir.join("jarmods");
                                    let _ = std::fs::create_dir_all(&jm_dir);
                                    open_external(&jm_dir.display().to_string());
                                }
                            });

                            if self.cached_jarmods.is_empty() {
                                ui.label(
                                    RichText::new("No JarMods configured. Order matters: lower entries override earlier ones.")
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                            } else {
                                let jarmods_snapshot = self.cached_jarmods.clone();
                                let mut pending_confirm = self.pending_inline_confirm.clone();
                                let mut move_req: Option<(usize, isize)> = None;
                                let mut remove_req: Option<String> = None;
                                for (idx, jm) in jarmods_snapshot.iter().enumerate() {
                                    let key = format!("jarmod:{}:{}", inst.instance_id, jm.filename);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{}. {} ({:.1} KB)",
                                                idx + 1,
                                                jm.filename,
                                                jm.size_bytes as f64 / 1024.0
                                            ))
                                            .size(11.5)
                                            .color(p.text),
                                        );
                                        if ui
                                            .add_enabled(!busy && idx > 0, Button::new("↑").small())
                                            .on_hover_text("Move up")
                                            .clicked()
                                        {
                                            move_req = Some((idx, -1));
                                        }
                                        if ui
                                            .add_enabled(
                                                !busy && idx + 1 < jarmods_snapshot.len(),
                                                Button::new("↓").small(),
                                            )
                                            .on_hover_text("Move down")
                                            .clicked()
                                        {
                                            move_req = Some((idx, 1));
                                        }
                                        if pending_confirm.as_deref() == Some(key.as_str()) {
                                            if ui
                                                .add(
                                                    Button::new(
                                                        RichText::new("Confirm")
                                                            .color(Color32::WHITE),
                                                    )
                                                    .fill(p.danger)
                                                    .small(),
                                                )
                                                .clicked()
                                            {
                                                remove_req = Some(jm.filename.clone());
                                                pending_confirm = None;
                                            }
                                            if ui.add(Button::new("Cancel").small()).clicked() {
                                                pending_confirm = None;
                                            }
                                        } else if ui
                                            .add_enabled(!busy, Button::new("Remove").small())
                                            .clicked()
                                        {
                                            pending_confirm = Some(key);
                                        }
                                    });
                                }
                                self.pending_inline_confirm = pending_confirm;
                                if let Some((idx, delta)) = move_req {
                                    if let Err(e) =
                                        reorder_instance_jarmod(&inst_dir, idx, delta)
                                    {
                                        self.notice_banner = Some((
                                            format!("Failed to reorder JarMod: {e}"),
                                            true,
                                        ));
                                    } else {
                                        self.cached_jarmods_for.clear();
                                    }
                                }
                                if let Some(fname) = remove_req {
                                    match remove_instance_jarmod(&inst_dir, &fname) {
                                        Ok(()) => {
                                            self.cached_jarmods_for.clear();
                                            self.notice_banner = Some((
                                                format!("Removed JarMod '{fname}'."),
                                                false,
                                            ));
                                        }
                                        Err(e) => {
                                            self.notice_banner = Some((
                                                format!("Failed to remove JarMod: {e}"),
                                                true,
                                            ));
                                        }
                                    }
                                }
                            }
                        });
                });
        }
        ui.add_space(6.0);

        if self.selected_mods.is_empty() {
            self.selected_mod_files.clear();
            let msg = if self.loading_mods.contains(&inst.instance_id) {
                "Scanning mods/ in background..."
            } else {
                "No mods installed in this instance's mods/ folder. Click '+ Add Mod' to browse Modrinth or CurseForge."
            };
            ui.label(RichText::new(msg).color(p.text_muted));
            return;
        }

        if modpack_protected && self.mod_status_filter == "updates" {
            self.mod_status_filter = "all".to_string();
        }
        let installed_names: std::collections::HashSet<&str> = self
            .selected_mods
            .iter()
            .map(|m| m.file_name.as_str())
            .collect();
        self.selected_mod_files
            .retain(|name| installed_names.contains(name.as_str()));

        let update_clean_names: std::collections::HashSet<String> = if modpack_protected {
            std::collections::HashSet::new()
        } else {
            self.mod_update_candidates
                .iter()
                .filter(|c| c.update_available)
                .map(|c| {
                    c.current_file_name
                        .trim_end_matches(".disabled")
                        .to_string()
                })
                .collect()
        };

        let visible_mods: Vec<mcw_mods::ModInfo> = self
            .selected_mods
            .iter()
            .filter(|m| {
                let clean = m.file_name.trim_end_matches(".disabled");
                let has_upd = update_clean_names.contains(clean);
                matches_mod_filter(
                    m,
                    &self.mod_search_query,
                    &self.mod_status_filter,
                    &inst.mod_loader.name,
                    has_upd,
                )
            })
            .cloned()
            .collect();

        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.mod_search_query)
                    .hint_text("Filter installed mods...")
                    .desired_width(210.0),
            );
            let cur_filter_lbl = match self.mod_status_filter.as_str() {
                "enabled" => "Enabled",
                "disabled" => "Disabled",
                "updates" => "Updates Available",
                "incompatible" => "Incompatible",
                _ => "All",
            };
            egui::ComboBox::from_id_salt("cb_mod_status_filter")
                .selected_text(cur_filter_lbl)
                .width(150.0)
                .truncate()
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.mod_status_filter, "all".to_string(), "All");
                    ui.selectable_value(
                        &mut self.mod_status_filter,
                        "enabled".to_string(),
                        "Enabled",
                    );
                    ui.selectable_value(
                        &mut self.mod_status_filter,
                        "disabled".to_string(),
                        "Disabled",
                    );
                    if !modpack_protected {
                        ui.selectable_value(
                            &mut self.mod_status_filter,
                            "updates".to_string(),
                            "Updates Available",
                        );
                    }
                    ui.selectable_value(
                        &mut self.mod_status_filter,
                        "incompatible".to_string(),
                        "Incompatible",
                    );
                });
            if ui
                .add_enabled(!visible_mods.is_empty(), Button::new("Select Visible"))
                .clicked()
            {
                for m in &visible_mods {
                    self.selected_mod_files.insert(m.file_name.clone());
                }
            }
            if ui
                .add_enabled(
                    !self.selected_mod_files.is_empty(),
                    Button::new("Clear Selection"),
                )
                .clicked()
            {
                self.selected_mod_files.clear();
            }
            if visible_mods.len() != self.selected_mods.len() {
                ui.label(
                    RichText::new(format!(
                        "Showing {} / {}",
                        visible_mods.len(),
                        self.selected_mods.len()
                    ))
                    .size(11.5)
                    .color(p.text_muted),
                );
            }
        });
        ui.add_space(6.0);

        #[derive(Clone, Copy)]
        enum BulkModAction {
            Enable,
            Disable,
            Lock,
            Unlock,
            Remove,
        }
        let mut bulk_action: Option<BulkModAction> = None;
        if !self.selected_mod_files.is_empty() {
            Frame::new()
                .fill(p.elevated)
                .stroke(Stroke::new(1.0_f32, p.accent))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{} selected", self.selected_mod_files.len()))
                                .strong()
                                .color(p.accent),
                        );
                        if ui.button("Enable").clicked() {
                            bulk_action = Some(BulkModAction::Enable);
                        }
                        if ui.button("Disable").clicked() {
                            bulk_action = Some(BulkModAction::Disable);
                        }
                        if !modpack_protected {
                            if ui.button("Lock").clicked() {
                                bulk_action = Some(BulkModAction::Lock);
                            }
                            if ui.button("Unlock").clicked() {
                                bulk_action = Some(BulkModAction::Unlock);
                            }
                        }
                        if inline_danger_confirm_button(
                            ui,
                            p,
                            &mut self.pending_inline_confirm,
                            "bulk_mods",
                            "Remove",
                            "Confirm Remove",
                            true,
                            false,
                        ) {
                            bulk_action = Some(BulkModAction::Remove);
                        }
                        if ui.button("Clear").clicked() {
                            self.selected_mod_files.clear();
                        }
                    });
                });
            ui.add_space(6.0);
        }

        if visible_mods.is_empty() {
            ui.label(
                RichText::new("No installed mods match the current search or status filter.")
                    .color(p.text_muted),
            );
            return;
        }

        let mut toggle_action: Option<(String, bool)> = None;
        let mut delete_action: Option<String> = None;
        let mut lock_toggle_action: Option<(String, bool)> = None;
        let mod_updates_by_file: std::collections::HashMap<String, usize> = self
            .mod_update_candidates
            .iter()
            .enumerate()
            .filter(|(_, c)| c.update_available)
            .map(|(idx, c)| {
                (
                    c.current_file_name
                        .trim_end_matches(".disabled")
                        .to_ascii_lowercase(),
                    idx,
                )
            })
            .collect();
        let provenance = self.instance_provenance_cache.get(&inst.instance_id);
        let mut next_pending_confirm = self.pending_inline_confirm.clone();

        ScrollArea::vertical()
            .id_salt("local_mods_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for m in &visible_mods {
                    let compat = is_loader_compatible(m.loader, &inst.mod_loader.name);
                    let mut is_sel = self.selected_mod_files.contains(&m.file_name);
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if is_sel { p.accent } else { p.border },
                        ))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let row_w = ui.available_width();
                            ui.horizontal(|ui| {
                                if ui
                                    .checkbox(&mut is_sel, "")
                                    .on_hover_text("Select for bulk action")
                                    .changed()
                                {
                                    if is_sel {
                                        self.selected_mod_files.insert(m.file_name.clone());
                                    } else {
                                        self.selected_mod_files.remove(&m.file_name);
                                    }
                                }
                                let left_w = (row_w - 300.0).max(140.0);
                                ui.vertical(|ui| {
                                    ui.set_max_width(left_w);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add(
                                            egui::Label::new(RichText::new(&m.name).strong())
                                                .truncate(),
                                        );
                                        ui.label(
                                            RichText::new(&m.version)
                                                .monospace()
                                                .size(11.0)
                                                .color(p.text_muted),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{:?} · Java {}+",
                                                m.loader, m.required_java_major
                                            ))
                                            .size(11.0)
                                            .color(p.text_muted),
                                        );
                                        if !compat {
                                            ui.label(
                                                RichText::new("INCOMPATIBLE")
                                                    .size(11.0)
                                                    .color(p.warning),
                                            );
                                        }
                                        if !modpack_protected {
                                            let clean_fname =
                                                m.file_name.trim_end_matches(".disabled");
                                            let cand_opt = mod_updates_by_file
                                                .get(&clean_fname.to_ascii_lowercase())
                                                .and_then(|&idx| {
                                                    self.mod_update_candidates.get(idx)
                                                });
                                            if let Some(cand) = cand_opt {
                                                if cand.update_available {
                                                    let is_locked = cand.locked
                                                        || provenance.is_some_and(|prov| {
                                                            prov.mods.values().any(|e| {
                                                                e.locked
                                                                    && e.file_name
                                                                        .trim_end_matches(
                                                                            ".disabled",
                                                                        )
                                                                        .eq_ignore_ascii_case(
                                                                            clean_fname,
                                                                        )
                                                            })
                                                        });
                                                    let (badge_text, badge_color) = if is_locked {
                                                        (
                                                            format!(
                                                                "LOCKED (update: {})",
                                                                cand.latest_version_number
                                                            ),
                                                            p.warning,
                                                        )
                                                    } else {
                                                        (
                                                            format!(
                                                                "UPDATE -> {}",
                                                                cand.latest_version_number
                                                            ),
                                                            p.accent,
                                                        )
                                                    };
                                                    ui.label(
                                                        RichText::new(badge_text)
                                                            .strong()
                                                            .monospace()
                                                            .size(10.5)
                                                            .color(badge_color),
                                                    );
                                                }
                                            }
                                        }
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&m.file_name)
                                                .monospace()
                                                .size(11.0)
                                                .color(p.text_muted),
                                        )
                                        .truncate(),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let confirm_key = format!("mod:{}", m.file_name);
                                    if inline_danger_confirm_button(
                                        ui,
                                        p,
                                        &mut next_pending_confirm,
                                        &confirm_key,
                                        "Remove",
                                        "Confirm",
                                        true,
                                        false,
                                    ) {
                                        delete_action = Some(m.file_name.clone());
                                    }
                                    if !modpack_protected {
                                        let clean_fname = m.file_name.trim_end_matches(".disabled");
                                        if let Some(tracked) = provenance.and_then(|prov| {
                                            prov.mods.values().find(|e| {
                                                e.file_name
                                                    .trim_end_matches(".disabled")
                                                    .eq_ignore_ascii_case(clean_fname)
                                            })
                                        }) {
                                            let lock_lbl =
                                                if tracked.locked { "Locked" } else { "Lock" };
                                            let lock_col = if tracked.locked {
                                                p.warning
                                            } else {
                                                p.text_muted
                                            };
                                            if ui
                                                .button(
                                                    RichText::new(lock_lbl)
                                                        .size(11.0)
                                                        .color(lock_col),
                                                )
                                                .on_hover_text(
                                                    "Lock or unlock this mod to skip it during 'Update Unlocked' in MCW Launcher (does not block external or in-game sync mods)",
                                                )
                                                .clicked()
                                            {
                                                lock_toggle_action =
                                                    Some((m.file_name.clone(), !tracked.locked));
                                            }
                                        }
                                    }
                                    if render_mod_toggle_switch(ui, p, m.enabled)
                                        .on_hover_text("Toggle this mod Enabled / Disabled")
                                        .clicked()
                                    {
                                        toggle_action = Some((m.file_name.clone(), !m.enabled));
                                    }
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
            });
        self.pending_inline_confirm = next_pending_confirm;

        if let Some(action) = bulk_action {
            let targets: Vec<mcw_mods::ModInfo> = self
                .selected_mods
                .iter()
                .filter(|m| self.selected_mod_files.contains(&m.file_name))
                .cloned()
                .collect();
            let mut changed = 0usize;
            let mut errors = 0usize;
            match action {
                BulkModAction::Enable | BulkModAction::Disable => {
                    let enable = matches!(action, BulkModAction::Enable);
                    let mgr = ModManager::new(&mods_dir);
                    for m in &targets {
                        if m.enabled != enable {
                            match mgr.set_enabled(&m.file_name, enable) {
                                Ok(_) => changed += 1,
                                Err(_) => errors += 1,
                            }
                        }
                    }
                    let verb = if enable { "Enabled" } else { "Disabled" };
                    self.notice_banner = Some((
                        if errors > 0 {
                            format!("{verb} {changed} mod(s), {errors} failed.")
                        } else {
                            format!("{verb} {changed} mod(s).")
                        },
                        errors > 0,
                    ));
                    self.mods_cache.remove(&inst.instance_id);
                    self.load_mods_async(&inst.instance_id, ctx, true);
                }
                BulkModAction::Lock | BulkModAction::Unlock => {
                    let new_locked = matches!(action, BulkModAction::Lock);
                    for m in &targets {
                        if let Ok(true) = ModProvenanceRegistry::set_locked_by_filename(
                            &inst_dir,
                            &m.file_name,
                            new_locked,
                        ) {
                            changed += 1;
                            let clean = m.file_name.trim_end_matches(".disabled");
                            for c in &mut self.mod_update_candidates {
                                if c.current_file_name
                                    .trim_end_matches(".disabled")
                                    .eq_ignore_ascii_case(clean)
                                {
                                    c.locked = new_locked;
                                }
                            }
                        }
                    }
                    let verb = if new_locked { "Locked" } else { "Unlocked" };
                    if changed > 0 {
                        self.invalidate_instance_ui_caches(&inst.instance_id);
                    }
                    self.notice_banner = Some((format!("{verb} {changed} tracked mod(s)."), false));
                }
                BulkModAction::Remove => {
                    let mgr = ModManager::new(&mods_dir);
                    for m in &targets {
                        match mgr.delete(&m.file_name) {
                            Ok(()) => changed += 1,
                            Err(_) => errors += 1,
                        }
                    }
                    self.notice_banner = Some((
                        if errors > 0 {
                            format!("Removed {changed} mod(s), {errors} failed.")
                        } else {
                            format!("Removed {changed} mod(s).")
                        },
                        errors > 0,
                    ));
                    self.mods_cache.remove(&inst.instance_id);
                    self.invalidate_instance_ui_caches(&inst.instance_id);
                    self.load_mods_async(&inst.instance_id, ctx, true);
                }
            }
            self.selected_mod_files.clear();
            return;
        }

        if let Some((file_name, new_locked)) = lock_toggle_action {
            let _ =
                ModProvenanceRegistry::set_locked_by_filename(&inst_dir, &file_name, new_locked);
            self.invalidate_instance_ui_caches(&inst.instance_id);
            let clean = file_name.trim_end_matches(".disabled");
            for c in &mut self.mod_update_candidates {
                if c.current_file_name
                    .trim_end_matches(".disabled")
                    .eq_ignore_ascii_case(clean)
                {
                    c.locked = new_locked;
                }
            }
        }
        if let Some((file_name, enable)) = toggle_action {
            if let Err(e) = ModManager::new(&mods_dir).set_enabled(&file_name, enable) {
                self.notice_banner = Some((format!("Failed to toggle mod: {e}"), true));
            }
            self.mods_cache.remove(&inst.instance_id);
            self.invalidate_instance_ui_caches(&inst.instance_id);
            self.load_mods_async(&inst.instance_id, ctx, true);
        }
        if let Some(file_name) = delete_action {
            if let Err(e) = ModManager::new(&mods_dir).delete(&file_name) {
                self.notice_banner = Some((format!("Failed to delete mod: {e}"), true));
            }
            self.mods_cache.remove(&inst.instance_id);
            self.invalidate_instance_ui_caches(&inst.instance_id);
            self.load_mods_async(&inst.instance_id, ctx, true);
        }
    }

    pub(crate) fn render_content_pack_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        inst: &Instance,
        kind: ContentKind,
    ) {
        let p = self.palette;
        let mc_dir = self.paths.minecraft_dir(&inst.instance_id);

        let (kind_singular, section_title, browser_cat) = match kind {
            ContentKind::ResourcePack => (
                "Resource Pack",
                format!(
                    "Installed Resource Packs ({})",
                    self.selected_content_packs.len()
                ),
                BrowserCategory::ResourcePacks,
            ),
            ContentKind::ShaderPack => (
                "Shader Pack",
                format!(
                    "Installed Shader Packs ({})",
                    self.selected_content_packs.len()
                ),
                BrowserCategory::ShaderPacks,
            ),
            ContentKind::DataPack => (
                "Data Pack",
                format!(
                    "Installed Data Packs ({})",
                    self.selected_content_packs.len()
                ),
                BrowserCategory::DataPacks,
            ),
        };
        if self.instance_inline_browser == Some(browser_cat) {
            self.render_inline_instance_browser(ui, ctx);
            return;
        }

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(section_title).strong().color(p.text));
            let add_btn = Button::new(
                RichText::new(format!("+ Add {kind_singular}"))
                    .color(p.accent_text)
                    .strong(),
            )
            .fill(p.accent)
            .corner_radius(CornerRadius::same(8));
            if ui.add(add_btn).clicked() {
                self.open_content_browser(browser_cat, None, ctx);
            }
            if matches!(kind, ContentKind::ResourcePack | ContentKind::ShaderPack) {
                let is_checking_this =
                    self.checking_pack_updates && self.pack_updates_kind == Some(kind);
                let check_lbl = if is_checking_this {
                    "Checking Pack Updates..."
                } else {
                    "Check Pack Updates"
                };
                if ui
                    .add_enabled(!self.checking_pack_updates, Button::new(check_lbl))
                    .clicked()
                {
                    self.start_check_content_pack_updates(kind, ctx);
                }
                if self.pack_updates_kind == Some(kind) {
                    let pack_updatable = self
                        .pack_update_candidates
                        .iter()
                        .filter(|c| c.update_available)
                        .count();
                    if pack_updatable > 0 {
                        let upd_btn = Button::new(
                            RichText::new(format!("Update Packs ({pack_updatable})"))
                                .color(p.accent_text)
                                .strong(),
                        )
                        .fill(p.accent);
                        if ui.add(upd_btn).clicked() {
                            self.start_apply_content_pack_updates(kind, ctx);
                        }
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("More ▾", |ui| {
                    ui.set_min_width(180.0);
                    if ui.button("Import Local .zip...").clicked() {
                        if let Some(chosen) = pick_file_dialog(
                            "Import Pack Archive (.zip)",
                            "Pack Archive (*.zip;*.zip.disabled)|*.zip;*.zip.disabled|All Files (*.*)|*.*",
                        ) {
                            self.import_local_pack_files(&inst.instance_id, kind, &[chosen], ctx);
                        }
                        ui.close_menu();
                    }
                    let folder_dir = mc_dir.join(kind.folder_name());
                    if ui.button("Open Folder").clicked() {
                        let _ = std::fs::create_dir_all(&folder_dir);
                        open_external(&folder_dir.display().to_string());
                        ui.close_menu();
                    }
                    if ui.button("Refresh").clicked() {
                        self.load_content_packs_async(&inst.instance_id, kind, ctx, true);
                        ui.close_menu();
                    }
                });
            });
        });

        ui.add_space(6.0);

        if self.selected_content_packs.is_empty() {
            let msg = if self
                .loading_content_packs
                .contains(&(inst.instance_id.clone(), kind))
            {
                "Scanning folder in background..."
            } else {
                "No packs installed in this folder yet. Click '+ Add' above to browse Modrinth or CurseForge."
            };
            ui.label(RichText::new(msg).color(p.text_muted));
            return;
        }

        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.content_pack_search)
                    .hint_text(format!("Filter {kind_singular}s..."))
                    .desired_width(220.0),
            );
            if !self.content_pack_search.is_empty() && ui.small_button("Clear").clicked() {
                self.content_pack_search.clear();
            }
        });
        ui.add_space(6.0);

        self.ensure_pack_icons_loaded(ctx);
        let pack_q = self.content_pack_search.trim().to_ascii_lowercase();
        let visible_packs: Vec<&ContentPackInfo> = self
            .selected_content_packs
            .iter()
            .filter(|pack| {
                pack_q.is_empty()
                    || pack.display_name.to_ascii_lowercase().contains(&pack_q)
                    || pack.file_name.to_ascii_lowercase().contains(&pack_q)
            })
            .collect();

        if visible_packs.is_empty() {
            ui.label(RichText::new("No packs match your search filter.").color(p.text_muted));
            return;
        }

        let mut toggle_action: Option<(String, bool)> = None;
        let mut delete_action: Option<String> = None;
        let pack_updates_by_file: std::collections::HashMap<&str, &str> =
            if self.pack_updates_kind == Some(kind) {
                self.pack_update_candidates
                    .iter()
                    .filter(|c| c.update_available)
                    .map(|c| (c.file_name.as_str(), c.latest_version_number.as_str()))
                    .collect()
            } else {
                std::collections::HashMap::new()
            };
        let mut next_pending_confirm = self.pending_inline_confirm.clone();

        ScrollArea::vertical()
            .id_salt("local_content_packs_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for pack in &visible_packs {
                    let icon_tex = self
                        .pack_icon_textures
                        .get(&pack.path)
                        .and_then(|o| o.as_ref());
                    let pack_upd = pack_updates_by_file.get(pack.file_name.as_str()).copied();
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let row_w = ui.available_width();
                            ui.horizontal(|ui| {
                                if let Some(tex) = icon_tex {
                                    ui.add(
                                        egui::Image::new((tex.id(), Vec2::splat(32.0)))
                                            .corner_radius(CornerRadius::same(6)),
                                    );
                                } else {
                                    let (r, _) = ui.allocate_exact_size(
                                        Vec2::splat(32.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect(
                                        r,
                                        CornerRadius::same(6),
                                        p.elevated,
                                        Stroke::new(1.0_f32, p.border),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                let left_w = (row_w - 280.0).max(140.0);
                                ui.vertical(|ui| {
                                    ui.set_max_width(left_w);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&pack.display_name).strong(),
                                            )
                                            .truncate(),
                                        );
                                        if let Some(new_ver) = pack_upd {
                                            ui.label(
                                                RichText::new(format!("UPDATE -> {new_ver}"))
                                                    .strong()
                                                    .monospace()
                                                    .size(10.5)
                                                    .color(p.accent),
                                            );
                                        }
                                    });
                                    let meta = if pack.is_dir {
                                        format!("{} · Folder", pack.file_name)
                                    } else {
                                        format!(
                                            "{} · {}",
                                            pack.file_name,
                                            format_bytes(pack.size_bytes)
                                        )
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(meta)
                                                .monospace()
                                                .size(11.0)
                                                .color(p.text_muted),
                                        )
                                        .truncate(),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let confirm_key =
                                        format!("pack:{}:{}", kind.folder_name(), pack.file_name);
                                    if inline_danger_confirm_button(
                                        ui,
                                        p,
                                        &mut next_pending_confirm,
                                        &confirm_key,
                                        "Remove",
                                        "Confirm",
                                        true,
                                        false,
                                    ) {
                                        delete_action = Some(pack.file_name.clone());
                                    }
                                    if render_mod_toggle_switch(ui, p, pack.enabled)
                                        .on_hover_text("Toggle this pack Enabled / Disabled")
                                        .clicked()
                                    {
                                        toggle_action =
                                            Some((pack.file_name.clone(), !pack.enabled));
                                    }
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
            });
        self.pending_inline_confirm = next_pending_confirm;

        if let Some((file_name, enable)) = toggle_action {
            if let Err(e) = ContentPackManager::set_enabled(&mc_dir, kind, &file_name, enable) {
                self.notice_banner = Some((format!("Failed to toggle pack: {e}"), true));
            }
            self.content_packs_cache
                .remove(&(inst.instance_id.clone(), kind));
            self.load_content_packs_async(&inst.instance_id, kind, ctx, true);
        }
        if let Some(file_name) = delete_action {
            if let Err(e) = ContentPackManager::delete(&mc_dir, kind, &file_name) {
                self.notice_banner = Some((format!("Failed to delete pack: {e}"), true));
            }
            self.content_packs_cache
                .remove(&(inst.instance_id.clone(), kind));
            self.load_content_packs_async(&inst.instance_id, kind, ctx, true);
        }
    }

    pub(crate) fn render_worlds_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        inst: &Instance,
        busy: bool,
    ) {
        if self.instance_inline_browser == Some(BrowserCategory::DataPacks) {
            self.render_inline_instance_browser(ui, ctx);
            return;
        }
        if let Some(world_folder) = self.selected_world_datapacks_folder.clone() {
            self.render_world_datapacks_inline(ui, ctx, inst, &world_folder, busy);
            return;
        }
        let p = self.palette;
        let mc_dir = self.paths.minecraft_dir(&inst.instance_id);
        let saves_dir = mc_dir.join("saves");
        let quick_play_ok = is_quick_play_supported(&inst.version_id);
        let missing_manual = self
            .pending_manual_counts
            .get(&inst.instance_id)
            .copied()
            .unwrap_or(0);

        let mut import_world_clicked = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "Singleplayer Worlds ({})",
                    self.selected_worlds.len()
                ))
                .strong()
                .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Open saves/ Folder").clicked() {
                    let _ = std::fs::create_dir_all(&saves_dir);
                    open_external(&saves_dir.display().to_string());
                }
                if ui.button("Refresh").clicked() {
                    self.load_worlds_async(&inst.instance_id, ctx, true);
                }
                if ui
                    .add_enabled(!busy, Button::new("Import World (.zip)"))
                    .clicked()
                {
                    import_world_clicked = true;
                }
            });
        });
        if import_world_clicked {
            if let Some(chosen) = pick_file_dialog(
                "Import Minecraft World (.zip)",
                "World Archives (*.zip)|*.zip|All Files (*.*)|*.*",
            ) {
                match WorldManager::import_world(&mc_dir, &chosen) {
                    Ok(world_name) => {
                        self.worlds_cache.remove(&inst.instance_id);
                        self.load_worlds_async(&inst.instance_id, ctx, true);
                        self.notice_banner =
                            Some((format!("Imported world '{world_name}'."), false));
                    }
                    Err(e) => {
                        self.notice_banner = Some((format!("World import failed: {e}"), true));
                    }
                }
            }
        }

        ui.add_space(6.0);

        if self.selected_worlds.is_empty() {
            let msg = if self.loading_worlds.contains(&inst.instance_id) {
                "Scanning saves/ in background..."
            } else {
                "No singleplayer worlds found in this instance's saves/ folder."
            };
            ui.label(RichText::new(msg).color(p.text_muted));
            return;
        }

        let mut quick_play_target: Option<String> = None;
        let mut world_shortcut_target: Option<String> = None;
        let mut datapacks_target: Option<String> = None;
        let mut copy_seed_target: Option<i64> = None;
        let mut export_world_target: Option<String> = None;
        let mut duplicate_target: Option<String> = None;
        let mut backup_target: Option<String> = None;
        let mut delete_target: Option<String> = None;

        ScrollArea::vertical()
            .id_salt("worlds_list_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let worlds_snapshot = self.selected_worlds.clone();
                for w in &worlds_snapshot {
                    let world_tex = w
                        .icon_path
                        .as_deref()
                        .and_then(|ip| self.load_world_icon_texture(ip, ctx));
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                if let Some(ref tex) = world_tex {
                                    ui.add(
                                        egui::Image::new(tex)
                                            .fit_to_exact_size(Vec2::splat(42.0))
                                            .corner_radius(CornerRadius::same(6)),
                                    );
                                } else {
                                    Frame::new()
                                        .fill(p.elevated)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(CornerRadius::same(6))
                                        .show(ui, |ui| {
                                            ui.set_min_size(Vec2::splat(42.0));
                                            ui.centered_and_justified(|ui| {
                                                ui.label(
                                                    RichText::new("W").strong().color(p.text_muted),
                                                );
                                            });
                                        });
                                }
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(&w.display_name).strong().size(13.5),
                                        );
                                        let mode_color =
                                            if w.is_hardcore { p.danger } else { p.accent };
                                        ui.label(
                                            RichText::new(w.game_mode.to_uppercase())
                                                .monospace()
                                                .size(10.5)
                                                .color(mode_color),
                                        );
                                        if !w.version_name.is_empty() {
                                            ui.label(
                                                RichText::new(format!("MC {}", w.version_name))
                                                    .monospace()
                                                    .size(11.0)
                                                    .color(p.text_muted),
                                            );
                                        }
                                        if let Some(seed) = w.seed {
                                            ui.label(
                                                RichText::new(format!("Seed: {seed}"))
                                                    .monospace()
                                                    .size(10.5)
                                                    .color(p.text_muted),
                                            );
                                        }
                                    });
                                    ui.label(
                                        RichText::new(format!(
                                            "{} · {}",
                                            w.folder_name,
                                            format_bytes(w.size_bytes)
                                        ))
                                        .monospace()
                                        .size(11.0)
                                        .color(p.text_muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.menu_button("•••", |ui| {
                                        ui.set_min_width(180.0);
                                        if let Some(seed) = w.seed {
                                            if ui.button("Copy Seed").clicked() {
                                                copy_seed_target = Some(seed);
                                                ui.close_menu();
                                            }
                                        }
                                        if ui.add_enabled(!busy, Button::new("Duplicate")).clicked()
                                        {
                                            duplicate_target = Some(w.folder_name.clone());
                                            ui.close_menu();
                                        }
                                        if ui
                                            .add_enabled(!busy, Button::new("Export World (.zip)"))
                                            .clicked()
                                        {
                                            export_world_target = Some(w.folder_name.clone());
                                            ui.close_menu();
                                        }
                                        if ui
                                            .add_enabled(!busy, Button::new("Backup World (.zip)"))
                                            .clicked()
                                        {
                                            backup_target = Some(w.folder_name.clone());
                                            ui.close_menu();
                                        }
                                        if quick_play_ok && ui.button("Create Shortcut").clicked() {
                                            world_shortcut_target = Some(w.folder_name.clone());
                                            ui.close_menu();
                                        }
                                        if ui.button("Open Folder").clicked() {
                                            open_external(&w.folder_path.display().to_string());
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if ui
                                            .add_enabled(
                                                !busy,
                                                Button::new(
                                                    RichText::new("Delete").color(p.danger),
                                                ),
                                            )
                                            .clicked()
                                        {
                                            delete_target = Some(w.folder_name.clone());
                                            ui.close_menu();
                                        }
                                    });
                                    if ui.button("Data Packs").clicked() {
                                        datapacks_target = Some(w.folder_name.clone());
                                    }
                                    if quick_play_ok {
                                        let can_play = !busy && missing_manual == 0;
                                        let play_btn = Button::new(
                                            RichText::new("Quick Play")
                                                .color(p.accent_text)
                                                .strong(),
                                        )
                                        .fill(p.accent);
                                        if ui.add_enabled(can_play, play_btn).clicked() {
                                            quick_play_target = Some(w.folder_name.clone());
                                        }
                                    }
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(seed) = copy_seed_target {
            ctx.copy_text(seed.to_string());
            self.notice_banner = Some((format!("Copied world seed: {seed}"), false));
        }
        if let Some(folder) = export_world_target {
            let default_name = format!("{folder}.zip");
            if let Some(dest_path) = save_file_dialog(
                "Export World (.zip)",
                "Zip Archive (*.zip)|*.zip|All Files (*.*)|*.*",
                &default_name,
            ) {
                match WorldManager::export_world(&mc_dir, &folder, &dest_path) {
                    Ok(count) => {
                        self.notice_banner = Some((
                            format!(
                                "Exported world '{}' ({count} files) to {}",
                                folder,
                                dest_path.display()
                            ),
                            false,
                        ));
                    }
                    Err(e) => {
                        self.notice_banner = Some((format!("World export failed: {e}"), true));
                    }
                }
            }
        }
        if let Some(folder) = quick_play_target {
            self.start_launch_with_world(Some(folder), ctx);
        }
        if let Some(folder) = world_shortcut_target {
            self.handle_create_target_shortcut(inst, Some(&folder), None);
        }
        if let Some(folder) = backup_target {
            let default_name = format!("world_{folder}.zip");
            if let Some(dest_path) = save_file_dialog(
                "Save World Backup (.zip)",
                "Zip Archive (*.zip)|*.zip|All Files (*.*)|*.*",
                &default_name,
            ) {
                match WorldManager::backup_world(&mc_dir, &folder, None) {
                    Ok(zip_path) => {
                        let final_path = if dest_path != zip_path {
                            let _ = std::fs::copy(&zip_path, &dest_path);
                            dest_path
                        } else {
                            zip_path
                        };
                        self.notice_banner = Some((
                            format!("Backed up world '{}' to {}", folder, final_path.display()),
                            false,
                        ));
                    }
                    Err(e) => {
                        self.notice_banner = Some((format!("World backup failed: {e}"), true));
                    }
                }
            }
        }
        if let Some(folder) = duplicate_target {
            match WorldManager::duplicate_world(&mc_dir, &folder) {
                Ok(dup) => {
                    self.worlds_cache.remove(&inst.instance_id);
                    self.load_worlds_async(&inst.instance_id, ctx, true);
                    self.notice_banner = Some((
                        format!("Duplicated world '{}' -> '{}'.", folder, dup.folder_name),
                        false,
                    ));
                }
                Err(e) => {
                    self.notice_banner = Some((format!("Duplicate world failed: {e}"), true));
                }
            }
        }
        if let Some(folder) = delete_target {
            self.pending_delete_world = Some((inst.instance_id.clone(), folder));
        }
        if let Some(folder) = datapacks_target {
            self.selected_world_datapacks = WorldManager::list_datapacks(&mc_dir, &folder);
            self.selected_world_datapacks_folder = Some(folder);
        }
    }

    fn render_world_datapacks_inline(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        inst: &Instance,
        world_folder: &str,
        busy: bool,
    ) {
        let p = self.palette;
        let mc_dir = self.paths.minecraft_dir(&inst.instance_id);
        let dp_dir = mc_dir.join("saves").join(world_folder).join("datapacks");
        let world_display = self
            .selected_worlds
            .iter()
            .find(|w| w.folder_name == world_folder)
            .map(|w| w.display_name.clone())
            .unwrap_or_else(|| world_folder.to_string());

        let mut go_back = false;
        let mut open_add_browser = false;
        let mut import_clicked = false;
        let mut refresh_clicked = false;
        let mut toggle_pack: Option<(String, bool)> = None;
        let mut remove_pack: Option<String> = None;

        ui.horizontal_wrapped(|ui| {
            if ui.button("← Back to Worlds").clicked() {
                go_back = true;
            }
            ui.label(
                RichText::new(format!(
                    "Data Packs — {} ({})",
                    world_display,
                    self.selected_world_datapacks.len()
                ))
                .strong()
                .size(14.0)
                .color(p.text),
            );
            let add_btn = Button::new(
                RichText::new("+ Add Data Pack")
                    .color(p.accent_text)
                    .strong(),
            )
            .fill(p.accent)
            .corner_radius(CornerRadius::same(8));
            if ui.add_enabled(!busy, add_btn).clicked() {
                open_add_browser = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("More ▾", |ui| {
                    ui.set_min_width(180.0);
                    if ui
                        .add_enabled(!busy, Button::new("Import Local .zip..."))
                        .clicked()
                    {
                        import_clicked = true;
                        ui.close_menu();
                    }
                    if ui.button("Open datapacks/ Folder").clicked() {
                        let _ = std::fs::create_dir_all(&dp_dir);
                        open_external(&dp_dir.display().to_string());
                        ui.close_menu();
                    }
                    if ui.button("Refresh").clicked() {
                        refresh_clicked = true;
                        ui.close_menu();
                    }
                });
            });
        });
        ui.add_space(6.0);

        if self.selected_world_datapacks.is_empty() {
            ui.label(
                RichText::new(format!(
                    "No data packs in '{world_display}'. Click '+ Add Data Pack' or drop a .zip file here to install."
                ))
                .color(p.text_muted),
            );
        } else {
            ScrollArea::vertical()
                .id_salt("world_datapacks_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for pack in &self.selected_world_datapacks {
                        Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(&pack.display_name)
                                                .strong()
                                                .color(p.text),
                                        );
                                        let kind_tag = if pack.is_directory {
                                            "Folder"
                                        } else if pack.enabled {
                                            "Enabled"
                                        } else {
                                            "Disabled"
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "{} · {} · {}",
                                                pack.file_name,
                                                format_bytes(pack.size_bytes),
                                                kind_tag
                                            ))
                                            .monospace()
                                            .size(11.0)
                                            .color(p.text_muted),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let confirm_key =
                                            format!("datapack:{world_folder}:{}", pack.file_name);
                                        if inline_danger_confirm_button(
                                            ui,
                                            p,
                                            &mut self.pending_inline_confirm,
                                            &confirm_key,
                                            "Remove",
                                            "Confirm",
                                            !busy,
                                            false,
                                        ) {
                                            remove_pack = Some(pack.file_name.clone());
                                        }
                                        if !pack.is_directory
                                            && ui
                                                .add_enabled_ui(!busy, |ui| {
                                                    render_mod_toggle_switch(ui, p, pack.enabled)
                                                })
                                                .inner
                                                .clicked()
                                        {
                                            toggle_pack =
                                                Some((pack.file_name.clone(), !pack.enabled));
                                        }
                                    });
                                });
                            });
                        ui.add_space(4.0);
                    }
                });
        }

        if go_back {
            self.selected_world_datapacks_folder = None;
            self.selected_world_datapacks.clear();
        } else if open_add_browser {
            self.browser_datapack_world = world_folder.to_string();
            self.open_content_browser(BrowserCategory::DataPacks, None, ctx);
        } else if import_clicked {
            if let Some(chosen) = pick_file_dialog(
                "Import Data Pack (.zip)",
                "Data Pack Archives (*.zip)|*.zip|All Files (*.*)|*.*",
            ) {
                match WorldManager::import_datapack(&mc_dir, world_folder, &chosen) {
                    Ok(name) => {
                        self.selected_world_datapacks =
                            WorldManager::list_datapacks(&mc_dir, world_folder);
                        self.notice_banner = Some((
                            format!("Imported data pack '{name}' into '{world_display}'."),
                            false,
                        ));
                    }
                    Err(e) => {
                        self.notice_banner = Some((format!("Data pack import failed: {e}"), true));
                    }
                }
            }
        } else if refresh_clicked {
            self.selected_world_datapacks = WorldManager::list_datapacks(&mc_dir, world_folder);
        } else if let Some((file_name, enable)) = toggle_pack {
            match WorldManager::toggle_datapack(&mc_dir, world_folder, &file_name, enable) {
                Ok(_) => {
                    self.selected_world_datapacks =
                        WorldManager::list_datapacks(&mc_dir, world_folder);
                }
                Err(e) => {
                    self.notice_banner = Some((format!("Failed to toggle data pack: {e}"), true));
                }
            }
        } else if let Some(file_name) = remove_pack {
            match WorldManager::remove_datapack(&mc_dir, world_folder, &file_name) {
                Ok(()) => {
                    self.selected_world_datapacks =
                        WorldManager::list_datapacks(&mc_dir, world_folder);
                    self.notice_banner = Some((
                        format!("Removed data pack '{file_name}' from '{world_display}'."),
                        false,
                    ));
                }
                Err(e) => {
                    self.notice_banner = Some((format!("Failed to remove data pack: {e}"), true));
                }
            }
        }
    }

    pub(crate) fn render_screenshots_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        inst: &Instance,
    ) {
        let p = self.palette;
        let shots_dir = self
            .paths
            .minecraft_dir(&inst.instance_id)
            .join("screenshots");

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("Screenshots ({})", self.selected_screenshots.len()))
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Open screenshots/ Folder").clicked() {
                    let _ = std::fs::create_dir_all(&shots_dir);
                    open_external(&shots_dir.display().to_string());
                }
                if ui.button("Refresh").clicked() {
                    self.load_screenshots_async(&inst.instance_id, ctx, true);
                }
            });
        });

        ui.add_space(6.0);

        if self.selected_screenshots.is_empty() {
            let msg = if self.loading_screenshots.contains(&inst.instance_id) {
                "Scanning screenshots/ in background..."
            } else {
                "No screenshots captured in this instance yet (press F2 in-game)."
            };
            ui.label(RichText::new(msg).color(p.text_muted));
            return;
        }

        let mut delete_path: Option<PathBuf> = None;
        let mut open_preview: Option<PathBuf> = None;
        let (cols, _card_w, inner_w) =
            compute_screenshot_grid_layout((ui.available_width() - 14.0).max(200.0));
        let spacing = 10.0_f32;
        let img_w = inner_w;
        let img_h = (img_w * 0.5625).clamp(96.0, 165.0);
        let card_h = img_h + 88.0;
        let row_h = card_h + 8.0;
        let num_rows = self.selected_screenshots.len().div_ceil(cols);
        let mut rendered_rows: Option<std::ops::Range<usize>> = None;

        ScrollArea::vertical()
            .id_salt("screenshots_list_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, row_h, num_rows, |ui, row_range| {
                rendered_rows = Some(row_range.clone());
                for row_idx in row_range {
                    let start = row_idx * cols;
                    let end = (start + cols).min(self.selected_screenshots.len());
                    if start >= end {
                        continue;
                    }
                    let row = &self.selected_screenshots[start..end];
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for s in row {
                            let thumb_tex =
                                self.screenshot_thumbs.get(&s.path).and_then(|o| o.as_ref());
                            // Wrap each card in `ui.vertical` so Frame inherits TopDown layout
                            // instead of the row's left-to-right layout.
                            ui.vertical(|ui| {
                                Frame::new()
                                    .fill(p.surface)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.set_width(inner_w);
                                        ui.set_min_height((card_h - 18.0).max(img_h + 64.0));
                                        let box_size = Vec2::new(img_w, img_h);
                                        let box_resp = ui.allocate_ui_with_layout(
                                            box_size,
                                            Layout::centered_and_justified(
                                                egui::Direction::LeftToRight,
                                            ),
                                            |ui| {
                                                let rect = ui.max_rect();
                                                ui.painter().rect_filled(
                                                    rect,
                                                    CornerRadius::same(8),
                                                    p.elevated,
                                                );
                                                if let Some(tex) = thumb_tex {
                                                    ui.add(
                                                        egui::Image::new(tex)
                                                            .fit_to_exact_size(box_size)
                                                            .corner_radius(CornerRadius::same(8)),
                                                    );
                                                } else {
                                                    ui.painter().text(
                                                        rect.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        "Loading...",
                                                        egui::FontId::proportional(11.5),
                                                        p.text_muted,
                                                    );
                                                }
                                                ui.interact(
                                                    rect,
                                                    ui.make_persistent_id((
                                                        "shot_card_img",
                                                        &s.path,
                                                    )),
                                                    egui::Sense::click(),
                                                )
                                            },
                                        );
                                        if box_resp
                                            .inner
                                            .on_hover_text("Click to preview & rename")
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            open_preview = Some(s.path.clone());
                                        }

                                        ui.add_space(6.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&s.file_name)
                                                    .monospace()
                                                    .strong()
                                                    .size(11.5),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(&s.file_name);
                                        ui.label(
                                            RichText::new(format_bytes(s.file_size_bytes))
                                                .monospace()
                                                .size(10.5)
                                                .color(p.text_muted),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal_wrapped(|ui| {
                                            if ui.small_button("Preview").clicked() {
                                                open_preview = Some(s.path.clone());
                                            }
                                            if ui.small_button("Open").clicked() {
                                                open_external(&s.path.display().to_string());
                                            }
                                            let confirm_key = format!("shot:{}", s.path.display());
                                            if inline_danger_confirm_button(
                                                ui,
                                                p,
                                                &mut self.pending_inline_confirm,
                                                &confirm_key,
                                                "Del",
                                                "Confirm",
                                                true,
                                                true,
                                            ) {
                                                delete_path = Some(s.path.clone());
                                            }
                                        });
                                    });
                            });
                        }
                    });
                    ui.add_space(8.0);
                }
            });

        if let Some(range) = rendered_rows {
            let lookahead_end = range.end.saturating_add(1).min(num_rows);
            let mut visible_paths: Vec<PathBuf> = Vec::new();
            for row_idx in range.start..lookahead_end {
                let start = row_idx * cols;
                let end = (start + cols).min(self.selected_screenshots.len());
                for s in &self.selected_screenshots[start..end] {
                    visible_paths.push(s.path.clone());
                }
            }
            self.last_visible_screenshot_count = visible_paths.len();
            for p_path in &visible_paths {
                self.ensure_screenshot_thumbnail(p_path, ctx);
            }
        }

        if let Some(path) = open_preview {
            self.screenshot_preview_rename_input = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            self.screenshot_preview_path = Some(path);
            self.screenshot_preview_loading = None;
            self.screenshot_preview_failed = None;
            self.screenshot_preview_texture = None;
        }
        if let Some(path) = delete_path {
            match ScreenshotManager::delete_screenshot(&path) {
                Ok(()) => {
                    self.screenshots_cache.remove(&inst.instance_id);
                    self.load_screenshots_async(&inst.instance_id, ctx, true);
                    self.notice_banner = Some(("Deleted screenshot.".to_string(), false));
                }
                Err(e) => {
                    self.notice_banner = Some((format!("Delete screenshot failed: {e}"), true));
                }
            }
        }
    }

    pub(crate) fn render_logs_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        inst: &Instance,
    ) {
        let p = self.palette;
        let log_file = self
            .paths
            .logs_root
            .join(format!("{}-latest.log", inst.instance_id));
        let (log_file_exists, latest_crash) = self.cached_log_status(&inst.instance_id);

        ui.horizontal_wrapped(|ui| {
            let lvl_lbl = match self.logs_level_filter.as_str() {
                "info" => "Level: INFO",
                "warn" => "Level: WARN",
                "error" => "Level: ERROR",
                _ => "Level: All",
            };
            egui::ComboBox::from_id_salt("cb_log_level_filter")
                .selected_text(lvl_lbl)
                .width(118.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.logs_level_filter,
                        "all".to_string(),
                        "Level: All",
                    );
                    ui.selectable_value(&mut self.logs_level_filter, "info".to_string(), "INFO");
                    ui.selectable_value(&mut self.logs_level_filter, "warn".to_string(), "WARN");
                    ui.selectable_value(&mut self.logs_level_filter, "error".to_string(), "ERROR");
                });
            ui.add(
                TextEdit::singleline(&mut self.logs_tab_search)
                    .hint_text("Filter logs...")
                    .desired_width(170.0),
            );
            if ui.button("Copy Logs").clicked() {
                if let Some(lines) = self.instance_logs.get(&inst.instance_id) {
                    let text: String = lines
                        .iter()
                        .map(|l| l.line.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.ctx().copy_text(text);
                }
            }
            if let Some(ref crash_path) = latest_crash {
                let crash_btn = Button::new(
                    RichText::new("Open Latest Crash Report")
                        .color(p.warning)
                        .strong(),
                );
                if ui.add(crash_btn).clicked() {
                    open_external(&crash_path.display().to_string());
                }
            }
            let upload_label = if self.uploading_mclogs {
                "Uploading..."
            } else {
                "Upload to mclo.gs"
            };
            let upload_btn = Button::new(RichText::new(upload_label).color(p.accent_text).strong())
                .fill(p.accent);
            if ui
                .add_enabled(!self.uploading_mclogs, upload_btn)
                .on_hover_text(
                    "Automatically redacts tokens, emails, and user paths before uploading",
                )
                .clicked()
            {
                let live_text = self
                    .instance_logs
                    .get(&inst.instance_id)
                    .map(|lines| {
                        lines
                            .iter()
                            .map(|l| l.line.text.as_str())
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                let content = if !live_text.trim().is_empty() {
                    live_text
                } else {
                    std::fs::read_to_string(&log_file).unwrap_or_default()
                };
                if content.trim().is_empty() {
                    self.notice_banner = Some((
                        "No live logs or latest.log file found to upload.".to_string(),
                        true,
                    ));
                } else {
                    self.start_mclogs_upload(content, ctx);
                }
            }
            if let Some(ref url) = self.last_mclogs_url {
                if ui.button("Open mclo.gs").clicked() {
                    open_external(url);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("More ▾", |ui| {
                    ui.set_min_width(196.0);
                    if log_file_exists && ui.button("Open Log File").clicked() {
                        open_external(&log_file.display().to_string());
                        ui.close_menu();
                    }
                    if ui.button("Export Diagnostics (.zip)").clicked() {
                        let epoch = unix_now_secs();
                        let default_name =
                            format!("mcw-diagnostics-{}-{epoch}.zip", inst.instance_id);
                        if let Some(out_zip) = save_file_dialog(
                            "Export Diagnostic Bundle (.zip)",
                            "Zip Archive (*.zip)|*.zip|All Files (*.*)|*.*",
                            &default_name,
                        ) {
                            self.start_export_diagnostics_bundle(inst, out_zip, ctx);
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Clear").clicked() {
                        self.instance_logs
                            .insert(inst.instance_id.clone(), VecDeque::new());
                        ui.close_menu();
                    }
                });
            });
        });

        ui.add_space(6.0);

        if let Some(summary) = self.crash_summaries.get(&inst.instance_id).cloned() {
            let mut dismiss_crash = false;
            let mut open_report = false;
            let mut export_diag = false;
            Frame::new()
                .fill(p.elevated)
                .stroke(Stroke::new(1.0_f32, p.danger))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("Crash Summary: {}", summary.title))
                                .strong()
                                .color(p.danger),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Dismiss").clicked() {
                                dismiss_crash = true;
                            }
                            if ui
                                .small_button(self.t("issue.export_diagnostics"))
                                .clicked()
                            {
                                export_diag = true;
                            }
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(self.t("issue.report_button"))
                                            .size(11.5)
                                            .color(p.accent_text)
                                            .strong(),
                                    )
                                    .fill(p.accent)
                                    .small(),
                                )
                                .clicked()
                            {
                                open_report = true;
                            }
                        });
                    });
                    ui.label(
                        RichText::new(&summary.likely_cause)
                            .size(12.0)
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new(format!("Suggestion: {}", summary.suggestion))
                            .size(11.5)
                            .color(p.accent),
                    );
                    for hint in &summary.culprit_hints {
                        ui.label(
                            RichText::new(format!("• {hint}"))
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    }
                });
            if open_report {
                self.open_issue_report_window(ctx);
            }
            if export_diag {
                let epoch = unix_now_secs();
                let default_name = format!("mcw-diagnostics-{}-{epoch}.zip", inst.instance_id);
                if let Some(out_zip) = save_file_dialog(
                    "Export Diagnostic Bundle (.zip)",
                    "Zip Archive (*.zip)|*.zip|All Files (*.*)|*.*",
                    &default_name,
                ) {
                    self.start_export_diagnostics_bundle(inst, out_zip, ctx);
                }
            }
            if dismiss_crash {
                self.crash_summaries.remove(&inst.instance_id);
            }
            ui.add_space(6.0);
        }

        let needle = self.logs_tab_search.trim().to_ascii_lowercase();
        Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let Some(lines) = self.instance_logs.get(&inst.instance_id) else {
                    ui.label(
                        RichText::new("No live logs captured for this session yet.")
                            .monospace()
                            .color(p.text_muted),
                    );
                    return;
                };
                if lines.is_empty() {
                    ui.label(
                        RichText::new("No live logs captured for this session yet.")
                            .monospace()
                            .color(p.text_muted),
                    );
                    return;
                }
                let filtered: Vec<usize> = lines
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, entry)| {
                        if self.logs_errors_only && !entry.errors_only_match {
                            return None;
                        }
                        if !crate::app::controllers::matches_log_level_flags(
                            entry.is_error,
                            entry.is_warn,
                            &self.logs_level_filter,
                        ) {
                            return None;
                        }
                        if !needle.is_empty()
                            && !entry.line.text.to_ascii_lowercase().contains(&needle)
                        {
                            return None;
                        }
                        Some(idx)
                    })
                    .collect();
                if filtered.is_empty() {
                    ui.label(
                        RichText::new("No log lines match the current filter.")
                            .monospace()
                            .color(p.text_muted),
                    );
                    return;
                }
                ScrollArea::both()
                    .id_salt("live_logs_scroll")
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show_rows(ui, 18.0, filtered.len(), |ui, row_range| {
                        for row_idx in row_range {
                            let entry = &lines[filtered[row_idx]];
                            let color = if entry.errors_only_match {
                                p.danger
                            } else if entry.is_warn {
                                p.warning
                            } else {
                                p.text
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&entry.line.text)
                                        .monospace()
                                        .size(11.5)
                                        .color(color),
                                )
                                .extend(),
                            );
                        }
                    });
            });
    }

    pub(crate) fn render_settings_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        inst: &Instance,
    ) {
        let p = self.palette;
        let preset_lbl = self.t("jvm_preset.label").to_string();
        let preset_options: [(JvmPresetId, String); 5] = [
            (
                JvmPresetId::Default,
                self.t(JvmPresetId::Default.i18n_key()).to_string(),
            ),
            (
                JvmPresetId::Aikar,
                self.t(JvmPresetId::Aikar.i18n_key()).to_string(),
            ),
            (
                JvmPresetId::Zgc,
                self.t(JvmPresetId::Zgc.i18n_key()).to_string(),
            ),
            (
                JvmPresetId::Shenandoah,
                self.t(JvmPresetId::Shenandoah.i18n_key()).to_string(),
            ),
            (
                JvmPresetId::Custom,
                self.t(JvmPresetId::Custom.i18n_key()).to_string(),
            ),
        ];

        let mc_dir = self.paths.minecraft_dir(&inst.instance_id);
        let tracked_pack = self.cached_installed_pack(&inst.instance_id);
        let optifine_state = self.cached_optifine_state(&inst.instance_id);
        let browse_lbl = self.t("instance_defaults.java.browse").to_string();
        let optifine_title_lbl = self.t("optifine.title").to_string();
        let optifine_choose_lbl = self.t("optifine.file.choose_title").to_string();
        let save_inst_lbl = self.t("instance_settings.save").to_string();
        let is_forge_family = matches!(
            inst.mod_loader.name.to_ascii_lowercase().as_str(),
            "forge" | "neoforge"
        );
        let last_status_text = match inst.last_exit_code {
            Some(code) => format!("{} (exit code: {code})", inst.last_launch_state),
            None => inst.last_launch_state.clone(),
        };

        let mut save_clicked = false;
        let mut dirty_save_now = false;
        let mut dirty_discard_now = false;
        let mut apply_runtime = false;
        let mut install_java_major: Option<u32> = None;
        let mut open_java_mgr = false;
        let mut optifine_install_mods = false;
        let mut optifine_launch_installer = false;
        let mut optifine_uninstall = false;

        if self.instance_settings_dirty {
            egui::TopBottomPanel::bottom("inst_settings_sticky_footer")
                .frame(
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.warning))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(12, 8)),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Unsaved changes in Instance Settings.")
                                .strong()
                                .color(p.warning),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Discard").clicked() {
                                dirty_discard_now = true;
                            }
                            let sb =
                                Button::new(RichText::new("Save").color(p.accent_text).strong())
                                    .fill(p.accent);
                            if ui.add(sb).clicked() {
                                dirty_save_now = true;
                            }
                        });
                    });
                });
        }

        let is_pack_default = self.cached_is_modpack(inst);
        let is_official_for_check = tracked_pack.is_some();
        let settings_before = self.selected_settings.clone();
        let jvm_before = self.edit_jvm_args_text.clone();
        let game_before = self.edit_game_args_text.clone();
        let env_before = self.edit_env_vars_text.clone();

        let Some(ref mut settings) = self.selected_settings else {
            return;
        };

        ScrollArea::vertical()
            .id_salt("instance_settings_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Instance Info").strong());
                        ui.add_space(4.0);
                        egui::Grid::new("inst_settings_info_grid")
                            .num_columns(2)
                            .spacing([18.0, 4.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Instance ID:").color(p.text_muted));
                                ui.label(RichText::new(&inst.instance_id).monospace());
                                ui.end_row();
                                ui.label(RichText::new("Game Directory:").color(p.text_muted));
                                ui.label(RichText::new(mc_dir.display().to_string()).monospace());
                                ui.end_row();
                                if let Some(ref pack) = tracked_pack {
                                    ui.label(RichText::new("Pack Origin:").color(p.text_muted));
                                    ui.label(
                                        RichText::new(format!(
                                            "{} · {} ({})",
                                            pack.provider, pack.pack_name, pack.version_name
                                        ))
                                        .monospace(),
                                    );
                                    ui.end_row();
                                }
                                if !inst.icon_origin.trim().is_empty()
                                    && !inst.icon_origin.eq_ignore_ascii_case("default")
                                {
                                    ui.label(RichText::new("Icon Origin:").color(p.text_muted));
                                    ui.label(RichText::new(&inst.icon_origin).monospace());
                                    ui.end_row();
                                }
                                ui.label(RichText::new("Last Status:").color(p.text_muted));
                                ui.label(RichText::new(&last_status_text).monospace());
                                ui.end_row();
                            });
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Instance Notes (notes.txt)")
                                .size(12.0)
                                .strong(),
                        );
                        ui.add_space(2.0);
                        ui.add(
                            TextEdit::multiline(&mut self.edit_instance_notes_text)
                                .hint_text("Write notes, modpack reminders, server IP, or TODOs for this instance...")
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        );
                    });
                ui.add_space(10.0);

                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Target Minecraft & Mod Loader").strong());
                        ui.add_space(6.0);
                        let supports_non_release = matches!(
                            self.edit_runtime_loader.to_ascii_lowercase().as_str(),
                            "vanilla" | "babric" | "ornithe" | "legacyfabric"
                        );
                        if !supports_non_release {
                            self.edit_runtime_show_snapshots = false;
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Minecraft Version:");
                            egui::ComboBox::from_id_salt("inst_settings_mc_ver_combo")
                                .selected_text(&self.edit_runtime_version)
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for (vid, vtype) in &self.available_versions {
                                        let is_release = vtype == "release";
                                        if !is_release
                                            && !(supports_non_release
                                                && self.edit_runtime_show_snapshots)
                                        {
                                            continue;
                                        }
                                        let label = if is_release {
                                            vid.clone()
                                        } else {
                                            format!("{vid} ({})", display_version_type(vtype))
                                        };
                                        ui.selectable_value(
                                            &mut self.edit_runtime_version,
                                            vid.clone(),
                                            label,
                                        );
                                    }
                                });
                            ui.add_space(6.0);
                            ui.label("Mod Loader:");
                            let loader_disp = display_loader_name(&self.edit_runtime_loader);
                            egui::ComboBox::from_id_salt("inst_settings_loader_combo")
                                .selected_text(&loader_disp)
                                .width(120.0)
                                .show_ui(ui, |ui| {
                                    for l in [
                                        "vanilla",
                                        "fabric",
                                        "quilt",
                                        "babric",
                                        "ornithe",
                                        "legacyfabric",
                                        "forge",
                                        "neoforge",
                                    ] {
                                        ui.selectable_value(
                                            &mut self.edit_runtime_loader,
                                            l.to_string(),
                                            display_loader_name(l),
                                        );
                                    }
                                });
                            if supports_non_release {
                                ui.checkbox(
                                    &mut self.edit_runtime_show_snapshots,
                                    "Show Snapshots / Beta",
                                );
                            }
                            if ui.button("Apply Version / Loader").clicked() {
                                apply_runtime = true;
                            }
                        });
                        ui.add_space(6.0);
                        let mut disable_prot =
                            settings.is_mod_repair_and_update_disabled(is_pack_default);
                        if ui
                            .checkbox(
                                &mut disable_prot,
                                "Disable Mod Repair & Mod Updates (Recommended for modpacks)",
                            )
                            .on_hover_text(
                                "Hides individual mod update checks and compatibility repair prompts in the Mods tab to avoid breaking curated modpacks.",
                            )
                            .changed()
                        {
                            settings.disable_mod_repair_and_updates = Some(disable_prot);
                        }

                        let mut disable_launch_chk =
                            settings.is_launch_checking_disabled(is_official_for_check);
                        if ui
                            .checkbox(
                                &mut disable_launch_chk,
                                "Disable pre-launch dependency checking (Recommended for modpacks)",
                            )
                            .on_hover_text(
                                "Skips pre-launch dependency warning modals across all modloaders while still writing findings to the Launcher Logs.",
                            )
                            .changed()
                        {
                            settings.disable_launch_checking = Some(disable_launch_chk);
                        }

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Account Override:");
                            let pref_lbl = match settings.preferred_account_uuid.as_deref() {
                                None => "Use Global Account".to_string(),
                                Some(uuid) => self
                                    .accounts
                                    .iter()
                                    .find(|a| a.uuid == uuid)
                                    .map(|a| {
                                        let kind = if a.account_type == AccountSource::Microsoft {
                                            "MSA"
                                        } else {
                                            "Offline"
                                        };
                                        format!("{} ({kind})", a.username)
                                    })
                                    .unwrap_or_else(|| "Missing account (Global fallback)".to_string()),
                            };
                            let aw = auto_combo_width(ui, &pref_lbl, 180.0, 280.0);
                            egui::ComboBox::from_id_salt("inst_account_override_combo")
                                .selected_text(&pref_lbl)
                                .width(aw)
                                .truncate()
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut settings.preferred_account_uuid,
                                        None,
                                        "Use Global Account",
                                    );
                                    for acc in &self.accounts {
                                        let kind = if acc.account_type == AccountSource::Microsoft {
                                            "MSA"
                                        } else {
                                            "Offline"
                                        };
                                        ui.selectable_value(
                                            &mut settings.preferred_account_uuid,
                                            Some(acc.uuid.clone()),
                                            format!("{} ({kind})", acc.username),
                                        );
                                    }
                                });
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);

                        ui.label(RichText::new("Memory & Window").strong());
                        let ram_cap = self.pc_ram_mb.clamp(4096, 65536);
                        ui.label(
                            RichText::new(format!("System RAM: {} MB", self.pc_ram_mb))
                                .size(11.0)
                                .color(p.text_muted),
                        );
                        ui.add_space(4.0);

                        ui.add(
                            egui::Slider::new(&mut settings.min_memory, 256..=ram_cap)
                                .step_by(256.0)
                                .suffix(" MB")
                                .text("Min RAM"),
                        );
                        ui.add(
                            egui::Slider::new(&mut settings.max_memory, 512..=ram_cap)
                                .step_by(256.0)
                                .suffix(" MB")
                                .text("Max RAM"),
                        );
                        if settings.min_memory > settings.max_memory {
                            ui.label(
                                RichText::new(
                                    "Warning: Min RAM is higher than Max RAM.",
                                )
                                .size(11.5)
                                .color(p.warning),
                            );
                        }

                        ui.horizontal(|ui| {
                            ui.label("Width:");
                            ui.add(egui::DragValue::new(&mut settings.width).range(320..=7680));
                            ui.label("Height:");
                            ui.add(egui::DragValue::new(&mut settings.height).range(240..=4320));
                            ui.checkbox(&mut settings.fullscreen, "Fullscreen");
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);

                        ui.label(RichText::new("Java Runtime").strong());
                        ui.add_space(6.0);

                        let current_java_label = settings
                            .java_path
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "Automatic (recommended)".to_string());

                        ui.horizontal_wrapped(|ui| {
                            egui::ComboBox::from_label("Java Executable")
                                .selected_text(current_java_label)
                                .width(360.0)
                                .truncate()
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut settings.java_path,
                                        None,
                                        "Automatic (recommended)",
                                    );
                                    for j in &self.java_installations {
                                        let label = format!(
                                            "Java {} ({}) - {}",
                                            j.major,
                                            j.version_string,
                                            j.path.display()
                                        );
                                        ui.selectable_value(
                                            &mut settings.java_path,
                                            Some(j.path.clone()),
                                            label,
                                        );
                                    }
                                });
                            if ui.button("Manage Java Runtimes...").clicked() {
                                open_java_mgr = true;
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for major in [25u32, 21, 17, 8] {
                                let installing = self.installing_java_majors.contains(&major);
                                let lbl = if installing {
                                    format!("Installing Java {major}...")
                                } else {
                                    format!("Install Temurin Java {major}")
                                };
                                if ui.add_enabled(!installing, Button::new(lbl)).clicked() {
                                    install_java_major = Some(major);
                                }
                            }
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);

                        // JVM Preset Dropdown + Custom JVM & Game Arguments
                        let current_jvm_lines: Vec<String> = self
                            .edit_jvm_args_text
                            .lines()
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let detected_preset = detect_preset(&current_jvm_lines);
                        let current_preset_text = preset_options
                            .iter()
                            .find(|(id, _)| *id == detected_preset)
                            .map(|(_, t)| t.clone())
                            .unwrap_or_else(|| "Custom".to_string());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&preset_lbl).strong());
                            egui::ComboBox::from_id_salt("inst_jvm_preset_combo")
                                .selected_text(current_preset_text)
                                .width(220.0)
                                .show_ui(ui, |ui| {
                                    for (preset, p_text) in &preset_options {
                                        let active = detected_preset == *preset;
                                        if ui.selectable_label(active, p_text).clicked()
                                            && *preset != JvmPresetId::Custom
                                        {
                                            self.edit_jvm_args_text =
                                                get_preset_flags(*preset).join("\n");
                                        }
                                    }
                                });
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new("JVM Arguments (one flag per line):").size(11.5).color(p.text_muted));
                        ui.add(
                            TextEdit::multiline(&mut self.edit_jvm_args_text)
                                .desired_rows(3)
                                .desired_width(520.0)
                                .font(egui::TextStyle::Monospace),
                        );
                        ui.add_space(4.0);
                        ui.label(RichText::new("Game Arguments (one flag per line):").size(11.5).color(p.text_muted));
                        ui.add(
                            TextEdit::multiline(&mut self.edit_game_args_text)
                                .desired_rows(2)
                                .desired_width(520.0)
                                .font(egui::TextStyle::Monospace),
                        );

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);

                        ui.label(RichText::new("Commands & Environment").strong());
                        ui.label(
                            RichText::new(
                                "Supports $INST_NAME, $INST_ID, $INST_DIR, $INST_MC_DIR, and $INST_JAVA in hook/env values.",
                            )
                            .size(11.0)
                            .color(p.text_muted),
                        );
                        ui.add_space(6.0);
                        egui::Grid::new("inst_commands_env_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Pre-launch command:");
                                ui.add(
                                    TextEdit::singleline(&mut settings.pre_launch_command)
                                        .desired_width(400.0)
                                        .font(egui::TextStyle::Monospace),
                                );
                                ui.end_row();
                                ui.label("Wrapper command:");
                                ui.add(
                                    TextEdit::singleline(&mut settings.wrapper_command)
                                        .hint_text("e.g. prime-run or env VAR=1")
                                        .desired_width(400.0)
                                        .font(egui::TextStyle::Monospace),
                                );
                                ui.end_row();
                                ui.label("Post-exit command:");
                                ui.add(
                                    TextEdit::singleline(&mut settings.post_exit_command)
                                        .desired_width(400.0)
                                        .font(egui::TextStyle::Monospace),
                                );
                                ui.end_row();
                            });
                        #[cfg(target_os = "linux")]
                        {
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.checkbox(
                                    &mut settings.enable_gamemode,
                                    "Enable GameMode (gamemoderun)",
                                );
                                ui.checkbox(
                                    &mut settings.enable_mangohud,
                                    "Enable MangoHud (mangohud)",
                                );
                            });
                        }
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Environment variables (KEY=VALUE, one per line):")
                                .size(11.5)
                                .color(p.text_muted),
                        );
                        ui.add(
                            TextEdit::multiline(&mut self.edit_env_vars_text)
                                .hint_text("MESA_GL_VERSION_OVERRIDE=4.6\n__GL_THREADED_OPTIMIZATIONS=1")
                                .desired_rows(2)
                                .desired_width(520.0)
                                .font(egui::TextStyle::Monospace),
                        );

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);

                        ui.label(RichText::new(&optifine_title_lbl).strong());
                        ui.add_space(4.0);
                        if optifine_state.installed {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Installed: OptiFine {} ({})",
                                        optifine_state.version_id, optifine_state.mode
                                    ))
                                    .monospace()
                                    .size(11.5)
                                    .color(p.accent),
                                );
                                if optifine_state.managed && ui.button("Uninstall OptiFine").clicked() {
                                    optifine_uninstall = true;
                                }
                            });
                            ui.add_space(4.0);
                        }
                        ui.label(
                            RichText::new(format!(
                                "Select or paste path to an official OptiFine_{}_*.jar file to validate and install.",
                                inst.version_id
                            ))
                            .size(11.5)
                            .color(p.text_muted),
                        );
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut self.optifine_jar_input)
                                    .hint_text("Select or paste path to OptiFine .jar...")
                                    .desired_width(300.0),
                            );
                            if ui.button(&browse_lbl).clicked() {
                                if let Some(chosen) = pick_file_dialog(
                                    &optifine_choose_lbl,
                                    "OptiFine JAR (*.jar)|*.jar|All Files (*.*)|*.*",
                                ) {
                                    self.optifine_jar_input = chosen.display().to_string();
                                }
                            }
                            if is_forge_family {
                                if ui.button("Install Managed Mod").clicked() {
                                    optifine_install_mods = true;
                                }
                            } else if ui
                                .add_enabled(
                                    !self.optifine_installing,
                                    Button::new(if self.optifine_installing {
                                        "Installing..."
                                    } else {
                                        "Install OptiFine Profile..."
                                    }),
                                )
                                .clicked()
                            {
                                optifine_launch_installer = true;
                            }
                            if ui.button("optifine.net").clicked() {
                                open_external(mcw_minecraft::OFFICIAL_OPTIFINE_URL);
                            }
                        });

                        ui.add_space(12.0);
                        let save_btn =
                            Button::new(RichText::new(&save_inst_lbl).color(p.accent_text).strong())
                                .fill(p.accent)
                                .corner_radius(CornerRadius::same(10));
                        if ui.add(save_btn).clicked() {
                            save_clicked = true;
                        }
                    });
            });

        if optifine_uninstall {
            match OptiFineManager::uninstall(&self.paths, inst) {
                Ok(true) => {
                    self.mods_cache.remove(&inst.instance_id);
                    self.invalidate_instance_ui_caches(&inst.instance_id);
                    self.notice_banner = Some((
                        "Uninstalled MCW-managed OptiFine successfully.".to_string(),
                        false,
                    ));
                }
                Ok(false) => {}
                Err(e) => {
                    self.notice_banner = Some((format!("OptiFine uninstall failed: {e}"), true));
                }
            }
        }
        if optifine_install_mods {
            let jar_path = PathBuf::from(self.optifine_jar_input.trim().trim_matches('"'));
            match OptiFineManager::install_managed_forge_mod(&self.paths, inst, &jar_path) {
                Ok(state) => {
                    self.mods_cache.remove(&inst.instance_id);
                    self.invalidate_instance_ui_caches(&inst.instance_id);
                    self.optifine_jar_input.clear();
                    self.notice_banner = Some((
                        format!("Installed managed OptiFine {} to mods/.", state.file_name),
                        false,
                    ));
                }
                Err(e) => {
                    self.notice_banner = Some((format!("OptiFine install failed: {e}"), true));
                }
            }
        }
        if optifine_launch_installer {
            let jar_path = PathBuf::from(self.optifine_jar_input.trim().trim_matches('"'));
            if inst.mod_loader.is_vanilla() {
                self.start_optifine_standalone_install(inst.clone(), jar_path, ctx);
            } else {
                let java_exe = self
                    .selected_settings
                    .as_ref()
                    .and_then(|s| s.java_path.clone())
                    .or_else(|| self.java_installations.first().map(|j| j.path.clone()));
                match java_exe {
                    Some(java) => match OptiFineManager::launch_official_installer(
                        &jar_path,
                        &java,
                        Some(&inst.version_id),
                    ) {
                        Ok(()) => {
                            self.notice_banner = Some((
                                "Launched official OptiFine installer window.".to_string(),
                                false,
                            ));
                        }
                        Err(e) => {
                            self.notice_banner =
                                Some((format!("OptiFine installer failed: {e}"), true));
                        }
                    },
                    None => {
                        self.notice_banner = Some((
                            "No Java runtime found. Install Java 17 or 21 first.".to_string(),
                            true,
                        ));
                    }
                }
            }
        }

        if apply_runtime {
            let new_loader = if self.edit_runtime_loader == "vanilla" {
                ModLoader::vanilla()
            } else {
                ModLoader {
                    name: self.edit_runtime_loader.clone(),
                    version: String::new(),
                }
            };
            let store = InstanceStore::new(&self.paths);
            match store.set_runtime_profile(
                &inst.instance_id,
                &self.edit_runtime_version,
                new_loader,
            ) {
                Ok(_) => {
                    self.reload_instances();
                    self.notice_banner = Some((
                        format!(
                            "Updated '{}' to Minecraft {} ({}).",
                            inst.name,
                            self.edit_runtime_version,
                            display_loader_name(&self.edit_runtime_loader)
                        ),
                        false,
                    ));
                }
                Err(e) => {
                    self.notice_banner =
                        Some((format!("Failed to update version/loader: {e}"), true));
                }
            }
        }

        if self.selected_settings.as_ref() != settings_before.as_ref()
            || self.edit_jvm_args_text != jvm_before
            || self.edit_game_args_text != game_before
            || self.edit_env_vars_text != env_before
            || self.edit_instance_notes_text != self.instance_notes_baseline
        {
            self.instance_settings_dirty = true;
        }

        if dirty_discard_now {
            self.discard_selected_instance_settings();
        } else if save_clicked || dirty_save_now {
            self.save_selected_instance_settings();
        }
        if let Some(major) = install_java_major {
            self.start_java_install(major, ctx);
        }
        if open_java_mgr {
            self.open_java_manager_window(ctx);
        }
    }
}

/// Renders a horizontal sliding toggle switch + explicit `Enabled` / `Disabled` label.
fn render_mod_toggle_switch(ui: &mut egui::Ui, p: ThemePalette, enabled: bool) -> egui::Response {
    let total_size = Vec2::new(106.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(total_size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let pill_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.center().y - 9.0),
            Vec2::new(34.0, 18.0),
        );
        let fill = if enabled { p.accent } else { p.elevated };
        let stroke_col = if hovered {
            p.text
        } else if enabled {
            p.accent
        } else {
            p.border
        };
        ui.painter()
            .rect_filled(pill_rect, CornerRadius::same(9), fill);
        ui.painter().rect_stroke(
            pill_rect,
            CornerRadius::same(9),
            Stroke::new(1.0_f32, stroke_col),
            egui::StrokeKind::Middle,
        );
        let knob_x = if enabled {
            pill_rect.right() - 9.0
        } else {
            pill_rect.left() + 9.0
        };
        let knob_col = if enabled { p.accent_text } else { p.text_muted };
        ui.painter()
            .circle_filled(egui::pos2(knob_x, pill_rect.center().y), 6.5, knob_col);

        let (label, lbl_col) = if enabled {
            ("Enabled", p.text)
        } else {
            ("Disabled", p.text_muted)
        };
        ui.painter().text(
            egui::pos2(pill_rect.right() + 7.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(11.5),
            lbl_col,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Computes `(cols, card_w, inner_w)` for the Screenshots gallery grid from `avail_w` inside ScrollArea.
pub(crate) fn compute_screenshot_grid_layout(avail_w: f32) -> (usize, f32, f32) {
    const SPACING: f32 = 10.0;
    const MIN_CARD_W: f32 = 236.0;
    const CARD_CHROME_W: f32 = 18.0; // Margin::same(8) * 2 + Stroke 1.0 * 2
    let safe_w = (avail_w - 4.0).max(200.0);
    let cols = (((safe_w + SPACING) / (MIN_CARD_W + SPACING)).floor() as usize).clamp(1, 5);
    let card_w = ((safe_w - SPACING * (cols.saturating_sub(1) as f32)) / (cols as f32)).max(190.0);
    let inner_w = (card_w - CARD_CHROME_W).max(168.0);
    (cols, card_w, inner_w)
}

#[cfg(test)]
mod screenshot_layout_tests {
    use super::compute_screenshot_grid_layout;

    #[test]
    fn screenshot_grid_layout_never_overflows_available_width() {
        for avail_w in [
            240.0_f32, 360.0, 480.0, 720.0, 1024.0, 1280.0, 1920.0, 2560.0,
        ] {
            let (cols, card_w, inner_w) = compute_screenshot_grid_layout(avail_w);
            assert!(
                (1..=5).contains(&cols),
                "cols out of bounds for {avail_w}: {cols}"
            );
            assert!(
                inner_w >= 168.0,
                "inner_w too narrow for {avail_w}: {inner_w}"
            );
            let total_w = (cols as f32) * card_w + ((cols - 1) as f32) * 10.0;
            assert!(
                total_w <= avail_w + 0.01,
                "grid overflows avail_w={avail_w}: total_w={total_w} (cols={cols}, card_w={card_w})"
            );
        }
    }
}
