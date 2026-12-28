# MCW Launcher: Rust Edition - Backlog (updated 2026-11-22, v1.0.0)

Parity checklist (Guide Section 7.1-7.8), UI v2.0 rebuild (`v0.11.0-beta.1` - `v0.13.2-beta.1`), full Python parity (`v0.14.0-beta.1`), migration/typography/i18n polish (`v0.15.0-beta.1`), Release Candidate (`v1.0.0-rc.1`), and official `v1.0.0` release prep (Cloudflare Edge CDN auto-updater enabled) are complete. Remaining post-release items:

## 1. Release readiness
- [x] Sync `README.md`, `CHANGELOG.md`, `DESIGN.md`, and `docs/BACKLOG.md` to `v1.0.0`.
- [x] Copy `SECURITY.md` from the Python repo.
- [x] Copy `assets/icons/` (`mcw_launcher.ico`, `mcw_launcher.png`); add `apps/desktop/build.rs` and `apps/updater/build.rs` for Windows `.ico` + version metadata and runtime `ViewportBuilder::with_icon`.
- [x] `release.yml`: package `mcw-updater` and `themes/` next to `mcw-desktop` and `mcw-cli`, and gate releases strictly on created GitHub Releases.
- [x] Build standalone transactional updater binary (`apps/updater` -> `mcw-updater`) with automatic fallback script + rollback protection.
- [x] Enable Rust-Edition auto-updater (`UPDATES_ENABLED = true`) wired to Cloudflare Edge CDN (`mcw-download.pages.dev/releases/rust/manifest.json`) with GitHub failover and SHA-256 verification.
- [ ] Push `v1.0.0` to GitHub, verify CI on `ubuntu-latest` + `windows-latest`, and publish the official `v1.0.0` Release on `mahiru7229/mcw-launcher-rust`.

## 2. Optional / Python-parity features (Completed in v0.14.0-beta.1)
- [x] UI OS window for `InstalledContentLibrary` (`mcw_vp_content_library` with search/filters/Pin/Open Folder).
- [x] In-place Modrinth `.mrpack` update check & safe upgrade (`ModpackUpdateService` + `mcw_vp_modpack_update`).
- [x] Interactive Forge/NeoForge Preflight compatibility confirmation (`mcw_vp_preflight_confirm`).
- [x] Sanitized `IssueReportBuilder` & `Report an Issue` OS window (`mcw_vp_issue_report`).
- [x] `DownloadJournal` persistence (`crates/mcw-net/src/journal.rs`) and `ConnectivityMonitor` Offline indicator.
- [x] External `ThemeIssues` diagnostics (`mcw_vp_theme_issues`) and `UnsavedChanges` guard for Instance Settings (`mcw_vp_unsaved_changes`).

## 3. SOLID refactor (SRP - ongoing maintenance)
- [x] Extract pages, unified Content Browser, Settings modal, and Stage 6 windows from `dialogs.rs` and `workspace.rs`.
- [ ] Further split remaining legacy dialogs in `apps/desktop/src/app/views/dialogs.rs` (`~2.4k` lines) and `apps/desktop/src/app/controllers.rs` (`~4.9k` lines) as needed cleanly.

## 4. v1.4.0-beta.1 — UI/UX Overhaul & Tournament Lifecycle (Planned)

### 4.1 Button Placement & Navigation Reflexes
- [x] **Top Bar Declutter & Quick Search**: Remove duplicate version text from Top Bar; show connectivity pill only when `Offline` / checking; move `About` and `Changelog` into a `?` Help & Support menu (plus clickable version label at bottom of Left Rail); collapse `Ctrl+K` pill to an icon below narrow widths; add `Tournament` to `Ctrl+K` Quick Search (`apps/desktop/src/app/views/shell_nav.rs`, `quick_search.rs`).
- [x] **Left Rail & Library Grid Flow**: Add a top `Library (⊞)` button on the Left Rail to toggle Library Grid instead of a dedicated Workspace header row; clicking any instance icon on the Left Rail switches `home_view_mode` back to `workspace`; allow clicking instance cards in Library Grid to open the instance (`shell_nav.rs`, `home_page.rs`).
- [x] **Single-Gear Settings Clarity**: Keep bottom-left Rail gear strictly for Launcher Settings; move Instance Settings onto the instance sub-tab bar as an explicit `Settings` tab instead of a second unlabeled gear next to `Play` (`home_page.rs`).
- [x] **Contextual Error Reporting**: Add `Report Issue...` and `Export Diagnostics (.zip)` directly on the Crash Summary card (`workspace.rs`), add a quick `Report` action on error notice banners (`dialogs.rs`), and expose `Report Issue...` inside the global `?` Help menu.
- [x] **Global vs Instance Scope Cleanup**: Surface `Skins & Capes...` directly in the top-right Account Switcher dropdown (`shell_nav.rs`); move `Installed Content Library...` out of single-instance `•••` to global scope (`Mod & Modpacks` / `Library Grid`); deduplicate `Open .minecraft Folder` and clarify `Repair` vs `Repair Center` in `•••`; separate `Import` clearly inside Create Instance (`dialogs.rs`).

