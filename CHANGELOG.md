# Changelog

All notable changes to **MCW Launcher: Rust Edition** are documented in this file.

## [1.5.0-beta.1] - 2026-12-31

First Beta pre-release for **MCW Launcher Android (`arm64-v8a`, branch `android`)**, consolidating the Alpha 1–2 fixes and adding core instance management, content browsing, backup/restore, in-app updates, launcher icon, and English/Vietnamese localization.

> **Upgrade Note (Alpha Debug → Signed Beta Release):** Android does not allow in-place installation across different signing keys. Before uninstalling an Alpha debug APK to install a release-signed Beta APK, export each instance using **Settings → Backup (.mcwpack w/ worlds)**, then restore via **+ Import** after installing Beta.

### Added
- **Theme, Navigation & Modular Compose UI (`apps/android`)**:
  - Adopted the MCW PC Obsidian-Emerald palette (`#111317` canvas, `#181B21` surface, `#20242C` elevated, `#2B303B` border, `#10B981` accent) with bundled `JetBrainsMono-Regular` font (`jetbrains_mono.ttf`) and modular screens (`InstancesScreen`, `InstanceDetailScreen`, `ModpacksScreen`, `LogsScreen`, `RuntimeScreen`, `AccountSheet`, `UiHelpers`).
  - Added responsive `NavigationBar` (`<600dp`) / `NavigationRail` (`>=600dp`) navigation.
  - Added official `ic_launcher.png` mipmaps (`mdpi` through `xxxhdpi`) generated from `assets/icons/mcw_launcher.png`.
  - Added English and Vietnamese localization (`res/values/strings.xml`, `res/values-vi/strings.xml`, `LocalMcwResources`/`tr()`) and a **Language (`System | English | Tiếng Việt`)** selector in **Runtime**.
- **Per-Instance Management & Safe Memory Bounds (`mcw-android`, `apps/android`)**:
  - Added `clamp_android_memory_mb` (`512 MB` floor, `75%` device RAM cap), `get_instance_settings`, `save_instance_settings`, `rename_instance`, and `clone_instance`.
  - Added the **Settings** sub-tab in `InstanceDetailScreen` with RAM sliders, custom JVM arguments, **Rename**, **Clone**, **Re-prepare with Latest JRE (25)**, **Backup (.mcwpack w/ worlds)**, and confirmed **Delete Instance**.
- **Unified Content Browser, Modpacks & Local Import/Export (`mcw-android`, `apps/android`)**:
  - Added **Modrinth** and **CurseForge** modpack search, version picker, and Release/Beta/Alpha channel filters (`search_modpacks`, `list_modpack_versions`, `install_modpack`, `curseforge_key_status`, `set_curseforge_api_key`).
  - Added `import_local_mod`, `import_local_modpack`, and `export_instance_mcwpack` (`ModpackExportMode::Portable { full: true }`) wired to Android SAF pickers (**+ Import**, **Import .jar**, **Backup (.mcwpack w/ worlds)**).
  - Added `search_content`, `install_content`, `list_content_packs`, and `delete_content_pack` across mods, resource packs, and shader packs on **Modrinth** and **CurseForge**, with `ManualDownloadDialog` when CurseForge disables third-party distribution.
- **Gameplay Display, Safe Lifecycle & Hardware Input (`apps/android`)**:
  - Added customizable HUD layout editor, full-screen **App Log** and **Instance Log** views, and customizable in-game Debug Overlay (vertical/horizontal, FPS/RAM/Display/CPU/GPU toggles).
  - Added **Gameplay & Display** settings (`TouchGameplayConfig`): **Render Scale (`50%–100%`)** via `SurfaceHolder.setFixedSize` and configurable **Look Sensitivity (`0.3×–3.0×`)**.
  - Added Android Back → `KEY_ESC` interception (`OnBackPressedCallback`), **Stop** force-close confirmation dialog, `logs/last-crash.json` exit marker with `MainActivity` Crash Summary dialog (**Copy Log**, **Open Logs**, **Dismiss**), hardware keyboard-to-GLFW mapping (`mapAndroidKeyToGlfw`) with printable char forwarding, and USB/Bluetooth mouse hover cursor forwarding.
- **In-App Android Update Checker & APK Installer (`mcw-android`, `apps/android`)**:
  - Added `mcw-updater` and `sha2` integration with `check_android_update` (`Stable | Beta | Alpha`) and `download_android_update` (HTTPS validation, optional SHA-256 verification, `.zip` APK extraction vs direct `.apk` passthrough).
  - Added `REQUEST_INSTALL_PACKAGES`, `FileProvider` (`res/xml/file_paths.xml`), and the **Updates** card in **Runtime**.

### Fixed
- Synced GLFW window size callbacks and display-cutout cursor mapping for exact menu/inventory touch coordinates (`b619af3`, `b82f99c`), hid hotbar on menus, and preserved EGL surface across resume.
- Added `preflight_play`, desktop-only **Ixeris** auto-disable (including `fabric.mod.json` inspection), `-Djava.awt.headless=true` / `-Dorg.lwjgl.system.allocator=system` JVM defaults, and **MobileGlues** `config.json` provisioning + UI (`3c73fa8`, `42ccfe1`).
- Achieved LWJGL 3.3.3 `org.lwjgl.glfw` method descriptor parity (`b9a3c7d`), consistent debug keystore signing with monotonic `versionCode` for in-place Alpha upgrades (`c98e1f4`), and direct raw APK uploads to the `android-alpha-latest` rolling pre-release (`864a706`).

### Changed
- **Release Signing Gate (`.github/workflows/release.yml`)**: Passed `RELEASE_TAG` to `Build and package Android APK`; stable non-prerelease tags now fail fast when `ANDROID_KEYSTORE_BASE64` is unset, while pre-release tags retain the debug-keystore fallback with a warning.
- Bumped workspace and Android `versionName` from `1.5.0-alpha.2` to `1.5.0-beta.1`.

## [1.5.0-alpha.1] - 2026-12-30

First pre-release adding Android (`arm64-v8a`, branch `android`) and macOS (`arm64` / `x64`) platform support alongside the Localization Studio tool.

### Added
- **Android Alpha 1 (`arm64-v8a`, `mcw-android`, `apps/android`)**:
  - Added `crates/mcw-android` JNI/JSON core bridge (`init`, `call`, `prepareInstance` with throttled progress callbacks) and Android `ring` AES-256-GCM token encryption fallback (`mcw-auth`).
  - Added native Kotlin + Jetpack Compose Material 3 launcher (`apps/android/`) with `Instances`, `Mods`, `Accounts`, and `Runtime` tabs, supporting 4 initial Alpha loaders (**Vanilla**, **Fabric**, **Quilt**, **Legacy Fabric**), in-memory Microsoft OAuth token refresh before Play (`${MCW_RUNTIME_ACCESS_TOKEN}` placeholder on disk), and offline accounts.
  - Added Android Runtime Manager (`crates/mcw-android/src/runtime.rs`) with 1-tap Android Bionic `arm64` JRE **8, 17, 21, 25** installation (including split `.tar.xz` archives for JRE 21/25), automatic fallback to latest installed JRE (`25 -> 21 -> 17`), MobileGlues renderer download/extraction, classpath patching, and `UnsupportedClassVersionError` log detection with 1-tap `Retry w/ JRE 25`.
  - Added in-process `:game` JVM host (`apps/android/app/src/main/cpp/mcw_gamehost.c`, `dlopen(libjli.so)` + `JLI_Launch`), clean-room MIT LWJGL3/GLFW/EGL bridge (`apps/android/lwjgl-bridge/` -> `mcw-lwjgl-glfw.jar`), EGL ES 3 lifecycle, `onCursorGrabChanged` callback, and CI-built bundled OpenAL Soft (`libopenal.so`) + LWJGL3 Android natives (`scripts/build-android-lwjgl.sh`).
  - Added Bedrock-style touch HUD (`TouchControls.kt`): Gameplay Mode (D-Pad/Joystick, look drag, hold-to-mine, tap-to-place, Hotbar 1–9) and automatic Inventory/Crafting Mode (`1x` pick/place, 320ms long-press split, `+1` drag-distribute across crafting slots, `Shift+LMB` quick-move, Drop/All), plus Android IME virtual keyboard forwarding (`MCW_EVENT_CHAR`).
- **macOS Platform Support (`arm64` & `x64`)**:
  - Added macOS `~/Library/Application Support/MCWLauncher` data path (`mcw-storage`), POSIX `kill(pid, 0)` run-lock checks, OS-split `keyring` (`mcw-auth`), `sysctl hw.memsize` / `vm_stat` memory detection, JDK bundle and Homebrew discovery, Adoptium `os=mac` provisioning, `system_profiler` GPU parsing, `macos` rule alias, and `-XstartOnFirstThread` injection (`mcw-runtime`, `mcw-minecraft`).
  - Added `.app` bundle detection, macOS system fonts, clickable `.app` desktop shortcuts, and multi-OS/arch updater asset scoring (`mcw-updater`, `mcw-desktop`, `apps/updater`).
- **Localization Studio & Live Translation Reload (`apps/translator`, `mcw-desktop`, `lang/`)**:
  - Added `apps/translator` MCW Localization Studio GUI with live preview sync.
  - Added live `lang/*.json` hot-reload with `--locale` / `--lang-dir` preview flags in `mcw-desktop` and completed 88 missing `vi-VN` translations.

### Changed
- **CI & Release Pipelines (`.github/workflows/ci.yml`, `.github/workflows/release.yml`)**:
  - Added `macos-latest`, `android-core-check`, and `android-build` jobs to `.github/workflows/ci.yml` (triggered on `main` and `android` pushes).
  - Added `macos-arm64`, `macos-x64`, and `build-android` (`mcw-launcher-android-arm64-v8a.apk`) jobs to `.github/workflows/release.yml`.

## [1.4.0] - 2026-12-28

Consolidates `v1.4.0-beta.1`, `v1.4.0-beta.2`, and `v1.4.0-beta.3` into the stable `v1.4.0` release.

### Added
- **UI/UX Overhaul & Navigation Reflexes (`mcw-desktop`, `lang/`)**:
  - Added top **Library (`⊞`)** grid button, bottom **`?` Help & Support** menu (**Report Issue...**, **Export Diagnostics (.zip)...**, **Changelog**, **Open Data Folder**, **About**), clickable Left Rail version label, **Tournament** in `Ctrl+K` Quick Search, **Skins & Capes...** inside the Account Switcher dropdown, and **Open Instance** jump button in **Installed Content Library**.
  - Added launcher-wide `Enter`-to-submit support (`submitted_on_enter`) across confirmable single-line inputs and shared inline 2-step delete confirmation (`inline_danger_confirm_button` / `pending_inline_confirm`).
  - Added **Tournament Retired-Instance 3-Day Grace Period & Safe Auto-Cleanup** (`mcw-providers`, `mcw-desktop`) with live-only manifest reconciliation, countdown warning banners, first-detection modal, **Keep as Normal Instance**, and **Delete Now**.
- **Legacy Fabric-Family Modloaders, Prism `OneSixPatch` & `JarModMerger` (`mcw-models`, `mcw-minecraft`, `mcw-mods`, `mcw-providers`, `mcw-desktop`)**:
  - Added **Babric** (`meta.babric.glass-launcher.net/v2`), **OrnitheMC** (`meta.ornithemc.net/v3`, `fabric-loader` endpoint), and **Legacy Fabric** (`meta.legacyfabric.net/v2`), preserving LWJGL `natives`/`downloads.classifiers`, synthesizing hybrid legacy JVM/game args, and allowing Fabric-format mods across all three loaders.
  - Added `prism_patch.rs` (`mmc-pack.json`, `patches/*.json`, `mainJar`, `libraries` replacement vs `+libraries`, `MMC-hint: local`, `MMC-absoluteUrl`, `+tweakers`, `+jvmArgs`, `+agents`, `traits`/`+traits`, `compatibleJavaMajors`, `jarMods`, `appletClass` launchwrapper fallback, and `assetIndex` protection restricted to `net.minecraft`).
  - Added deterministic SHA-256 cached `merge_jarmods` (`jarmod-merge-v2`) preserving directory entries and jarmod manifests/services while stripping base `META-INF/*` and signature files.
  - Added `virtual` and `map_to_resources` legacy asset virtualization (`assets/virtual/<index_id>/` and `<game_dir>/resources/`) plus `${game_assets}` and `${auth_session}` placeholders.
  - Upgraded `install_prism_zip` to detect Babric/OrnitheMC/Legacy Fabric UIDs (retaining `vanilla` when local `patches/<loader_uid>.json` is bundled), preserve `mmc-pack.json`/`patches/`/`jarmods/`/`libraries/`, import `instance.cfg` `iconKey` artwork, and disable mod repair/launch checks for patched/jarmod packs.
  - Added legacy loader pickers (with **Show Snapshots / Beta** support in Instance Settings) and a collapsible **Patches & JarMods** card in the **Mods** tab.
