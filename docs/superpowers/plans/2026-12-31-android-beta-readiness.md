# MCW Launcher Android Beta 1 (`v1.5.0-beta.1`) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Graduate MCW Launcher Android (`arm64-v8a`, branch `android`) from `1.5.0-alpha.2` (`42ccfe1`) to a stable, daily-usable `v1.5.0-beta.1`.

**Architecture:** Keep launcher state, validation, downloads, modpack import/export, and update checks inside the shared Rust core (`crates/mcw-android`, delegating to `mcw-storage`, `mcw-providers`, `mcw-mods`, and `mcw-updater`) over the existing JSON-over-JNI bridge, while keeping the Android layer (`apps/android`) a thin Jetpack Compose Material 3 UI over the clean-room MIT LWJGL 3.3.3 GLFW / EGL host (`mcw_gamehost.c`).

**Tech Stack:** Rust (`mcw-android`, `mcw-models`, `mcw-storage`, `mcw-providers`, `mcw-mods`, `mcw-updater`), Kotlin + Jetpack Compose M3, Android NDK C (`apps/android/app/src/main/cpp/mcw_gamehost.c`), Java 8 (`apps/android/lwjgl-bridge`).

**Spec:** Conversation Beta 1 readiness review (2026-12-31) on branch `android` at commit `42ccfe1`.

## Global Constraints

- **Clean-room MIT 100%:** Do not copy, port, or derive code from LGPL/GPL launchers (`AngelAuraMC/Amethyst-Android`, `PojavLauncher`, `ZalithLauncher2`).
- **Android SDK & ABI floor:** `minSdk = 24` (Android 7.0), `targetSdk = 35` (Android 14–17 compatible), ABI `arm64-v8a`, `useLegacyPackaging = true`.
- **Auth token hygiene:** Never persist live Microsoft `access_token` values on disk (`${MCW_RUNTIME_ACCESS_TOKEN}` placeholder in `android-launch-plan.json` only).
- **Untouched workspace file:** Never modify, revert, or stage pre-existing unstaged `lang/vi-VN.json` unless explicitly requested.
- **Release & commit rules:** Commit atomically after each completed task. Any release tag commit (`v1.5.0-beta.1`) must update `CHANGELOG.md` and include English Release Notes Markdown.

## Review Focus

1. **Touch coordinate drift when Render Resolution Scale `< 100%`:** `SurfaceHolder.setFixedSize` changes framebuffer dimensions relative to the Compose view size — pinned by unit test in **Task 2** (`McwJsonTest.kt`).
2. **Android OOM Killer terminating `:game` when `-Xmx` exceeds safe device RAM:** Setting `-Xmx` near or above `available_memory_mb` silently kills `:game` without a JVM crash log — pinned by `clamp_android_memory_mb` test in **Task 1**.
3. **CurseForge Manual Download `.jar` files stranded in device `Downloads/`:** Users downloading opt-out CurseForge mods via browser need a direct SAF import path into `mods/` — pinned by `import_local_mod` test in **Task 4**.
4. **Accidental Android Back gesture or `Stop` tap corrupting an active world:** System Back must forward `KEY_ESC` instead of killing `GameActivity`, and `Stop` must require explicit confirmation — pinned in **Task 3**.
5. **Switching signing key from `debug.keystore` (Alpha) to release keystore (Beta):** Android forbids in-place upgrades across different signing keys, risking save loss — pinned by `.mcwpack` backup export (`include_saves = true`) in **Task 4** and the fail-fast signing gate in **Task 8**.

---

## File Structure

- `crates/mcw-android/Cargo.toml` — add `mcw-updater.workspace = true` (Task 6).
- `crates/mcw-android/src/runtime.rs` — `clamp_android_memory_mb` helper (Task 1).
- `crates/mcw-android/src/lib.rs` — new JSON-over-JNI actions across Tasks 1, 4, 5, 6:
  - Task 1: `get_instance_settings`, `save_instance_settings`, `rename_instance`, `clone_instance`.
  - Task 4: `import_local_mod`, `import_local_modpack`, `export_instance_mcwpack`.
  - Task 5: `search_content`, `install_content`, `list_content_packs`, `delete_content_pack`.
  - Task 6: `check_android_update`, `download_android_update`.
