package com.mcw.launcher.ui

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
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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

private enum class DetailSubTab(val label: String) {
    Mods("Mods"),
    Packs("Packs"),
    Settings("Settings"),
    Logs("Logs"),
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
                Text("  PLAY", fontWeight = FontWeight.Bold)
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
                    Text(" Download")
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
                    label = { Text(tab.label) },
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
            DetailSubTab.Packs -> McwCard {
                Text("Resource Packs & Shaders", fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.height(4.dp))
                Text(
                    "Pack browser arrives in the next Beta step.",
                    style = MaterialTheme.typography.bodySmall,
                    color = McwTextMuted,
                )
            }
            DetailSubTab.Settings -> McwCard {
                Text("Instance Actions", fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.height(8.dp))
                OutlinedButton(
                    enabled = busyId == null,
                    onClick = { onPrepare(id, true) },
                    modifier = Modifier.fillMaxWidth().height(44.dp),
                ) { Text("Re-prepare with Latest JRE (25)") }
                Spacer(Modifier.height(8.dp))
                Button(
                    onClick = { confirmDelete = true },
                    colors = ButtonDefaults.buttonColors(containerColor = McwDanger),
                    modifier = Modifier.fillMaxWidth().height(48.dp),
                ) { Text("Delete Instance") }
            }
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
private fun InstanceModsPane(
    instanceId: String,
    gameVersion: String,
    loader: String,
    onStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var mods by remember(instanceId) { mutableStateOf(emptyList<JSONObject>()) }
    var browsing by remember(instanceId) { mutableStateOf(false) }
    var query by remember { mutableStateOf("") }
    var hits by remember { mutableStateOf(emptyList<JSONObject>()) }

    suspend fun reloadMods() {
        McwNative.callAsync("list_mods", JSONObject().put("instance_id", instanceId)).onSuccess { data ->
            mods = (data as? JSONArray)?.toObjectList().orEmpty()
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
                if (browsing) "Browse Modrinth" else "Installed (${mods.size})",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            OutlinedButton(
                onClick = { browsing = !browsing },
                modifier = Modifier.height(40.dp),
            ) {
                Text(if (browsing) "← Installed" else "+ Add Mod")
            }
        }

        if (browsing) {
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
                                .put("query", query)
                                .put("game_version", gameVersion)
                                .put("loader", loader)
                                .put("limit", 15)
                            McwNative.callAsync("search_modrinth", payload)
                                .onSuccess { data ->
                                    hits = (data as? JSONObject)?.optJSONArray("hits")?.toObjectList().orEmpty()
                                }
                                .onFailure { onStatus(it.message ?: "Search failed") }
                        }
                    },
                    modifier = Modifier.height(48.dp),
                ) { Text("Search") }
            }
            LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(hits, key = { "hit_${it.optString("project_id")}" }) { hit ->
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
                                    val pid = hit.optString("project_id")
                                    scope.launch {
                                        McwNative.callAsync(
                                            "install_modrinth",
                                            JSONObject().put("instance_id", instanceId).put("project_id", pid),
                                        ).onSuccess {
                                            onStatus("Installed ${hit.optString("title")}")
                                            reloadMods()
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
}