- **Smart Drag & Drop ZIP Recognition (`mcw-minecraft`, `mcw-desktop`)**:
  - Added `inspect_zip_archive` recognizing **Modrinth**, **CurseForge**, **MCW Portable**, and **Prism / MultiMC** modpacks (including BTA archives), **Worlds**, **Shader Packs**, **Resource Packs**, and **Data Packs**, plus a live hover card (`READY TO IMPORT` / `CANNOT IMPORT` with exact reason) cached per hovered path.

### Changed & Improved
- **Workspace Declutter & Modals (`mcw-desktop`)**:
  - Decluttered the Top Bar, moved **Instance Settings** into an explicit **`Settings`** sub-tab (with RAM sliders, sticky `Save`/`Discard`, and Linux-only GameMode/MangoHud gating), collapsed `SecurityStatus::Protected` to a compact Hero badge, rebuilt **Create Instance** with `Custom | Modpacks | Import` and version search filter, removed the duplicate detail panel in **Content Browser**, unified instance tab toolbars, raised **Launcher Settings** modal height cap to `820px`, shortened Startup Splash to `0.95s`, updated English/Vietnamese localization keys, and added **Report Issue...** / **Export Diagnostics (.zip)** on Crash Summary and error notices.
- **Download Engine Throughput (`mcw-net`, `mcw-minecraft`, `mcw-providers`)**:
  - Replaced `.seg.*` temp files and merge copy passes with zero-copy direct-offset writes into a single pre-allocated `.part` file (`set_len`).
  - Added `compute_adaptive_segments`, skipped SHA-1 hashing when `expected_sha1` is absent, enabled `HEAD` range probing for unknown-size single-file downloads, widened HTTP/2 windows (`8 MiB` stream / `32 MiB` connection, 20s keep-alive, 64 idle pool/host), switched `download_batch` to largest-first (LPT) scheduling, and raised batch concurrency defaults (assets `32`, libraries `24`, modpacks `24`).

### Fixed
- **Modal-Scoped Notice & Error Banners (`mcw-desktop`)**:
  - Scoped notices and errors strictly to their originating modal (`notice_banner_scope`, `reconcile_notice_scope`) so modal errors (e.g. **Accounts**) never leak onto the main launcher after closing.
- **Better than Adventure! 8.0.1 & Legacy Launch Compatibility (`mcw-minecraft`, `mcw-desktop`)**:
  - Replaced Mojang base libraries when `patches/net.minecraft.json` declares `"libraries"`, resolved `mainClass` from jarmod `META-INF/MANIFEST.MF` or `noapplet`/`legacyLaunch` traits, handled `FirstThreadOnMacOS`, matched Prism OS-arch rules (`windows-arm64`, `osx-arm64`, `linux-arm64`, `linux-arm32`), strictly enforced `compatibleJavaMajors`, ordered legacy `minecraftArguments` before dimension flags, handled omitted `assetIndex` gracefully, and fixed Library Grid click-to-open navigation.

## [1.4.0-beta.3] - 2026-12-28

### Added
- **Smart Drag & Drop ZIP Recognition & Hover Preview (`mcw-minecraft`, `mcw-desktop`)**:
  - Added `inspect_zip_archive` and `ZipArchiveInspection` recognizing **Modrinth Modpack** (`modrinth.index.json`), **CurseForge Modpack** (`manifest.json`), **MCW Portable Package** (`mcw_package.json`), **Prism / MultiMC Modpack** (`mmc-pack.json` / `instance.cfg`, including BTA archives), **Minecraft World** (`level.dat`), **Shader Pack**, **Resource Pack**, and **Data Pack**.
  - Replaced the generic drag-and-drop overlay with a live hover card (`classify_drop_preview`, cached per hovered path) displaying the detected type and `READY TO IMPORT` or `CANNOT IMPORT` with the exact reason.

### Fixed
- **Modal-Scoped Notice & Error Banners (`mcw-desktop`)**:
  - Added `notice_banner_scope`, `is_notice_modal_open`, and `reconcile_notice_scope` so notices and errors raised inside a modal (such as **Accounts** offline username or sign-in failures) stay inside that modal and clear automatically when it closes instead of leaking onto the main launcher.
  - Preserved main-launcher confirmation notices emitted on the same frame a modal closes (e.g. Delete Instance).

### Improved
- **Download Engine Throughput (`mcw-net`, `mcw-minecraft`, `mcw-providers`)**:
  - Replaced temporary `.seg.*` files and post-download combine copies with zero-copy direct-offset writes into a single pre-allocated `.part` file (`set_len`).
  - Added `compute_adaptive_segments`, skipped SHA-1 hashing when `expected_sha1` is absent, enabled `HEAD` range probing for unknown-size single-file downloads (`download_file_with_progress`) without adding overhead to batch requests, tuned HTTP/2 windows (`8 MiB` stream / `32 MiB` connection, 20s keep-alive, 64 idle pool/host), switched `download_batch` to largest-first (LPT) scheduling, and raised batch concurrency defaults (assets `20 -> 32`, libraries `20 -> 24`, modpacks `20 -> 24`).

## [1.4.0-beta.2] - 2026-12-28

### Added
- **Legacy Fabric-Family Modloaders (`mcw-minecraft`, `mcw-mods`, `mcw-providers`, `mcw-desktop`)**:
  - Extended `LoaderKind` and `ModLoaderService` with **Babric** (`meta.babric.glass-launcher.net/v2`), **OrnitheMC** (`meta.ornithemc.net/v3`, `fabric-loader` segment), and **Legacy Fabric** (`meta.legacyfabric.net/v2`).
  - Preserved LWJGL `natives` and `downloads.classifiers` from `MavenProfileLibrary`, synthesized missing legacy JVM/game args for Ornithe-style hybrid profiles, and updated `normalize_modloader` and `is_loader_compatible` so Fabric-format mods work on legacy Fabric-family loaders.
- **Prism `OneSixPatch` Layering Engine & Deterministic `JarModMerger` (`mcw-minecraft`)**:
  - Added `crates/mcw-minecraft/src/prism_patch.rs` parsing `mmc-pack.json` and `patches/*.json` (`mainJar`, `mainClass`, `appletClass` launchwrapper fallback, `libraries` vs `+libraries`, `MMC-hint: local`, `MMC-absoluteUrl`, `+tweakers`, `+jvmArgs`, `+agents`, `traits` / `+traits`, `compatibleJavaMajors`, `jarMods`, and `assetIndex` restricted to `net.minecraft`).
  - Added deterministic SHA-256 cached `merge_jarmods` (`jarmod-merge-v2`) merging ordered `jarmods/*.jar` / `.zip` onto the base client JAR while preserving directory entries and jarmod manifests/services, stripping base `META-INF/*` and signature files (`.SF`/`.DSA`/`.RSA`/`.EC`/`SIG-*`).
  - Extended `LibraryManager` (`ensure_libraries_with_local_dirs`) and `ClasspathBuilder` (`build_with_extra_dirs`) for instance-local libraries.
- **Legacy Asset Virtualization (`mcw-models`, `mcw-minecraft`)**:
  - Parsed `virtual` and `map_to_resources` on `AssetIndex`; added `materialize_legacy_assets` and `ensure_assets_for_instance` to materialize `assets/virtual/<index_id>/` and `<game_dir>/resources/` idempotently, and populated `${game_assets}` and `${auth_session}` launch placeholders.
- **Upgraded Prism / MultiMC ZIP Import (`mcw-providers`)**:
  - Updated `install_prism_zip` to detect Babric/OrnitheMC/Legacy Fabric UIDs (keeping `vanilla` when local `patches/<loader_uid>.json` is bundled), preserve `mmc-pack.json`, `patches/`, `jarmods/`, and `libraries/`, import custom instance icons referenced by `instance.cfg`'s `iconKey`, and disable mod repair/launch checks automatically when patches or jarmods are extracted.
- **Desktop Legacy Loader Pickers & JarMods UI (`mcw-desktop`)**:
  - Added **Babric**, **OrnitheMC**, and **Legacy Fabric** to Create Instance and Instance Settings `ComboBox`es, plus a collapsible **Patches & JarMods** card inside the **Mods** tab with Add (`.jar`/`.zip`), reorder (`↑`/`↓`), 2-step inline Remove confirmation, and `Open jarmods/ Folder`.

### Fixed
- **Better than Adventure! 8.0.1 / Legacy Launch Compatibility (`mcw-minecraft`, `mcw-desktop`)**:
  - Replaced base Mojang libraries when `patches/net.minecraft.json` declares `"libraries"` (preventing LWJGL 2 / LWJGL 3.3.3 classpath conflicts), resolved `mainClass` from jarmod `META-INF/MANIFEST.MF` or `noapplet`/`legacyLaunch` traits, and added `FirstThreadOnMacOS` handling on macOS.
  - Added Prism OS-arch rule matching (`windows-arm64`, `osx-arm64`, `linux-arm64`, `linux-arm32`, etc.) in `LibraryRules`.
  - Enforced `compatibleJavaMajors` strictly (`allow_higher = false` when declared) so Java 17 packs do not pick incompatible newer runtimes.
  - Reordered legacy `minecraftArguments` ahead of `--width`/`--height` (and omitted dimension flags for positional Beta 1.7.3 arguments).
  - Handled missing `assetIndex` gracefully when patched packs bundle their own resources.
  - Enabled the `Show Snapshots / Beta` toggle for **Babric**, **OrnitheMC**, and **Legacy Fabric** in Instance Settings.

## [1.4.0-beta.1] - 2026-12-28

### Added
- **Tournament Retired-Instance 3-Day Grace Period & Safe Auto-Cleanup (`mcw-providers`, `mcw-desktop`)**:
  - Added `TournamentService::reconcile_retired_instances`, `keep_retired_instance`, `clear_retirement_entry`, and `format_retirement_remaining` with a 3-day (`TOURNAMENT_RETIREMENT_GRACE_SECS = 72h`) grace window persisted in `cache/tournament/retirement-state.json`.
  - Strictly skips reconciliation while offline or using cached manifests (`from_offline_cache`), automatically cancels retirement if an instance ID reappears in a live manifest, defers auto-deletion while an instance is running or preparing, and automatically checks on startup whenever any local instance carries the `tournament` tag.
  - Added countdown warning banners on both the **Tournament** page and **Home Workspace**, a first-detection In-App Centered Modal, and a delete confirmation modal with **Keep as Normal Instance** (removes `tournament`/`vanilla-fallback` tags, `"Tournament"` group, and `.mcc-sync-state.json`) and **Delete Now** actions.
- **Launcher-Wide `Enter`-to-Submit Support (`mcw-desktop`)**:
  - Added shared `submitted_on_enter` helper across all confirmable single-line inputs: **Create Instance** (`name`, archive path, archive name override), **Rename**, **Clone**, **Edit Group & Tags**, **Accounts** & **First-Run** offline username, **Manual Downloads**, **Color Picker**, **Custom Accent**, **Universal Import**, **Python Import**, **Modpack Install**, **Install Target**, **Screenshot Preview Rename**, **Servers & LAN** (`Name` & `Address`), **Launcher Settings** (Proxy fields & CurseForge API key), **Tournament Source**, **Backups** note, and **Content Browser** search.
- **Inline 2-Step Delete Confirmation (`mcw-desktop`)**:
  - Added shared `inline_danger_confirm_button` and `pending_inline_confirm` state (automatically cleared on tab or instance switches) guarding destructive `Remove` / `Delete` / `Del` actions in **Mods** (single and bulk), **Resource Packs**, **Shaders**, **Data Packs**, **Screenshots**, **Backups**, and **Servers & LAN**.
- **Reflex Navigation & Support Triggers (`mcw-desktop`)**:
  - Added a top **Library (`⊞`)** grid button, a bottom **`?` Help & Support** menu (`Report Issue...`, `Export Diagnostics (.zip)...`, `Changelog`, `Open Data Folder`, `About`), and a clickable version label on the Left Rail (opens Update dialog if an update is available, otherwise Changelog).
  - Added **Tournament** to `Ctrl+K` Quick Search, surfaced **Skins & Capes...** directly in the top-right Account Switcher dropdown, moved global **Installed Library...** triggers to **Library Grid** and **Mod & Modpacks**, and added an **Open Instance** jump button inside **Installed Content Library**.

### Changed
- **Top Bar, Hero Header & Startup Splash (`mcw-desktop`)**:
  - Decluttered the Top Bar by removing the duplicate version label, `Changelog`, `About`, and default `Online` pill (connectivity pill now appears only when `Offline` or checking), narrowing the Account `ComboBox`, and collapsing `Ctrl+K` to a compact magnifying-glass icon below `1180px`.
  - Moved **Instance Settings** into an explicit **`Settings`** sub-tab (keeping the bottom-left Rail gear strictly for **Launcher Settings**), collapsed `SecurityStatus::Protected` to a compact Hero Header badge (expanding the full banner only on `PartiallyProtected`/`Unprotected`), removed redundant Hero Action Bar icons and duplicate `•••` entries, clarified `Quick Repair Files` vs `Repair Center / Health Check...`, and shortened Startup Splash to `0.95s` (skippable after `0.15s`, skipped when `MotionMode::Off`).