- `apps/android/app/src/main/java/com/mcw/launcher/game/HudConfig.kt` — `renderScale` and `lookSensitivity` settings (Task 2).
- `apps/android/app/src/main/java/com/mcw/launcher/game/GameActivity.kt` — `SurfaceHolder.setFixedSize`, Back → `KEY_ESC`, hardware key/mouse forwarding, crash exit result (Tasks 2, 3).
- `apps/android/app/src/main/java/com/mcw/launcher/game/TouchControls.kt` — `lookSensitivity` scaling + `Stop` confirmation dialog (Tasks 2, 3).
- `apps/android/app/src/main/java/com/mcw/launcher/MainActivity.kt` — Instance Settings / Rename / Clone / Import / Export dialogs, Crash Summary dialog, unified Mods / Resource Packs / Shader Packs browser, Update card, Language selector (Tasks 1, 3, 4, 5, 6, 7).
- `apps/android/app/src/test/java/com/mcw/launcher/McwJsonTest.kt` — JVM unit tests for scaled touch mapping and `HudConfig` fields (Task 2).
- `apps/android/app/src/main/AndroidManifest.xml` + `res/xml/file_paths.xml` — `FileProvider` and `REQUEST_INSTALL_PACKAGES` (Task 6).
- `apps/android/app/src/main/res/values/strings.xml`, `res/values-vi/strings.xml`, `res/mipmap-*/ic_launcher*.png` — localization and official app icon (Task 7).
- `.github/workflows/release.yml`, `Cargo.toml`, `apps/android/app/build.gradle.kts`, `CHANGELOG.md` — Beta release signing gate and version cut (Task 8).

---

### Task 1: Per-Instance Settings, Safe RAM Clamping & Instance Management

