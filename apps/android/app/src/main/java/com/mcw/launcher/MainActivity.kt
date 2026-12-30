package com.mcw.launcher

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.material.icons.filled.AccountCircle
import androidx.compose.material.icons.filled.Description
import androidx.compose.material.icons.filled.Extension
import androidx.compose.material.icons.filled.Memory
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mcw.launcher.core.McwNative
import com.mcw.launcher.core.collectInstanceLog
import com.mcw.launcher.core.collectLauncherLog
import com.mcw.launcher.core.copyToClipboard
import com.mcw.launcher.core.optNonNullString
import com.mcw.launcher.game.DebugOverlayConfig
import com.mcw.launcher.game.GameActivity
import com.mcw.launcher.game.loadDebugConfig
import com.mcw.launcher.game.saveDebugConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val dataRoot = filesDir.resolve("mcw").absolutePath
        setContent {
            MaterialTheme(colorScheme = darkColorScheme()) {
                McwAndroidApp(dataRoot)
            }
        }
    }
}

private enum class Tab(val label: String) {
    Instances("Instances"),
    Mods("Mods"),
    Logs("Logs"),
    Accounts("Accounts"),
    Runtime("Runtime"),
}

private fun JSONArray.toObjectList(): List<JSONObject> =
    (0 until length()).map { getJSONObject(it) }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun McwAndroidApp(dataRoot: String) {
    val scope = rememberCoroutineScope()
    var ready by remember { mutableStateOf(false) }
    var tab by remember { mutableStateOf(Tab.Instances) }
    var status by remember { mutableStateOf("Initializing core...") }
    var statusHistory by remember { mutableStateOf(emptyList<String>()) }
    var instances by remember { mutableStateOf(emptyList<JSONObject>()) }
    var accounts by remember { mutableStateOf(emptyList<JSONObject>()) }
    var systemInfo by remember { mutableStateOf<JSONObject?>(null) }
    var selectedInstanceId by remember { mutableStateOf<String?>(null) }

    val pushStatus: (String) -> Unit = { msg ->
        status = msg
        if (msg.isNotBlank()) {
            statusHistory = (statusHistory + msg).takeLast(40)
        }
    }

    suspend fun refreshCore() {
        McwNative.callAsync("list_instances").onSuccess { data ->
            val list = (data as? JSONArray)?.toObjectList().orEmpty()
            instances = list
            if (selectedInstanceId == null || list.none { it.optString("instance_id") == selectedInstanceId }) {
                selectedInstanceId = list.firstOrNull()?.optString("instance_id")
            }
        }
        McwNative.callAsync("list_accounts").onSuccess { data ->
            accounts = (data as? JSONArray)?.toObjectList().orEmpty()
        }
        McwNative.callAsync("system_info").onSuccess { data ->
            systemInfo = data as? JSONObject
        }
    }

    val context = LocalContext.current
    LaunchedEffect(dataRoot) {
        McwNative.initAsync(dataRoot)
            .onSuccess {
                withContext(Dispatchers.IO) {
                    runCatching {
                        val dest = File(dataRoot, "runtimes/android/lwjgl/mcw-lwjgl-glfw.jar")
                        dest.parentFile?.mkdirs()
                        context.assets.open("runtime/mcw-lwjgl-glfw.jar").use { input ->
                            dest.outputStream().use { output -> input.copyTo(output) }
                        }
                    }
                }
                McwNative.callAsync(
                    "set_native_lib_dir",
                    JSONObject().put("path", context.applicationInfo.nativeLibraryDir),
                )
                ready = true
                pushStatus("")
                refreshCore()
            }
            .onFailure { pushStatus("Init failed: ${it.message}") }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("MCW Launcher", maxLines = 1, overflow = TextOverflow.Ellipsis) },
                actions = {
                    TextButton(
                        onClick = {
                            scope.launch {
                                val report = withContext(Dispatchers.IO) {
                                    collectLauncherLog(context, dataRoot, systemInfo, statusHistory)
                                }
                                val lines = copyToClipboard(context, "MCW Launcher Log", report)
                                pushStatus("Copied launcher log ($lines lines)")
                            }
                        },
                    ) { Text("App Log") }
                    TextButton(
                        enabled = selectedInstanceId != null,
                        onClick = {
                            val id = selectedInstanceId ?: return@TextButton
                            scope.launch {
                                val report = withContext(Dispatchers.IO) {
                                    collectInstanceLog(dataRoot, id)
                                }
                                val lines = copyToClipboard(context, "MCW Instance Log ($id)", report)
                                pushStatus("Copied log for $id ($lines lines)")
                            }
                        },
                    ) { Text("Game Log") }
                },
            )
        },
        bottomBar = {
            NavigationBar {
                Tab.entries.forEach { entry ->
                    val icon = when (entry) {
                        Tab.Instances -> Icons.Default.PlayArrow
                        Tab.Mods -> Icons.Default.Extension
                        Tab.Logs -> Icons.Default.Description
                        Tab.Accounts -> Icons.Default.AccountCircle
                        Tab.Runtime -> Icons.Default.Memory
                    }
                    NavigationBarItem(
                        selected = tab == entry,
                        onClick = { tab = entry },
                        icon = { Icon(icon, contentDescription = entry.label) },
                        label = { Text(entry.label) },
                    )
                }
            }
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (status.isNotBlank()) {
                Text(status, style = MaterialTheme.typography.bodySmall)
            }
            if (!ready) return@Column
            when (tab) {
                Tab.Instances -> InstancesTab(
                    dataRoot = dataRoot,
                    instances = instances,
                    onStatus = pushStatus,
                    onRefresh = { scope.launch { refreshCore() } },
                    onSelectInstance = { selectedInstanceId = it },
                    onSelectForMods = {
                        selectedInstanceId = it
                        tab = Tab.Mods
                    },
                )
                Tab.Mods -> ModsTab(
                    instances = instances,
                    selectedId = selectedInstanceId,
                    onSelect = { selectedInstanceId = it },
                    onStatus = pushStatus,
                )
                Tab.Logs -> LogsTab(
                    dataRoot = dataRoot,
                    instances = instances,
                    selectedId = selectedInstanceId,
                    systemInfo = systemInfo,
                    statusHistory = statusHistory,
                    onSelect = { selectedInstanceId = it },
                    onClearStatusHistory = { statusHistory = emptyList() },
                    onStatus = pushStatus,
                )
                Tab.Accounts -> AccountsTab(
                    accounts = accounts,
                    onStatus = pushStatus,
                    onRefresh = { scope.launch { refreshCore() } },
                )
                Tab.Runtime -> RuntimeTab(
                    dataRoot = dataRoot,
                    systemInfo = systemInfo,
                    onStatus = pushStatus,
                )
            }
        }
    }
}