- **Create Instance, Content Browser, Instance Settings & Accounts (`mcw-desktop`)**:
  - Rebuilt **Create Instance** with 3 tabs (`Custom | Modpacks | Import`), `ScrollArea::vertical()`, sticky footer actions, and a Minecraft version quick search filter.
  - Removed the duplicate right detail panel in **Content Browser** when inline detail is open and tightened row button reserves for wider titles and summaries.
  - Added a sticky `Save` / `Discard` footer, RAM sliders with system RAM readout and `min > max` warning, a **Manage Java Runtimes...** button, and Linux-only `#[cfg(target_os = "linux")]` gating for GameMode/MangoHud in **Instance Settings**.
  - Updated Microsoft sign-in button labels to **Sign in with Microsoft (Browser)** and **Sign in with Code / QR** (with OAuth/QR tooltips), added inline 2-step confirmation before removing saved accounts, and raised **Launcher Settings** modal max height from `620px` to `820px`.
- **Unified Instance Tabs (`mcw-desktop`)**:
  - Collapsed the 9-button row in **Worlds** into `Quick Play` + `Data Packs` + `•••` menu; bounded and truncated long **Mods** rows; switched **Resource Packs** / **Shaders** to right-side toggle switches with search filter and `More ▾`; grouped secondary actions in **Mods**, **Data Packs**, and **Logs** under `More ▾`; removed the redundant `Stderr / Errors only` checkbox in the **Logs** tab; wrapped the **Backups** creation bar; disabled `+ Add Server` when Address is empty and replaced disabled `Join`/`Shortcut` buttons on MC `< 1.20` with a single caption in **Servers & LAN**.

### Improved
- **Contextual Error Reporting, Modals & i18n (`mcw-desktop`, `lang/`)**:
  - Added **Report Issue...** and **Export Diagnostics (.zip)** directly on the **Crash Summary** card and a quick **Report** button on error notice banners (fixing long-message wrapping).
  - Standardized top-right modal close buttons to `×` across `render_in_app_modal` and **Launcher Settings**; added `ScrollArea` / sticky footers to **About**, **Issue Report** (disabling diagnostics export when no instance is selected), and **Modpack Update** (showing instance display name and renaming `"I know what I'm doing"` to **Update Without Backup**); collapsed technical FreeType RCE details inside **Security RP Confirm**; fixed **Repair Center** `"Refresh"` hint text; hid the duplicate `Install Latest` button in **Java Runtimes** when already selected.
  - Added English and Vietnamese localization keys in `lang/en-US.json` and `lang/vi-VN.json` for new navigation, tabs, accounts, reporting, updates (`settings.section.updates`), and tournament retirement controls.

### Fixed
- **Library Grid Selection Flow (`mcw-desktop`)**:
  - Clicking an instance icon on the Left Rail or picking an instance in `Ctrl+K` Quick Search while in `Library Grid` mode now switches `home_view_mode` back to `workspace`, and clicking anywhere on an instance card body in `Library Grid` opens the instance.

---

## [1.3.6] - 2026-12-24

### Fixed
- **CurseForge Modpack ZIP `HTTP 404 Not Found` During Segmented Downloads (`mcw-net`)**:
  - Updated `probe_range_length` to preserve the final redirected URL (`resp.url()`, e.g. `mediafilez.forgecdn.net` after `302 Found` from `edge.forgecdn.net`) and route segmented `Range` downloads directly to the resolved target instead of re-sending `Range` headers to redirector origins that reject them with `404 Not Found`.
  - Changed `download_segment_part` to fall back cleanly to single-stream download (`FallbackSingleStream`) when a `Range` segment returns `4xx`/`501` after `HEAD` succeeded, rather than aborting the URL as permanent.
  - Updated single-stream resume (`download_once_with_progress`) to clear partial `.part` files and retry once without a `Range` header whenever a resumed `Range` request receives a non-success status (such as `404` or `416`).

### Improved
- **Diagnostics Bundle Launcher Logs (`mcw-runtime`, `mcw-desktop`)**:
  - Added `DiagnosticsExporter::export_bundle_with_global_logs` and attached sanitized `logs/launcher-global.log` to exported `*-diagnostics.zip` bundles so launcher-level errors (such as modpack/provider download failures) are captured alongside instance logs.

---

## [1.3.5] - 2026-12-21