### 4.2 Core UI/UX Friction Fixes
- [x] **Create Instance Modal**: Wrap modal body in `ScrollArea::vertical()` with sticky footer actions so `Modpacks` optional/manual download lists never clip; add quick search/filter to the Minecraft version `ComboBox` (`dialogs.rs`).
- [x] **Content Browser Layout**: Eliminate the duplicate detail view (hide right summary column when full inline detail is open) and free horizontal width for result titles/summaries (`content_browser.rs`).
- [x] **Hero & Mods Header Polish**: Collapse `SecurityStatus::Protected` to a compact shield badge in Hero Header (expand full banner only on `PartiallyProtected` / `Unprotected`); group secondary Mods tab buttons (`Export Modlist`, `Open mods/ Folder`, `Refresh Local`) under a compact menu (`home_page.rs`, `workspace.rs`).
- [x] **Instance Settings & Accounts UX**: Add sticky Save/Discard footer, visual RAM slider with system RAM reference and `min > max` guard, hide Linux-only GameMode/MangoHud checkboxes on non-Linux OSes; rename `Browser (PKCE)` / `Device Code` to user-friendly labels, require confirmation before removing an account, and allow `Enter` to submit Offline username (`workspace.rs`, `dialogs.rs`).
- [x] **General Polish & i18n**: Shorten or make Startup Splash configurable; raise Launcher Settings modal height cap on tall displays; fix long-message wrapping in `render_notice_banner_box`; replace remaining hardcoded English UI strings with `self.t(...)` (`shell_nav.rs`, `settings_modal.rs`, `dialogs.rs`, `i18n`).

### 4.3 Tournament Retired-Instance Auto-Cleanup (3-Day Grace Period)
- [x] **Manifest Reconciliation & Retirement Tracking (`crates/mcw-providers/src/tournament.rs`)**: When a fresh, live (non-offline-cache) tournament manifest is fetched, detect any local instance tagged `tournament` whose `instance_id` is no longer present in the manifest's active IDs (`effective_instance_id()` / `vanilla_fallback_instance_id()`), and persist a `retired_since_unix` timestamp (3-day = 72h deadline). Automatically cancel retirement if a subsequent live manifest re-includes that instance ID.
- [x] **Safe Auto-Deletion (`crates/mcw-providers`, `apps/desktop`)**: Once `now >= retired_since_unix + 3 days` and the instance is not running/preparing and has not been kept by the user, automatically delete the retired tournament instance and post a clear notice banner/log entry. Never trigger or expire countdowns while offline or on manifest fetch failure.
- [x] **Warning Banner & User Choice (`apps/desktop/src/app/views/tournament_page.rs`, `home_page.rs`)**: During the 3-day grace window, show a countdown warning banner on both the Tournament page and the affected instance workspace (with In-App Centered Modal notification on first detection) offering two explicit actions: **Keep as Normal Instance** (removes `tournament` tag & sync state so it is preserved permanently) or **Delete Now** (deletes immediately after confirmation).

## 5. v1.4.0-beta.2 — Beta / Legacy Modloaders & Prism ZIP Import (Implemented)
- [x] **Prism / MultiMC ZIP Import (`crates/mcw-providers/src/modpack.rs`)**: Detect and preserve `mmc-pack.json`, `patches/*.json`, `jarmods/`, and instance-local `libraries/` when importing `.zip` archives (priority: Better Than Adventure / Beta 1.7.3 packs).
- [x] **Patch-Layering Launch Engine (`crates/mcw-minecraft`)**: Add `OneSixPatch` layering over `VersionDetails` supporting `mainJar`, `mainClass`, `libraries` / `+libraries` (including `MMC-hint: local` and `MMC-absoluteUrl`), `+tweakers`, `+jvmArgs`, `+agents`, `jarMods`, `compatibleJavaMajors`, and Mojang `launchwrapper` fallback when `appletClass` is present without `mainClass`.
- [x] **Deterministic JarMod Merger (`crates/mcw-minecraft`)**: Merge ordered `jarmods/*.jar` / `.zip` onto the base client JAR while stripping `META-INF`, cached per instance by SHA-256 of `(base_jar, ordered_jarmods[])`.
- [x] **Legacy Asset Virtualization (`crates/mcw-minecraft/src/assets.rs`)**: Materialize `resources/` / `assets/virtual/legacy` for `pre-1.6` and `legacy` asset indexes so Beta 1.7.3 and BTA instances have working audio.
- [x] **Legacy Fabric-Family Modloader Endpoints (`crates/mcw-minecraft/src/modloader.rs`)**: Extend `ModLoaderService` with Fabric Meta v2/v3 endpoints for Babric (`meta.babric.glass-launcher.net/v2`), OrnitheMC (`meta.ornithemc.net/v3`), and Legacy Fabric (`meta.legacyfabric.net/v2`).
- [x] **Desktop UI Follow-up (`apps/desktop`)**: Expose legacy modloaders in Create Instance (for Beta/legacy versions) and add an optional `JarMods` management view for patched instances.
