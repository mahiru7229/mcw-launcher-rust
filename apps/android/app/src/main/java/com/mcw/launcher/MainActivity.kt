package com.mcw.launcher

import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AccountCircle
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.Description
import androidx.compose.material.icons.filled.Extension
import androidx.compose.material.icons.filled.Memory
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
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
import com.mcw.launcher.core.McwNative
import com.mcw.launcher.core.collectInstanceLog
import com.mcw.launcher.core.collectLauncherLog
import com.mcw.launcher.core.copyToClipboard
import com.mcw.launcher.core.optNonNullString
import com.mcw.launcher.game.GameActivity
import com.mcw.launcher.ui.AccountSheet
import com.mcw.launcher.ui.InstanceDetailScreen
import com.mcw.launcher.ui.InstancesScreen
import com.mcw.launcher.ui.LocalMcwResources
import com.mcw.launcher.ui.LogsScreen
import com.mcw.launcher.ui.ModpacksScreen
import com.mcw.launcher.ui.RuntimeScreen
import com.mcw.launcher.ui.loadLanguagePref
import com.mcw.launcher.ui.saveLanguagePref
import com.mcw.launcher.ui.tr
import com.mcw.launcher.ui.theme.McwAccent
import com.mcw.launcher.ui.theme.McwCanvas
import com.mcw.launcher.ui.theme.McwElevated
import com.mcw.launcher.ui.theme.McwLauncherTheme
import com.mcw.launcher.ui.theme.McwSurface
import com.mcw.launcher.ui.theme.McwTextMuted
import com.mcw.launcher.ui.toObjectList
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Locale

class MainActivity : ComponentActivity() {
    private val resumeTick = mutableIntStateOf(0)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val dataRoot = filesDir.resolve("mcw").absolutePath
        setContent {
            McwLauncherTheme {
                McwAndroidApp(dataRoot = dataRoot, resumeTick = resumeTick.intValue)
            }
        }
    }

    override fun onResume() {
        super.onResume()
        resumeTick.intValue += 1
    }
}

private data class CrashSummary(
    val instanceId: String,
    val exitCode: Int,
    val badJava: Boolean,
)