private fun formatDownloads(count: Long): String = when {
    count >= 1_000_000L -> "${"%.1f".format(count / 1_000_000.0)}M"
    count >= 1_000L -> "${"%.1f".format(count / 1_000.0)}K"
    else -> count.toString()
}

private fun formatBytes(bytes: Long): String = when {
    bytes >= 1024L * 1024L -> "${"%.1f".format(bytes / (1024.0 * 1024.0))} MB"
    bytes >= 1024L -> "${"%.0f".format(bytes / 1024.0)} KB"
    bytes > 0L -> "$bytes B"
    else -> ""
}

@Composable
private fun InstancesTab(
    dataRoot: String,
    instances: List<JSONObject>,
    onStatus: (String) -> Unit,
    onRefresh: () -> Unit,
    onSelectInstance: (String) -> Unit,
    onSelectForMods: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var showCreate by remember { mutableStateOf(false) }
    var showModpacks by remember { mutableStateOf(false) }
    var mpProvider by remember { mutableStateOf("modrinth") }
    var mpLoader by remember { mutableStateOf("fabric") }
    var mpQuery by remember { mutableStateOf("") }
    var mpResults by remember { mutableStateOf(emptyList<JSONObject>()) }
    var mpSearching by remember { mutableStateOf(false) }
    var mpInstallingId by remember { mutableStateOf<String?>(null) }
    var versionPickerPack by remember { mutableStateOf<JSONObject?>(null) }
    var manualDownloadsDialog by remember { mutableStateOf<Pair<String, List<JSONObject>>?>(null) }
    var busyId by remember { mutableStateOf<String?>(null) }
    var progressMsg by remember { mutableStateOf("") }
    var progressFrac by remember { mutableStateOf(0f) }
    var planDialog by remember { mutableStateOf<JSONObject?>(null) }
    var logDialog by remember { mutableStateOf<Triple<String, String, Boolean>?>(null) }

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

    LaunchedEffect(showModpacks, mpProvider, mpLoader) {
        if (showModpacks) searchModpacks()
    }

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
                onRefresh()
                if (instId.isNotBlank()) onSelectInstance(instId)
                showModpacks = false
                val supported = setOf("vanilla", "fabric", "quilt", "legacyfabric", "legacy-fabric", "legacy_fabric")
                val note = if (loaderName.lowercase() !in supported) {
                    " (Android Alpha launches Vanilla/Fabric/Quilt/Legacy Fabric)"
                } else {
                    ""
                }
                onStatus("Installed $instId (MC $mcVer • $loaderName, $dlCount files). Tap Download then Play.$note")
                if (manuals.isNotEmpty()) {
                    manualDownloadsDialog = instId to manuals
                }
            }.onFailure {
                onStatus("Modpack install failed: ${it.message}")
            }
            mpInstallingId = null
        }
    }

    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            FilterChip(
                selected = !showModpacks,
                onClick = { showModpacks = false },
                label = { Text("Installed") },
            )
            FilterChip(
                selected = showModpacks,
                onClick = { showModpacks = true },
                label = { Text("Modpacks") },
            )
        }
        if (!showModpacks) {
            Button(onClick = { showCreate = true }) { Text("+ New") }
        }
    }

    if (showModpacks) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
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
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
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
                label = { Text("Search modpacks...") },
                modifier = Modifier.weight(1f),
                singleLine = true,
            )
            Button(
                enabled = !mpSearching && mpInstallingId == null,
                onClick = { scope.launch { searchModpacks() } },
            ) { Text("Search") }
        }
        if (mpInstallingId != null) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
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
                val slug = item.optString("slug")
                val title = item.optString("title", pid)
                val author = item.optString("author").ifBlank { prov }
                val dl = formatDownloads(item.optLong("downloads", 0L))
                Card(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                            Text(title, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text("$author • $dl", style = MaterialTheme.typography.bodySmall, color = Color(0xFF9CA3AF))
                            Text(
                                item.optString("description"),
                                style = MaterialTheme.typography.bodySmall,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Button(
                            enabled = mpInstallingId == null,
                            onClick = { versionPickerPack = item },
                        ) { Text("Install") }
                    }
                }
            }
        }
    } else {
        if (busyId != null) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(progressMsg, style = MaterialTheme.typography.bodySmall)
                LinearProgressIndicator(progress = { progressFrac }, modifier = Modifier.fillMaxWidth())
            }
        }

        LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(instances, key = { it.optString("instance_id") }) { inst ->
            val id = inst.optString("instance_id")
            val version = inst.optString("version_id")
            val loader = inst.optJSONObject("mod_loader")?.optString("name", "vanilla") ?: "vanilla"
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(inst.optString("name", id), fontWeight = FontWeight.SemiBold)
                    Text("$version • $loader", style = MaterialTheme.typography.bodySmall)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Button(
                            enabled = busyId == null,
                            onClick = {
                                onSelectInstance(id)
                                scope.launch {
                                    McwNative.callAsync("preflight_play", JSONObject().put("instance_id", id))
                                        .onSuccess { data ->
                                            val plan = data as? JSONObject
                                            val libjli = plan?.optNonNullString("libjli_path").orEmpty()
                                            if (plan == null) {
                                                onStatus("Tap Download first to prepare $id")
                                            } else if (libjli.isBlank() || !File(libjli).isFile) {
                                                onStatus("Install an Android JRE in Runtime tab, then tap Download")
                                            } else {
                                                val disabledMods = plan.optJSONArray("disabled_incompatible_mods")
                                                    ?.let { arr -> (0 until arr.length()).map { arr.optString(it) } }
                                                    .orEmpty()
                                                if (disabledMods.isNotEmpty()) {
                                                    onStatus("Auto-disabled desktop-only mod: ${disabledMods.joinToString()}")
                                                } else if (!plan.optBoolean("android_runtime_ready", false)) {
                                                    onStatus("Alpha launch: missing renderer or LWJGL pack")
                                                }
                                                val auth = McwNative.callAsync("resolve_play_auth").getOrNull() as? JSONObject
                                                val logPath = File(dataRoot, "instances/$id/logs/android-latest.log").absolutePath
                                                val intent = Intent(context, GameActivity::class.java)
                                                    .putExtra(GameActivity.EXTRA_PLAN_JSON, plan.toString())
                                                    .putExtra(GameActivity.EXTRA_LOG_PATH, logPath)
                                                    .putExtra(GameActivity.EXTRA_DATA_ROOT, dataRoot)
                                                if (auth != null) {
                                                    intent.putExtra(GameActivity.EXTRA_AUTH_JSON, auth.toString())
                                                }
                                                context.startActivity(intent)
                                            }
                                        }
                                        .onFailure { onStatus(it.message ?: "Failed") }
                                }
                            },
                        ) { Text("Play") }
                        OutlinedButton(
                            enabled = busyId == null,
                            onClick = {
                                onSelectInstance(id)
                                busyId = id
                                progressMsg = "Preparing $id..."
                                progressFrac = 0f
                                scope.launch {
                                    McwNative.prepareAsync(id) { _, msg, cur, tot ->
                                        progressMsg = msg
                                        progressFrac = if (tot > 0) (cur.toFloat() / tot).coerceIn(0f, 1f) else 0f
                                    }.onSuccess { data ->
                                        val disabledMods = (data as? JSONObject)
                                            ?.optJSONArray("disabled_incompatible_mods")
                                            ?.let { arr -> (0 until arr.length()).map { arr.optString(it) } }
                                            .orEmpty()
                                        onStatus(
                                            if (disabledMods.isNotEmpty()) {
                                                "Downloaded $id (disabled desktop-only: ${disabledMods.joinToString()})"
                                            } else {
                                                "Downloaded $id"
                                            },
                                        )
                                        planDialog = data as? JSONObject
                                    }.onFailure { onStatus("Prepare failed: ${it.message}") }
                                    busyId = null
                                }
                            },
                        ) { Text("Download") }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        TextButton(onClick = {
                            onSelectInstance(id)
                            scope.launch {
                                McwNative.callAsync("get_launch_plan", JSONObject().put("instance_id", id))
                                    .onSuccess { data ->
                                        val obj = data as? JSONObject
                                        if (obj != null) planDialog = obj
                                        else onStatus("No launch plan yet — tap Download first")
                                    }
                                    .onFailure { onStatus(it.message ?: "Failed") }
                            }
                        }) { Text("Plan") }
                        TextButton(onClick = {
                            onSelectInstance(id)
                            scope.launch {
                                McwNative.callAsync("read_instance_log", JSONObject().put("instance_id", id))
                                    .onSuccess { data ->
                                        val obj = data as? JSONObject
                                        val text = obj?.optString("text").orEmpty()
                                        val badJava = obj?.optBoolean("unsupported_class_version", false) == true
                                        logDialog = Triple(id, text.ifBlank { "(no game log yet)" }, badJava)
                                    }
                                    .onFailure { onStatus(it.message ?: "Log read failed") }
                            }
                        }) { Text("Logs") }
                        TextButton(onClick = { onSelectForMods(id) }) { Text("Mods") }
                        TextButton(onClick = {
                            scope.launch {
                                McwNative.callAsync("delete_instance", JSONObject().put("instance_id", id))
                                    .onSuccess {
                                        onStatus("Deleted $id")
                                        onRefresh()
                                    }
                                    .onFailure { onStatus(it.message ?: "Delete failed") }
                            }
                        }) { Text("Delete") }
                    }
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
                .onFailure {
                    loadError = it.message ?: "Failed to load versions"
                }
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
                        FilterChip(
                            selected = showRelease,
                            onClick = { showRelease = !showRelease },
                            label = { Text("Release") },
                        )
                        FilterChip(
                            selected = showBeta,
                            onClick = { showBeta = !showBeta },
                            label = { Text("Beta") },
                        )
                        FilterChip(
                            selected = showAlpha,
                            onClick = { showAlpha = !showAlpha },
                            label = { Text("Alpha") },
                        )
                    }
                    when {
                        loadingVersions -> LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                        loadError != null -> Text(
                            loadError.orEmpty(),
                            style = MaterialTheme.typography.bodySmall,
                            color = Color(0xFFEF4444),
                        )
                        visibleVersions.isEmpty() -> Text(
                            "No versions in selected channels ($betaCount beta, $alphaCount alpha available)",
                            style = MaterialTheme.typography.bodySmall,
                            color = Color(0xFF9CA3AF),
                        )
                        else -> Column(
                            modifier = Modifier
                                .height(240.dp)
                                .verticalScroll(rememberScrollState()),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            visibleVersions.forEach { v ->
                                val vid = v.optString("id")
                                val channel = v.optString("channel", "release")
                                val channelColor = when (channel) {
                                    "beta" -> Color(0xFFF59E0B)
                                    "alpha" -> Color(0xFFEF4444)
                                    else -> Color(0xFF10B981)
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
                                val sizeStr = formatBytes(v.optLong("file_size", 0L))
                                val meta = listOf(mcVers, loaders, sizeStr)
                                    .filter { it.isNotBlank() }
                                    .joinToString(" • ")
                                val selected = vid == selectedVersionId
                                Card(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable { selectedVersionId = vid },
                                    colors = CardDefaults.cardColors(
                                        containerColor = if (selected) {
                                            MaterialTheme.colorScheme.primaryContainer
                                        } else {
                                            MaterialTheme.colorScheme.surfaceVariant
                                        },
                                    ),
                                ) {
                                    Column(
                                        modifier = Modifier.padding(10.dp),
                                        verticalArrangement = Arrangement.spacedBy(2.dp),
                                    ) {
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
                                            Text(
                                                channel.uppercase(),
                                                color = channelColor,
                                                fontSize = 10.sp,
                                                fontWeight = FontWeight.Bold,
                                            )
                                        }
                                        if (meta.isNotBlank()) {
                                            Text(
                                                meta,
                                                style = MaterialTheme.typography.bodySmall,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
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
            dismissButton = {
                TextButton(onClick = { versionPickerPack = null }) { Text("Cancel") }
            },
        )
    }

    manualDownloadsDialog?.let { (instId, items) ->
        AlertDialog(
            onDismissRequest = { manualDownloadsDialog = null },
            title = { Text("Manual Downloads ($instId)") },
            text = {
                Column(
                    modifier = Modifier.height(260.dp).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        "These CurseForge files disable third-party downloads. Open them to download manually:",
                        style = MaterialTheme.typography.bodySmall,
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
                                onClick = {
                                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                                },
                            ) { Text("Open") }
                        }
                    }
                }
            },
            confirmButton = { Button(onClick = { manualDownloadsDialog = null }) { Text("Close") } },
        )
    }

    if (showCreate) {
        var name by remember { mutableStateOf("") }
        var loader by remember { mutableStateOf("vanilla") }
        var versions by remember { mutableStateOf(listOf("1.21.4")) }
        var selectedVer by remember { mutableStateOf("1.21.4") }

        LaunchedEffect(Unit) {
            McwNative.callAsync("list_versions", JSONObject().put("limit", 15)).onSuccess { data ->
                val list = (data as? JSONArray)?.toObjectList()?.map { it.optString("id") }.orEmpty()
                if (list.isNotEmpty()) {
                    versions = list
                    selectedVer = list.firstOrNull { it.startsWith("1.21") } ?: "1.21.4"
                }
            }
        }

        AlertDialog(
            onDismissRequest = { showCreate = false },
            title = { Text("Create Instance") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = name,
                        onValueChange = { name = it },
                        label = { Text("Instance name") },
                        singleLine = true,
                    )
                    OutlinedTextField(
                        value = selectedVer,
                        onValueChange = { selectedVer = it },
                        label = { Text("Minecraft version (Alpha 1: 1.21.x GLFW; 26.x uses SDL3)") },
                        singleLine = true,
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf("vanilla", "fabric", "quilt", "legacyfabric").forEach { option ->
                            FilterChip(
                                selected = loader == option,
                                onClick = { loader = option },
                                label = { Text(if (option == "legacyfabric") "legacy" else option) },
                            )
                        }
                    }
                }
            },
            confirmButton = {
                Button(onClick = {
                    scope.launch {
                        val payload = JSONObject()
                            .put("name", name)
                            .put("version_id", selectedVer)
                            .put("loader", loader)
                            .put("loader_version", if (loader == "vanilla") "-1" else "latest")
                        McwNative.callAsync("create_instance", payload)
                            .onSuccess {
                                showCreate = false
                                onStatus("Created $name")
                                onRefresh()
                            }
                            .onFailure { onStatus(it.message ?: "Create failed") }
                    }
                }) { Text("Create") }
            },
            dismissButton = { TextButton(onClick = { showCreate = false }) { Text("Cancel") } },
        )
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
                )
            },
            confirmButton = { Button(onClick = { planDialog = null }) { Text("OK") } },
        )
    }

    logDialog?.let { (instId, text, badJava) ->
        AlertDialog(
            onDismissRequest = { logDialog = null },
            title = { Text("Log: $instId") },
            text = {
                Text(
                    text = text,
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier.height(300.dp).verticalScroll(rememberScrollState()),
                )
            },
            confirmButton = {
                if (badJava) {
                    Button(onClick = {
                        logDialog = null
                        busyId = instId
                        progressMsg = "Re-preparing with Latest JRE (25)..."
                        scope.launch {
                            McwNative.callAsync(
                                "prepare_instance",
                                JSONObject().put("instance_id", instId).put("prefer_latest_jre", true),
                            ).onSuccess { data ->
                                val plan = data as? JSONObject ?: return@onSuccess
                                val auth = McwNative.callAsync("resolve_play_auth").getOrNull() as? JSONObject
                                val logPath = File(dataRoot, "instances/$instId/logs/android-latest.log").absolutePath
                                val intent = Intent(context, GameActivity::class.java)
                                    .putExtra(GameActivity.EXTRA_PLAN_JSON, plan.toString())
                                    .putExtra(GameActivity.EXTRA_LOG_PATH, logPath)
                                    .putExtra(GameActivity.EXTRA_DATA_ROOT, dataRoot)
                                if (auth != null) intent.putExtra(GameActivity.EXTRA_AUTH_JSON, auth.toString())
                                context.startActivity(intent)
                            }.onFailure { onStatus("Retry failed: ${it.message}") }
                            busyId = null
                        }
                    }) { Text("Retry w/ JRE 25") }
                } else {
                    Button(onClick = { logDialog = null }) { Text("Close") }
                }
            },
            dismissButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    TextButton(onClick = {
                        scope.launch {
                            val full = withContext(Dispatchers.IO) {
                                collectInstanceLog(dataRoot, instId)
                            }.ifBlank { text }
                            val lines = copyToClipboard(context, "MCW Instance Log ($instId)", full)
                            onStatus("Copied log for $instId ($lines lines)")
                        }
                    }) { Text("Copy") }
                    if (badJava) {
                        TextButton(onClick = { logDialog = null }) { Text("Close") }
                    }
                }
            },
        )
    }
}