**Files:**
- Modify: `crates/mcw-android/src/runtime.rs`
- Modify: `crates/mcw-android/src/lib.rs`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/MainActivity.kt`

**Interfaces:**
- Consumes: `InstanceStore::{get_instance, save_settings, rename_instance, clone_instance}` in `crates/mcw-storage/src/instance_store.rs`, `detect_total_memory_mb()` / `detect_available_memory_mb()` in `mcw-runtime`.
- Produces:
  - `pub fn clamp_android_memory_mb(min_mb: u32, max_mb: u32, total_mb: u32) -> (u32, u32)` in `crates/mcw-android/src/runtime.rs`
  - JNI actions: `get_instance_settings`, `save_instance_settings`, `rename_instance`, `clone_instance`.

- [x] **Step 1: Write failing Rust tests in `crates/mcw-android/src/runtime.rs` and `lib.rs`**
  - `clamps_android_memory_within_safe_bounds`: assert `clamp_android_memory_mb(2048, 8192, 6000)` clamps `max_mb <= 4500` (75% cap) and `min_mb <= max_mb`; assert `clamp_android_memory_mb(1024, 512, 8000)` yields `(512, 512)`; assert `max_mb >= 512`.
  - `instance_settings_rename_and_clone_roundtrip`: create `"Base"`, call `save_instance_settings` with `min_memory: 768, max_memory: 2048, jvm_arguments: ["-XX:+UseG1GC"]`, read back via `get_instance_settings`, call `clone_instance` → `"Base Copy"`, call `rename_instance` → `"Main"`.
- [x] **Step 2: Run tests to verify failure**
  - Run: `cargo test -p mcw-android --lib`
  - Expected: FAIL (missing `clamp_android_memory_mb` and unknown actions).
- [x] **Step 3: Implement Rust helpers & JNI actions**
  - Implement `clamp_android_memory_mb` (floor `512 MB`, ceiling `max(512, total_mb * 3 / 4)` when `total_mb > 0`, `min_mb <= max_mb`).
  - Wire `get_instance_settings`, `save_instance_settings` (clamps memory before `save_settings`), `rename_instance`, `clone_instance` in `dispatch_inner`, and enforce `clamp_android_memory_mb` inside `prepare_instance_with_options` + `preflight_play`.
- [x] **Step 4: Add Instance Settings / Rename / Clone UI in `MainActivity.kt`**
  - Add `"Settings"` button on each instance card opening an `AlertDialog` with: Instance Name (`Rename`), RAM `Min`/`Max` sliders (bounded by `system_info.total_memory_mb * 0.75`), Custom JVM Args text field, and `Clone` action.
- [x] **Step 5: Verify & commit**
  - Run: `cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test -p mcw-android --lib`
  - Expected: all exit `0`.
  - Commit: `feat(android): add per-instance settings, safe RAM clamping, rename, and clone`

---

### Task 2: Render Resolution Scale (`50%–100%`) & Look Sensitivity

**Files:**
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/game/HudConfig.kt`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/game/GameActivity.kt`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/game/TouchControls.kt`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/MainActivity.kt`
- Test: `apps/android/app/src/test/java/com/mcw/launcher/McwJsonTest.kt`

**Interfaces:**
- Consumes: `mapSurfaceToFramebuffer(...)` in `TouchControls.kt`, `DebugOverlayConfig` / `HudLayoutConfig` persistence pattern in `HudConfig.kt`.
- Produces: `data class TouchGameplayConfig(val renderScale: Float = 1.0f, val lookSensitivity: Float = 1.4f)` with `toJson()` / `fromJson()` + `loadTouchGameplayConfig(dataRoot)` / `saveTouchGameplayConfig(dataRoot, cfg)`.

- [x] **Step 1: Write failing unit tests in `McwJsonTest.kt`**
  - Test `TouchGameplayConfig` roundtrip and clamping (`renderScale` in `0.5f..1.0f`, `lookSensitivity` in `0.3f..3.0f`).
  - Test `mapSurfaceToFramebuffer` at `50%` render scale (`viewW = 2400, viewH = 1080, fbW = 1200, fbH = 540`) maps center `(1200f, 540f)` to `(600.0, 270.0)` and edge `(2400f, 1080f)` to `(1200.0, 540.0)`.
- [x] **Step 2: Run unit test to verify failure**
  - Run: `gradle -p apps/android :app:testDebugUnitTest` (or CI if Android SDK is absent locally).
  - Expected: FAIL (`Unresolved reference: TouchGameplayConfig`).
- [x] **Step 3: Implement `TouchGameplayConfig` and apply in `GameActivity.kt` & `TouchControls.kt`**
  - Store at `config/android-gameplay-settings.json`.
  - In `GameActivity.kt`, when `surfaceCreated` / `surfaceChanged` fires and `renderScale < 0.99f`, compute scaled `(w * renderScale, h * renderScale)` rounded to even integers, call `holder.setFixedSize(scaledW, scaledH)`, and pass `scaledW` / `scaledH` to `McwGameHost.nativeSetSurface` and `BedrockTouchHud`.
  - In `TouchControls.kt`, multiply look drag delta by `gameplayConfig.lookSensitivity` (replacing hardcoded `1.4`).
  - In `MainActivity.kt` (`RuntimeTab`), add a compact **Gameplay & Display** card with `Render Scale` chips (`50%`, `65%`, `75%`, `85%`, `100%`) and `Look Sensitivity` slider (`0.3×–3.0×`).
- [x] **Step 4: Verify tests pass**
  - Run: `gradle -p apps/android :app:testDebugUnitTest`
  - Expected: PASS.
- [x] **Step 5: Commit**
  - Commit: `feat(android): add render resolution scale and configurable look sensitivity`

---

### Task 3: Safe Game Lifecycle (Back → ESC, Stop Confirm, Crash Summary & Hardware Input)

**Files:**
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/game/GameActivity.kt`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/game/TouchControls.kt`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/MainActivity.kt`

**Interfaces:**
- Consumes: `McwGameHost.nativePushKey(keyCode, action)`, `McwGameHost.nativePushMouseButton(button, action)`, `McwGameHost.nativePushChar(codePoint)`, `collectInstanceLog(dataRoot, instanceId)`.
- Produces: `GameActivity.EXTRA_INSTANCE_ID`, `GameActivity.EXTRA_LAST_EXIT_PATH` (or shared `config/last-game-exit.json` read on `MainActivity` resume) so crashes display an immediate summary modal.

- [x] **Step 1: Add Back gesture interception in `GameActivity.kt`**
  - Register `onBackPressedDispatcher.addCallback(this)` that sends `KEY_ESC` press+release instead of finishing the activity.
- [x] **Step 2: Add `Stop` confirmation dialog in `TouchControls.kt`**
  - Tapping `Stop` opens an in-game `AlertDialog` (`"Force-stop Minecraft? Unsaved world chunks may be lost."`) with `Cancel` and `Force Stop`.
- [x] **Step 3: Forward hardware keyboard & USB/Bluetooth mouse events in `GameActivity.kt`**
  - Override `dispatchKeyEvent` (map common Android `KeyEvent.KEYCODE_*` — letters, digits, Enter, Esc, Space, Shift, Ctrl, Backspace, F3/F5, arrows — to GLFW key codes) and `dispatchGenericMotionEvent` (scroll wheel + mouse hover movement when `SOURCE_MOUSE`).
