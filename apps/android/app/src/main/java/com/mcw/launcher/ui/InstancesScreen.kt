package com.mcw.launcher.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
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
import com.mcw.launcher.R
import com.mcw.launcher.core.McwNative
import com.mcw.launcher.ui.theme.McwAccent
import com.mcw.launcher.ui.theme.McwCard
import com.mcw.launcher.ui.theme.McwElevated
import com.mcw.launcher.ui.theme.McwFocus
import com.mcw.launcher.ui.theme.McwSurface
import com.mcw.launcher.ui.theme.McwTextMuted
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

@Composable
internal fun InstancesScreen(
    instances: List<JSONObject>,
    busyId: String?,
    progressMsg: String,
    progressFrac: Float,
    onOpenInstance: (String) -> Unit,
    onPlayInstance: (String) -> Unit,
    onBrowseModpacks: () -> Unit,
    onStatus: (String) -> Unit,
    onRefresh: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var showCreate by remember { mutableStateOf(false) }
    var importingPack by remember { mutableStateOf(false) }

    val packPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        importingPack = true
        onStatus("Importing modpack archive...")
        scope.launch {
            runCatching {
                val staged = withContext(Dispatchers.IO) { copyUriToCache(context, uri, prefix = "pack-") }
                try {
                    McwNative.callAsync(
                        "import_local_modpack",
                        JSONObject().put("path", staged.absolutePath),
                    ).getOrThrow()
                } finally {
                    staged.delete()
                }
            }.onSuccess { data ->
                val instId = (data as? JSONObject)?.optString("instance_id").orEmpty()
                onRefresh()
                if (instId.isNotBlank()) {
                    onStatus("Imported $instId")
                    onOpenInstance(instId)
                } else {
                    onStatus("Imported modpack")
                }
            }.onFailure { onStatus("Import failed: ${it.message}") }
            importingPack = false
        }
    }

    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "${tr(R.string.nav_instances)} (${instances.size})",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(
                    enabled = !importingPack && busyId == null,
                    onClick = { packPicker.launch(arrayOf("*/*")) },
                    modifier = Modifier.height(44.dp),
                ) {
                    Text(if (importingPack) "Importing..." else "+ ${tr(R.string.action_import)}")
                }
                Button(
                    onClick = { showCreate = true },
                    modifier = Modifier.height(44.dp),
                ) {
                    Icon(Icons.Default.Add, contentDescription = null)
                    Text(" ${tr(R.string.action_new)}")
                }
            }
        }

        if (busyId != null) {
            McwCard(borderColor = McwAccent, containerColor = McwElevated) {
                Text(progressMsg, style = MaterialTheme.typography.bodySmall)
                Spacer(Modifier.height(6.dp))
                LinearProgressIndicator(
                    progress = { progressFrac },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        if (instances.isEmpty()) {
            McwCard {
                Text("No instances yet", fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.height(4.dp))
                Text(
                    "Create a Vanilla/Fabric/Quilt instance or install a modpack from Modrinth or CurseForge.",
                    style = MaterialTheme.typography.bodySmall,
                    color = McwTextMuted,
                )
                Spacer(Modifier.height(10.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        onClick = { showCreate = true },
                        modifier = Modifier.height(48.dp),
                    ) { Text("+ Create") }
                    TextButton(
                        onClick = onBrowseModpacks,
                        modifier = Modifier.height(48.dp),
                    ) { Text("Browse Modpacks") }
                }
            }
        } else {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(instances, key = { it.optString("instance_id") }) { inst ->
                    val id = inst.optString("instance_id")
                    val name = inst.optString("name", id)
                    val version = inst.optString("version_id")
                    val loader = inst.optJSONObject("mod_loader")?.optString("name", "vanilla") ?: "vanilla"
                    McwCard(onClick = { onOpenInstance(id) }) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(
                                modifier = Modifier.weight(1f).padding(end = 12.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    name,
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    McwBadge(version, color = McwFocus)
                                    McwBadge(loader)
                                }
                            }
                            Button(
                                enabled = busyId == null,
                                onClick = { onPlayInstance(id) },
                                modifier = Modifier.height(48.dp),
                            ) {
                                Icon(Icons.Default.PlayArrow, contentDescription = null)
                                Text(tr(R.string.action_play))
                            }
                        }
                    }
                }
            }
        }
    }

    if (showCreate) {
        var name by remember { mutableStateOf("") }
        var loader by remember { mutableStateOf("vanilla") }
        var selectedVer by remember { mutableStateOf("1.21.4") }

        LaunchedEffect(Unit) {
            McwNative.callAsync("list_versions", JSONObject().put("limit", 15)).onSuccess { data ->
                val list = (data as? JSONArray)?.toObjectList()?.map { it.optString("id") }.orEmpty()
                if (list.isNotEmpty()) {
                    selectedVer = list.firstOrNull { it.startsWith("1.21") } ?: "1.21.4"
                }
            }
        }

        AlertDialog(
            onDismissRequest = { showCreate = false },
            containerColor = McwSurface,
            title = { Text("Create Instance") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = name,
                        onValueChange = { name = it },
                        label = { Text("Instance name") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = selectedVer,
                        onValueChange = { selectedVer = it },
                        label = { Text("MC version (Alpha/Beta: 1.21.x GLFW)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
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
                Button(
                    enabled = name.isNotBlank() && selectedVer.isNotBlank(),
                    onClick = {
                        scope.launch {
                            val payload = JSONObject()
                                .put("name", name.trim())
                                .put("version_id", selectedVer.trim())
                                .put("loader", loader)
                                .put("loader_version", if (loader == "vanilla") "-1" else "latest")
                            McwNative.callAsync("create_instance", payload)
                                .onSuccess {
                                    showCreate = false
                                    onStatus("Created ${name.trim()}")
                                    onRefresh()
                                }
                                .onFailure { onStatus(it.message ?: "Create failed") }
                        }
                    },
                ) { Text("Create") }
            },
            dismissButton = { TextButton(onClick = { showCreate = false }) { Text("Cancel") } },
        )
    }
}
