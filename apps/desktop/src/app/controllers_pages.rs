//! Page & Content Browser controllers separated from legacy `controllers.rs` (SOLID SRP).

use super::*;

pub(crate) const BROWSER_PAGE_SIZE: u32 = 20;

impl McwApp {
    pub(crate) fn load_servers_async(
        &mut self,
        instance_id: &str,
        ctx: &egui::Context,
        force: bool,
    ) {
        if !force {
            if let Some(cached) = self.servers_cache.get(instance_id) {
                if self.selected_instance_id.as_deref() == Some(instance_id) {
                    self.selected_servers = cached.clone();
                }
                return;
            }
        }
        if !self.loading_servers.insert(instance_id.to_string()) {
            return;
        }
        let mc_dir = self.paths.minecraft_dir(instance_id);
        let id = instance_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();

        self.runtime.spawn(async move {
            let servers = tokio::task::spawn_blocking(move || ServerManager::list_servers(&mc_dir))
                .await
                .unwrap_or_default();
            let _ = tx.send(AppEvent::ServersLoaded {
                instance_id: id,
                servers,
            });
            ctx.request_repaint();
        });
    }

    pub(crate) fn load_cached_versions_async(&mut self, ctx: &egui::Context) {
        if self.cached_versions_loading {
            return;
        }
        self.cached_versions_loading = true;
        let paths = self.paths.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();

        self.runtime.spawn(async move {
            let list = tokio::task::spawn_blocking(move || {
                StorageCleanupService::list_cached_versions(&paths)
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(AppEvent::CachedVersionsLoaded(list));
            ctx.request_repaint();
        });
    }

    pub(crate) fn start_launch_with_server(&mut self, server_ip: String, ctx: &egui::Context) {
        self.start_launch_impl(None, Some(server_ip), ctx);
    }

    pub(crate) fn open_content_browser(
        &mut self,
        category: BrowserCategory,
        provider: Option<BrowserProvider>,
        ctx: &egui::Context,
    ) {
        self.open_content_browser_mode(category, provider, false, ctx);
    }

    pub(crate) fn open_content_browser_mode(
        &mut self,
        category: BrowserCategory,
        provider: Option<BrowserProvider>,
        global_mode: bool,
        ctx: &egui::Context,
    ) {
        let global_mode = global_mode || category == BrowserCategory::Modpacks;
        let was_open = if global_mode {
            self.active_page == AppPage::Modpacks
        } else {
            self.active_page == AppPage::Home && self.instance_inline_browser.is_some()
        };
        let prev_global = self.browser_global_mode;
        let prev_provider = self.browser_provider;
        self.show_content_browser = false;
        if global_mode {
            self.instance_inline_browser = None;
            self.active_page = AppPage::Modpacks;
        } else {
            self.active_page = AppPage::Home;
            self.active_tab = match category {
                BrowserCategory::Mods => DetailTab::Mods,
                BrowserCategory::ResourcePacks => DetailTab::ResourcePacks,
                BrowserCategory::ShaderPacks => DetailTab::Shaders,
                BrowserCategory::DataPacks => DetailTab::Worlds,
                BrowserCategory::Modpacks => DetailTab::Mods,
            };
            if self
                .selected_instance()
                .map(|i| i.mod_loader.is_vanilla())
                .unwrap_or(false)
                && matches!(self.active_tab, DetailTab::Mods | DetailTab::Shaders)
            {
                self.active_tab = DetailTab::Worlds;
            }
            self.instance_inline_browser = Some(category);
        }
        self.browser_global_mode = global_mode;
        let category_changed = self.browser_category != category;
        self.browser_category = category;

        if let Some(prov) = provider {
            self.browser_provider = prov;
        }
        if category != BrowserCategory::Modpacks
            && !matches!(
                self.browser_provider,
                BrowserProvider::Modrinth | BrowserProvider::CurseForge
            )
        {
            self.browser_provider = BrowserProvider::Modrinth;
        }
        let provider_changed = self.browser_provider != prev_provider;
        if category_changed || global_mode != prev_global || !was_open {
            self.browser_query.clear();
            self.browser_inline_detail_open = false;
            self.browser_detail = None;
            self.browser_detail_loading_key = None;
        } else if provider_changed {
            self.browser_inline_detail_open = false;
            self.browser_detail = None;
            self.browser_detail_loading_key = None;
        }

        // Global Mod & Modpacks defaults: Relevance, All Loaders, All Versions.
        if (category == BrowserCategory::Modpacks
            && (!was_open || category_changed || provider_changed))
            || (global_mode && (category_changed || !prev_global || !was_open))
        {
            self.browser_sort = "relevance".to_string();
            self.browser_loader_filter = "all".to_string();
            self.browser_mc_version_filter.clear();
        } else if !global_mode && category == BrowserCategory::Mods {
            if let Some(inst) = self.selected_instance() {
                if !inst.mod_loader.name.is_empty() && !inst.mod_loader.is_vanilla() {
                    self.browser_loader_filter = inst.mod_loader.name.to_ascii_lowercase();
                }
            }
        }

        if !global_mode && category == BrowserCategory::DataPacks {
            if let Some(id) = self.selected_instance_id.clone() {
                self.load_worlds_async(&id, ctx, false);
            }
        }

        self.record_nav_location();

        let scope_key = if self.browser_global_mode {
            format!("global:{}", self.browser_mc_version_filter)
        } else {
            self.selected_instance_id
                .as_deref()
                .unwrap_or("")
                .to_string()
        };
        let target_key = format!(
            "{:?}:{:?}:{}",
            self.browser_category, self.browser_provider, scope_key
        );
        let provider_empty = match self.browser_provider {
            BrowserProvider::Modrinth => self.browser_mr_results.is_empty(),
            BrowserProvider::CurseForge => self.browser_cf_results.is_empty(),
            BrowserProvider::Ftb => self.browser_ftb_results.is_empty(),
            BrowserProvider::AtLauncher => self.browser_atl_results.is_empty(),
            BrowserProvider::Technic => self.browser_technic_results.is_empty(),
        };
        if category_changed
            || provider_changed
            || global_mode != prev_global
            || self.browser_initialized_key.as_deref() != Some(target_key.as_str())
            || provider_empty
        {
            self.browser_page = 0;
            self.browser_total_hits = 0;
            self.browser_selected_key = None;
            self.browser_initialized_key = Some(target_key);
            self.start_content_browser_search(ctx);
        }
    }

    pub(crate) fn start_content_browser_search(&mut self, ctx: &egui::Context) {
        self.browser_request_id = self.browser_request_id.wrapping_add(1);
        let request_id = self.browser_request_id;
        let category = self.browser_category;
        let provider = if category != BrowserCategory::Modpacks
            && !matches!(
                self.browser_provider,
                BrowserProvider::Modrinth | BrowserProvider::CurseForge
            ) {
            BrowserProvider::Modrinth
        } else {
            self.browser_provider
        };
        self.browser_provider = provider;
        self.browser_searching = true;

        let scope_key = if self.browser_global_mode {
            format!("global:{}", self.browser_mc_version_filter)
        } else {
            self.selected_instance_id
                .as_deref()
                .unwrap_or("")
                .to_string()
        };
        let target_key = format!("{:?}:{:?}:{}", category, provider, scope_key);
        self.browser_initialized_key = Some(target_key);

        let query = self.browser_query.clone();
        let sort = self.browser_sort.clone();
        let inst = self.selected_instance().cloned();
        let game_version = if self.browser_global_mode {
            let v = self.browser_mc_version_filter.trim();
            if v.is_empty() || v.eq_ignore_ascii_case("all") {
                None
            } else {
                Some(v.to_string())
            }
        } else {
            inst.as_ref().map(|i| i.version_id.clone())
        };
        let loader = if matches!(category, BrowserCategory::Mods | BrowserCategory::Modpacks)
            && !self.browser_loader_filter.trim().is_empty()
            && self.browser_loader_filter != "all"
        {
            Some(self.browser_loader_filter.clone())
        } else {
            None
        };

        let api_key = self.resolved_cf_api_key();
        let page_size = BROWSER_PAGE_SIZE;
        let offset = self.browser_page.saturating_mul(page_size);
        let cache = self.provider_cache.clone();
        let http = self.download_client.http().clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();

        self.runtime.spawn(async move {
            let mut mr_res = Ok(Vec::new());
            let mut cf_res = Ok(Vec::new());
            let mut ftb_res = Ok(Vec::new());
            let mut atl_res = Ok(Vec::new());
            let mut technic_res = Ok(Vec::new());
            let mut total_hits: u32 = 0;

            match provider {
                BrowserProvider::Modrinth => {
                    match async {
                        let mr = ModrinthClient::with_client(http, cache);
                        let search = mr
                            .search(&ModrinthSearchParams {
                                query,
                                project_type: category.modrinth_project_type().to_string(),
                                loader,
                                game_version,
                                index: sort,
                                limit: page_size,
                                offset,
                            })
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok::<_, String>((search.hits, search.total_hits))
                    }
                    .await
                    {
                        Ok((hits, tot)) => {
                            total_hits = tot;
                            mr_res = Ok(hits);
                        }
                        Err(err) => mr_res = Err(err),
                    }
                }
                BrowserProvider::CurseForge => {
                    match async {
                        let cf = CurseForgeClient::with_client(http, api_key, cache)
                            .map_err(|e| e.to_string())?;
                        let search = cf
                            .search(&CurseForgeSearchParams {
                                query,
                                kind: category.curseforge_kind().to_string(),
                                loader,
                                game_version,
                                sort,
                                page_size,
                                index: offset.min(9980),
                            })
                            .await
                            .map_err(|e| e.to_string())?;
                        let tot = search
                            .pagination
                            .as_ref()
                            .map(|pg| pg.total_count)
                            .unwrap_or(0);
                        Ok::<_, String>((search.data, tot))
                    }
                    .await
                    {
                        Ok((mods, tot)) => {
                            total_hits = tot;
                            cf_res = Ok(mods);
                        }
                        Err(err) => cf_res = Err(err),
                    }
                }
                BrowserProvider::Ftb => {
                    match async {
                        let ftb = FtbClient::with_client(http, cache);
                        let all = ftb
                            .search_packs(&query, 50)
                            .await
                            .map_err(|e| e.to_string())?;
                        let tot = all.len() as u32;
                        let page: Vec<_> = all
                            .into_iter()
                            .skip(offset as usize)
                            .take(page_size as usize)
                            .collect();
                        Ok::<_, String>((page, tot))
                    }
                    .await
                    {
                        Ok((packs, tot)) => {
                            total_hits = tot;
                            ftb_res = Ok(packs);
                        }
                        Err(err) => ftb_res = Err(err),
                    }
                }
                BrowserProvider::AtLauncher => {
                    match async {
                        let atl = AtLauncherClient::with_client(http, cache);
                        atl.search_paged(&query, offset as usize, page_size as usize)
                            .await
                            .map_err(|e| e.to_string())
                    }
                    .await
                    {
                        Ok((packs, tot)) => {
                            total_hits = tot;
                            atl_res = Ok(packs);
                        }
                        Err(err) => atl_res = Err(err),
                    }
                }
                BrowserProvider::Technic => {
                    match async {
                        let technic = TechnicClient::with_client(http, cache);
                        let all = technic.search(&query).await.map_err(|e| e.to_string())?;
                        let tot = all.len() as u32;
                        let page: Vec<_> = all
                            .into_iter()
                            .skip(offset as usize)
                            .take(page_size as usize)
                            .collect();
                        Ok::<_, String>((page, tot))
                    }
                    .await
                    {
                        Ok((packs, tot)) => {
                            total_hits = tot;
                            technic_res = Ok(packs);
                        }
                        Err(err) => technic_res = Err(err),
                    }
                }
            }

            let _ = tx.send(AppEvent::ContentBrowserSearchFinished {
                request_id,
                category,
                provider,
                total_hits,
                modrinth: mr_res,
                curseforge: cf_res,
                ftb: ftb_res,
                atl: atl_res,
                technic: technic_res,
            });
            ctx.request_repaint();
        });
    }

    pub(crate) fn current_nav_location(&self) -> NavLocation {
        NavLocation {
            page: self.active_page,
            instance_id: self.selected_instance_id.clone(),
            tab: self.active_tab,
            browser_category: self.browser_category,
            inline_browser: self.instance_inline_browser,
        }
    }

    pub(crate) fn record_nav_location(&mut self) {
        if self.nav_suppress_record {
            return;
        }
        let loc = self.current_nav_location();
        push_nav_location(&mut self.nav_history, &mut self.nav_history_idx, loc);
    }

    pub(crate) fn can_go_back(&self) -> bool {
        self.nav_history_idx > 0
    }

    pub(crate) fn can_go_forward(&self) -> bool {
        self.nav_history_idx + 1 < self.nav_history.len()
    }

    pub(crate) fn navigate_to_page(&mut self, page: AppPage, ctx: &egui::Context) {
        match page {
            AppPage::Home => {
                self.active_page = AppPage::Home;
                self.instance_inline_browser = None;
                self.browser_global_mode = false;
                self.ensure_active_tab_loaded(ctx);
                self.clear_remote_thumbs_if_idle();
                self.record_nav_location();
            }
            AppPage::Modpacks => {
                self.open_content_browser_mode(
                    self.browser_category,
                    Some(self.browser_provider),
                    true,
                    ctx,
                );
            }
            AppPage::Versions => {
                self.active_page = AppPage::Versions;
                self.instance_inline_browser = None;
                self.browser_global_mode = false;
                if self.cached_versions.is_empty() {
                    self.load_cached_versions_async(ctx);
                }
                self.clear_remote_thumbs_if_idle();
                self.record_nav_location();
            }
            AppPage::Tournament => {
                self.active_page = AppPage::Tournament;
                self.instance_inline_browser = None;
                self.browser_global_mode = false;
                self.clear_remote_thumbs_if_idle();
                if self.tournament_manifest.is_none() && !self.tournament_manifest_loading {
                    self.start_tournament_manifest_refresh(ctx, false);
                } else {
                    self.refresh_tournament_local_status_async(ctx);
                }
                self.record_nav_location();
            }
            AppPage::Logs => {
                self.active_page = AppPage::Logs;
                self.instance_inline_browser = None;
                self.browser_global_mode = false;
                self.clear_remote_thumbs_if_idle();
                self.record_nav_location();
            }
            AppPage::Changelog => {
                self.active_page = AppPage::Changelog;
                self.instance_inline_browser = None;
                self.browser_global_mode = false;
                self.clear_remote_thumbs_if_idle();
                if self.changelog_markdown.is_empty() && !self.changelog_refreshing {
                    self.start_changelog_refresh(ctx);
                }
                self.record_nav_location();
            }
        }
    }

    pub(crate) fn navigate_back(&mut self, ctx: &egui::Context) {
        if !self.can_go_back() {
            return;
        }
        self.nav_history_idx -= 1;
        if let Some(loc) = self.nav_history.get(self.nav_history_idx).cloned() {
            self.apply_nav_location(loc, ctx);
        }
    }

    pub(crate) fn navigate_forward(&mut self, ctx: &egui::Context) {
        if !self.can_go_forward() {
            return;
        }
        self.nav_history_idx += 1;
        if let Some(loc) = self.nav_history.get(self.nav_history_idx).cloned() {
            self.apply_nav_location(loc, ctx);
        }
    }

    fn apply_nav_location(&mut self, loc: NavLocation, ctx: &egui::Context) {
        self.nav_suppress_record = true;
        if let Some(ref id) = loc.instance_id {
            if self.instances.iter().any(|i| &i.instance_id == id)
                && self.selected_instance_id.as_deref() != Some(id.as_str())
            {
                self.selected_instance_id = Some(id.clone());
                self.sync_selected_from_cache();
            }
        }
        self.active_tab = loc.tab;
        self.browser_category = loc.browser_category;
        match loc.page {
            AppPage::Home => {
                self.active_page = AppPage::Home;
                if let Some(cat) = loc.inline_browser {
                    self.open_content_browser_mode(cat, Some(self.browser_provider), false, ctx);
                } else {
                    self.instance_inline_browser = None;
                    self.browser_global_mode = false;
                    self.ensure_active_tab_loaded(ctx);
                    self.clear_remote_thumbs_if_idle();
                }
            }
            AppPage::Modpacks => {
                self.open_content_browser_mode(
                    loc.browser_category,
                    Some(self.browser_provider),
                    true,
                    ctx,
                );
            }
            AppPage::Versions => {
                self.active_page = AppPage::Versions;
                self.instance_inline_browser = None;
                self.browser_global_mode = false;
                if self.cached_versions.is_empty() {
                    self.load_cached_versions_async(ctx);
                }
                self.clear_remote_thumbs_if_idle();
            }
            AppPage::Tournament => {
                self.active_page = AppPage::Tournament;
                self.instance_inline_browser = None;
                self.browser_global_mode = false;
                self.clear_remote_thumbs_if_idle();
                if self.tournament_manifest.is_none() && !self.tournament_manifest_loading {
                    self.start_tournament_manifest_refresh(ctx, false);
                } else {
                    self.refresh_tournament_local_status_async(ctx);
                }
            }
            AppPage::Logs => {
                self.active_page = AppPage::Logs;
                self.instance_inline_browser = None;
                self.browser_global_mode = false;
                self.clear_remote_thumbs_if_idle();
            }
            AppPage::Changelog => {
                self.active_page = AppPage::Changelog;
                self.instance_inline_browser = None;
                self.browser_global_mode = false;
                self.clear_remote_thumbs_if_idle();
                if self.changelog_markdown.is_empty() && !self.changelog_refreshing {
                    self.start_changelog_refresh(ctx);
                }
            }
        }
        self.nav_suppress_record = false;
    }
}

pub(crate) fn push_nav_location(history: &mut Vec<NavLocation>, idx: &mut usize, loc: NavLocation) {
    if history.is_empty() {
        history.push(loc);
        *idx = 0;
        return;
    }
    let clamped = (*idx).min(history.len() - 1);
    *idx = clamped;
    if history.get(clamped) == Some(&loc) {
        return;
    }
    history.truncate(clamped + 1);
    history.push(loc);
    const MAX_NAV_HISTORY: usize = 50;
    if history.len() > MAX_NAV_HISTORY {
        let drop_n = history.len() - MAX_NAV_HISTORY;
        history.drain(0..drop_n);
    }
    *idx = history.len() - 1;
}

#[cfg(test)]
mod nav_history_tests {
    use super::*;

    fn loc(page: AppPage, inst: Option<&str>, tab: DetailTab) -> NavLocation {
        NavLocation {
            page,
            instance_id: inst.map(str::to_string),
            tab,
            browser_category: BrowserCategory::Modpacks,
            inline_browser: None,
        }
    }

    #[test]
    fn nav_history_push_back_forward_and_branch_truncate() {
        let mut hist = vec![loc(AppPage::Home, Some("a"), DetailTab::Mods)];
        let mut idx = 0usize;

        // Duplicate current location is a no-op
        push_nav_location(
            &mut hist,
            &mut idx,
            loc(AppPage::Home, Some("a"), DetailTab::Mods),
        );
        assert_eq!(hist.len(), 1);
        assert_eq!(idx, 0);

        push_nav_location(
            &mut hist,
            &mut idx,
            loc(AppPage::Modpacks, Some("a"), DetailTab::Mods),
        );
        push_nav_location(
            &mut hist,
            &mut idx,
            loc(AppPage::Versions, Some("a"), DetailTab::Mods),
        );
        assert_eq!(hist.len(), 3);
        assert_eq!(idx, 2);

        // Simulate navigating back once, then branching to Logs (truncates Versions)
        idx = 1;
        push_nav_location(
            &mut hist,
            &mut idx,
            loc(AppPage::Logs, Some("a"), DetailTab::Mods),
        );
        assert_eq!(hist.len(), 3);
        assert_eq!(idx, 2);
        assert_eq!(hist[2].page, AppPage::Logs);

        push_nav_location(
            &mut hist,
            &mut idx,
            loc(AppPage::Tournament, Some("a"), DetailTab::Mods),
        );
        assert_eq!(hist.len(), 4);
        assert_eq!(idx, 3);
        assert_eq!(hist[3].page, AppPage::Tournament);
    }
}