@Composable
private fun ModsTab(
    instances: List<JSONObject>,
    selectedId: String?,
    onSelect: (String) -> Unit,
    onStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val currentInst = instances.firstOrNull { it.optString("instance_id") == selectedId }
    var mods by remember { mutableStateOf(emptyList<JSONObject>()) }
    var query by remember { mutableStateOf("") }
    var hits by remember { mutableStateOf(emptyList<JSONObject>()) }

    suspend fun reloadMods() {
        val id = selectedId ?: return
        McwNative.callAsync("list_mods", JSONObject().put("instance_id", id)).onSuccess { data ->
            mods = (data as? JSONArray)?.toObjectList().orEmpty()
        }
    }

    LaunchedEffect(selectedId) { reloadMods() }

    if (instances.isEmpty()) {
        Text("Create an instance first to manage mods.")
        return
    }

    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        instances.forEach { inst ->
            val id = inst.optString("instance_id")
            FilterChip(selected = id == selectedId, onClick = { onSelect(id) }, label = { Text(id) })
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
            label = { Text("Search Modrinth") },
            modifier = Modifier.weight(1f),
            singleLine = true,
        )
        Button(onClick = {
            val inst = currentInst ?: return@Button
            val loader = inst.optJSONObject("mod_loader")?.optString("name", "vanilla") ?: "vanilla"
            scope.launch {
                val payload = JSONObject()
                    .put("query", query)
                    .put("game_version", inst.optString("version_id"))
                    .put("loader", loader)
                    .put("limit", 15)
                McwNative.callAsync("search_modrinth", payload)
                    .onSuccess { data ->
                        hits = (data as? JSONObject)?.optJSONArray("hits")?.toObjectList().orEmpty()
                    }
                    .onFailure { onStatus(it.message ?: "Search failed") }
            }
        }) { Text("Search") }
    }

    LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(hits, key = { "hit_${it.optString("project_id")}" }) { hit ->
            Card(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(hit.optString("title"), fontWeight = FontWeight.SemiBold)
                        Text(hit.optString("description"), style = MaterialTheme.typography.bodySmall, maxLines = 2)
                    }
                    Button(onClick = {
                        val id = selectedId ?: return@Button
                        val pid = hit.optString("project_id")
                        scope.launch {
                            McwNative.callAsync(
                                "install_modrinth",
                                JSONObject().put("instance_id", id).put("project_id", pid),
                            ).onSuccess {
                                onStatus("Installed ${hit.optString("title")}")
                                reloadMods()
                            }.onFailure { onStatus(it.message ?: "Install failed") }
                        }
                    }) { Text("Install") }
                }
            }
        }
        item {
            Spacer(modifier = Modifier.height(4.dp))
            Text("Installed (${mods.size})", style = MaterialTheme.typography.titleSmall)
        }
        items(mods, key = { "mod_${it.optString("file_name")}" }) { mod ->
            val fileName = mod.optString("file_name")
            val enabled = mod.optBoolean("enabled", true)
            Card(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(mod.optString("name", fileName), modifier = Modifier.weight(1f))
                    Switch(
                        checked = enabled,
                        onCheckedChange = { checked ->
                            val id = selectedId ?: return@Switch
                            scope.launch {
                                McwNative.callAsync(
                                    "toggle_mod",
                                    JSONObject()
                                        .put("instance_id", id)
                                        .put("file_name", fileName)
                                        .put("enable", checked),
                                ).onSuccess { reloadMods() }
                                    .onFailure { onStatus(it.message ?: "Toggle failed") }
                            }
                        },
                    )
                    TextButton(onClick = {
                        val id = selectedId ?: return@TextButton
                        scope.launch {
                            McwNative.callAsync(
                                "delete_mod",
                                JSONObject().put("instance_id", id).put("file_name", fileName),
                            ).onSuccess { reloadMods() }
                                .onFailure { onStatus(it.message ?: "Delete failed") }
                        }
                    }) { Text("Del") }
                }
            }
        }
    }
}

