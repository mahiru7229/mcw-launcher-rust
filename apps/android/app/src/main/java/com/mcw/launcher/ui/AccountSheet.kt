package com.mcw.launcher.ui

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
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
import com.mcw.launcher.core.McwNative
import com.mcw.launcher.ui.theme.McwAccent
import com.mcw.launcher.ui.theme.McwCard
import com.mcw.launcher.ui.theme.McwDanger
import com.mcw.launcher.ui.theme.McwElevated
import com.mcw.launcher.ui.theme.McwFocus
import com.mcw.launcher.ui.theme.McwJetBrainsMono
import com.mcw.launcher.ui.theme.McwSurface
import com.mcw.launcher.ui.theme.McwTextMuted
import kotlinx.coroutines.launch
import org.json.JSONObject

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun AccountSheet(
    accounts: List<JSONObject>,
    onDismiss: () -> Unit,
    onStatus: (String) -> Unit,
    onRefresh: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var showOffline by remember { mutableStateOf(false) }
    var deviceCodeInfo by remember { mutableStateOf<JSONObject?>(null) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = McwSurface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                "Accounts",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    onClick = { showOffline = true },
                    modifier = Modifier.weight(1f).height(48.dp),
                ) { Text("+ Offline") }
                OutlinedButton(
                    onClick = {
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
                    },
                    modifier = Modifier.weight(1f).height(48.dp),
                ) { Text("+ Microsoft") }
            }

            deviceCodeInfo?.let { info ->
                McwCard(borderColor = McwAccent, containerColor = McwElevated) {
                    Text(
                        "Enter code at ${info.optString("verification_uri")}",
                        style = MaterialTheme.typography.bodySmall,
                        color = McwTextMuted,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        info.optString("user_code"),
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.Bold,
                        fontFamily = McwJetBrainsMono,
                        color = McwFocus,
                    )
                    Text("Waiting for approval...", style = MaterialTheme.typography.bodySmall)
                }
            }

            if (accounts.isEmpty()) {
                Text(
                    "No accounts yet. Add an Offline or Microsoft account.",
                    style = MaterialTheme.typography.bodySmall,
                    color = McwTextMuted,
                )
            } else {
                LazyColumn(
                    modifier = Modifier.heightIn(max = 320.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(accounts, key = { it.optString("uuid") }) { acc ->
                        val uuid = acc.optString("uuid")
                        val active = acc.optBoolean("active", false)
                        McwCard(borderColor = if (active) McwAccent else com.mcw.launcher.ui.theme.McwBorder) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(acc.optString("username"), fontWeight = FontWeight.SemiBold)
                                    Text(
                                        "${acc.optString("account_type")}${if (active) " • active" else ""}",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = if (active) McwFocus else McwTextMuted,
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
                                }) { Text("Remove", color = McwDanger) }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showOffline) {
        var username by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { showOffline = false },
            containerColor = McwSurface,
            title = { Text("Add Offline Account") },
            text = {
                OutlinedTextField(
                    value = username,
                    onValueChange = { username = it },
                    label = { Text("Username") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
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