private enum class AppTab(val labelRes: Int) {
    Instances(R.string.nav_instances),
    Modpacks(R.string.nav_modpacks),
    Logs(R.string.nav_logs),
    Runtime(R.string.nav_runtime),
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun McwAndroidApp(dataRoot: String, resumeTick: Int) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var langPref by remember(dataRoot) { mutableStateOf(loadLanguagePref(dataRoot)) }
    val localizedResources = remember(langPref, context) {
        if (langPref == "en" || langPref == "vi") {
            val cfg = Configuration(context.resources.configuration).apply {
                setLocale(Locale.forLanguageTag(langPref))
            }
            context.createConfigurationContext(cfg).resources
        } else {
            context.resources
        }
    }
    var ready by remember { mutableStateOf(false) }
    var tab by remember { mutableStateOf(AppTab.Instances) }
    var detailInstanceId by remember { mutableStateOf<String?>(null) }
    var showAccountSheet by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf("Initializing core...") }
    var statusHistory by remember { mutableStateOf(emptyList<String>()) }
    var instances by remember { mutableStateOf(emptyList<JSONObject>()) }
    var accounts by remember { mutableStateOf(emptyList<JSONObject>()) }
    var systemInfo by remember { mutableStateOf<JSONObject?>(null) }
    var selectedInstanceId by remember { mutableStateOf<String?>(null) }
    var busyId by remember { mutableStateOf<String?>(null) }
    var progressMsg by remember { mutableStateOf("") }
    var progressFrac by remember { mutableFloatStateOf(0f) }
    var crashSummary by remember { mutableStateOf<CrashSummary?>(null) }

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
            if (detailInstanceId != null && list.none { it.optString("instance_id") == detailInstanceId }) {
                detailInstanceId = null
            }
        }
        McwNative.callAsync("list_accounts").onSuccess { data ->
            accounts = (data as? JSONArray)?.toObjectList().orEmpty()
        }
        McwNative.callAsync("system_info").onSuccess { data ->
            systemInfo = data as? JSONObject
        }
    }

    fun playInstance(id: String) {
        selectedInstanceId = id
        scope.launch {
            McwNative.callAsync("preflight_play", JSONObject().put("instance_id", id))
                .onSuccess { data ->
                    val plan = data as? JSONObject
                    val libjli = plan?.optNonNullString("libjli_path").orEmpty()
                    if (plan == null) {
                        pushStatus("Tap Download first to prepare $id")
                        detailInstanceId = id
                        tab = AppTab.Instances
                    } else if (libjli.isBlank() || !File(libjli).isFile) {
                        pushStatus("Install an Android JRE in Runtime tab, then tap Download")
                    } else {
                        val disabledMods = plan.optJSONArray("disabled_incompatible_mods")
                            ?.let { arr -> (0 until arr.length()).map { arr.optString(it) } }
                            .orEmpty()
                        if (disabledMods.isNotEmpty()) {
                            pushStatus("Auto-disabled desktop-only mod: ${disabledMods.joinToString()}")
                        } else if (!plan.optBoolean("android_runtime_ready", false)) {
                            pushStatus("Missing renderer or LWJGL pack")
                        }
                        val auth = McwNative.callAsync("resolve_play_auth").getOrNull() as? JSONObject
                        val logPath = File(dataRoot, "instances/$id/logs/android-latest.log").absolutePath
                        val intent = Intent(context, GameActivity::class.java)
                            .putExtra(GameActivity.EXTRA_PLAN_JSON, plan.toString())
                            .putExtra(GameActivity.EXTRA_LOG_PATH, logPath)
                            .putExtra(GameActivity.EXTRA_DATA_ROOT, dataRoot)
                            .putExtra(GameActivity.EXTRA_INSTANCE_ID, id)
                        if (auth != null) {
                            intent.putExtra(GameActivity.EXTRA_AUTH_JSON, auth.toString())
                        }
                        context.startActivity(intent)
                    }
                }
                .onFailure { pushStatus(it.message ?: "Launch failed") }
        }
    }

    fun prepareInstance(id: String, preferLatestJre: Boolean) {
        selectedInstanceId = id
        busyId = id
        progressMsg = if (preferLatestJre) "Re-preparing $id with JRE 25..." else "Preparing $id..."
        progressFrac = 0f
        scope.launch {
            val result = if (preferLatestJre) {
                McwNative.callAsync(
                    "prepare_instance",
                    JSONObject().put("instance_id", id).put("prefer_latest_jre", true),
                )
            } else {
                McwNative.prepareAsync(id) { _, msg, cur, tot ->
                    progressMsg = msg
                    progressFrac = if (tot > 0) (cur.toFloat() / tot).coerceIn(0f, 1f) else 0f
                }
            }
            result.onSuccess { data ->
                val disabledMods = (data as? JSONObject)
                    ?.optJSONArray("disabled_incompatible_mods")
                    ?.let { arr -> (0 until arr.length()).map { arr.optString(it) } }
                    .orEmpty()
                pushStatus(
                    if (disabledMods.isNotEmpty()) {
                        "Downloaded $id (disabled desktop-only: ${disabledMods.joinToString()})"
                    } else {
                        "Downloaded $id"
                    },
                )
            }.onFailure { pushStatus("Prepare failed: ${it.message}") }
            busyId = null
        }
    }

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

    LaunchedEffect(ready, resumeTick) {
        if (!ready) return@LaunchedEffect
        val marker = File(dataRoot, "logs/last-crash.json")
        if (!marker.isFile) return@LaunchedEffect
        val parsed = withContext(Dispatchers.IO) {
            runCatching { JSONObject(marker.readText()) }.getOrNull()
        } ?: return@LaunchedEffect
        val instId = parsed.optString("instance_id")
        val exitCode = parsed.optInt("exit_code", -1)
        val badJava = if (instId.isNotBlank()) {
            (McwNative.callAsync("read_instance_log", JSONObject().put("instance_id", instId))
                .getOrNull() as? JSONObject)
                ?.optBoolean("unsupported_class_version", false) == true
        } else {
            false
        }
        crashSummary = CrashSummary(instId, exitCode, badJava)
    }

    val activeAccountName = accounts.firstOrNull { it.optBoolean("active", false) }?.optString("username")
        ?: accounts.firstOrNull()?.optString("username")
        ?: "Player"

    val navIcon: (AppTab) -> androidx.compose.ui.graphics.vector.ImageVector = { entry ->
        when (entry) {
            AppTab.Instances -> Icons.Default.PlayArrow
            AppTab.Modpacks -> Icons.Default.Extension
            AppTab.Logs -> Icons.Default.Description
            AppTab.Runtime -> Icons.Default.Memory
        }
    }

    CompositionLocalProvider(LocalMcwResources provides localizedResources) {
        BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
            val useRail = maxWidth >= 600.dp
            Scaffold(
                containerColor = McwCanvas,
                topBar = {
                    TopAppBar(
                        colors = TopAppBarDefaults.topAppBarColors(containerColor = McwSurface),
                        title = {
                            Text(
                                tr(R.string.app_name),
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        },
                    actions = {
                        IconButton(
                            onClick = {
                                scope.launch {
                                    val report = withContext(Dispatchers.IO) {
                                        collectLauncherLog(context, dataRoot, systemInfo, statusHistory)
                                    }
                                    val lines = copyToClipboard(context, "MCW Launcher Log", report)
                                    pushStatus("Copied launcher log ($lines lines)")
                                }
                            },
                        ) {
                            Icon(Icons.Default.ContentCopy, contentDescription = "Copy app log")
                        }
                        Surface(
                            onClick = { showAccountSheet = true },
                            color = McwElevated,
                            shape = RoundedCornerShape(20.dp),
                            modifier = Modifier.padding(end = 10.dp),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Icon(
                                    Icons.Default.AccountCircle,
                                    contentDescription = "Accounts",
                                    tint = McwAccent,
                                    modifier = Modifier.size(18.dp),
                                )
                                Text(
                                    activeAccountName,
                                    style = MaterialTheme.typography.labelLarge,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    },
                )
            },
            bottomBar = {
                if (!useRail) {
                    NavigationBar(containerColor = McwSurface) {
                        AppTab.entries.forEach { entry ->
                            val tabLabel = tr(entry.labelRes)
                            NavigationBarItem(
                                selected = tab == entry,
                                onClick = {
                                    tab = entry
                                    if (entry != AppTab.Instances) detailInstanceId = null
                                },
                                icon = { Icon(navIcon(entry), contentDescription = tabLabel) },
                                label = { Text(tabLabel) },
                            )
                        }
                    }
                }
            },
        ) { padding ->
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(padding),
            ) {
                if (useRail) {
                    NavigationRail(
                        containerColor = McwSurface,
                        modifier = Modifier.fillMaxHeight(),
                    ) {
                        AppTab.entries.forEach { entry ->
                            val tabLabel = tr(entry.labelRes)
                            NavigationRailItem(
                                selected = tab == entry,
                                onClick = {
                                    tab = entry
                                    if (entry != AppTab.Instances) detailInstanceId = null
                                },
                                icon = { Icon(navIcon(entry), contentDescription = tabLabel) },
                                label = { Text(tabLabel) },
                            )
                        }
                    }
                }

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (status.isNotBlank()) {
                        Surface(
                            color = McwElevated,
                            shape = RoundedCornerShape(8.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                status,
                                style = MaterialTheme.typography.bodySmall,
                                color = McwTextMuted,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                            )
                        }
                    }
                    if (!ready) {
                        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Text(tr(R.string.status_starting), color = McwTextMuted)
                        }
                    } else {
                        when (tab) {
                            AppTab.Instances -> {
                                val detailInst = detailInstanceId?.let { target ->
                                    instances.firstOrNull { it.optString("instance_id") == target }
                                }
                                if (detailInst != null) {
                                    InstanceDetailScreen(
                                        dataRoot = dataRoot,
                                        instance = detailInst,
                                        busyId = busyId,
                                        progressMsg = progressMsg,
                                        progressFrac = progressFrac,
                                        onBack = { detailInstanceId = null },
                                        onPlay = { playInstance(it) },
                                        onPrepare = { instId, latest -> prepareInstance(instId, latest) },
                                        onRefresh = { scope.launch { refreshCore() } },
                                        onInstanceChanged = { nextId ->
                                            selectedInstanceId = nextId
                                            detailInstanceId = nextId
                                        },
                                        onDeleted = { detailInstanceId = null },
                                        onStatus = pushStatus,
                                    )
                                } else {
                                    InstancesScreen(
                                        instances = instances,
                                        busyId = busyId,
                                        progressMsg = progressMsg,
                                        progressFrac = progressFrac,
                                        onOpenInstance = {
                                            selectedInstanceId = it
                                            detailInstanceId = it
                                        },
                                        onPlayInstance = { playInstance(it) },
                                        onBrowseModpacks = { tab = AppTab.Modpacks },
                                        onStatus = pushStatus,
                                        onRefresh = { scope.launch { refreshCore() } },
                                    )
                                }
                            }
                            AppTab.Modpacks -> ModpacksScreen(
                                onStatus = pushStatus,
                                onInstalled = { instId ->
                                    selectedInstanceId = instId
                                    detailInstanceId = instId
                                    tab = AppTab.Instances
                                    scope.launch { refreshCore() }
                                },
                            )
                            AppTab.Logs -> LogsScreen(
                                dataRoot = dataRoot,
                                instances = instances,
                                selectedId = selectedInstanceId,
                                systemInfo = systemInfo,
                                statusHistory = statusHistory,
                                onSelect = { selectedInstanceId = it },
                                onClearStatusHistory = { statusHistory = emptyList() },
                                onStatus = pushStatus,
                            )
                            AppTab.Runtime -> RuntimeScreen(
                                dataRoot = dataRoot,
                                systemInfo = systemInfo,
                                langPref = langPref,
                                onLanguageChange = { next ->
                                    langPref = next
                                    saveLanguagePref(dataRoot, next)
                                },
                                onStatus = pushStatus,
                            )
                        }
                    }
                }
            }
        }
    }
    }

    if (showAccountSheet) {
        AccountSheet(
            accounts = accounts,
            onDismiss = { showAccountSheet = false },
            onStatus = pushStatus,
            onRefresh = { scope.launch { refreshCore() } },
        )
    }

    crashSummary?.let { crash ->
        val dismissCrash = {
            File(dataRoot, "logs/last-crash.json").delete()
            crashSummary = null
        }
        val instLabel = crash.instanceId.ifBlank { "Minecraft" }
        val javaHint = if (crash.badJava) {
            "\n\nDetected UnsupportedClassVersionError — try Re-prepare with Latest JRE (25) in Instance Settings."
        } else {
            ""
        }
        AlertDialog(
            onDismissRequest = dismissCrash,
            containerColor = McwSurface,
            title = { Text("$instLabel exited unexpectedly (code ${crash.exitCode})") },
            text = { Text("The game process stopped with exit code ${crash.exitCode}.$javaHint") },
            confirmButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TextButton(
                        onClick = {
                            if (crash.instanceId.isNotBlank()) selectedInstanceId = crash.instanceId
                            tab = AppTab.Logs
                            dismissCrash()
                        },
                    ) { Text("Open Logs") }
                    Button(
                        onClick = {
                            scope.launch {
                                val text = withContext(Dispatchers.IO) {
                                    if (crash.instanceId.isNotBlank()) {
                                        collectInstanceLog(dataRoot, crash.instanceId)
                                    } else {
                                        collectLauncherLog(context, dataRoot, systemInfo, statusHistory)
                                    }
                                }
                                val lines = copyToClipboard(context, "MCW Crash Log", text)
                                pushStatus("Copied crash log ($lines lines)")
                                dismissCrash()
                            }
                        },
                    ) { Text("Copy Log") }
                }
            },
            dismissButton = { TextButton(onClick = dismissCrash) { Text("Dismiss") } },
        )
    }
}
