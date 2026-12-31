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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mcw.launcher.R
import com.mcw.launcher.core.collectInstanceLog
import com.mcw.launcher.core.collectLauncherLog
import com.mcw.launcher.core.copyToClipboard
import com.mcw.launcher.ui.theme.McwBorder
import com.mcw.launcher.ui.theme.McwCanvas
import com.mcw.launcher.ui.theme.McwJetBrainsMono
import com.mcw.launcher.ui.theme.McwText
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File

@Composable
internal fun LogsScreen(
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
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            FilterChip(
                selected = showAppLog,
                onClick = { showAppLog = true },
                label = { Text(tr(R.string.label_app_log)) },
            )
            FilterChip(
                selected = !showAppLog,
                onClick = { showAppLog = false },
                label = { Text(tr(R.string.label_instance_log)) },
            )
            Spacer(modifier = Modifier.padding(horizontal = 4.dp))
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
            OutlinedButton(
                onClick = { scope.launch { reload() } },
                modifier = Modifier.height(44.dp),
            ) { Text(tr(R.string.action_refresh)) }
            Button(
                onClick = {
                    val lines = copyToClipboard(
                        context,
                        if (showAppLog) "MCW Launcher Log" else "MCW Instance Log",
                        fullText,
                    )
                    onStatus("Copied $lines lines")
                },
                modifier = Modifier.height(44.dp),
            ) { Text(tr(R.string.action_copy)) }
            OutlinedButton(
                onClick = {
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
                },
                modifier = Modifier.height(44.dp),
            ) { Text("Clear") }
        }

        SelectionContainer(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .background(McwCanvas, RoundedCornerShape(10.dp))
                .border(1.dp, McwBorder, RoundedCornerShape(10.dp))
                .padding(12.dp)
                .verticalScroll(rememberScrollState()),
        ) {
            Text(
                text = displayText,
                color = McwText,
                fontSize = 11.sp,
                lineHeight = 16.sp,
                fontFamily = McwJetBrainsMono,
            )
        }
    }
}