@Composable
private fun AccountsTab(
    accounts: List<JSONObject>,
    onStatus: (String) -> Unit,
    onRefresh: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var showOffline by remember { mutableStateOf(false) }
    var deviceCodeInfo by remember { mutableStateOf<JSONObject?>(null) }

    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button(onClick = { showOffline = true }) { Text("+ Offline") }
        OutlinedButton(onClick = {
            scope.launch {
                McwNative.callAsync("ms_device_code_start")
                    .onSuccess { data ->
                        val info = data as? JSONObject ?: return@onSuccess
                        deviceCodeInfo = info
                        val url = info.optString("verification_uri")
                        if (url.isNotBlank()) {
                            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                        }
                        val pollPayload = JSONObject()
                            .put("device_code", info.optString("device_code"))
                            .put("interval", info.optLong("interval", 5))
                            .put("expires_in", info.optLong("expires_in", 900))
                        McwNative.callAsync("ms_device_code_poll", pollPayload)
                            .onSuccess {
                                deviceCodeInfo = null
                                onStatus("Signed in with Microsoft")
                                onRefresh()
                            }
                            .onFailure {
                                deviceCodeInfo = null
                                onStatus("Microsoft sign-in failed: ${it.message}")
                            }
                    }
                    .onFailure { onStatus("Device code error: ${it.message}") }
            }
        }) { Text("+ Microsoft") }
    }

    deviceCodeInfo?.let { info ->
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("Enter code at ${info.optString("verification_uri")}")
                Text(info.optString("user_code"), style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                Text("Waiting for approval...", style = MaterialTheme.typography.bodySmall)
            }
        }
    }

    LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(accounts, key = { it.optString("uuid") }) { acc ->
            val uuid = acc.optString("uuid")
            val active = acc.optBoolean("active", false)
            Card(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(acc.optString("username"), fontWeight = FontWeight.SemiBold)
                        Text(
                            "${acc.optString("account_type")}${if (active) " • active" else ""}",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    if (!active) {
                        TextButton(onClick = {
                            scope.launch {
                                McwNative.callAsync("set_active_account", JSONObject().put("uuid", uuid))
                                    .onSuccess { onRefresh() }
                                    .onFailure { onStatus(it.message ?: "Switch failed") }
                            }
                        }) { Text("Use") }
                    }
                    TextButton(onClick = {
                        scope.launch {
                            McwNative.callAsync("remove_account", JSONObject().put("uuid", uuid))
                                .onSuccess { onRefresh() }
                                .onFailure { onStatus(it.message ?: "Remove failed") }
                        }
                    }) { Text("Remove") }
                }
            }
        }
    }

    if (showOffline) {
        var username by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { showOffline = false },
            title = { Text("Add Offline Account") },
            text = {
                OutlinedTextField(
                    value = username,
                    onValueChange = { username = it },
                    label = { Text("Username") },
                    singleLine = true,
                )
            },
            confirmButton = {
                Button(onClick = {
                    scope.launch {
                        McwNative.callAsync("add_offline_account", JSONObject().put("username", username))
                            .onSuccess {
                                showOffline = false
                                onStatus("Added $username")
                                onRefresh()
                            }
                            .onFailure { onStatus(it.message ?: "Invalid username") }
                    }
                }) { Text("Add") }
            },
            dismissButton = { TextButton(onClick = { showOffline = false }) { Text("Cancel") } },
        )
    }
}