- [x] **Step 4: Write exit summary on non-zero exit & show Crash Summary dialog in `MainActivity.kt`**
  - Before exiting `:game` with non-zero code, write `{ instance_id, exit_code, timestamp }` to `logs/last-crash.json`.
  - When `MainActivity` resumes and sees a new `logs/last-crash.json`, show an `AlertDialog` with exit code, `UnsupportedClassVersionError` hint if detected, **Copy Log**, **Open Logs**, and **Dismiss** (clears marker).
- [x] **Step 5: Verify & commit**
  - Run: `gradle -p apps/android :app:testDebugUnitTest :app:assembleDebug` (or verify in Android CI).
  - Commit: `feat(android): add safe Back/Stop guards, crash summary dialog, and hardware input`

---

### Task 4: Local Mod / Modpack Import & `.mcwpack` World Backup Export

**Files:**
- Modify: `crates/mcw-android/src/lib.rs`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/MainActivity.kt`

**Interfaces:**
- Consumes: `ModpackInstaller::install_from_archive_with_progress` and `ModpackInstaller::export_instance` (`ModpackExportOptions`, `ModpackExportMode::Portable { full: true }`) in `crates/mcw-providers/src/modpack.rs`.
- Produces: JNI actions `import_local_mod`, `import_local_modpack`, `export_instance_mcwpack`.

- [x] **Step 1: Write failing Rust test in `crates/mcw-android/src/lib.rs`**
  - `imports_local_mod_and_exports_mcwpack_backup`:
    - Create instance `"BackupTest"`, write a sample `saves/World1/level.dat`, import a stub `manual-mod.jar` via `import_local_mod`, assert it lands in `mods/manual-mod.jar` (and rejects non-`.jar` extensions).
    - Call `export_instance_mcwpack` with `include_saves: true`, assert output `.mcwpack` archive exists and contains `mcw_package.json`.
    - Call `import_local_modpack` on that `.mcwpack` archive with `name: "RestoredWorld"`, assert a new instance `"RestoredWorld"` is created containing `mods/manual-mod.jar` and `saves/World1/level.dat`.
- [x] **Step 2: Run test to verify failure**
  - Run: `cargo test -p mcw-android --lib imports_local_mod_and_exports_mcwpack_backup`
  - Expected: FAIL (unknown actions).
- [x] **Step 3: Implement `import_local_mod`, `import_local_modpack`, and `export_instance_mcwpack` in `crates/mcw-android/src/lib.rs`**
  - `import_local_mod`: validate `.jar` extension, copy file safely using bare `file_name()` into `self.paths.minecraft_dir(id).join("mods")`.
  - `import_local_modpack`: invoke `ModpackInstaller::install_from_archive_with_progress` with optional `CurseForgeClient::from_root` and run `runtime::disable_android_incompatible_mods`.
  - `export_instance_mcwpack`: invoke `ModpackInstaller::export_instance` with `ModpackExportMode::Portable { full: true }` and `include_saves`.
- [x] **Step 4: Wire Android SAF pickers in `MainActivity.kt`**
  - `ModsTab`: add **Import `.jar`** button (`OpenDocument` → stage to cache → `import_local_mod` → delete temp → reload list).
  - `InstancesTab`: add **Import** button next to `+ New` (`OpenDocument` → `import_local_modpack`), and **Backup** action in instance settings (`CreateDocument("application/zip")` → `export_instance_mcwpack` to cache → stream into user-picked URI → delete temp).
- [x] **Step 5: Verify & commit**
  - Run: `cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test -p mcw-android --lib`
  - Commit: `feat(android): add local mod/modpack import and .mcwpack backup export`

---

### Task 5: Unified Content Browser (CurseForge Mods + Resource Packs & Shader Packs)

**Files:**
- Modify: `crates/mcw-android/src/lib.rs`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/MainActivity.kt`

**Interfaces:**
- Consumes: `ModrinthClient::{search, install_with_dependencies, install_content_pack}`, `CurseForgeClient::{from_root, search, install_mod, install_content_pack}`.
- Produces: JNI actions `search_content`, `install_content`, `list_content_packs`, `delete_content_pack` (keeping existing `search_modrinth`/`install_modrinth` working).

- [x] **Step 1: Write failing Rust test in `crates/mcw-android/src/lib.rs`**
  - `validates_content_kind_provider_and_lists_deletes_packs`:
    - Assert invalid `kind` (`"plugin"`) and invalid `provider` return `ok: false`.
    - Create `resourcepacks/pack.zip` and `shaderpacks/shader.zip`, verify `list_content_packs` lists both and `delete_content_pack` removes them cleanly (and rejects path traversal like `../evil.zip`).
