package com.mcw.launcher.ui

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mcw.launcher.R
import com.mcw.launcher.core.McwNative
import com.mcw.launcher.core.collectInstanceLog
import com.mcw.launcher.core.copyToClipboard
import com.mcw.launcher.core.optNonNullString
import com.mcw.launcher.ui.theme.McwAccent
import com.mcw.launcher.ui.theme.McwBorder
import com.mcw.launcher.ui.theme.McwCanvas
import com.mcw.launcher.ui.theme.McwCard
import com.mcw.launcher.ui.theme.McwDanger
import com.mcw.launcher.ui.theme.McwElevated
import com.mcw.launcher.ui.theme.McwFocus
import com.mcw.launcher.ui.theme.McwJetBrainsMono
import com.mcw.launcher.ui.theme.McwSurface
import com.mcw.launcher.ui.theme.McwText
import com.mcw.launcher.ui.theme.McwTextMuted
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

private enum class DetailSubTab(val labelRes: Int) {
    Mods(R.string.tab_mods),
    Packs(R.string.tab_packs),
    Settings(R.string.tab_settings),
    Logs(R.string.tab_logs),
}

@Composable
internal fun InstanceDetailScreen(
    dataRoot: String,
    instance: JSONObject,
    busyId: String?,
    progressMsg: String,
    progressFrac: Float,
    onBack: () -> Unit,
    onPlay: (String) -> Unit,
    onPrepare: (String, Boolean) -> Unit,
    onRefresh: () -> Unit,
    onInstanceChanged: (String) -> Unit,
    onDeleted: () -> Unit,
    onStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val id = instance.optString("instance_id")
    val name = instance.optString("name", id)
    val version = instance.optString("version_id")
    val loader = instance.optJSONObject("mod_loader")?.optString("name", "vanilla") ?: "vanilla"

    var subTab by remember(id) { mutableStateOf(DetailSubTab.Mods) }
    var planDialog by remember { mutableStateOf<JSONObject?>(null) }
    var confirmDelete by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        // PC-style back header + Hero card
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    name,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    McwBadge(version, color = McwFocus)
                    McwBadge(loader)
                }
            }
        }

        McwCard(borderColor = if (busyId == id) McwAccent else McwBorder) {
            Button(
                enabled = busyId == null,
                onClick = { onPlay(id) },
                modifier = Modifier.fillMaxWidth().height(52.dp),
            ) {
                Icon(Icons.Default.PlayArrow, contentDescription = null)
                Text("  ${tr(R.string.action_play).uppercase()}", fontWeight = FontWeight.Bold)
            }
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedButton(
                    enabled = busyId == null,
                    onClick = { onPrepare(id, false) },
                    modifier = Modifier.weight(1f).height(44.dp),
                ) {
                    Icon(Icons.Default.Download, contentDescription = null)
                    Text(" ${tr(R.string.action_download)}")
                }
                OutlinedButton(
                    onClick = {
                        scope.launch {
                            McwNative.callAsync("get_launch_plan", JSONObject().put("instance_id", id))
                                .onSuccess { data ->
                                    val obj = data as? JSONObject
                                    if (obj != null) planDialog = obj
                                    else onStatus("No launch plan yet — tap Download first")
                                }
                                .onFailure { onStatus(it.message ?: "Failed") }
                        }
                    },
                    modifier = Modifier.height(44.dp),
                ) { Text("Plan") }
            }
            if (busyId == id) {
                Spacer(Modifier.height(8.dp))
                Text(progressMsg, style = MaterialTheme.typography.bodySmall, color = McwFocus)
                Spacer(Modifier.height(4.dp))
                LinearProgressIndicator(progress = { progressFrac }, modifier = Modifier.fillMaxWidth())
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            DetailSubTab.entries.forEach { tab ->
                FilterChip(
                    selected = subTab == tab,
                    onClick = { subTab = tab },
                    label = { Text(tr(tab.labelRes)) },
                )
            }
        }

        when (subTab) {
            DetailSubTab.Mods -> InstanceModsPane(
                instanceId = id,
                gameVersion = version,
                loader = loader,
                onStatus = onStatus,
            )
            DetailSubTab.Packs -> InstancePacksPane(
                instanceId = id,
                gameVersion = version,
                onStatus = onStatus,
            )
            DetailSubTab.Settings -> InstanceSettingsPane(
                instanceId = id,
                instanceName = name,
                busyId = busyId,
                onPrepareLatestJre = { onPrepare(id, true) },
                onRequestDelete = { confirmDelete = true },
                onRefresh = onRefresh,
                onInstanceChanged = onInstanceChanged,
                onStatus = onStatus,
            )
            DetailSubTab.Logs -> {
                var logText by remember(id) { mutableStateOf("Loading log...") }
                var badJava by remember(id) { mutableStateOf(false) }
                LaunchedEffect(id) {
                    McwNative.callAsync("read_instance_log", JSONObject().put("instance_id", id))
                        .onSuccess { data ->
                            val obj = data as? JSONObject
                            badJava = obj?.optBoolean("unsupported_class_version", false) == true
                        }
                    logText = withContext(Dispatchers.IO) { collectInstanceLog(dataRoot, id) }
                }
                Column(
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            onClick = {
                                val lines = copyToClipboard(context, "MCW Instance Log ($id)", logText)
                                onStatus("Copied log for $id ($lines lines)")
                            },
                            modifier = Modifier.height(44.dp),
                        ) { Text("Copy") }
                        if (badJava) {
                            OutlinedButton(
                                enabled = busyId == null,
                                onClick = { onPrepare(id, true) },
                                modifier = Modifier.height(44.dp),
                            ) { Text("Retry w/ JRE 25") }
                        }
                    }
                    SelectionContainer(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth()
                            .background(McwCanvas, RoundedCornerShape(10.dp))
                            .border(1.dp, McwBorder, RoundedCornerShape(10.dp))
                            .padding(10.dp)
                            .verticalScroll(rememberScrollState()),
                    ) {
                        Text(
                            text = logText.ifBlank { "(no game log yet)" },
                            color = McwText,
                            fontSize = 11.sp,
                            fontFamily = McwJetBrainsMono,
                        )
                    }
                }
            }
        }
    }

    planDialog?.let { plan ->
        val cpCount = plan.optJSONArray("classpath")?.length() ?: 0
        val disabledMods = plan.optJSONArray("disabled_incompatible_mods")
            ?.let { arr -> (0 until arr.length()).map { arr.optString(it) } }
            .orEmpty()
        val disabledNote = if (disabledMods.isNotEmpty()) {
            "\nAuto-disabled (desktop-only): ${disabledMods.joinToString()}"
        } else {
            ""
        }
        AlertDialog(
            onDismissRequest = { planDialog = null },
            containerColor = McwSurface,
            title = { Text("Launch Plan: ${plan.optString("version_id")}") },
            text = {
                Text(
                    "Main class: ${plan.optString("main_class")}\n" +
                        "Java required: ${plan.optInt("required_java_major")}\n" +
                        "JRE: ${plan.optNonNullString("libjli_path").ifBlank { "missing" }}\n" +
                        "Renderer: ${plan.optNonNullString("renderer_lib").ifBlank { "missing" }}\n" +
                        "LWJGL ready: ${plan.optBoolean("lwjgl_ready")}\n" +
                        "Classpath entries: $cpCount\n" +
                        "Runtime ready: ${plan.optBoolean("android_runtime_ready")}$disabledNote",
                    fontFamily = McwJetBrainsMono,
                    fontSize = 12.sp,
                )
            },
            confirmButton = { Button(onClick = { planDialog = null }) { Text("OK") } },
        )
    }

    if (confirmDelete) {
        AlertDialog(
            onDismissRequest = { confirmDelete = false },
            containerColor = McwSurface,
            title = { Text("Delete \"$name\"?") },
            text = { Text("All mods, configs, and worlds inside this instance will be permanently removed.") },
            confirmButton = {
                Button(
                    colors = ButtonDefaults.buttonColors(containerColor = McwDanger),
                    onClick = {
                        confirmDelete = false
                        scope.launch {
                            McwNative.callAsync("delete_instance", JSONObject().put("instance_id", id))
                                .onSuccess {
                                    onStatus("Deleted $name")
                                    onRefresh()
                                    onDeleted()
                                }
                                .onFailure { onStatus(it.message ?: "Delete failed") }
                        }
                    },
                ) { Text("Delete") }
            },
            dismissButton = { TextButton(onClick = { confirmDelete = false }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun InstanceSettingsPane(
    instanceId: String,
    instanceName: String,
    busyId: String?,
    onPrepareLatestJre: () -> Unit,
    onRequestDelete: () -> Unit,
    onRefresh: () -> Unit,
    onInstanceChanged: (String) -> Unit,
    onStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var minMem by remember(instanceId) { mutableFloatStateOf(512f) }
    var maxMem by remember(instanceId) { mutableFloatStateOf(2048f) }
    var safeMaxMem by remember(instanceId) { mutableFloatStateOf(4096f) }
    var jvmText by remember(instanceId) { mutableStateOf("") }
    var newName by remember(instanceId) { mutableStateOf(instanceName) }
    var exporting by remember(instanceId) { mutableStateOf(false) }

    val backupPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/zip"),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        exporting = true
        onStatus("Exporting backup for $instanceName...")
        scope.launch {
            runCatching {
                val tempOut = File(context.cacheDir, "$instanceId-backup.mcwpack")
                try {
                    val res = McwNative.callAsync(
                        "export_instance_mcwpack",
                        JSONObject()
                            .put("instance_id", instanceId)
                            .put("output_path", tempOut.absolutePath)
                            .put("include_saves", true),
                    ).getOrThrow() as? JSONObject
                    withContext(Dispatchers.IO) {
                        context.contentResolver.openOutputStream(uri)?.use { output ->
                            tempOut.inputStream().use { input -> input.copyTo(output) }
                        } ?: error("Cannot open destination file")
                    }
                    res?.optInt("exported_files", 0) ?: 0
                } finally {
                    tempOut.delete()
                }
            }.onSuccess { count ->
                onStatus("Backed up $instanceName ($count files)")
            }.onFailure { onStatus("Backup failed: ${it.message}") }
            exporting = false
        }
    }

    LaunchedEffect(instanceId) {
        McwNative.callAsync("get_instance_settings", JSONObject().put("instance_id", instanceId))
            .onSuccess { data ->
                val obj = data as? JSONObject ?: return@onSuccess
                safeMaxMem = obj.optInt("safe_max_memory_mb", 4096).coerceAtLeast(1024).toFloat()
                minMem = obj.optInt("min_memory", 512).toFloat().coerceIn(512f, safeMaxMem)
                maxMem = obj.optInt("max_memory", 2048).toFloat().coerceIn(minMem, safeMaxMem)
                val args = obj.optJSONArray("jvm_arguments")
                    ?.let { arr -> (0 until arr.length()).map { arr.optString(it) } }
                    .orEmpty()
                jvmText = args.joinToString(" ")
            }
    }

    Column(
        modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        McwCard {
            Text("Memory (Safe 75% Android Cap)", fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(6.dp))
            Text(
                "Min: ${minMem.toInt()} MB  •  Max: ${maxMem.toInt()} MB  (cap ${safeMaxMem.toInt()} MB)",
                fontFamily = McwJetBrainsMono,
                style = MaterialTheme.typography.bodySmall,
                color = McwFocus,
            )
            Slider(
                value = minMem,
                onValueChange = {
                    val snapped = ((it / 128f).toInt() * 128).coerceAtLeast(512).toFloat()
                    minMem = snapped.coerceAtMost(maxMem)
                },
                valueRange = 512f..safeMaxMem,
            )
            Slider(
                value = maxMem,
                onValueChange = {
                    val snapped = ((it / 128f).toInt() * 128).coerceAtLeast(512).toFloat()
                    maxMem = snapped.coerceIn(512f, safeMaxMem)
                    if (minMem > maxMem) minMem = maxMem
                },
                valueRange = 512f..safeMaxMem,
            )
            OutlinedTextField(
                value = jvmText,
                onValueChange = { jvmText = it },
                label = { Text("Custom JVM args (space-separated)") },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            Button(
                onClick = {
                    scope.launch {
                        McwNative.callAsync(
                            "save_instance_settings",
                            JSONObject()
                                .put("instance_id", instanceId)
                                .put("min_memory", minMem.toInt())
                                .put("max_memory", maxMem.toInt())
                                .put("jvm_args_text", jvmText.trim()),
                        ).onSuccess {
                            onStatus("Saved settings for $instanceName (re-prepare to apply)")
                        }.onFailure { onStatus("Save failed: ${it.message}") }
                    }
                },
                modifier = Modifier.fillMaxWidth().height(48.dp),
            ) { Text(tr(R.string.action_save_settings)) }
        }

        McwCard {
            Text("Manage Instance", fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(6.dp))
            OutlinedTextField(
                value = newName,
                onValueChange = { newName = it },
                label = { Text("Name") },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(
                    enabled = newName.isNotBlank() && newName.trim() != instanceName,
                    onClick = {
                        val target = newName.trim()
                        scope.launch {
                            McwNative.callAsync(
                                "rename_instance",
                                JSONObject().put("instance_id", instanceId).put("new_name", target),
                            ).onSuccess { data ->
                                val nextId = (data as? JSONObject)?.optString("instance_id").orEmpty()
                                onRefresh()
                                if (nextId.isNotBlank()) onInstanceChanged(nextId)
                                onStatus("Renamed to $target")
                            }.onFailure { onStatus("Rename failed: ${it.message}") }
                        }
                    },
                    modifier = Modifier.weight(1f).height(44.dp),
                ) { Text(tr(R.string.action_rename)) }
                OutlinedButton(
                    onClick = {
                        val copyName = "$instanceName Copy"
                        scope.launch {
                            McwNative.callAsync(
                                "clone_instance",
                                JSONObject()
                                    .put("instance_id", instanceId)
                                    .put("new_name", copyName)
                                    .put("include_saves", true),
                            ).onSuccess { data ->
                                val nextId = (data as? JSONObject)?.optString("instance_id").orEmpty()
                                onRefresh()
                                if (nextId.isNotBlank()) onInstanceChanged(nextId)
                                onStatus("Cloned to $copyName")
                            }.onFailure { onStatus("Clone failed: ${it.message}") }
                        }
                    },
                    modifier = Modifier.weight(1f).height(44.dp),
                ) { Text(tr(R.string.action_clone)) }
            }
            Spacer(Modifier.height(8.dp))
            OutlinedButton(
                enabled = busyId == null,
                onClick = onPrepareLatestJre,
                modifier = Modifier.fillMaxWidth().height(44.dp),
            ) { Text("Re-prepare with Latest JRE (25)") }
            Spacer(Modifier.height(8.dp))
            OutlinedButton(
                enabled = !exporting && busyId == null,
                onClick = { backupPicker.launch("$instanceName.mcwpack") },
                modifier = Modifier.fillMaxWidth().height(44.dp),
            ) { Text(if (exporting) "Exporting Backup..." else tr(R.string.action_backup)) }
            Spacer(Modifier.height(8.dp))
            Button(
                onClick = onRequestDelete,
                colors = ButtonDefaults.buttonColors(containerColor = McwDanger),
                modifier = Modifier.fillMaxWidth().height(48.dp),
            ) { Text(tr(R.string.action_delete_instance)) }
        }
    }
}

@Composable
private fun InstanceModsPane(
    instanceId: String,
    gameVersion: String,
    loader: String,
    onStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var mods by remember(instanceId) { mutableStateOf(emptyList<JSONObject>()) }
    var browsing by remember(instanceId) { mutableStateOf(false) }
    var provider by remember { mutableStateOf("modrinth") }
    var query by remember { mutableStateOf("") }
    var hits by remember { mutableStateOf(emptyList<JSONObject>()) }
    var manualUrl by remember { mutableStateOf<Pair<String, String>?>(null) }

    suspend fun reloadMods() {
        McwNative.callAsync("list_mods", JSONObject().put("instance_id", instanceId)).onSuccess { data ->
            mods = (data as? JSONArray)?.toObjectList().orEmpty()
        }
    }

    val modJarPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            runCatching {
                val staged = withContext(Dispatchers.IO) { copyUriToCache(context, uri, prefix = "") }
                try {
                    McwNative.callAsync(
                        "import_local_mod",
                        JSONObject()
                            .put("instance_id", instanceId)
                            .put("path", staged.absolutePath)
                            .put("file_name", staged.name),
                    ).getOrThrow()
                } finally {
                    staged.delete()
                }
            }.onSuccess { data ->
                val obj = data as? JSONObject
                val fname = obj?.optString("file_name").orEmpty()
                val disabled = obj?.optJSONArray("disabled_incompatible_mods")
                    ?.let { arr -> (0 until arr.length()).map { arr.optString(it) } }
                    .orEmpty()
                onStatus(
                    if (disabled.isNotEmpty()) {
                        "Imported $fname (auto-disabled incompatible: ${disabled.joinToString()})"
                    } else {
                        "Imported $fname"
                    },
                )
                reloadMods()
            }.onFailure { onStatus("Mod import failed: ${it.message}") }
        }
    }

    LaunchedEffect(instanceId) { reloadMods() }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                if (browsing) "Browse Mods" else "Installed (${mods.size})",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                if (!browsing) {
                    OutlinedButton(
                        onClick = { modJarPicker.launch(arrayOf("*/*")) },
                        modifier = Modifier.height(40.dp),
                    ) { Text("Import .jar") }
                }
                OutlinedButton(
                    onClick = { browsing = !browsing },
                    modifier = Modifier.height(40.dp),
                ) {
                    Text(if (browsing) "← Installed" else "+ Add Mod")
                }
            }
        }

        if (browsing) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("modrinth" to "Modrinth", "curseforge" to "CurseForge").forEach { (pKey, label) ->
                    FilterChip(
                        selected = provider == pKey,
                        onClick = {
                            provider = pKey
                            hits = emptyList()
                        },
                        label = { Text(label) },
                    )
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    label = { Text("Search mods...") },
                    modifier = Modifier.weight(1f),
                    singleLine = true,
                )
                Button(
                    onClick = {
                        scope.launch {
                            val payload = JSONObject()
                                .put("provider", provider)
                                .put("kind", "mod")
                                .put("query", query)
                                .put("game_version", gameVersion)
                                .put("loader", loader)
                                .put("limit", 15)
                            McwNative.callAsync("search_content", payload)
                                .onSuccess { data ->
                                    hits = (data as? JSONArray)?.toObjectList().orEmpty()
                                }
                                .onFailure { onStatus(it.message ?: "Search failed") }
                        }
                    },
                    modifier = Modifier.height(48.dp),
                ) { Text("Search") }
            }
            LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(hits, key = { "hit_${it.optString("provider")}_${it.optString("id")}" }) { hit ->
                    McwCard {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                                Text(hit.optString("title"), fontWeight = FontWeight.SemiBold)
                                Text(
                                    hit.optString("description"),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = McwTextMuted,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Button(
                                onClick = {
                                    scope.launch {
                                        McwNative.callAsync(
                                            "install_content",
                                            JSONObject()
                                                .put("instance_id", instanceId)
                                                .put("provider", hit.optString("provider", provider))
                                                .put("kind", "mod")
                                                .put("project_id", hit.optString("id"))
                                                .put("slug", hit.optString("slug")),
                                        ).onSuccess { data ->
                                            val obj = data as? JSONObject
                                            if (obj?.optBoolean("manual_download", false) == true) {
                                                manualUrl = obj.optString("file_name") to obj.optString("website_url")
                                            } else {
                                                onStatus("Installed ${hit.optString("title")}")
                                                reloadMods()
                                            }
                                        }.onFailure { onStatus(it.message ?: "Install failed") }
                                    }
                                },
                                modifier = Modifier.height(44.dp),
                            ) { Text("Install") }
                        }
                    }
                }
            }
        } else {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(mods, key = { "mod_${it.optString("file_name")}" }) { mod ->
                    val fileName = mod.optString("file_name")
                    val enabled = mod.optBoolean("enabled", true)
                    McwCard(containerColor = if (enabled) McwSurface else McwElevated) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                mod.optString("name", fileName),
                                modifier = Modifier.weight(1f).padding(end = 8.dp),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                color = if (enabled) McwText else McwTextMuted,
                            )
                            Switch(
                                checked = enabled,
                                onCheckedChange = { checked ->
                                    scope.launch {
                                        McwNative.callAsync(
                                            "toggle_mod",
                                            JSONObject()
                                                .put("instance_id", instanceId)
                                                .put("file_name", fileName)
                                                .put("enable", checked),
                                        ).onSuccess { reloadMods() }
                                            .onFailure { onStatus(it.message ?: "Toggle failed") }
                                    }
                                },
                            )
                            TextButton(onClick = {
                                scope.launch {
                                    McwNative.callAsync(
                                        "delete_mod",
                                        JSONObject().put("instance_id", instanceId).put("file_name", fileName),
                                    ).onSuccess { reloadMods() }
                                        .onFailure { onStatus(it.message ?: "Delete failed") }
                                }
                            }) { Text("Del", color = McwDanger) }
                        }
                    }
                }
            }
        }
    }

    manualUrl?.let { (fname, url) ->
        ManualDownloadDialog(
            fileName = fname,
            websiteUrl = url,
            hint = "Download the file in your browser, then return and tap \"Import .jar\".",
            onDismiss = { manualUrl = null },
        )
    }
}