private fun copyUriToCache(context: android.content.Context, uri: Uri): File {
    var displayName = "import.bin"
    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
        if (c.moveToFirst()) {
            displayName = c.getString(0) ?: displayName
        }
    }
    val out = File(context.cacheDir, "rt-$displayName")
    context.contentResolver.openInputStream(uri)?.use { input ->
        out.outputStream().use { output -> input.copyTo(output) }
    } ?: error("Cannot open selected file")
    return out
}

@Composable
private fun LogsTab(
    dataRoot: String,
    instances: List<JSONObject>,
    selectedId: String?,
    systemInfo: JSONObject?,
    statusHistory: List<String>,
    onSelect: (String) -> Unit,
    onClearStatusHistory: () -> Unit,
    onStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var showAppLog by remember { mutableStateOf(true) }
    var errorsOnly by remember { mutableStateOf(false) }
    var fullText by remember { mutableStateOf("Loading log...") }

    suspend fun reload() {
        fullText = withContext(Dispatchers.IO) {
            if (showAppLog) {
                collectLauncherLog(context, dataRoot, systemInfo, statusHistory)
            } else {
                val id = selectedId ?: instances.firstOrNull()?.optString("instance_id")
                if (id.isNullOrBlank()) {
                    "(no instance selected)"
                } else {
                    collectInstanceLog(dataRoot, id)
                }
            }
        }
    }

    LaunchedEffect(showAppLog, selectedId, statusHistory.size) { reload() }

    val displayText = remember(fullText, errorsOnly) {
        if (!errorsOnly) {
            fullText
        } else {
            val needles = listOf("WARN", "ERROR", "Exception", "Error", "failed", "FATAL")
            fullText.lines()
                .filter { line -> needles.any { line.contains(it) } }
                .joinToString("\n")
                .ifBlank { "(no warnings or errors matched)" }
        }
    }

    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(
                selected = showAppLog,
                onClick = { showAppLog = true },
                label = { Text("App Log") },
            )
            FilterChip(
                selected = !showAppLog,
                onClick = { showAppLog = false },
                label = { Text("Instance Log") },
            )
            Spacer(modifier = Modifier.weight(1f))
            FilterChip(
                selected = !errorsOnly,
                onClick = { errorsOnly = false },
                label = { Text("All") },
            )
            FilterChip(
                selected = errorsOnly,
                onClick = { errorsOnly = true },
                label = { Text("Warn/Err") },
            )
        }

        if (!showAppLog && instances.isNotEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                instances.forEach { inst ->
                    val id = inst.optString("instance_id")
                    FilterChip(
                        selected = id == selectedId,
                        onClick = { onSelect(id) },
                        label = { Text(inst.optString("name", id)) },
                    )
                }
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { scope.launch { reload() } }) { Text("Refresh") }
            Button(onClick = {
                val lines = copyToClipboard(
                    context,
                    if (showAppLog) "MCW Launcher Log" else "MCW Instance Log",
                    fullText,
                )
                onStatus("Copied $lines lines")
            }) { Text("Copy") }
            OutlinedButton(onClick = {
                scope.launch {
                    if (showAppLog) {
                        onClearStatusHistory()
                    } else {
                        val id = selectedId ?: instances.firstOrNull()?.optString("instance_id")
                        if (!id.isNullOrBlank()) {
                            withContext(Dispatchers.IO) {
                                runCatching {
                                    File(dataRoot, "instances/$id/logs/android-latest.log").writeText("")
                                }
                            }
                        }
                    }
                    reload()
                    onStatus(if (showAppLog) "Cleared launcher status history" else "Cleared instance log")
                }
            }) { Text("Clear") }
        }

        SelectionContainer(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .background(Color(0xFF0D1117), RoundedCornerShape(8.dp))
                .padding(10.dp)
                .verticalScroll(rememberScrollState()),
        ) {
            Text(
                text = displayText,
                color = Color(0xFFE5E7EB),
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace,
            )
        }
    }
}