- [x] **Step 2: Run test to verify failure**
  - Run: `cargo test -p mcw-android --lib validates_content_kind_provider_and_lists_deletes_packs`
  - Expected: FAIL.
- [x] **Step 3: Implement `search_content`, `install_content`, `list_content_packs`, `delete_content_pack` in `crates/mcw-android/src/lib.rs`**
  - Map `kind` ∈ `{"mod" -> "mods", "resourcepack" -> "resourcepacks", "shader" -> "shaderpacks"}` and reject any other value.
  - Validate `file_name` contains no `/`, `\`, or `..` before deleting.
  - On `install_content`, route `"mod"` through `install_with_dependencies` / `install_mod` (and run `disable_android_incompatible_mods`), and route `"resourcepack"`/`"shader"` through `install_content_pack`. Return `ManualDownloadRequired` URL cleanly if CurseForge opts out.
- [x] **Step 4: Upgrade `ModsTab` in `MainActivity.kt`**
  - Add kind chips (`Mods | Resource Packs | Shaders`) and provider chips (`Modrinth | CurseForge`).
  - Surface CurseForge manual download URLs with an `Open` action directing users to the browser + **Import `.jar`** (from Task 4).
- [x] **Step 5: Verify & commit**
  - Run: `cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test -p mcw-android --lib`
  - Commit: `feat(android): support CurseForge mods, resource packs, and shader packs`

---

### Task 6: In-App Android Update Checker & APK Installer

**Files:**
- Modify: `crates/mcw-android/Cargo.toml`
- Modify: `crates/mcw-android/src/lib.rs`
- Modify: `apps/android/app/src/main/AndroidManifest.xml`
- Create: `apps/android/app/src/main/res/xml/file_paths.xml`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/MainActivity.kt`

**Interfaces:**
- Consumes: `mcw_updater::{UpdateChecker, UpdateChannel}` and `DownloadClient`.
- Produces: JNI actions `check_android_update` and `download_android_update` (`{ "url": "...", "sha256"?: "..." }`).

- [x] **Step 1: Add `mcw-updater.workspace = true` to `crates/mcw-android/Cargo.toml`**
- [x] **Step 2: Write failing Rust test in `crates/mcw-android/src/lib.rs`**
  - `rejects_invalid_update_url_and_channel`: assert `download_android_update` rejects non-`https://` URLs cleanly and `check_android_update` accepts `"stable"` / `"beta"` / `"alpha"` channel parsing without panicking.
- [x] **Step 3: Implement `check_android_update` and `download_android_update` in `crates/mcw-android/src/lib.rs`**
  - `check_android_update`: calls `UpdateChecker::new()?.check(APP_VERSION, channel)` and returns `{ has_update, latest_version, release_notes, download_url, asset_name, sha256 }`.
  - `download_android_update`: validates `https://` scheme, downloads APK into `<cache_root>/updates/mcw-launcher-update.apk` (verifying SHA-256 if provided), and returns `{ path }`.
- [x] **Step 4: Add `FileProvider` & `REQUEST_INSTALL_PACKAGES` permission + Update card in `RuntimeTab`**
  - Add `<uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES" />` and `<provider android:name="androidx.core.content.FileProvider" android:authorities="${applicationId}.fileprovider" ...>` referencing `res/xml/file_paths.xml` (`<files-path>` for `mcw/cache/updates/`).
  - Add **Updates** card in `RuntimeTab`: channel selector (`Stable | Beta | Alpha`), **Check for Updates**, **Download & Install** (fires `Intent.ACTION_VIEW` with `application/vnd.android.package-archive` and `FLAG_GRANT_READ_URI_PERMISSION`).
- [x] **Step 5: Verify & commit**
  - Run: `cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test -p mcw-android --lib`
  - Commit: `feat(android): add in-app update checker and APK installer`

---

### Task 7: Official App Icon & Vietnamese/English Localization

**Files:**
- Create: `apps/android/app/src/main/res/values/strings.xml`
- Create: `apps/android/app/src/main/res/values-vi/strings.xml`
- Create: `apps/android/app/src/main/res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher.png` (generated from `assets/icons/mcw_launcher.png`)
- Modify: `apps/android/app/src/main/AndroidManifest.xml`
- Modify: `apps/android/app/src/main/java/com/mcw/launcher/MainActivity.kt`