@Composable
private fun InstancePacksPane(
    instanceId: String,
    gameVersion: String,
    onStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var kind by remember(instanceId) { mutableStateOf("resourcepack") }
    var provider by remember { mutableStateOf("modrinth") }
    var browsing by remember(instanceId) { mutableStateOf(false) }
    var query by remember { mutableStateOf("") }
    var installed by remember(instanceId, kind) { mutableStateOf(emptyList<JSONObject>()) }
    var hits by remember { mutableStateOf(emptyList<JSONObject>()) }
    var manualUrl by remember { mutableStateOf<Pair<String, String>?>(null) }

    suspend fun reloadPacks() {
        McwNative.callAsync(
            "list_content_packs",
            JSONObject().put("instance_id", instanceId).put("kind", kind),
        ).onSuccess { data ->
            installed = (data as? JSONArray)?.toObjectList().orEmpty()
        }
    }

    LaunchedEffect(instanceId, kind) { reloadPacks() }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("resourcepack" to "Resource Packs", "shader" to "Shaders").forEach { (k, label) ->
                    FilterChip(
                        selected = kind == k,
                        onClick = {
                            kind = k
                            hits = emptyList()
                        },
                        label = { Text(label) },
                    )
                }
            }
            OutlinedButton(
                onClick = { browsing = !browsing },
                modifier = Modifier.height(40.dp),
            ) {
                Text(if (browsing) "← Installed" else "+ Add Pack")
            }
        }

        if (browsing) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("modrinth" to "Modrinth", "curseforge" to "CurseForge").forEach { (pKey, label) ->
                    FilterChip(
                        selected = provider == pKey,
                        onClick = {
                            provider = pKey
                            hits = emptyList()
                        },
                        label = { Text(label) },
                    )
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    label = { Text("Search ${if (kind == "shader") "shaders" else "resource packs"}...") },
                    modifier = Modifier.weight(1f),
                    singleLine = true,
                )
                Button(
                    onClick = {
                        scope.launch {
                            McwNative.callAsync(
                                "search_content",
                                JSONObject()
                                    .put("provider", provider)
                                    .put("kind", kind)
                                    .put("query", query)
                                    .put("game_version", gameVersion)
                                    .put("limit", 15),
                            ).onSuccess { data ->
                                hits = (data as? JSONArray)?.toObjectList().orEmpty()
                            }.onFailure { onStatus(it.message ?: "Search failed") }
                        }
                    },
                    modifier = Modifier.height(48.dp),
                ) { Text("Search") }
            }
            LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(hits, key = { "pack_${it.optString("provider")}_${it.optString("id")}" }) { hit ->
                    McwCard {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                                Text(hit.optString("title"), fontWeight = FontWeight.SemiBold)
                                Text(
                                    hit.optString("description"),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = McwTextMuted,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Button(
                                onClick = {
                                    scope.launch {
                                        McwNative.callAsync(
                                            "install_content",
                                            JSONObject()
                                                .put("instance_id", instanceId)
                                                .put("provider", hit.optString("provider", provider))
                                                .put("kind", kind)
                                                .put("project_id", hit.optString("id"))
                                                .put("slug", hit.optString("slug")),
                                        ).onSuccess { data ->
                                            val obj = data as? JSONObject
                                            if (obj?.optBoolean("manual_download", false) == true) {
                                                manualUrl = obj.optString("file_name") to obj.optString("website_url")
                                            } else {
                                                onStatus("Installed ${hit.optString("title")}")
                                                reloadPacks()
                                            }
                                        }.onFailure { onStatus(it.message ?: "Install failed") }
                                    }
                                },
                                modifier = Modifier.height(44.dp),
                            ) { Text("Install") }
                        }
                    }
                }
            }
        } else {
            if (installed.isEmpty()) {
                McwCard {
                    Text(
                        "No ${if (kind == "shader") "shader packs" else "resource packs"} installed yet.",
                        style = MaterialTheme.typography.bodySmall,
                        color = McwTextMuted,
                    )
                }
            } else {
                LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(installed, key = { "inst_pack_${it.optString("file_name")}" }) { item ->
                        val fname = item.optString("file_name")
                        val sizeText = formatBytes(item.optLong("size_bytes", 0L))
                        McwCard {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                                    Text(fname, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    if (sizeText.isNotBlank()) {
                                        Text(sizeText, style = MaterialTheme.typography.bodySmall, color = McwTextMuted)
                                    }
                                }
                                TextButton(
                                    onClick = {
                                        scope.launch {
                                            McwNative.callAsync(
                                                "delete_content_pack",
                                                JSONObject()
                                                    .put("instance_id", instanceId)
                                                    .put("kind", kind)
                                                    .put("file_name", fname),
                                            ).onSuccess { reloadPacks() }
                                                .onFailure { onStatus(it.message ?: "Delete failed") }
                                        }
                                    },
                                ) { Text("Del", color = McwDanger) }
                            }
                        }
                    }
                }
            }
        }
    }

    manualUrl?.let { (fname, url) ->
        ManualDownloadDialog(
            fileName = fname,
            websiteUrl = url,
            hint = "This CurseForge project disables third-party downloads. Open it in your browser to download manually.",
            onDismiss = { manualUrl = null },
        )
    }
}

@Composable
private fun ManualDownloadDialog(
    fileName: String,
    websiteUrl: String,
    hint: String,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = McwSurface,
        title = { Text("Manual Download Required") },
        text = {
            Text(
                "$fileName\n\n$hint\n\n$websiteUrl",
                style = MaterialTheme.typography.bodySmall,
            )
        },
        confirmButton = {
            Button(
                onClick = {
                    runCatching {
                        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(websiteUrl)))
                    }
                    onDismiss()
                },
            ) { Text("Open in Browser") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Close") } },
    )
}
