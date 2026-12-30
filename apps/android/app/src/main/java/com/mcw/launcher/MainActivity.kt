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
    var busyId by remember { mutableStateOf<String?>(null) }
    var progressMsg by remember { mutableStateOf("") }
    var progressFrac by remember { mutableStateOf(0f) }
    var planDialog by remember { mutableStateOf<JSONObject?>(null) }
    var logDialog by remember { mutableStateOf<Triple<String, String, Boolean>?>(null) }

    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("Instances", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
        Button(onClick = { showCreate = true }) { Text("+ New") }
    }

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
                                    McwNative.callAsync("get_launch_plan", JSONObject().put("instance_id", id))
                                        .onSuccess { data ->
                                            val plan = data as? JSONObject
                                            val libjli = plan?.optNonNullString("libjli_path").orEmpty()
                                            if (plan == null) {
                                                onStatus("Tap Download first to prepare $id")
                                            } else if (libjli.isBlank() || !File(libjli).isFile) {
                                                onStatus("Install an Android JRE in Runtime tab, then tap Download")
                                            } else {
                                                if (!plan.optBoolean("android_runtime_ready", false)) {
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
                                        onStatus("Downloaded $id")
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
                        "Runtime ready: ${plan.optBoolean("android_runtime_ready")}",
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