### Added
- **Dedicated `Tournament` Tab & Automated Client Sync (`mcw-providers`, `mcw-desktop`)**:
  - Added a dedicated top-level **`Tournament`** navigation tab (`AppPage::Tournament`) with full Back/Forward navigation history and `TOURNAMENT` badges on managed tournament instances in the Home library grid.
  - Added `mcw_providers::tournament` (`TournamentService`, `TournamentManifest` v1) implementing 3-tier manifest and asset distribution: **Cloudflare Pages** primary (`https://mcw-download.pages.dev/tournament/manifest.json`), **GitHub Raw** fallback (`https://raw.githubusercontent.com/mahiru7229/mcw-download/main/public/tournament/manifest.json`), and **Offline Cache** (`cache/tournament/manifest-cache.json`), plus **Custom HTTPS URL** and **Local Manifest File** testing modes configurable in an In-App Centered Modal (`Configure Source...`).
  - Added automated isolated Fabric instance synchronization (`mcc-championship` by default) with strict SHA-256 + byte-size verification, atomic `.tmp` replacement, obsolete/removed mod & resource pack pruning (`managedPrefix`, `removedMods`, `removedResourcePacks`), optional `modrinthProject` dependency resolution (e.g. `fabric-api`, `sodium`, `lithium`), non-destructive `defaultConfigs` seeding, and an isolated **`Play Vanilla <mc>`** fallback instance (`<id>-vanilla`).
  - Added inline **MCC HUD Mod Config** controls (`MccHudConfig` synced directly with `<instance>/minecraft/config/mcc_hud.json` matching `mc-championship-hud` mod's 7 toggles) and quick RAM preset/slider controls inside the `Tournament` tab.

### Fixed
- **Java 25 Inference for Minecraft `26.x` (`mcw-runtime`)**:
  - Updated `JavaMajorPolicy::required_for_minecraft` to infer Java `25` for modern year-based Minecraft versions (`26.1`, `26.4.1`, etc.) when version metadata omits `javaVersion.majorVersion`, instead of falling back to Java `8`.

### Security
- Enforced `https://`-only URLs for remote tournament manifests, mod/resource-pack downloads, and mirrors, and validated all `fileName`, `instanceId`, and `defaultConfigs[].path` fields against path traversal.

---

## [1.3.4] - 2026-12-08

### Performance
- **Launch & Download Pipeline (`mcw-net`, `mcw-runtime`, `mcw-minecraft`)**:
  - Redesigned `VerificationCache` with zero-allocation lookups (`HashMap<PathBuf, (u64, u128, String)>`), inline SHA-1 hashing during streaming downloads and segment merges, skipped redundant startup disk checks and `HEAD` probes when `expected_size == 0`, and flushed persistent verification state asynchronously via `spawn_blocking`.
  - Fast-pathed Java runtime inspection via JDK `release` metadata + `(canonical_path, size, mtime_ns)` probe caching, parallelized `JavaDiagnosticsManager::scan` with `std::thread::scope`, and switched JAR bytecode class scanning to buffered Central Directory `file_names()` iteration.
  - Added offline-first profile resolution for pinned Fabric, Quilt, Forge, and NeoForge versions, executed `ensure_libraries` and `ensure_assets` concurrently via `tokio::try_join!`, routed library/client/OptiFine verification through `VerificationCache`, and gated `LegacyLibLoaderManager` strictly to pre-1.13 Forge.
- **Storage, Mods & Providers (`mcw-storage`, `mcw-mods`, `mcw-providers`)**:
  - Replaced Windows `tasklist.exe` subprocess spawning in `InstanceRunLock` with direct Win32 `OpenProcess` / `GetExitCodeProcess` FFI calls, eliminated redundant hashing in `ContentStore`, added an `AtomicBool` fast path for unlimited download bandwidth, switched junk/unused-version cleanup to single-pass scans, and added 256 KiB buffered atomic backup ZIP I/O.
  - Updated mod/JiJ JAR scanning to single-open buffered Central Directory traversal, parallelized `ContentPackManager::list_impl` via Rayon, introduced shared SQLite WAL `ApiCache::shared` connections (`busy_timeout` + `prepare_cached`), enabled `reqwest::Client` reuse (`with_client`) across all 5 online providers, and bounded concurrent mod/modpack update checks and batch downloads.
- **Desktop UI 60 FPS Hotpaths (`apps/desktop`)**:
  - Shared one `provider_cache: Option<Arc<ApiCache>>` and pooled `DownloadClient::http()` client across controllers and thumbnail/gallery fetches.
  - Cached per-instance disk metadata (`detect_installed_pack`, `is_verified_or_imported_modpack`, `ModProvenanceRegistry`, `OptiFineManager`, `detect_export_origin`, log/crash/agent status) and active-folder watcher checks off the 60 FPS render loop with event-driven invalidation.
  - Switched `instance_logs` to `VecDeque<CachedLogLine>` with precomputed severity flags and virtualized `ScrollArea::both().show_rows(...)`, indexed mod/content-pack update lookups with O(1) maps, removed per-frame `selected_content_packs` PNG byte cloning, and offloaded diagnostics export, icon/preview decoding, manual downloads scans, and export tree scans to `spawn_blocking`.

### Fixed
- **Mod Lock Hardening & Clarity (`mcw-providers`, `mcw-desktop`)**:
  - Enforced case-insensitive lock filename matching and defense-in-depth disk lock re-verification inside `ModUpdateManager::apply_updates`.
  - Added explicit `LOCKED (update: <version>)` badges alongside clarified Mod Lock hover tooltips indicating scope (`Update Unlocked` in MCW Launcher vs external/in-game sync mods).
- **Screenshots Thumbnail Thrashing (`mcw-desktop`)**:
  - Virtualized the Screenshots grid using `ScrollArea::vertical().show_rows(...)` with 1-row lookahead and dynamic LRU sizing (`max(96, visible * 2)`), eliminating reload thrashing loops when galleries contain more than 48 screenshots.
- **Runtime, Auth, Storage & Updater Reliability (`mcw-runtime`, `mcw-auth`, `mcw-storage`, `mcw-updater`)**:
  - Fixed multi-byte UTF-8 boundary splitting in `JavaCommandCompactor::wrap_manifest_line` and pre-existing target replacement on Windows; replaced blocking per-line log flushes with an async buffered supervisor log writer and `Notify` cross-platform stop signaling.
  - Fixed Microsoft OAuth loopback callback handling to skip stray browser requests (e.g. `/favicon.ico`) until `code` or `error` arrives with per-socket read timeouts, and added transient `5xx` / `429` retry backoff to device-code polling.
  - Added transactional staging swap + `.tar.gz` extraction support in `JavaProvisioner`, hardened Windows self-update scripts with strict wait-PID checks and retryable `.zip` file copies, and fixed Rust `"mods"` provenance parsing in `InstalledContentLibrary`.

### Security
- Enforced expected SHA-256 verification before hardlinking from `ContentStore`, validated backup IDs and updater `asset_name` segments against path traversal, required fail-closed verification in `AccountStore::verify_integrity` when `accounts.sig` is present, enforced streaming size bounds on downloaded skin PNGs, and registered Windows dedicated GPU preferences directly via Win32 Registry APIs instead of spawning `reg.exe`.

---

## [1.3.3] - 2026-12-04

### Fixed
- **Screenshots Gallery Responsive Layout & Preview Modal (`mcw-desktop`)**:
  - Wrapped each screenshot card in vertical column containers (`ui.vertical` inside `ui.horizontal_top` rows) and moved grid column geometry calculation inside `ScrollArea::vertical()`, eliminating horizontal button-on-thumbnail overlap and right-edge column clipping at narrow or high-DPI widths.
  - Standardized card thumbnails inside uniform `16:9` rounded letterboxed containers with cleanly stacked truncated filename, file size, and wrapped `Preview` / `Open` / `Del` action buttons below each image.
  - Updated `Screenshot Preview` modal image height (`render_screenshot_preview_modal`) to scale proportionally with available modal height so the bottom rename and action bar remains visible on compact windows.

### Security
- **Minecraft2Shell Protection Scope (`1.20.5`-`1.21.11`) (`mcw-minecraft`, `mcw-desktop`, `docs/security`)**:
  - Added version scope classification (`classify_minecraft2shell_version` / `is_minecraft2shell_affected_version`) restricting automatic `MCW Security Agent` injection, pre-launch `MojangLibrarySync`, and the Pre-Launch Server Resource Pack RCE Guard strictly to **Minecraft `1.20.5`-`1.21.11`** (including `24w03a`-`25w53z` snapshots and modloader profiles) following Mojang's official FreeType `2.15.0+` patches across `26.1+` (`3.4.1-mojang-2.15.0` and `3.4.3-mojang-2.15.0`).
  - Versions `<= 1.20.4` and `> 1.21.11` (`26.1+`) now assess immediately as **`PROTECTED`** in the Workspace Security Bar and launch cleanly without runtime agent attachment, manifest sync delay, or Server RP RCE warnings.

---

## [1.3.2] - 2026-11-26

### Added
- **3D Skin & Cape Manager (`mcw-auth`, `mcw-desktop`)**:
  - Added a pure-Rust Z-buffered 3D character & cape software rasterizer (`render_skin_3d_rgba`) supporting mouse-drag yaw/pitch rotation, outer overlay layer toggles (`Hat`, `Jacket`, `Sleeves`, `Pants`), Classic (4px arms) vs Slim (3px arms), modern `64x64` and legacy `64x32` skin layouts, and active cape previews.
  - Added an **In-App Centered Modal** (`3D Skin & Cape Manager`) accessible from the **Accounts** modal, backed by `<app_root>/skins/` local skin library management (import/list/delete PNGs) and full **Mojang Profile API** integration (`fetch_full_profile`, multipart `upload_skin`, `set_active_cape`, `hide_cape`) for Microsoft accounts.
- **Inline World Data Packs Manager (`mcw-minecraft`, `mcw-desktop`)**:
  - Added per-world **`Data Packs`** management directly inside the `Worlds` tab with `← Back to Worlds`, **`+ Add Data Pack`** (opening the locked inline Data Packs browser targeting the selected world), **Import Local `.zip`...**, **Open `datapacks/` Folder**, sliding enable/disable switches (`.zip` <-> `.zip.disabled`), and delete actions.
- **Prism-Inspired UX & Navigation Conveniences (`mcw-minecraft`, `mcw-desktop`)**:
  - Added a crisp, scannable **QR Code** (`qrcode`) alongside the Microsoft Device Login code & verification URL in both the Accounts modal and First-Run wizard.
  - Added direct desktop **Shortcut** creation buttons on **World** and **Server** cards (for Minecraft `>= 1.20` Quick Play) generating `--launch <id> --world <folder>` and `--server <ip>` shortcuts.
  - Enhanced global **Drag & Drop** handling with a translucent drop-target overlay and automatic routing for `.mrpack` / `.mcwpack` modpacks, `.jar` mods, `.png` (`64x64` / `64x32`) skins into `<app_root>/skins/`, and smart `.zip` inspection (`ZipContentKind`: worlds, data packs, shaders, resource packs, modpacks).
  - Defaulted startup Home view to **Library Grid** (`default_home_view_mode: "grid"`) with a **Default Startup Home View** `ComboBox` (`Library Grid` / `Workspace View`) in *Launcher Settings -> General*.

### Improved & Restored
- **MCW Security Bar Inline Verification & Windows Signing Infrastructure (`mcw-minecraft`, `mcw-desktop`, `.github/workflows/release.yml`, `docs/security/WINDOWS_SIGNING.md`)**:
  - Added an inline **`Sync & Verify`** button directly on the Workspace Security Status bar (auto-hidden when `PROTECTED`), removed duplicated status label prefixes, and cached SHA-1-verified Mojang version metadata immediately during sync so unlaunched instances transition out of `UNKNOWN` right away.
  - Added Windows PE `VERSIONINFO` metadata in `apps/desktop/build.rs` and `apps/updater/build.rs`, generated `SHA256SUMS.txt` release manifests, wired optional SignPath Foundation Authenticode signing + `Get-AuthenticodeSignature` verification for both **`MCW-Launcher.exe`** and **`mcw-updater.exe`** in `.github/workflows/release.yml`, and documented Windows SmartScreen / Authenticode trust preparation in `docs/security/WINDOWS_SIGNING.md`.
- **Transactional Repair Center Rebuild (`mcw-minecraft`, `mcw-desktop`)**:
  - Rebuilt `RepairService::repair_instance` with transactional backup/rollback staging across Vanilla, Fabric, Quilt, Forge, and NeoForge-re-verifying client JARs, libraries, and assets, clearing `last_launch_crashed`, and strictly preserving `saves/`, `mods/`, and `options.txt`-alongside the restored footer **`Repair`** button and live progress bar inside *Repair Center & Health*.

---

## [1.3.1] - 2026-11-25

### Security
- **Two-Layer Minecraft2Shell Security Hotfix (`mcw-runtime`, `mcw-minecraft`, `mcw-desktop`, `tools/mcw_security_agent`)**:
  - **Layer 1 - Mojang FreeType Library Sync (`MojangLibrarySync`, `LibraryManager`, `VersionManifestService`)**: Refreshes official `version_manifest_v2.json` and verifies SHA-1 checksums to detect and apply Mojang's patched **`org.lwjgl:lwjgl-freetype:3.4.3-mojang-2.15.0`** (`FreeType 2.15.0`, shipped on `26.3` and `26.4-pre-1`), cleaning stale FreeType natives while leaving unrelated dependencies untouched and providing full transactional backup + automatic rollback on failure or offline interruption.
  - **Layer 2 - Independent Runtime Mitigation (`MCW Security Agent` / `mcw-security-agent.jar`)**: Pure-Java `--release 8` instrumentation agent attached automatically **only** to instances with unpatched `lwjgl-freetype` (`1.20.5`-`1.21.11`, `26.1`-`26.2`), forcing `FT_LOAD_NO_HINTING` (`0x2`) across `nFT_Load_Glyph`, `nFT_Load_Char`, `FT_Load_Glyph`, and `FT_Load_Char` to block `Ins_SHZ` hinting bytecode exploits. Emits a verified runtime status handshake (`mcw-security-agent-status.json`: `INITIALIZED` -> `ACTIVE_VERIFIED` / `INCOMPATIBLE` / `FAILED`), validates Java 8+ compatibility, omits automatically once patched Mojang FreeType is verified on disk, and supports clean independent uninstallation.
- **MCW Security Manager (`SecurityManager`)**:
  - Evaluates merged dependencies, on-disk SHA-1s, Java runtime compatibility, runtime verification status, and policy into 4 transparent states (**`PROTECTED`**, **`PARTIALLY_PROTECTED`**, **`UNPROTECTED`**, **`UNKNOWN`**) always accompanied by a clear human-readable description in Workspace, *Launcher Settings -> Security*, Launch Logs, and Pre-Launch confirmation prompts.
- **Signed Remote Security Policy (`SecurityPolicyService`, `ring` Ed25519)**:
  - Verifies remote policy metadata envelopes with Ed25519 signatures and explicit expiration checks (pure declarative metadata-no remote code execution) with offline baseline fallback (`3.4.3-mojang-2.15.0` verified SHA-1s).
- **Pre-Launch Server Resource Pack Warning Modal (`mcw_modal_security_rp_confirm`)**:
  - Scans `servers.dat` before launching FreeType-enabled versions for `acceptTextures = 1` auto-accept servers and shows the instance's full security assessment description, per-server **Delete Server**, **I know what I'm doing (Trust & Don't Ask Again)**, and **Cancel Launch** controls.

### Added
- **Security Architecture & Lifecycle Documentation (`docs/security/`)**: Added `README.md`, `THREAT_MODEL.md`, `SECURITY_AGENT.md`, `LIBRARY_SYNC.md`, `LIFECYCLE.md`, and `TEST_PLAN.md`.
- **JSON `$schema` Support (`schemas/`, `mcw-models`, `mcw-desktop`)**:
  - Added Draft-07 JSON Schemas (`schemas/launcher-settings.schema.json`, `schemas/instance-settings.schema.json`, `schemas/instance.schema.json`) and automatic `$schema` fields across `config/launcher_settings.json`, `instances/<id>/settings.json`, and `instances/<id>/instance.json`.

---

## [1.3.0] - 2026-11-25

### Highlights
- **All-in-One Mod & Modpack Ecosystem (`mcw-providers`, `mcw-mods`, `mcw-desktop`)**:
  - Added **Technic Platform & Solder API** modpack browsing, installation, and updates alongside **Modrinth**, **CurseForge**, **FTB**, and **ATLauncher** (5 online providers), plus **Prism Launcher / MultiMC `.zip`** import and **Universal Launcher Importer** (read-only migration from Prism/MultiMC, Modrinth App, CurseForge App, and Vanilla `.minecraft`).
  - Added **Modrinth-style Inline Project Detail View** in the Content Browser (`← Back to Results`, categories/loaders/compatibility chips, inline Markdown formatting with clickable links, CurseForge creator attribution, and a clickable **Gallery** thumbnail strip opening an **In-App Image Preview Modal** `mcw_modal_gallery_preview`).
  - Added **Multi-Mod Download Cart** (`+ Cart` -> `Review & Confirm`), **Bulk Mod Management** with status/search filters and sliding **Enabled/Disabled** toggle switch, **Resource Pack & Shader `pack.png` Icons + Modrinth Updates**, and **Selective File Tree** exports.
- **Workspace AIO, Accounts & Quick Launch (`mcw-minecraft`, `mcw-desktop`)**:
  - Added collapsible **Library Grid View** on `Home`, quick top-bar **Account Switcher** + per-instance **Preferred Account** override, `--launch` / `--world` / `--server` direct launch CLI flags, and **Create Desktop Shortcut** (`.lnk` / `.desktop`).
  - Added **Instance Notes (`notes.txt`)**, visual **Screenshot Gallery & Preview Modal**, World **`icon.png`** / **Copy Seed** / **Export `.zip`**, and **Export Modlist...** (`.md` / `.txt`).
- **Networking, Appearance & Diagnostics (`mcw-net`, `mcw-minecraft`, `mcw-runtime`, `mcw-desktop`)**:
  - Added **HTTP & SOCKS5 Proxy Settings** (`reqwest` `"socks"`), **Crash Auto-Log**, `All` / `INFO` / `WARN` / `ERROR` **Log Level Filter**, and automatic **Crash Cause Summary** diagnostics.
  - Added centered HSV **In-App Accent Color Picker Modal** (`mcw_modal_color_picker`), unified **`Apply` / `Reset Defaults`** typography controls (`UI Font`, `UI Scale`, `Font Size`), conditional **`Show Snapshots`** checkbox for Vanilla instances, remote-only **GitHub Changelog** loading, and **Asset Cache Zero-Rewrite Fast Path** (including 0-byte objects and cached vs missing progress).
- **Final Pre-Release Fixes & Temporary Removals**:
  - Left-aligned card summary labels in Content Browser, decoded extended HTML typography entities (`&ensp;`, `&emsp;`, `&thinsp;`, `&mdash;`, `&ndash;`, `&hellip;`), fixed overlapping buttons in the **About** modal footer, and cleared stale search filters across category/tab switches.
  - **Temporarily Removed**: The **`Repair`** action button in *Repair Center & Health* has known issues and has been temporarily removed (keeping `Refresh` and `Close`) so users can act on diagnostics directly; it will return fixed in a future update.

---

## [1.3.0-beta.4] - 2026-11-25

### Added
- **Modrinth-Style Inline Detail View & Rich Provider Metadata (`mcw-providers`, `mcw-desktop`)**:
  - Clicking any card in **Mod & Modpacks** (or an instance inline browser) now opens a Modrinth-style **Inline Detail View** inside the main results frame with `← Back to Results`, icon, categories/loaders/compatibility chips, action buttons (**Install**, **`+ Cart`**, **Open Web Page**, **Source**, **Issues**), an async full overview preview, and a horizontal **Gallery** thumbnail strip.
  - Added `ModrinthClient::get_project` (`ModrinthProjectDetail`, `ModrinthGalleryImage`) and `CurseForgeClient::get_mod_description` (`strip_html_to_preview`), and populated **CurseForge creator attribution** (`by <author>` via `CurseForgeMod::primary_author`).
- **In-App Accent Color Picker Modal (`mcw-desktop`)**:
  - Added a centered HSV **Accent Color Picker** modal (`mcw_modal_color_picker`) opened by clicking the accent swatch or **`Pick Color...`** in *Launcher Settings -> Appearance*, with two-way `#RRGGBB` hex sync and quick color presets.
- **Conditional Vanilla Snapshots in Instance Settings (`mcw-desktop`)**:
  - Added a **`Show Snapshots`** checkbox next to Target Minecraft & Mod Loader when **Mod Loader** is set to **Vanilla** (`edit_runtime_show_snapshots`), mixing snapshot versions cleanly into the Minecraft Version `ComboBox` when enabled.

### Changed & Temporarily Removed
- **Mods Tab Sliding Toggle Switch (`mcw-desktop`)**: Replaced the plain `Enabled`/`Disabled` text button on mod cards in the Mods tab with a sliding pill toggle switch + explicit state label (`render_mod_toggle_switch`) to avoid action-vs-status confusion.
- **Unified Typography `Apply` / `Reset Defaults` (`mcw-desktop`)**: Staged `UI Font`, `UI Scale`, and `Font Size` in *Launcher Settings -> Appearance* with live `Preview` sizing and explicit **`Apply`** / **`Reset Defaults`** buttons so slider drags no longer shift UI layout underneath the cursor.
- **Remote-Only GitHub Changelog (`mcw-desktop`)**: Removed the compile-time `include_str!("../../../CHANGELOG.md")` embed so `CHANGELOG.md` always loads directly from GitHub Raw on opening the Changelog page, with clear loading/offline retry UX.
- **Temporary Removal of Repair Button (`Repair Center & Health`)**: The **`Repair`** action button inside *Repair Center & Health* currently has known issues and has been temporarily removed (alongside leaving `Refresh` & `Close` intact) so users can follow diagnostic messages directly; repair automation will return fixed in a future update.

### Fixed
- **Asset Cache Verification & Zero-Rewrite Fast Path (`mcw-minecraft`)**: Fixed `AssetManager::ensure_assets` (`collect_missing_asset_requests`) to reuse cached 0-byte objects alongside non-empty assets, skip `download_batch` completely with zero SSD writes when all assets are present, and display explicit `<cached> cached` vs `<missing> missing` progress.
- **Content Browser Truncation & Tab Search Reset (`mcw-desktop`)**: Prevented long mod descriptions from pushing into the download count and `+ Cart` button, and automatically cleared stale search filters when switching Mod & Modpacks categories or instance tabs.
- **About Modal Footer Responsive Layout (`mcw-desktop`)**: Fixed button overlap between **`Report Issue...`** and **`Close`** inside the About modal footer.

---

## [1.3.0-beta.3] - 2026-11-25

### Added
- **HTTP & SOCKS5 Proxy Settings (`mcw-net`, `mcw-desktop`)**:
  - Enabled the `reqwest` `"socks"` feature and added global proxy configuration (`ProxyConfig`, `apply_global_proxy`, `set_global_proxy_config`) across launcher HTTP clients.
  - Added **HTTP** and **SOCKS5** proxy controls (`None`, `HTTP`, `SOCKS5`, host, port, optional username/password) inside **Launcher Settings -> Downloads**.
- **Resource Pack & Shader `pack.png` Icons + Modrinth Update Checker (`mcw-mods`, `mcw-providers`, `mcw-desktop`)**:
  - Added `pack.png` thumbnail extraction (`read_pack_icon_png`) for Resource Packs and Shader Packs (`.zip` archives and extracted folders) with cached desktop preview thumbnails.
  - Added `ContentPackUpdateCandidate` and `ModUpdateManager::{check_content_pack_updates, apply_content_pack_updates}` backed by Modrinth version lookup, exposed in the Resource Packs & Shaders tabs.
- **Crash Auto-Log, Log Level Filter & Crash Cause Summary (`mcw-runtime`, `mcw-desktop`)**:
  - Added `CrashCauseSummary` and `analyze_crash_cause` to diagnose common Minecraft crash patterns (`OutOfMemoryError`, missing dependency/class, Java version mismatch, LWJGL/OpenGL, Mixin failure).
  - Added **Auto-open Logs on Crash** (`auto_open_logs_on_crash` in *Launcher Settings -> Updates / General* and Logs controls), an `All` / `INFO` / `WARN` / `ERROR` `ComboBox` level filter (`matches_log_level`), and an inline crash cause summary banner in the Logs tab.
- **Universal Launcher Importer (`mcw-storage`, `mcw-desktop`)**:
  - Added read-only auto-detection, inspection, and selective copy import (`ExternalLauncherKind`, `detect_default_launcher_roots`, `inspect_external_launcher`, `import_external_instances`) supporting **Prism Launcher / MultiMC**, **Modrinth App**, **CurseForge App**, and **Vanilla `.minecraft`**.
  - Added the centered **In-App Universal Launcher Importer** modal (`mcw_modal_universal_import`) accessible from **Create Instance -> Modpacks** and **Launcher Settings -> Storage**.

---

## [1.3.0-beta.2] - 2026-11-25

### Added
- **Multi-Mod Download Cart ("Select for Download" -> "Review & Confirm") (`mcw-desktop`)**:
  - Added **`+ Cart`** / **`In Cart ✓`** toggles on **Modrinth** and **CurseForge** mod search results and detail panes, paired with a **`Review & Confirm (N)`** toolbar strip.
  - Added the centered **In-App Mod Cart Modal** (`mcw_modal_mod_cart`) with a non-Vanilla target instance `ComboBox`, asynchronous compatible-version and recursive required-dependency preview (`start_resolve_mod_cart_preview`), per-item issue display, and tracked batch installation (`start_install_mod_cart`) updating `ModProvenanceRegistry`.
- **Bulk Mod Management & Status/Search Filtering (`mcw-desktop`)**:
  - Added instant search filtering (`name`, `file_name`, `mod_id`) and a `ComboBox` status filter (`All`, `Enabled`, `Disabled`, `Updates Available`, `Incompatible`) in the Mods tab (`matches_mod_filter`).
  - Added multi-select checkboxes, **Select Visible**, **Clear Selection**, and a bulk action bar supporting batch **Enable**, **Disable**, **Lock**, **Unlock**, and **Remove** alongside individual **`Enabled`/`Disabled`** toggle buttons.
- **Collapsible Library Grid View on `Home` (`mcw-desktop`)**:
  - Added a persisted **View Mode** switcher (`Workspace View` / `Library Grid`) and sort preference (`Last Played`, `Playtime`, `Name`) in `LauncherPrefs` (`sort_instances_for_grid`).
  - Added a responsive multi-column card grid organized by collapsible instance groups (`Ungrouped` + custom groups) with text filtering, status pills, playtime summaries, and quick **`Play`** / **`Open`** controls.
- **Selective File Tree for Modpack Exports (`mcw-providers`, `mcw-desktop`)**:
  - Added `ModpackInstaller::scan_export_candidates` (`ExportTreeEntry`) and extended `ModpackExportOptions` with `excluded_paths` and `extra_included_paths` while guarding against duplicate ZIP entries in `ModpackInstaller::export_instance`.
  - Added a collapsible **"Customize Files to Export"** parent/child checkbox tree inside **Export Modpack** across `.mrpack`, `.mcwpack`, and profile `.zip` exports.

---

## [1.3.0-beta.1] - 2026-11-25

### Added
- **Technic Platform & Solder API Modpack Provider (`mcw-providers`, Desktop)**:
  - Added `TechnicClient` supporting both Technic Platform single-zip packs and Technic Solder API manifests (`builds` + per-mod `md5` verification).
  - Integrated `BrowserProvider::Technic` & `ModpackInstallProvider::Technic` into the **Mod & Modpacks** browser and extended `ModpackUpdateService` across all **5 modpack providers** (**Modrinth**, **CurseForge**, **FTB**, **ATLauncher**, **Technic**).
- **Prism Launcher / MultiMC `.zip` Import (`mcw-providers`)**:
  - Added detection and import support for Prism Launcher / MultiMC `.zip` exports (`mmc-pack.json`, `instance.cfg`, `notes.txt`, `.minecraft/`), mapping Minecraft version, loader (`Fabric`, `Quilt`, `Forge`, `NeoForge`), memory/JVM preferences, and instance notes.
- **Quick Account Switcher & Per-Instance Account Override (`mcw-models`, Desktop)**:
  - Added a `ComboBox` quick account switcher in the top navigation bar alongside per-instance `preferred_account_uuid` override selection in **Instance Settings** (`resolve_account_for_instance`).
- **Direct Launch CLI & Create Desktop Shortcut (`mcw-desktop`)**:
  - Added `--launch <instance>` (with optional `--world <folder>` and `--server <host[:port]>`) CLI flags to `mcw-desktop` (`parse_startup_launch_args`).
  - Added **`Create Desktop Shortcut`** in the instance `...` Actions menu (`.lnk` on Windows, `.desktop` on Linux).
- **Workspace AIO Tools (`mcw-minecraft`, Desktop)**:
  - **Instance Notes (`notes.txt`)**: Multiline editor under **Instance Info** (*Instance Settings*) synced with `<instance_dir>/notes.txt` and previewed in the Home hero header.
  - **Visual Screenshot Gallery & Preview Modal**: Asynchronous decoded screenshot thumbnail grid (up to 48-entry LRU texture cache) with a centered **In-App Preview Modal** supporting rename, open, and delete.
  - **World Icon, Copy Seed & World Export (`.zip`)**: Renders world `icon.png`, reads NBT world seed (`WorldGenSettings.seed` / `RandomSeed`) with one-click **`Copy Seed`**, and exports worlds to `.zip` via `SaveFileDialog`.
  - **Export Modlist (`.md` / `.txt`)**: Added **`Export Modlist...`** in the Mods tab (`SaveFileDialog`), exporting sorted Markdown tables or plain-text summaries.

---

## [1.2.1] - 2026-11-23

### Added
- **In-App `Changelog` Tab (Next to `Logs`)**: Added a dedicated `Changelog` tab to the top navigation bar and `Ctrl+K` quick search, rendering the bundled `CHANGELOG.md` directly via Markdown formatting with an optional `"Refresh from GitHub"` button (with Offline guard).
- **Pre-Launch Dependency Check Toggle Across All Modloaders**:
  - Disabled pre-launch dependency warning modals (`Launch Anyway`) and blocking prompts across **all modloaders** on official modpacks (`Modrinth`, `CurseForge`, `FTB`, `ATLauncher`) and `.mcwpack` archives where enabled, while continuing to record all findings silently into Instance & Global Launcher Logs (`[LaunchCheck]`).
  - Added an independent **`Disable pre-launch dependency checking`** option (checked by default) when exporting `.mcwpack` archives and in per-instance *Instance Settings* (`disable_launch_checking`).
- **Safe `C:` / `os error 5` Handling & World Migration in `mcw-updater.exe` & Desktop**:
  - Updated standalone `mcw-updater.exe` (`apps/updater`) to detect non-writable install folders (such as protected `C:` locations) and `os error 5 (Access is Denied)` during binary replacement, redirecting into `%LOCALAPPDATA%\MCWLauncher` (`~/.local/share/mcw-launcher` on Linux).
  - Added a 5-second safety countdown dialog before actions unlock, offering **`Backup & Move (Recommended)`** (ZIP backup + user data & `saves/` worlds migration), **`Move Directly (Faster, risky)`**, and **`Cancel (Move Manually)`** when existing user data/worlds are found, or a single **`OK`** button when clean - mirrored by a startup write-probe In-App Modal guard in `mcw-desktop`.
- **Thorough Online / Offline Detection (`ConnectivityMonitor` v2)**:
  - Upgraded connectivity probing to race 4 independent endpoints concurrently (`api.modrinth.com`, `sessionserver.mojang.com`, `piston-meta.mojang.com`, `api.adoptium.net`) with a `3.5s` timeout and periodic background polling (`15s` while `Offline`, `45s` while `Online`).
  - Added an always-visible clickable **`Online`** / **`Offline`** indicator pill in the top bar and guarded network-only actions (manual update check, Microsoft login, Changelog refresh) when offline while allowing offline-account launches.

### Changed
- **New `v1.2.1` Defaults (`JetBrains Mono` & `Stable` Update Channel)**: Defaulted UI font to `"JetBrains Mono (Bundled)"` and launcher `update_channel` to `"stable"` for all fresh installs and existing users via a one-time `v121_defaults_migrated` migration (still user-editable afterward in Settings).
- **Default Global Browser Filters (`Relevance`, `All Loaders`, `All Versions`)**: Set global **Mod & Modpacks** searches to default to `Relevance`, `All Loaders`, and `All Versions` across Modrinth, CurseForge, FTB, and ATLauncher, showing the `All Versions` filter alongside `All Loaders` on Modpacks while keeping auto-filtered instance context for inline `+ Add` tabs.
- **Smart Short Modpack Naming on Import**: Added `suggest_short_instance_name` and `inspect_archive_name` across archive/online modpack imports so normal names stay exact (`<= 36` chars) and overly long titles (e.g., long suffixes/brackets) cleanly condense without filesystem/path issues.

### Fixed
- **Batch Progress ETA (`ETA 1s` on `35/567` Files)**: Reset phase timing, baseline count, and smoothed throughput EMA whenever tasks switch between byte-streaming transfers and discrete item-count batches (`ActiveTask::record_progress` + `estimated_remaining_secs`), ensuring accurate total remaining time across **Modrinth**, **CurseForge**, **FTB**, and **ATLauncher** modpack installations.

---

## [1.2.0] - 2026-11-22

### Added
- **Download Engine v2 (`mcw-net` + Desktop)**:
  - Enabled HTTP/2 ALPN multiplexing (`reqwest` `"http2"`), adaptive HTTP/2 stream/connection flow windows (`2 MiB` / `4 MiB`), `tcp_nodelay(true)`, `30s` socket read timeout (replacing whole-transfer timeouts so large files no longer drop on slow connections), `pool_max_idle_per_host(32)`, and `256 KiB` buffered writers (`BufWriter`), eliminating cyber-cafe ~500 KB/s single-stream stalls.
  - Added multi-segment HTTP `Range` downloads for files `>= 4 MiB` (automatic `HEAD` probe with transparent single-stream fallback), configurable in **Launcher Settings -> Downloads** via `ComboBox` (`Off (1)` / `4` / `6 (Default)` / `8`).
  - Added smart HTTP retry logic (skipping permanent non-408/429 4xx errors and honoring `Retry-After`) plus `ETag` / `If-None-Match` (`304 Not Modified`) caching via `DownloadClient::get_text_cached` for Mojang manifests.
  - Displayed live `MB / MB` byte progress (`48.2 / 192.0 MB (25%) · ↓ 8.40 MB/s · ETA 17s`) for large single files (client JAR, Java JDK, Forge/NeoForge installers, modpacks, mods, and launcher updates) alongside smoothed ETA on all active tasks.
- **Persistent Disk Caches & Shared ContentStore Auto-Hardlinking**:
  - Persisted `VerificationCache` entries across sessions in `cache/verification_cache.json`.
  - Added `ModScanner::scan_dir_cached` (`cache/mod_metadata/<instance_id>.json`) to eliminate redundant `.jar` ZIP parsing across restarts.
  - Enabled automatic SHA-256 `ContentStore::try_hardlink_from_store` in `.mrpack` modpack installs and `ContentStore::adopt` for downloaded mods `>= 64 KiB`.
- **Runtime Security, Custom Lifecycle Hooks & Real-Time Folder Watcher**:
  - Automatically injected Log4Shell mitigation (`-Dlog4j2.formatMsgNoLookups=true`) for vulnerable Minecraft `1.7`-`1.18.1` versions.
  - Added per-instance `Pre-launch command`, `Wrapper command`, `Post-exit command`, `KEY=VALUE` environment variables (`$INST_NAME`, `$INST_ID`, `$INST_DIR`, `$INST_MC_DIR`, `$INST_JAVA`), and Linux **GameMode** (`gamemoderun`) / **MangoHud** (`mangohud`) toggles in **Instance Settings**.
  - Added debounced real-time directory watching (`notify`) on the active instance's visible `mods/`, `resourcepacks/`, `shaderpacks/`, or `screenshots/` folder.
- **Bundled `JetBrains Mono` Font (`SIL OFL-1.1`)**: Embedded static `JetBrainsMono-Regular.ttf` as the default `Monospace` font across logs and paths, plus `"JetBrains Mono (Bundled)"` selectable in **Appearance -> Font**, with attribution in **About** and `assets/fonts/JetBrainsMono-OFL.txt`.
- **Automatic Junk File Detection & Cleanup Reminder Modal**:
  - Background startup scan checking leftover `.part` / staging files, aged logs/crash-reports, and expired caches/unused versions while strictly protecting `saves/`, `mods/`, `config/`, `backups/`, `accounts/`, and `runtimes/`.
  - Opens an In-App Centered Modal when reclaimable junk reaches `>= 50 MB` with per-category checkboxes, `Later (Remind in 3 days)` snooze, and a two-way synced `Don't show automatic cleanup reminders` option backed by **Launcher Settings -> Storage** (`Retention days` + `Scan Junk Now`).

### Fixed
- **Linux Folder/File Browser & `open_external`**: Replaced non-Windows dialog stubs with native `rfd` (`xdg-desktop-portal`) + `zenity`/`kdialog` CLI fallbacks for `pick_file_dialog`, `pick_folder_dialog`, and `save_file_dialog`, and added a multi-launcher Linux fallback chain (`xdg-open` -> `gio` -> `kioclient` -> `kde-open` -> common file managers) with warning logging on failure.
- **Fresh-Machine Theme & `ComboBox` Visuals**: Styled `visuals.widgets.open`, explicitly synced `ThemePreference` and `ctx.set_theme(...)`, and applied active styles across both `Theme::Dark` and `Theme::Light` so `ComboBox` and theme tokens render properly on first run on brand-new machines without needing to re-apply in Settings.

---

## [1.1.1] - 2026-11-22

### Fixed
- **Forge 1.17+ / NeoForge `BootstrapLauncher` Split-Package Launch Crash (`_1._20._1` vs `minecraft`)**: Updated `ClasspathBuilder::build` in `mcw-minecraft` to omit the base vanilla `client_jar` when `main_class` is `BootstrapLauncher` (e.g., Forge 1.20.1 / NeoForge), and updated `ArgumentBuilder::build` to automatically ensure `<inherits_from>.jar` is present in `-DignoreList=`. Resolves `java.lang.module.ResolutionException` on modpacks such as *DeceasedCraft* (`1.20.1-forge-47.4.0` + `customnpcs` + Sinytra `Connector`).
- **Sticky Tab Counts Across Instance Tabs**: Preserved loaded item counts (`Mods (306)`, `Worlds (...)`, `Resource packs (...)`, `Shaders (...)`, `Screenshots (...)`, `Backups (...)`) when switching to other tabs within the same instance, updating live on asynchronous tab reloads and clearing automatically when switching to a different instance.
- **Single Active-Window Notification Banner**: Removed duplicate notice rendering in `Mod & Modpacks`, gated the main `CentralPanel` banner when any modal is open, scoped in-app modal notice display to the single highest-priority active modal (`topmost_notice_modal`), and added unified notice display inside *Launcher Settings* so notifications only appear once in the currently active window.
- **Immediate Download Speed Hiding When Idle**: Snapped `current_download_bps` immediately to `0.0` when sampled network byte delta is zero and suppressed the speed indicator whenever no unpaused/unfinished download task is actively running.
- **Rendered Markdown Release Notes in Update Dialog**: Replaced raw Markdown text in the Update Dialog with formatted rich-text Markdown rendering supporting headings (`#`-`####`), horizontal rules, fenced code blocks, blockquotes, nested bullet/numbered lists, bold, italic, inline code, and styled links.
- **Comprehensive Global Launcher Event Log**: Expanded Global Log retention to 2,000 entries with `[HH:MM:SS]` UTC timestamps and recorded full lifecycle diagnostics (version manifest loads, deduplicated download/launch stages, update checks & installs, modpack/mod/content pack operations, Java/repair/backup actions, and notification banners).

---

## [1.1.0] - 2026-11-22

### Added
- **In-App Centered Modal System (`render_in_app_modal`)**: Converted all 25 non-log popups (including `First-Run Setup`, `Create Instance`, `Select Version`, `Install Destination`, `Accounts`, `Export Modpack`, `Modpack Update`, `Repair Center`, `Java Runtimes`, `Content Library`, `Python Import`, `About`, `Update Dialog`, `All Active Tasks`) into In-App Centered Modals with backdrop dim and in-modal notice banners. Only `Global Logs` and `LAN Agent Log` remain OS viewports.
- **Inline Single-Category Per-Instance Browsing**: `+ Add Mod`, `+ Add Resource Pack`, `+ Add Shader Pack`, and Data Pack browsing now open locked single-category browsers directly inside the matching instance tab with `← Back to Installed`.
- **Modpack Protection (`disable_mod_repair_and_updates`)**: Verified online modpacks and imported `.mcwpack` instances default to hiding per-mod update checks, `Lock`, and dependency/compatibility repair banners inside `Mods`, configurable in `.mcwpack` Export and *Instance Settings*.
- **4-Provider In-Place Modpack Updater & Pre-Update Backup Prompt**: Added origin tracking & in-place `ModpackUpdateService` support for **CurseForge**, **FTB**, and **ATLauncher** alongside **Modrinth**, replacing `Check Mod Updates` with `Check Modpack Update` on official packs and prompting **`Yes (Launcher Backup)`** / **`I know what I'm doing`** / **`Cancel`** before updating.
- **Duplicate Mod Prompt & Auto-Suffix `(2)`**: Added 3-option confirmation (`Overwrite Existing` / `Keep Both` / `Cancel`) when adding duplicate mods via local `.jar` import or remote install, plus `InstanceStore::resolve_unique_instance_name` across modpack installers.
- **Python Launcher Root Auto-Detection (`resolve_python_launcher_root`)**: Selecting a parent folder in the Python Importer automatically locates the nested Python launcher root and updates the path field.

### Changed
- **Independent Rust Edition (`v1.1.0`)**: Updated project rules so MCW Launcher: Rust Edition evolves independently from MCW Launcher Python (retaining read-only Python migration tooling).
- **Responsive Bounds & UI Polish**: Set clamped `1024x640` minimum main-window size; fixed right-edge clipping in *Select Version* and *Accounts*; removed redundant `Choose Instance & Install...` CTA; simplified *Create Instance -> Modpacks* to a single `Browse Modpacks...` button; replaced fake path hints with neutral hints; enforced full main-window Back/Forward navigation (`<` / `>`) disabled while modals are open; hid `Mods` & `Shaders` tabs on Vanilla instances; displayed `(count)` only on the active instance tab; bounded remote thumbnails with a 64-entry LRU + idle cleanup (`~45-70 MB` idle / `~85-110 MB` active browsing RAM); enabled `auto_check_updates = true` by default with one-time `v1.1.0` migration; extended and polished the startup splash screen (`2.40s` with pulsing glow rings, staggered title reveal, and click/key skip).

---

## [1.0.0] - 2026-11-22

### Added
- **Official Cloudflare Edge CDN Auto-Updater (`UPDATES_ENABLED = true`)**: Enabled launcher self-updates for **MCW Launcher: Rust Edition** (`crates/mcw-updater`) targeting the Rust release feed first via `https://mcw-download.pages.dev/releases/rust/manifest.json` (`CLOUDFLARE_RUST_MANIFEST_URL`), with automatic failover to GitHub Releases (`mahiru7229/mcw-launcher-rust`).
- **SHA-256 Digest Verification & Mirror Failover**: Extended `ReleaseInfo` and `UpdateInstaller::download_and_stage` to extract platform archive SHA-256 digests (`sha256` / GitHub `digest`), verify streamed downloads byte-for-byte before staging (`sha2::Sha256`), exclude checksum/signature files (`.txt`, `.sha256`, `.sig`) from binary selection, and automatically fail over across `mirror_urls` if a CDN edge or upstream request fails.

### Changed
- **First Official General Availability Release (`1.0.0`)**: Promoted workspace version from `1.0.0-rc.1` to `1.0.0` with standalone transactional `mcw-updater`, Method 2 fallback script rollback, inline `Mod & Modpacks`, Back/Forward `<` / `>` shell navigation, animated startup splash, staged UI Scale `Apply`, universal `Enable MCW LAN Agent` creation opt-in, and safe Python Launcher migration.

---

## [1.0.0-rc.1] - 2026-11-22

### Added
- **Standalone Transactional Updater (`apps/updater` -> `mcw-updater`)**: Added a dedicated `eframe` updater executable (`mcw-updater.exe` / `mcw-updater`) spawned by the launcher to display loading progress while safely replacing binaries even when the running executable would otherwise be locked. Protects user directories (`instances`, `accounts`, `config`, `cache`, `backups`, `logs`, `runtimes`, `themes`, `lang`), creates a transactional pre-update backup with automatic rollback + `"Launch Previous Version"` button on failure, and automatically falls back to detached script replacement (Method 2, also with transactional `$backupDir` rollback) if `mcw-updater` is missing or fails to launch. Updated `.github/workflows/release.yml` to build and package `mcw-updater` alongside `mcw-desktop` and `mcw-cli`. *(Note: `mcw_updater::UPDATES_ENABLED` remains `false` during `v1.0.0-rc.1`; self-updates will be enabled in the official `v1.0.0` release.)*
- **Animated Startup Splash Screen (`render_startup_splash`)**: Added a `1.35s` startup loading screen featuring the embedded MCW logo, `"MCW Launcher: Rust Edition"`, version pill (`v1.0.0-rc.1`), ease-out progress bar, live stage status labels, and smooth fade-out (bypassed immediately when `MotionMode::Off`).
- **Back / Forward Navigation History (`<` / `>`)**: Added `NavLocation` history navigation (`can_go_back`, `can_go_forward`, up to 50 entries across pages, instances, and detail tabs), circular top-bar `<` / `>` buttons, and `Alt+Left` / `Alt+Right` keyboard shortcuts.
- **Python Migration Option in First-Run Setup**: Added a `"Migrating from MCW Launcher Python?"` card in First-Run Setup Step 0 (`Welcome`) so returning users can launch `mcw_vp_python_import` directly during onboarding.
- **`Enable MCW LAN Agent` in All Instance Creation Flows**: Added an `"Enable MCW LAN Agent (allow offline players to join LAN worlds)"` option (`apply_lan_agent_option`) across Custom creation, Import Local Archive, Online Modpack Install Dialog, and Global Install Destination -> Create New Instance.

### Changed
- **Inline `Mod & Modpacks` Workspace Page**: Unified global **Mod & Modpacks** browsing (`AppPage::Modpacks`) directly into the main workspace alongside `Versions` and `Logs`, used for both the top pill bar and *Create Instance -> Modpacks* online providers (keeping per-instance `+ Add Mod` / Content Pack pickers in isolated OS windows).
- **MCW Logo Replaces Top-Left Hamburger & Instance Flyout**: Removed the redundant top-left hamburger button and `render_instance_flyout` / `render_instance_list` (keeping the slim left instance rail as the single instance switcher) and placed the clickable MCW Launcher logo (navigating to `Home`) next to `<` / `>`.
- **UI Scale Staged Apply + High-Scale Warning**: Changed the *Appearance -> UI Scale* slider to stage `pending_ui_scale_pct` until clicking **Apply Scale** (preventing the slider from shifting under the cursor mid-drag) and added a warning notice when selecting `> 125%` scale.

---

## [0.15.0-beta.1] - 2026-11-21

### Added
- **Custom System Font, UI Scale & Font Size Controls**: Added SFNT font discovery (`scan_system_fonts()`), `UI Font` `ComboBox` selector (`Default (System UI)` + installed `.ttf`/`.otf` fonts), live `UI Scale` (`75%`-`175%`), `Font Size` (`10`-`22 px`) controls, and English/Vietnamese preview in *Launcher Settings -> Appearance*, persisted in `LauncherPrefs`.
- **Safe Import / Migration from MCW Launcher Python (`mcw_vp_python_import`)**: Added read-only `inspect_python_launcher` and copy-only `migrate_from_python_launcher` in `mcw-storage`, supporting both modern Python 2.x/v0.5+ flat instances (UUID `id` remapping, nested `settings.json`, `icon_origin` objects, `.mcw/*-pack.json` and `mod-provenance.json` schema normalization, Java runtime path sanitization) and legacy 1.8.x `.minecraft/` layouts, plus optional global settings, Java runtimes (`runtimes/java-*`), custom themes, conflict strategy (`Skip` / `RenameImported`), and clear DPAPI `accounts.db` re-login warning. Accessible from *Launcher Settings -> Storage* and *Create Instance -> Modpacks*.
- **Full English i18n Key Coverage & Language Completion Indicator**: Populated all missing desktop UI keys in `lang/en-US.json` (while preserving `lang/vi-VN.json` for manual translation) and added dynamic translation completeness calculation (`LanguageManager::translation_completion`) displaying completion `%` and incomplete-translation guidance inside First-Run Setup Step 1 and *Launcher Settings -> General*.

### Fixed
- **Manual Downloads Responsive Layout (`mcw_vp_manual_downloads`)**: Fixed overflowing filenames and off-screen `Open Page` buttons by reserving the action button first (`Layout::right_to_left`), wrapping text/instructions cleanly, pinning the footer bar, adding a native `Browse...` folder picker, and letting the `ScrollArea` occupy remaining viewport height cleanly.
- **Initial Window Sizing (`1600x900` on `1920x1080`, `1280x720` on `1366x768`)**: Enabled Windows Per-Monitor v2 DPI awareness before screen measurement in `main.rs`, divided physical targets by monitor DPI scaling to logical points accurately, gated legacy auto-saved dimensions with `window_size_schema_version = 2`, and added a 2-second startup grace window before setting `window_size_customized`.
- **Auto-Open Accounts on Missing Account or Expired Token**: Kept Launch / Quick Play / Join Server buttons actionable when signed out and added `is_account_or_token_error` detection on launch/refresh failures to immediately open and focus the Accounts OS window.

---

## [0.14.0-beta.1] - 2026-11-21

### Added
- **Native App Icon, Windows Executable Metadata & Security Policy**: Added `assets/icons/mcw_launcher.ico` and `mcw_launcher.png`, Windows resource embedding (`apps/desktop/build.rs` + `winresource`), runtime window/taskbar icon loading in `main.rs`, and `SECURITY.md`.
- **In-Place Modrinth Modpack Updater (`ModpackUpdateService`)**: Recorded Modrinth project/version/managed files via `ModrinthPackRegistry` (`.mcw/modrinth-pack.json`) and added a dedicated `Modpack Update` OS window (`mcw_vp_modpack_update`, accessible from Home `...` Actions menu) that upgrades `.mrpack` instances in-place while protecting `saves/`, `config/`, `options.txt`, `servers.dat`, `screenshots/`, `resourcepacks/`, and `shaderpacks/`.
- **Installed Content Library OS Window (`mcw_vp_content_library`)**: Added UI inspector over `mcw-mods::InstalledContentLibrary` supporting multi-instance search, kind/instance/pinned filters, persistent `Pin`/`Unpin`, and `Open Folder`.
- **Interactive Compatibility Confirmation Dialog (`mcw_vp_preflight_confirm`)**: Added `"Launch anyway this time"`, `"Always allow for this instance"` (`InstanceSettings.forge_preflight_always_allow`), and `"Cancel"` confirmation before Forge/NeoForge launches when compatibility issues trigger confirmation.
- **Sanitized Issue Report OS Window (`IssueReportBuilder` & `mcw_vp_issue_report`)**: Added Markdown bug report builder (scrubbing tokens/paths/usernames via `sanitize_log_text`), Diagnostics `.zip` export, and one-click GitHub Issue URL generation accessible from `Logs`, `About`, and `Ctrl+K` Quick Search.
- **Connectivity Monitor, Download Journal, Theme Validation & Unsaved Settings Guard**: Added `mcw_net::{ConnectivityMonitor, DownloadJournal}`, top-bar clickable `"Offline"` indicator when unreachable, external JSON `ThemeCatalog` validation issues window (`mcw_vp_theme_issues`), and `"Unsaved Changes"` confirmation (`mcw_vp_unsaved_changes`) when switching away from modified Instance Settings.

### Changed
- **Release Archive Packaging**: Updated `.github/workflows/release.yml` so Windows (`x64`) and Linux (`x64`) release archives also bundle the `themes/` directory alongside binaries and docs.
- **Backlog & Design Sync**: Updated `docs/BACKLOG.md` and appended Section 10 to `DESIGN.md`.

---

## [0.13.2-beta.1] - 2026-11-21

### Added
- **Content Browser Pagination (`Previous` / `Next`)**: Added full page controls (`Page X / Y (N results)`, `PageSize = 20`) inside the global and per-instance **Content Browser** across **Modrinth**, **CurseForge** (`CurseForgePagination`), **FTB**, and **ATLauncher** (`search_paged`), resetting to Page 1 whenever query/sort/loader/MC-version filters change.
- **Dedicated Step-2 `Install Destination` OS Window (`mcw_vp_install_target`)**: Clicking `Install` or `Install Selected Version` in global **Mod & Modpacks** Version Picker now opens a clean second OS window allowing users to choose an **Existing Instance** (strictly filtered by **exact matching Minecraft version** + **exact matching mod loader**, with Data Pack world selection) or **Create New Instance** (MC version & loader `ComboBox`), with `Back` support to return to Version Picker.
- **Dedicated `Java Runtimes` OS Window (`mcw_vp_java_manager`) & Dynamic Latest JDK Lookup**: Replaced inline stacked buttons and overflowing Java paths in *Launcher Settings -> Runtime* with a compact summary card (`Manage Java Runtimes...`, dynamic `Install latest JDK (Java {major})` queried from Adoptium `available_releases`, and `Scan Java installations`) and a dedicated scrollable OS window with version dropdown, Latest JDK button, truncated paths with hover tooltips, `Open Folder`, and `Uninstall`.
- **Native Dedicated GPU Detection (`GpuPreferenceManager::detect()`)**: Added Windows (`Win32_VideoController`) and Linux (`lspci`) dedicated vs. integrated adapter detection inside `FirstRunRecommendation`.

### Changed
- **Responsive Content Browser Header Pill Bar**: Split Title + `Close` (Row 1) from the left-to-right Category Pill Bar (`Mods`, `Modpacks`, `Resource packs`, `Shader packs`, `Data packs` on Row 2) so tabs never squeeze or wrap awkwardly onto a second line.
- **Smart Default Window Size**: Fresh launches automatically size to `1600x900` on `>= 1920x1080` displays and `1280x720` on `>= 1366x768` displays (DPI-clamped on high-DPI), tracking explicit user resizes via `window_size_customized` so prior auto-saved `1080x680` defaults upgrade cleanly.
- **Pure Black Default Background (`#000000`)**: Removed the procedural Horizon pixel-landscape fallback; Dark mode now uses pure `#000000` black by default when no custom user wallpaper is configured.
- **Python-Parity 6-Step First-Run Setup Wizard**: Rebuilt First-Run Setup (`Welcome` -> `Account` -> `Java` -> `Memory` -> `Graphics` -> `Finish`) matching MCW Launcher Python's `first_run_setup_dialog.py` workflow, i18n keys, account creation/OAuth helpers, Java auto-selection, RAM slider, GPU preference toggle, and extended configuration summary.

---

## [0.13.1-beta.1] - 2026-11-21

### Added
- **1-Step Global Content Install Target Dialog**: Browsing **Mod & Modpacks** (`Mods`, `Resource packs`, `Shader packs`, `Data packs`) from the top navigation opens a dedicated target selector directly inside the version picker (`Existing Instance` with Data Pack world selection, or `Create New Instance` pre-filled with the matching MC version and loader).
- **JVM Preset Selector in Modpack Install Dialog**: Added a `JVM Preset` `ComboBox` (`Default`, `Aikar`, `ZGC`, `Shenandoah`) directly inside the Modpack Install dialog, persisting selected flags into the created instance's `settings.json`.
- **Cross-Category Right-Pane Search in Launcher Settings**: Searching in `Launcher Settings` now filters setting cards across all 6 categories (`General`, `Downloads`, `Runtime`, `Appearance`, `Storage`, `Updates`) and displays matched cards with category headers in the right pane.
- **Secondary OS Viewport Re-Focus**: Re-triggering an already-open secondary OS window (`Create Instance`, `Export Modpack`, `Content Browser`, `Accounts`, `Repair Center`, `Global Logs`, `First-Run Setup`, `Manual Downloads`, `About`, `All Active Tasks`, `Rename`/`Clone`/`Delete`/`Group & Tags`) brings it back to the foreground.

### Changed
- **Navigation & Home Tab Restructure**: Renamed top-bar `Mods` to **Mod & Modpacks** (global browsing mode); moved **Servers & LAN** from the top bar into each instance's Home tab bar; replaced the Home quick-edit pencil with an 8-tooth **Gear** icon opening `Instance Settings` and removed the `Instance Settings` pill from the tab bar; removed the duplicate `MCW LAN Agent` block from `Instance Settings`.
- **Manual-Only Instant LAN Hosting**: Removed `e4mc` tunnel options and the `Apply LAN Hosting` button from **Servers & LAN**; toggling `Enable MCW LAN Agent` now saves `Manual (Local LAN / VPN)` mode immediately without touching user-installed tunnel mods.
- **Content Browser Vertical Card Layout & Global Filters**: Fixed horizontal stacking in the Content Browser result list by wrapping split columns in explicit top-down layouts, added a global MC Version filter `ComboBox`, and set Modpacks default loader filters to `Fabric` (Modrinth) and `Forge` (CurseForge, ATLauncher, FTB).
- **Versions Page Single Overall Scroll**: Made `Cached Versions` collapsible (`Show` / `Hide`) and removed the inner `max_height` scroll inside `Available Minecraft Versions` so the entire page scrolls smoothly together.
- **Origin-Aware Modpack Export Formats**: Restricted Export Modpack formats by detected instance origin (`Modrinth` -> `.mrpack` + `.mcwpack`; `CurseForge` -> `CurseForge Modpack (.zip)` + `.mcwpack`; `ATLauncher`/`FTB` -> `Provider Profile (.zip)` + `.mcwpack`; manual/custom -> `.mcwpack` only).
- **First-Run / Default Recommended RAM Formula**: Updated default max memory calculation to `max(4096 MB, 50% total RAM)` snapped to 256 MB steps (`<= total - 1024 MB` safety clamp on `<= 4 GB` PCs, `16384 MB` cap).
- **Display Polish**: Title-cased mod loader and version type labels (`Vanilla`, `Fabric`, `Quilt`, `Forge`, `NeoForge`, `Release`, `Snapshot`, `Old Beta`, `Old Alpha`, `All Loaders`) across the UI while keeping lowercase JSON slugs; replaced all Unicode em/en-dashes in UI strings and window titles with ASCII `-`.

### Fixed
- **Background Picker Hang**: Moved background picture file picking (`TopMost` Windows dialog) and PNG/JPEG/WebP image decoding onto background threads so clicking `Choose a picture...` never freezes the UI thread.
- **OptiFine / Import Browse Label Leak**: Fixed raw `"common.browse"` key display by switching to the verified `instance_defaults.java.browse` localization key.

---

## [0.13.0-beta.1] - 2026-11-21

### Added
- **Global `Ctrl+K` Quick Search (`quick_search.rs`)**: Top-bar compact `Search...  Ctrl K` trigger pill (`shell_nav.rs`) and centered in-app command palette overlay searching instances, pages (`Home`, `Servers`, `Versions`, `Logs`), Content Browser categories (`Mods`, `Modpacks`, `Resource packs`, `Shader packs`, `Data packs`), and quick actions with instant `Enter` selection and `Esc` / backdrop dismiss.

### Changed
- **Full UI v2.0 Dialog & Component Restyle**: Upgraded remaining sharp `CornerRadius::same(2..4)` tokens across Create Instance, Modpack Install, Version Picker, Accounts, Manual Downloads, First-Run Wizard, Update Dialog, Repair Center, Global Logs, About, LAN Agent Log, Launcher Settings cards, flyout cards, right-click context menu, thumbnails, account avatars, and group/tag badges to cohesive UI v2.0 radii (`6px-14px`), rounded Create Instance pill tabs, translucent bottom Tasks Bar (`p.glass(...)`), and consistent `Esc`-to-close across all secondary OS viewports.
- **Simple Animation Polish (`shell.rs`)**: Smoothed active task progress bars using `animate_value_with_time` (`self.motion_secs(0.15)`) and gated indeterminate spinner animation on `MotionMode::Off`.
- **SOLID & Maintenance Cleanup**: Extracted the in-app Launcher Settings modal into `apps/desktop/src/app/views/settings_modal.rs` (bringing `dialogs.rs` down to ~2.2k lines), removed dead mod-install events/helpers (`CurseForgeModInstallFinished`, `ModrinthInstallFinished`, `apply_theme`), cleaned stale `#[allow(dead_code)]` attributes, wired additional official i18n keys, and synced `README.md`, `DESIGN.md`, and `docs/BACKLOG.md`.

---

## [0.12.0-beta.1] - 2026-11-21

### Added
- **Home / Instance Page (`home_page.rs`)**: Horizon-style hero header (icon, title, playtime/mod/world stats, responsive group/tag pills), large `Play` button, `•••` Actions menu (consolidating all instance management actions), quick vector icon actions (Add Content, Open Folder, Edit Settings), and one floating translucent tabbed panel (`Mods`, `Worlds`, `Resource packs`, `Shaders`, `Screenshots`, `Backups`, `Logs`, `Settings`).
- **Unified Content Browser OS Window (`content_browser.rs`)**: Centered OS viewport covering `Mods`, `Modpacks`, `Resource packs`, `Shader packs`, and `Data packs` (`mcw-mods::ContentKind::DataPack` + CurseForge class ID `6945`) with `ComboBox` filters (`Provider`, `Sort`, `Loader`, `Target Instance`), split scrollable list + right-hand detail panel (with per-world vs global target selector for Data Packs).
- **Versions Page (`versions_page.rs`)**: Dedicated management for cached Minecraft versions under `cache/versions/` (`StorageCleanupService::list_cached_versions` / `delete_cached_version`, usage tracking, `Prune Unused`) plus Mojang manifest browser (`Releases` / `Snapshots` / `All`).
- **Servers & LAN Page (`servers_page.rs`)**: Uncompressed NBT `servers.dat` reader/writer (`mcw-minecraft::ServerManager`) with Add/Remove/Copy IP, direct `--quickPlayMultiplayer` join on MC 1.20+, plus direct MCW LAN Agent & `e4mc` tunnel controls.
- **Logs Page (`logs_page.rs`)**: Unified in-app log inspector for both Global Launcher Events and per-instance live stdout/stderr streams (with Crash Report jump, `mclo.gs` upload, Diagnostic `.zip` export, and Pop Out Global Window).

### Changed
- Split desktop pages & unified Content Browser into focused modules per `SOLID.md`, trimming ~2,000 lines across `dialogs.rs` and `workspace.rs`.
- Replaced interim v0.11 top-bar destinations with dedicated `Home`, `Mods` (OS window), `Servers`, `Versions`, and `Logs` views.

---

## [0.11.0-beta.1] - 2026-11-20

### Added
- **UI v2.0 foundation (Horizon-style, see DESIGN.md)**: full-window background picture (user PNG/JPEG/WebP or a bundled procedural pixel landscape) with *Panel opacity* and *Background dimming* sliders in Launcher Settings -> Appearance (no blur).
- **Theme presets**: Violet (new default), Sunrise, Neon, Ocean, plus the classic Emerald (`dark`) and Light; custom accent and `themes/*.json` keep working.
- **New shell**: floating top pill navigation (Home, Mods, Servers, Versions, Logs), slim instance icon rail with status dots and right-click menu, instance flyout (search, favorites, groups, tags).
- **Launcher Settings is now an in-app centered modal** with category list + search (Esc / click outside to close).
- Simple animations only (hover/fade, page and modal fade-in), honoring Motion Full / Reduced / Off.

### Changed
- Global corner radii enlarged; panels are translucent over the background.
- Interim nav wiring until v0.12 pages: Servers -> instance Settings tab, Versions -> Settings -> Storage, Logs -> Global Logs window.

---

## [0.10.0-beta.1] - 2026-11-20

### Added
- **Stage 5 Full Python Parity**: Completed final parity modules across the core workspace (`92df5aa`):
  - **Shared Content Store (`mcw-storage::content_store`) & Content Library (`mcw-mods::library`)**: Content-addressed SHA-256 hardlink deduplication across instances plus unified library scanning and pin flags.
  - **Managed OptiFine Lifecycle (`mcw-minecraft::optifine`)**: Transactional Forge-based OptiFine validation, install/rollback, registry tracking, and clean uninstall.
  - **Forge Preflight Analyzer (`mcw-minecraft::preflight`)**: Pre-launch mod compatibility confirmation policies and sanitized loader diagnostics `.zip` export.
  - **LAN & Legacy Compatibility (`mcw-minecraft::lan_targets`, `legacy_libloader`)**: Mojang/Tiny mappings parser, JVM bytecode method table resolver, and embedded legacy library loader extraction.
  - **Pack Registry & Java Diagnostics (`mcw-providers::pack_registry`, `mcw-runtime::java_diagnostics`, `mcw-models::policy`)**: FTB/ATLauncher persistent registries, export origin detection, optional-file inspection (`.mrpack` / CurseForge), detailed Java runtime diagnostics + managed uninstaller, and dedicated LAN Agent Log OS window (`stage5_dialogs.rs`).

---

## [0.9.0-beta.1] - 2026-11-20

### Added
- **Stage 4 Security, Compatibility & Diagnostics**:
  - **Token Integrity & Network Controls**: RFC-2104 HMAC-SHA256 verification on encrypted `AccountStore` refresh tokens (`mcw-auth::integrity`), global MB/s bandwidth limiter (`mcw-net::bandwidth`), and optional runtime CurseForge API key override.
  - **Mod Compatibility & Instance Health**: Loader mismatch, duplicate mod & missing dependency checks (`mcw-mods::compat`), instance health repair scanning + startup stale lock/staging orphan recovery (`mcw-storage::health`).
  - **GPU Preference & OS Windows**: Windows DirectX high-performance GPU preference registry support (`mcw-runtime::gpu`), native window activation (`mcw-runtime::window_activator`), and dedicated Repair Center, Global Logs & About OS windows (`stage4_dialogs.rs`).

### Changed
- **Updater Disabled (`mcw_updater::UPDATES_ENABLED = false`)**: Disabled in-app self-updates (`e262586`) and removed the legacy Python/Cloudflare update channel while preserving the Rust-Edition GitHub Releases checker/installer scaffold.

---

## [0.8.0-beta.1] - 2026-11-20

### Added
- **Stage 1 - Runtime, Cloning & Organization**: JVM Flag Presets (`Default`, `Aikar`, `ZGC`, `Shenandoah`), Windows classpath compactor (`compactor.rs`), instance cloning & runtime/loader switcher, sidebar search + Favorites/Groups/Tags with responsive auto-sized pill badges, and `.mcwpack` portable import/export.
- **Stage 2 - Providers, LAN & World Backups**: `ModProvenanceRegistry` & `ModUpdateManager` with version locking, recursive CurseForge dependencies, `LanHostingManager`, per-world backup/restore/import, `LaunchErrorPresenter` & `DiagnosticsExporter`, SHA-1 `VerificationCache`, async `SaveFileDialog`/`OpenFileDialog`, mod version channel/version/loader filters, and schema 2.1 diagnostics.
- **Stage 3 - Appearance, Hardware Scan & Maintenance**: Microsoft skin face avatars (`mcw-auth::skin`, `skin_render.rs`), Discord IPC Rich Presence (`mcw-runtime::discord_rpc`), initial `FirstRunRecommendation` hardware/RAM/Java wizard, `StorageCleanupService` inspector & unreferenced version pruner (`mcw-storage::cleanup`), external `themes/*.json` pack loading + custom accent hex picker, and `mcw-updater::installer` scaffold (`stage3_dialogs.rs`).

### Changed
- **SOLID Architectural Refactor**: Split monolithic GUI state (`e763106`) into cohesive `controllers.rs`, `platform.rs`, and focused view modules (`views/`) and introduced the `InstanceRepository` storage trait.

---

## [0.6.0-beta.1] - 2026-11-19

### Added
- **Worlds, Screenshots, Packs & Logs**: Worlds Manager with Quick Play (`--quickPlaySingleplayer`), Screenshots gallery manager, sanitized `mclo.gs` log uploads, and Resource Packs / Shader Packs management with Modrinth & CurseForge browsing.
- **Bilingual i18n & OptiFine / LAN Agent**: Ported official MCW Python `LanguageManager` reusing embedded `lang/en-US.json` and `lang/vi-VN.json`, added OptiFine installer support and embedded MCW LAN Agent (`mcw_lan_agent`), and rebuilt Launcher Settings sections from MCW Python.
- **Rich Modpack & Content UX**: Direct FTB / ATLauncher / Modrinth modpack installs, 3-mode Modpack Export (`.mrpack`, CurseForge `.zip`, `.mcwpack`), async preview thumbnails, Version Picker & Modpack Install config dialog (Beta/Alpha channels, RAM, Java, Open Web), live download speed readout, and inline Pause/Cancel controls.

### Changed
- Preferred `javaw.exe` (suppressing extra console windows on Windows), isolated sub-windows into centered OS viewports, and switched the GitHub Release workflow to manual-only (`be36bca`, `5cfae45`).

---

## [0.5.0-beta.1] - 2026-11-19

### Added
- **Modpack Installer**: `.mrpack` (Modrinth) and CurseForge `.zip` archive import, plus CurseForge Modpacks, FTB, and ATLauncher search browsers inside the `Create Instance` window.
- **Forge & NeoForge Launch Pipeline**: Legacy Forge (`1.12.2` `install_profile.json` universal JAR extraction) and modern Forge / NeoForge (`--installClient`) wired directly into instance launching.
- **Concurrent Multi-Install & Global Live Progress Bar**: Non-blocking parallel installs for Modpacks, Mods (Modrinth/CurseForge), and managed Temurin Java runtimes with a live `ACTIVE INSTALLS (N)` bottom progress bar.
- **Incomplete Modpack Guard & Auto/Manual Download Scanner**:
  - Instances missing CurseForge opt-out manual mods are persistently flagged (`Incomplete (N)`) on the Sidebar and Detail Header.
  - Per-instance Manual Downloads windows with clear instance names, **Auto-scan** (every 2s), **Manual Scan**, browser `(1)` duplicate suffix matching, and direct CurseForge countdown links.
- **Launcher Settings Window**: Dedicated separate window accessible via top-right vector gear icon with `Appearance` tab (`Dark (Default)` / `Light` theme).
- **Backup & Safe Rollback Restore** (`mcw-storage::backup`) and **Instance Repair** (`mcw-minecraft::repair`).
- **Python 1.8.x Migration** (`mcw-storage::migration`, `mcw-cli migrate`) with `--dry-run` support.
- **Compile-Time Encrypted CurseForge API Key (`build.rs`) & CI/Release Workflows**: Automated Windows & Linux GitHub Actions builds with per-build SHA-256 CTR obfuscation for embedded API keys (`cdd049a`) and size-optimized release profile.

### Changed
- **Instant Instance Switching**: Replaced synchronous `mods/` & `backups/` scanning on click with lightweight cache sync + lazy async Tokio background loading.
- **Button Typography & Sizing**: Removed cramped `.small()` buttons globally and tuned `button_padding` so all controls auto-size cleanly around their text.
- **Download Reliability**: Deduplicated concurrent library download requests and switched temp files to unique `.{pid}-{seq}.part` names.

---

## [0.4.0-alpha.1] - 2026-11-19

### Added
- Initial native desktop GUI (`apps/desktop`, `egui`/`eframe`) implementing `DESIGN.md` (Dark Slate + Light theme, Emerald accent, Master-Detail layout).
- Microsoft OAuth PKCE & Device Code sign-in with cancellation support and Windows DPAPI encrypted refresh token storage.

---

## [0.3.0-alpha.1] - 2026-11-19

### Added
- `mcw-mods`: Parallel `rayon` `.jar` metadata scanner (Fabric, Forge, NeoForge, Jar-in-Jar) and mod enable/disable/delete manager.
- `mcw-providers`: SQLite WAL `ApiCache`, Modrinth v2 client, and CurseForge API v1 client.
- `mcw-updater`: Update checker with Cloudflare CDN + GitHub Releases failover.

---

## [0.2.0-alpha.1] - 2026-11-19

### Added
- Instance CRUD + `InstanceRunLock`.
- Microsoft OAuth (PKCE + Device Code + Xbox Live / XSTS / Minecraft token chain).
- Managed Adoptium Java Provisioner + `.class` bytecode version scanner.
- Fabric & Quilt mod loader integration.
- Win32 Job Object `ProcessSupervisor` with live log streaming and crash classification.

---

## [0.1.0-alpha.1] - 2026-11-19

### Added
- Initial Cargo workspace (`mcw-models`, `mcw-storage`, `mcw-net`, `mcw-auth`, `mcw-runtime`, `mcw-minecraft`, `apps/cli`).
- Full Vanilla Minecraft download & launch pipeline with SHA-1 verification.