**Interfaces:**
- Consumes: `assets/icons/mcw_launcher.png` and `AppCompatDelegate.setApplicationLocales` / Android resources `stringResource(R.string.*)`.
- Produces: Localized EN/VI navigation tabs, core buttons, status labels, and launcher icon (`android:icon="@mipmap/ic_launcher"`).

- [x] **Step 1: Generate Android mipmap launcher icons from `assets/icons/mcw_launcher.png`**
  - Resize cleanly to `48`, `72`, `96`, `144`, `192` px (`mdpi` through `xxxhdpi`) with Python Pillow (no manual asset edits) and reference `android:icon="@mipmap/ic_launcher"` in `AndroidManifest.xml`.
- [x] **Step 2: Author `res/values/strings.xml` and `res/values-vi/strings.xml`**
  - Cover all bottom-nav tab titles, top-bar log buttons, primary instance/mod/account/runtime actions, error/confirmation dialogs, and update labels.
- [x] **Step 3: Replace hardcoded UI strings in `MainActivity.kt` with `stringResource(...)`**
  - Keep `lang/vi-VN.json` untouched.
- [x] **Step 4: Verify XML & build**
  - Run Python `xml.etree.ElementTree.parse` on `strings.xml`, `values-vi/strings.xml`, `AndroidManifest.xml` (and verify key parity between EN and VI!).
- [x] **Step 5: Commit**
  - Commit: `feat(android): add launcher icon and English/Vietnamese localization`

---

### Task 8: Beta Release Signing Gate, On-Device QA & `v1.5.0-beta.1` Cut

**Files:**
- Modify: `.github/workflows/release.yml`
- Modify: `Cargo.toml`
- Modify: `apps/android/app/build.gradle.kts`
- Modify: `CHANGELOG.md`

**Interfaces:**
- Consumes: All Tasks 1–7 merged on branch `android`, repository secrets `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`, `CURSEFORGE_API_KEY`.
- Produces: Signed release `mcw-launcher-android-arm64-v8a.apk` + `mcw-launcher-android-arm64-v8a.zip` + `SHA256SUMS.txt` + English Release Notes Markdown.

- [x] **Step 1: Confirm Android release signing in `.github/workflows/release.yml`**
  - Fail fast when cutting a non-alpha tag if `ANDROID_KEYSTORE_BASE64` is missing (avoid accidentally publishing a debug-signed Beta that breaks future Beta → Stable upgrades).
- [x] **Step 2: Run full automated check suite**
  - Run:
    ```powershell
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test -p mcw-android --lib
    ```
  - Expected: all exit `0`.
- [ ] **Step 3: Complete On-Device QA Checklist (real Android phone)**
  - Vanilla `1.21.11` creates world, saves cleanly, resumes after background tab without black screen.
  - **Fabulously Optimized `1.21.11`** (Fabric + Sodium + Iris + Lithium) launches cleanly via `preflight_play` (Ixeris auto-disabled, MobileGlues `config.json` active).
  - Touch coords align accurately at both `100%` and `65%` Render Scale.
  - Back gesture sends `ESC`; `Stop` shows confirmation dialog.
  - Export `.mcwpack` (with saves), uninstall Alpha debug APK, install Beta APK, import `.mcwpack`, confirm world & mods intact.
  - Verify In-App Update check detects a newer pre-release.
- [x] **Step 4: Bump version to `1.5.0-beta.1`, update `CHANGELOG.md`, and prepare English Release Notes**
  - Update `Cargo.toml` and `apps/android/app/build.gradle.kts` to `1.5.0-beta.1`.
  - Document all changes from `v1.5.0-alpha.1` through `v1.5.0-beta.1` in `CHANGELOG.md`, including an explicit one-time Alpha-debug → Beta-release reinstall warning (advise `.mcwpack` backup first).
- [ ] **Step 5: Commit & tag (only after user confirmation)**
  - Commit: `chore(release): prepare v1.5.0-beta.1`
  - Tag & push `v1.5.0-beta.1`.

---

## Explicitly Deferred After Beta 1

- **Beta 2:** **Forge & NeoForge** support (requires running Forge/NeoForge Java processors in-process via `libjli.so` instead of spawning `java`).
- **`v1.6.0`:** **Minecraft `26.x`** clean-room `LWJGL 3.4.3 + SDL3` bridge and optional secondary renderer (e.g., GL4ES/Zink for MC `< 1.17`).
- **Later:** Bluetooth gamepad button remapping UI.