@Composable
private fun RuntimeTab(
    dataRoot: String,
    systemInfo: JSONObject?,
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
                    val res = McwNative.callAsync(
                        "import_runtime_archive",
                        JSONObject().put("kind", kind).put("path", staged.absolutePath),
                    )
                    res.getOrThrow()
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
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("Device & Core", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                    if (systemInfo == null) {
                        Text("Loading...")
                    } else {
                        Text("Version: ${systemInfo.optString("app_version")} • Arch: ${systemInfo.optString("arch")}")
                        Text("RAM: ${systemInfo.optInt("available_memory_mb")} / ${systemInfo.optInt("total_memory_mb")} MB")
                        Text("Data root: ${systemInfo.optString("root")}", style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
        }
        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Android JRE (Bionic arm64)", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                    if (jres.isEmpty()) {
                        Text("None installed yet.", style = MaterialTheme.typography.bodySmall)
                    } else {
                        jres.forEach { j ->
                            Text("• ${j.optString("name")} (Java ${j.optInt("major")})", style = MaterialTheme.typography.bodySmall)
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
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
                            ) { Text(if (ver == 25) "25★" else "$ver") }
                        }
                    }
                    OutlinedButton(
                        enabled = !busy,
                        onClick = {
                            pendingKind = "jre"
                            importPicker.launch(arrayOf("*/*"))
                        },
                    ) { Text("Import JRE (.tar.xz/.zip)") }
                }
            }
        }
        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("OpenGL Renderer", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                    if (renderers.isEmpty()) {
                        Text("None installed yet.", style = MaterialTheme.typography.bodySmall)
                    } else {
                        renderers.forEach { r ->
                            Text("• ${r.optString("name")}", style = MaterialTheme.typography.bodySmall)
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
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
                        ) { Text("Install MobileGlues") }
                        OutlinedButton(
                            enabled = !busy,
                            onClick = {
                                pendingKind = "renderer"
                                importPicker.launch(arrayOf("*/*"))
                            },
                        ) { Text("Import") }
                    }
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
                    Card(modifier = Modifier.fillMaxWidth()) {
                        Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text("MobileGlues Config", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                            DebugSettingRow("Direct State Access (DSA)", cfg.optBoolean("enable_ext_direct_state_access", true)) {
                                updateMg { put("enable_ext_direct_state_access", it) }
                            }
                            DebugSettingRow("Compute Shader (ARB)", cfg.optBoolean("enable_ext_compute_shader", false)) {
                                updateMg { put("enable_ext_compute_shader", it) }
                            }
                            Text("GLSL Cache", style = MaterialTheme.typography.bodySmall)
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                val cacheSize = cfg.optInt("max_glsl_cache_size", 128)
                                listOf(64 to "64 MB", 128 to "128 MB", 256 to "256 MB").forEach { (mb, label) ->
                                    FilterChip(
                                        selected = cacheSize == mb,
                                        onClick = { updateMg { put("max_glsl_cache_size", mb) } },
                                        label = { Text(label) },
                                    )
                                }
                            }
                            Text("OpenGL Version", style = MaterialTheme.typography.bodySmall)
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                val glVer = cfg.optInt("custom_gl_version", 0)
                                listOf(0 to "Auto", 40 to "4.0", 43 to "4.3", 46 to "4.6").forEach { (ver, label) ->
                                    FilterChip(
                                        selected = glVer == ver,
                                        onClick = { updateMg { put("custom_gl_version", ver) } },
                                        label = { Text(label) },
                                    )
                                }
                            }
                            Text("Ignore GL Errors", style = MaterialTheme.typography.bodySmall)
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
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
        }
        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("LWJGL Android Bridge", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                    val ready = lwjgl?.optBoolean("installed", false) == true
                    val jars = lwjgl?.optJSONArray("jar_paths")?.length() ?: 0
                    Text(
                        if (ready) "Ready ($jars jars + native .so)" else "Not imported yet ($jars jars). Import an LWJGL Android .zip/.jar pack.",
                        style = MaterialTheme.typography.bodySmall,
                    )
                    OutlinedButton(
                        enabled = !busy,
                        onClick = {
                            pendingKind = "lwjgl"
                            importPicker.launch(arrayOf("*/*"))
                        },
                    ) { Text("Import LWJGL Pack") }
                }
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
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("CurseForge API Key", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                    Text("Status: $statusLabel", style = MaterialTheme.typography.bodySmall)
                    OutlinedTextField(
                        value = cfInput,
                        onValueChange = { cfInput = it },
                        label = { Text("Custom API key (optional)") },
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                    )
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
                        ) { Text("Clear") }
                    }
                }
            }
        }
        item {
            var dbg by remember(dataRoot) { mutableStateOf(loadDebugConfig(dataRoot)) }
            fun updateDbg(next: DebugOverlayConfig) {
                dbg = next
                saveDebugConfig(dataRoot, next)
            }
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("Debug Overlay (In-Game)", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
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
        }
    }
}

@Composable
private fun DebugSettingRow(label: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, style = MaterialTheme.typography.bodySmall)
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
