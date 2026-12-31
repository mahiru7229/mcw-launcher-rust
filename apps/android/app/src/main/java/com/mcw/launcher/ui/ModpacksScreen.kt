package com.mcw.launcher.ui

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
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
import com.mcw.launcher.ui.theme.McwAccent
import com.mcw.launcher.ui.theme.McwCard
import com.mcw.launcher.ui.theme.McwDanger
import com.mcw.launcher.ui.theme.McwElevated
import com.mcw.launcher.ui.theme.McwSurface
import com.mcw.launcher.ui.theme.McwTextMuted
import com.mcw.launcher.ui.theme.McwWarning
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

@Composable
internal fun ModpacksScreen(
    onStatus: (String) -> Unit,
    onInstalled: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var mpProvider by remember { mutableStateOf("modrinth") }
    var mpLoader by remember { mutableStateOf("fabric") }
    var mpQuery by remember { mutableStateOf("") }
    var mpResults by remember { mutableStateOf(emptyList<JSONObject>()) }
    var mpSearching by remember { mutableStateOf(false) }
    var mpInstallingId by remember { mutableStateOf<String?>(null) }
    var progressMsg by remember { mutableStateOf("") }
    var progressFrac by remember { mutableFloatStateOf(0f) }
    var versionPickerPack by remember { mutableStateOf<JSONObject?>(null) }
    var manualDownloadsDialog by remember { mutableStateOf<Pair<String, List<JSONObject>>?>(null) }

    suspend fun searchModpacks() {
        mpSearching = true
        val payload = JSONObject()
            .put("provider", mpProvider)
            .put("query", mpQuery)
            .put("loader", mpLoader)
            .put("limit", 20)
        McwNative.callAsync("search_modpacks", payload)
            .onSuccess { data ->
                mpResults = (data as? JSONArray)?.toObjectList().orEmpty()
            }
            .onFailure {
                mpResults = emptyList()
                onStatus("Modpack search failed: ${it.message}")
            }
        mpSearching = false
    }

    LaunchedEffect(mpProvider, mpLoader) { searchModpacks() }

    fun startModpackInstall(item: JSONObject, versionId: String?, customName: String?) {
        val pid = item.optString("id")
        val prov = item.optString("provider", mpProvider)
        val slug = item.optString("slug")
        val title = item.optString("title", pid)
        mpInstallingId = pid
        progressMsg = "Starting $title..."
        progressFrac = 0f
        scope.launch {
            val payload = JSONObject()
                .put("provider", prov)
                .put("project_id", pid)
                .put("slug", slug)
                .put("loader", mpLoader)
            if (!versionId.isNullOrBlank()) payload.put("version_id", versionId)
            if (!customName.isNullOrBlank()) payload.put("name", customName)
            McwNative.installModpackAsync(payload) { _, msg, cur, tot ->
                progressMsg = msg
                progressFrac = if (tot > 0) (cur.toFloat() / tot).coerceIn(0f, 1f) else 0f
            }.onSuccess { data ->
                val rep = data as? JSONObject
                val instId = rep?.optString("instance_id").orEmpty()
                val mcVer = rep?.optString("game_version").orEmpty()
                val loaderName = rep?.optJSONObject("loader")?.optString("name", "vanilla") ?: "vanilla"
                val dlCount = rep?.optInt("downloaded_files", 0) ?: 0
                val manuals = rep?.optJSONArray("manual_downloads")?.toObjectList().orEmpty()
                val supported = setOf("vanilla", "fabric", "quilt", "legacyfabric", "legacy-fabric", "legacy_fabric")
                val note = if (loaderName.lowercase() !in supported) {
                    " (Android Beta 1 launches Vanilla/Fabric/Quilt/Legacy Fabric)"
                } else {
                    ""
                }
                onStatus("Installed $instId (MC $mcVer • $loaderName, $dlCount files). Tap Download then Play.$note")
                if (manuals.isNotEmpty()) {
                    manualDownloadsDialog = instId to manuals
                } else if (instId.isNotBlank()) {
                    onInstalled(instId)
                }
            }.onFailure {
                onStatus("Modpack install failed: ${it.message}")
            }
            mpInstallingId = null
        }
    }

    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            FilterChip(
                selected = mpProvider == "modrinth",
                onClick = { mpProvider = "modrinth" },
                label = { Text("Modrinth") },
            )
            FilterChip(
                selected = mpProvider == "curseforge",
                onClick = { mpProvider = "curseforge" },
                label = { Text("CurseForge") },
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            listOf("fabric" to "Fabric", "quilt" to "Quilt", "" to "All").forEach { (value, label) ->
                FilterChip(
                    selected = mpLoader == value,
                    onClick = { mpLoader = value },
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
                value = mpQuery,
                onValueChange = { mpQuery = it },
                label = { Text(tr(R.string.label_search_modpacks)) },
                modifier = Modifier.weight(1f),
                singleLine = true,
            )
            Button(
                enabled = !mpSearching && mpInstallingId == null,
                onClick = { scope.launch { searchModpacks() } },
                modifier = Modifier.height(48.dp),
            ) { Text(tr(R.string.action_search)) }
        }

        if (mpInstallingId != null) {
            McwCard(borderColor = McwAccent, containerColor = McwElevated) {
                Text(progressMsg, style = MaterialTheme.typography.bodySmall)
                LinearProgressIndicator(progress = { progressFrac }, modifier = Modifier.fillMaxWidth())
            }
        } else if (mpSearching) {
            LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
        }

        LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(mpResults, key = { "${it.optString("provider")}_${it.optString("id")}" }) { item ->
                val pid = item.optString("id")
                val prov = item.optString("provider", mpProvider)
                val title = item.optString("title", pid)
                val author = item.optString("author").ifBlank { prov }
                val dl = formatDownloads(item.optLong("downloads", 0L))
                McwCard {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
                            Text(title, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text("$author • $dl", style = MaterialTheme.typography.bodySmall, color = McwTextMuted)
                            Text(
                                item.optString("description"),
                                style = MaterialTheme.typography.bodySmall,
                                color = McwTextMuted,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Button(
                            enabled = mpInstallingId == null,
                            onClick = { versionPickerPack = item },
                            modifier = Modifier.height(44.dp),
                        ) { Text("Install") }
                    }
                }
            }
        }
    }

    versionPickerPack?.let { pack ->
        var customName by remember(pack) { mutableStateOf("") }
        var showRelease by remember(pack) { mutableStateOf(true) }
        var showBeta by remember(pack) { mutableStateOf(false) }
        var showAlpha by remember(pack) { mutableStateOf(false) }
        var allVersions by remember(pack) { mutableStateOf(emptyList<JSONObject>()) }
        var loadingVersions by remember(pack) { mutableStateOf(true) }
        var loadError by remember(pack) { mutableStateOf<String?>(null) }
        var selectedVersionId by remember(pack) { mutableStateOf<String?>(null) }

        LaunchedEffect(pack) {
            loadingVersions = true
            loadError = null
            val payload = JSONObject()
                .put("provider", pack.optString("provider", mpProvider))
                .put("project_id", pack.optString("id"))
                .put("loader", mpLoader)
                .put("include_beta", true)
                .put("include_alpha", true)
                .put("limit", 50)
            McwNative.callAsync("list_modpack_versions", payload)
                .onSuccess { data ->
                    allVersions = (data as? JSONArray)?.toObjectList().orEmpty()
                }
                .onFailure { loadError = it.message ?: "Failed to load versions" }
            loadingVersions = false
        }

        val visibleVersions = remember(allVersions, showRelease, showBeta, showAlpha) {
            allVersions.filter { v ->
                when (v.optString("channel", "release")) {
                    "beta" -> showBeta
                    "alpha" -> showAlpha
                    else -> showRelease
                }
            }
        }
        val betaCount = remember(allVersions) { allVersions.count { it.optString("channel") == "beta" } }
        val alphaCount = remember(allVersions) { allVersions.count { it.optString("channel") == "alpha" } }

        LaunchedEffect(visibleVersions) {
            if (visibleVersions.none { it.optString("id") == selectedVersionId }) {
                selectedVersionId = visibleVersions.firstOrNull()?.optString("id")
            }
        }

        AlertDialog(
            onDismissRequest = { versionPickerPack = null },
            containerColor = McwSurface,
            title = {
                Text(
                    "Install: ${pack.optString("title")}",
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = customName,
                        onValueChange = { customName = it },
                        label = { Text("Instance name (optional)") },
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChip(selected = showRelease, onClick = { showRelease = !showRelease }, label = { Text("Release") })
                        FilterChip(selected = showBeta, onClick = { showBeta = !showBeta }, label = { Text("Beta") })
                        FilterChip(selected = showAlpha, onClick = { showAlpha = !showAlpha }, label = { Text("Alpha") })
                    }
                    when {
                        loadingVersions -> LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                        loadError != null -> Text(loadError.orEmpty(), style = MaterialTheme.typography.bodySmall, color = McwDanger)
                        visibleVersions.isEmpty() -> Text(
                            "No versions in selected channels ($betaCount beta, $alphaCount alpha available)",
                            style = MaterialTheme.typography.bodySmall,
                            color = McwTextMuted,
                        )
                        else -> Column(
                            modifier = Modifier.height(240.dp).verticalScroll(rememberScrollState()),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            visibleVersions.forEach { v ->
                                val vid = v.optString("id")
                                val channel = v.optString("channel", "release")
                                val channelColor = when (channel) {
                                    "beta" -> McwWarning
                                    "alpha" -> McwDanger
                                    else -> McwAccent
                                }
                                val mcVers = v.optJSONArray("game_versions")
                                    ?.let { arr -> (0 until arr.length()).map { arr.optString(it) } }
                                    .orEmpty()
                                    .take(3)
                                    .joinToString(", ")
                                val loaders = v.optJSONArray("loaders")
                                    ?.let { arr -> (0 until arr.length()).map { arr.optString(it) } }
                                    .orEmpty()
                                    .joinToString(", ")
                                val meta = listOf(mcVers, loaders, formatBytes(v.optLong("file_size", 0L)))
                                    .filter { it.isNotBlank() }
                                    .joinToString(" • ")
                                val selected = vid == selectedVersionId
                                Card(
                                    modifier = Modifier.fillMaxWidth().clickable { selectedVersionId = vid },
                                    colors = CardDefaults.cardColors(
                                        containerColor = if (selected) MaterialTheme.colorScheme.primaryContainer else McwElevated,
                                    ),
                                ) {
                                    Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Text(
                                                v.optString("name", vid),
                                                fontWeight = FontWeight.SemiBold,
                                                fontSize = 13.sp,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                                modifier = Modifier.weight(1f).padding(end = 6.dp),
                                            )
                                            Text(channel.uppercase(), color = channelColor, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                                        }
                                        if (meta.isNotBlank()) {
                                            Text(meta, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                Button(
                    enabled = selectedVersionId != null && mpInstallingId == null,
                    onClick = {
                        val target = selectedVersionId
                        val name = customName.trim().ifBlank { null }
                        versionPickerPack = null
                        startModpackInstall(pack, target, name)
                    },
                ) { Text("Install") }
            },
            dismissButton = { TextButton(onClick = { versionPickerPack = null }) { Text("Cancel") } },
        )
    }

    manualDownloadsDialog?.let { (instId, items) ->
        AlertDialog(
            onDismissRequest = {
                manualDownloadsDialog = null
                if (instId.isNotBlank()) onInstalled(instId)
            },
            containerColor = McwSurface,
            title = { Text("Manual Downloads ($instId)") },
            text = {
                Column(
                    modifier = Modifier.height(260.dp).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        "These CurseForge files disable third-party downloads. Download them in your browser, then import the .jar files in Instance → Mods.",
                        style = MaterialTheme.typography.bodySmall,
                        color = McwTextMuted,
                    )
                    items.forEach { item ->
                        val fileName = item.optString("file_name")
                        val url = item.optString("website_url")
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                fileName,
                                style = MaterialTheme.typography.bodySmall,
                                modifier = Modifier.weight(1f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            TextButton(
                                enabled = url.isNotBlank(),
                                onClick = { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) },
                            ) { Text("Open") }
                        }
                    }
                }
            },
            confirmButton = {
                Button(onClick = {
                    manualDownloadsDialog = null
                    if (instId.isNotBlank()) onInstalled(instId)
                }) { Text("Done") }
            },
        )
    }
}
