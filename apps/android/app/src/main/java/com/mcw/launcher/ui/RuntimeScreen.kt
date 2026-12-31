package com.mcw.launcher.ui

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.FileProvider
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.mcw.launcher.R
import com.mcw.launcher.core.McwNative
import com.mcw.launcher.game.DebugOverlayConfig
import com.mcw.launcher.game.TouchGameplayConfig
import com.mcw.launcher.game.loadDebugConfig
import com.mcw.launcher.game.loadTouchGameplayConfig
import com.mcw.launcher.game.saveDebugConfig
import com.mcw.launcher.game.saveTouchGameplayConfig
import com.mcw.launcher.ui.theme.McwCard
import com.mcw.launcher.ui.theme.McwJetBrainsMono
import com.mcw.launcher.ui.theme.McwTextMuted
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File

@Composable
internal fun RuntimeScreen(
    dataRoot: String,
    systemInfo: JSONObject?,
    langPref: String,
    onLanguageChange: (String) -> Unit,
    onStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var runtimeStatus by remember { mutableStateOf<JSONObject?>(null) }
    var busy by remember { mutableStateOf(false) }
    var pendingKind by remember { mutableStateOf("jre") }

    suspend fun reloadRuntime() {
        McwNative.callAsync("runtime_status").onSuccess { data ->
            runtimeStatus = data as? JSONObject
        }
    }

    val importPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val kind = pendingKind
        busy = true
        onStatus("Importing $kind archive...")
        scope.launch {
            runCatching {
                val staged = withContext(Dispatchers.IO) { copyUriToCache(context, uri) }
                try {
                    McwNative.callAsync(
                        "import_runtime_archive",
                        JSONObject().put("kind", kind).put("path", staged.absolutePath),
                    ).getOrThrow()
                } finally {
                    staged.delete()
                }
            }.onSuccess {
                onStatus("Imported $kind runtime")
                reloadRuntime()
            }.onFailure {
                onStatus("Import failed: ${it.message}")
            }
            busy = false
        }
    }

    LaunchedEffect(Unit) { reloadRuntime() }

    val jres = runtimeStatus?.optJSONArray("jres")?.toObjectList().orEmpty()
    val renderers = runtimeStatus?.optJSONArray("renderers")?.toObjectList().orEmpty()
    val lwjgl = runtimeStatus?.optJSONObject("lwjgl")

    LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item {
            McwCard {
                Text(tr(R.string.label_device_core), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(4.dp))
                if (systemInfo == null) {
                    Text("Loading...", color = McwTextMuted)
                } else {
                    Text(
                        "Version: ${systemInfo.optString("app_version")} • Arch: ${systemInfo.optString("arch")}",
                        fontFamily = McwJetBrainsMono,
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Text(
                        "RAM: ${systemInfo.optInt("available_memory_mb")} / ${systemInfo.optInt("total_memory_mb")} MB",
                        fontFamily = McwJetBrainsMono,
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Text(
                        "Data root: ${systemInfo.optString("root")}",
                        style = MaterialTheme.typography.bodySmall,
                        color = McwTextMuted,
                    )
                }
            }
        }
        item {
            McwCard {
                Text("Android JRE (Bionic arm64)", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(6.dp))
                if (jres.isEmpty()) {
                    Text("None installed yet.", style = MaterialTheme.typography.bodySmall, color = McwTextMuted)
                } else {
                    jres.forEach { j ->
                        Text("• ${j.optString("name")} (Java ${j.optInt("major")})", style = MaterialTheme.typography.bodySmall)
                    }
                }
                Spacer(Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf(8, 17, 21, 25).forEach { ver ->
                        Button(
                            enabled = !busy,
                            onClick = {
                                busy = true
                                onStatus("Downloading Android JRE $ver...")
                                scope.launch {
                                    McwNative.callAsync("install_android_jre", JSONObject().put("major", ver))
                                        .onSuccess { onStatus("Installed JRE $ver"); reloadRuntime() }
                                        .onFailure { onStatus("JRE $ver failed: ${it.message}") }
                                    busy = false
                                }
                            },
                            modifier = Modifier.height(44.dp),
                        ) { Text(if (ver == 25) "25★" else "$ver") }
                    }
                }
                Spacer(Modifier.height(8.dp))
                OutlinedButton(
                    enabled = !busy,
                    onClick = {
                        pendingKind = "jre"
                        importPicker.launch(arrayOf("*/*"))
                    },
                    modifier = Modifier.height(44.dp),
                ) { Text("Import JRE (.tar.xz/.zip)") }
            }
        }
        item {
            McwCard {
                Text("OpenGL Renderer", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(6.dp))
                if (renderers.isEmpty()) {
                    Text("None installed yet.", style = MaterialTheme.typography.bodySmall, color = McwTextMuted)
                } else {
                    renderers.forEach { r ->
                        Text("• ${r.optString("name")}", style = MaterialTheme.typography.bodySmall)
                    }
                }
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        enabled = !busy,
                        onClick = {
                            busy = true
                            onStatus("Downloading MobileGlues...")
                            scope.launch {
                                McwNative.callAsync("install_mobileglues")
                                    .onSuccess { onStatus("Installed MobileGlues"); reloadRuntime() }
                                    .onFailure { onStatus("MobileGlues failed: ${it.message}") }
                                busy = false
                            }
                        },
                        modifier = Modifier.height(44.dp),
                    ) { Text("Install MobileGlues") }
                    OutlinedButton(
                        enabled = !busy,
                        onClick = {
                            pendingKind = "renderer"
                            importPicker.launch(arrayOf("*/*"))
                        },
                        modifier = Modifier.height(44.dp),
                    ) { Text("Import") }
                }
            }
        }
        if (renderers.any { it.optString("name").contains("mobileglues", ignoreCase = true) }) {
            item {
                var mgCfg by remember { mutableStateOf<JSONObject?>(null) }
                LaunchedEffect(renderers.size) {
                    McwNative.callAsync("get_mobileglues_config").onSuccess { data ->
                        val obj = data as? JSONObject
                        if (obj?.optBoolean("installed", false) == true) {
                            mgCfg = obj.optJSONObject("config")
                        }
                    }
                }
                val cfg = mgCfg
                fun updateMg(mutate: JSONObject.() -> Unit) {
                    val base = JSONObject((cfg ?: JSONObject()).toString())
                    base.mutate()
                    mgCfg = base
                    scope.launch {
                        McwNative.callAsync("save_mobileglues_config", base)
                            .onFailure { onStatus("MobileGlues config save failed: ${it.message}") }
                    }
                }
                if (cfg != null) {
                    McwCard {
                        Text("MobileGlues Config", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                        DebugSettingRow("Direct State Access (DSA)", cfg.optBoolean("enable_ext_direct_state_access", true)) {
                            updateMg { put("enable_ext_direct_state_access", it) }
                        }
                        DebugSettingRow("Compute Shader (ARB)", cfg.optBoolean("enable_ext_compute_shader", false)) {
                            updateMg { put("enable_ext_compute_shader", it) }
                        }
                        Text("GLSL Cache", style = MaterialTheme.typography.bodySmall, color = McwTextMuted)
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            val cacheSize = cfg.optInt("max_glsl_cache_size", 128)
                            listOf(64 to "64 MB", 128 to "128 MB", 256 to "256 MB").forEach { (mb, label) ->
                                FilterChip(
                                    selected = cacheSize == mb,
                                    onClick = { updateMg { put("max_glsl_cache_size", mb) } },
                                    label = { Text(label) },
                                )
                            }
                        }
                        Text("OpenGL Version", style = MaterialTheme.typography.bodySmall, color = McwTextMuted)
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            val glVer = cfg.optInt("custom_gl_version", 0)
                            listOf(0 to "Auto", 40 to "4.0", 43 to "4.3", 46 to "4.6").forEach { (ver, label) ->
                                FilterChip(
                                    selected = glVer == ver,
                                    onClick = { updateMg { put("custom_gl_version", ver) } },
                                    label = { Text(label) },
                                )
                            }
                        }
                        Text("Ignore GL Errors", style = MaterialTheme.typography.bodySmall, color = McwTextMuted)
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            val noErr = cfg.optInt("enable_no_error", 0)
                            listOf(0 to "Auto", 1 to "Off", 2 to "Shader", 3 to "FB").forEach { (mode, label) ->
                                FilterChip(
                                    selected = noErr == mode,
                                    onClick = { updateMg { put("enable_no_error", mode) } },
                                    label = { Text(label) },
                                )
                            }
                        }
                    }
                }
            }
        }
        item {
            McwCard {
                Text("LWJGL Android Bridge", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                val ready = lwjgl?.optBoolean("installed", false) == true
                val jars = lwjgl?.optJSONArray("jar_paths")?.length() ?: 0
                Spacer(Modifier.height(4.dp))
                Text(
                    if (ready) "Ready ($jars jars + native .so)" else "Not imported yet ($jars jars). Import an LWJGL Android .zip/.jar pack.",
                    style = MaterialTheme.typography.bodySmall,
                    color = McwTextMuted,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedButton(
                    enabled = !busy,
                    onClick = {
                        pendingKind = "lwjgl"
                        importPicker.launch(arrayOf("*/*"))
                    },
                    modifier = Modifier.height(44.dp),
                ) { Text("Import LWJGL Pack") }
            }
        }
        item {
            var cfStatus by remember { mutableStateOf<JSONObject?>(null) }
            var cfInput by remember { mutableStateOf("") }
            LaunchedEffect(Unit) {
                McwNative.callAsync("curseforge_key_status").onSuccess { data ->
                    cfStatus = data as? JSONObject
                }
            }
            val configured = cfStatus?.optBoolean("configured", false) == true
            val hasCustom = cfStatus?.optBoolean("has_custom", false) == true
            val statusLabel = when {
                hasCustom -> "Configured (custom)"
                configured -> "Configured (built-in)"
                else -> "Not set"
            }
            McwCard {
                Text("CurseForge API Key", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                Text("Status: $statusLabel", style = MaterialTheme.typography.bodySmall, color = McwTextMuted)
                Spacer(Modifier.height(6.dp))
                OutlinedTextField(
                    value = cfInput,
                    onValueChange = { cfInput = it },
                    label = { Text("Custom API key (optional)") },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        enabled = !busy && cfInput.isNotBlank(),
                        onClick = {
                            scope.launch {
                                McwNative.callAsync(
                                    "set_curseforge_api_key",
                                    JSONObject().put("api_key", cfInput.trim()),
                                ).onSuccess { data ->
                                    cfStatus = data as? JSONObject
                                    cfInput = ""
                                    onStatus("Saved custom CurseForge API key")
                                }.onFailure { onStatus("Key save failed: ${it.message}") }
                            }
                        },
                        modifier = Modifier.height(44.dp),
                    ) { Text("Save") }
                    OutlinedButton(
                        enabled = !busy && hasCustom,
                        onClick = {
                            scope.launch {
                                McwNative.callAsync(
                                    "set_curseforge_api_key",
                                    JSONObject().put("api_key", ""),
                                ).onSuccess { data ->
                                    cfStatus = data as? JSONObject
                                    onStatus("Cleared custom CurseForge API key")
                                }.onFailure { onStatus("Key clear failed: ${it.message}") }
                            }
                        },
                        modifier = Modifier.height(44.dp),
                    ) { Text("Clear") }
                }
            }
        }
        item {
            var gp by remember(dataRoot) { mutableStateOf(loadTouchGameplayConfig(dataRoot)) }
            fun updateGp(next: TouchGameplayConfig) {
                val c = next.clamped()
                gp = c
                saveTouchGameplayConfig(dataRoot, c)
            }
            McwCard {
                Text(tr(R.string.label_gameplay_display), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(4.dp))
                Text(
                    "Render Scale (${(gp.renderScale * 100).toInt()}%)",
                    style = MaterialTheme.typography.bodySmall,
                    color = McwTextMuted,
                )
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf(0.5f to "50%", 0.65f to "65%", 0.75f to "75%", 0.85f to "85%", 1.0f to "100%").forEach { (scale, label) ->
                        FilterChip(
                            selected = kotlin.math.abs(gp.renderScale - scale) < 0.02f,
                            onClick = { updateGp(gp.copy(renderScale = scale)) },
                            label = { Text(label) },
                        )
                    }
                }
                Text(
                    "Look Sensitivity (${"%.1f".format(gp.lookSensitivity)}×)",
                    style = MaterialTheme.typography.bodySmall,
                    color = McwTextMuted,
                )
                Slider(
                    value = gp.lookSensitivity,
                    onValueChange = { updateGp(gp.copy(lookSensitivity = it)) },
                    valueRange = 0.3f..3.0f,
                )
            }
        }
        item {
            var dbg by remember(dataRoot) { mutableStateOf(loadDebugConfig(dataRoot)) }
            fun updateDbg(next: DebugOverlayConfig) {
                dbg = next
                saveDebugConfig(dataRoot, next)
            }
            McwCard {
                Text(tr(R.string.label_debug_overlay), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                DebugSettingRow("Enable Debug HUD", dbg.enabled) { updateDbg(dbg.copy(enabled = it)) }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    FilterChip(
                        selected = !dbg.horizontal,
                        onClick = { updateDbg(dbg.copy(horizontal = false)) },
                        label = { Text("Vertical") },
                    )
                    FilterChip(
                        selected = dbg.horizontal,
                        onClick = { updateDbg(dbg.copy(horizontal = true)) },
                        label = { Text("Horizontal") },
                    )
                }
                DebugSettingRow("FPS", dbg.showFps) { updateDbg(dbg.copy(showFps = it)) }
                DebugSettingRow("RAM (App + System)", dbg.showRam) { updateDbg(dbg.copy(showRam = it)) }
                DebugSettingRow("DISPLAY (Res / Hz / Mode)", dbg.showDisplay) { updateDbg(dbg.copy(showDisplay = it)) }
                DebugSettingRow("CPU (ABI / Cores)", dbg.showCpu) { updateDbg(dbg.copy(showCpu = it)) }
                DebugSettingRow("GPU (Renderer / GL)", dbg.showGpu) { updateDbg(dbg.copy(showGpu = it)) }
            }
        }
        item {
            var channel by remember { mutableStateOf("beta") }
            var checking by remember { mutableStateOf(false) }
            var installing by remember { mutableStateOf(false) }
            var updateInfo by remember { mutableStateOf<JSONObject?>(null) }
            McwCard {
                Text(tr(R.string.label_updates), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(4.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("stable" to "Stable", "beta" to "Beta", "alpha" to "Alpha").forEach { (ch, label) ->
                        FilterChip(
                            selected = channel == ch,
                            onClick = { channel = ch },
                            label = { Text(label) },
                        )
                    }
                }
                Spacer(Modifier.height(6.dp))
                Button(
                    enabled = !checking && !installing,
                    onClick = {
                        checking = true
                        scope.launch {
                            McwNative.callAsync(
                                "check_android_update",
                                JSONObject().put("channel", channel),
                            ).onSuccess { data ->
                                updateInfo = data as? JSONObject
                                val has = updateInfo?.optBoolean("has_update", false) == true
                                val latest = updateInfo?.optString("latest_version").orEmpty()
                                onStatus(if (has) "Update available: $latest" else "Up to date")
                            }.onFailure {
                                onStatus("Update check failed: ${it.message}")
                            }
                            checking = false
                        }
                    },
                    modifier = Modifier.fillMaxWidth().height(44.dp),
                ) { Text(if (checking) tr(R.string.status_checking) else tr(R.string.action_check_updates)) }
                updateInfo?.let { info ->
                    val hasUpdate = info.optBoolean("has_update", false)
                    val latest = info.optString("latest_version", "")
                    val dlUrl = info.optString("download_url", "")
                    val sha = info.optString("sha256", "")
                    val notes = info.optString("release_notes", "").trim()
                    Spacer(Modifier.height(6.dp))
                    Text(
                        if (hasUpdate) "Latest: $latest (current ${info.optString("current_version")})"
                        else "Up to date (${info.optString("current_version")})",
                        style = MaterialTheme.typography.bodySmall,
                        color = McwTextMuted,
                    )
                    if (notes.isNotBlank()) {
                        Spacer(Modifier.height(4.dp))
                        Text(notes.take(280), style = MaterialTheme.typography.bodySmall, color = McwTextMuted)
                    }
                    if (hasUpdate && dlUrl.isNotBlank()) {
                        Spacer(Modifier.height(8.dp))
                        OutlinedButton(
                            enabled = !installing,
                            onClick = {
                                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
                                    !context.packageManager.canRequestPackageInstalls()
                                ) {
                                    runCatching {
                                        context.startActivity(
                                            Intent(
                                                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                                                Uri.parse("package:${context.packageName}"),
                                            ),
                                        )
                                    }
                                    onStatus("Allow \"Install unknown apps\", then tap Download & Install again")
                                    return@OutlinedButton
                                }
                                installing = true
                                scope.launch {
                                    val payload = JSONObject().put("url", dlUrl)
                                    if (sha.isNotBlank()) payload.put("sha256", sha)
                                    McwNative.callAsync("download_android_update", payload)
                                        .onSuccess { data ->
                                            val apkPath = (data as? JSONObject)?.optString("path").orEmpty()
                                            if (apkPath.isNotBlank()) {
                                                val apkUri = FileProvider.getUriForFile(
                                                    context,
                                                    "${context.packageName}.fileprovider",
                                                    File(apkPath),
                                                )
                                                val installIntent = Intent(Intent.ACTION_VIEW)
                                                    .setDataAndType(apkUri, "application/vnd.android.package-archive")
                                                    .addFlags(
                                                        Intent.FLAG_GRANT_READ_URI_PERMISSION or
                                                            Intent.FLAG_ACTIVITY_NEW_TASK,
                                                    )
                                                runCatching { context.startActivity(installIntent) }
                                                    .onFailure { onStatus("Cannot open installer: ${it.message}") }
                                            }
                                        }
                                        .onFailure { onStatus("Download failed: ${it.message}") }
                                    installing = false
                                }
                            },
                            modifier = Modifier.fillMaxWidth().height(44.dp),
                        ) { Text(if (installing) "Downloading APK..." else tr(R.string.action_download_install)) }
                    }
                }
            }
        }
        item {
            McwCard {
                Text(tr(R.string.label_language), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(4.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf(
                        "system" to tr(R.string.lang_system),
                        "en" to tr(R.string.lang_en),
                        "vi" to tr(R.string.lang_vi),
                    ).forEach { (code, label) ->
                        FilterChip(
                            selected = langPref == code,
                            onClick = { onLanguageChange(code) },
                            label = { Text(label) },
                        )
                    }
                }
            }
        }
    }
}
