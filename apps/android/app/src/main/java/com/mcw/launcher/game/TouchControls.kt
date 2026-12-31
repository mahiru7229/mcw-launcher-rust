package com.mcw.launcher.game

import android.app.ActivityManager
import android.content.Context
import android.os.Build
import android.os.Debug
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlin.math.roundToInt

enum class InventoryTouchMode(val badge: String) {
    PICK_PLACE("1x"),
    SINGLE_SPLIT("+1"),
    QUICK_MOVE("⚡"),
}

enum class MoveControlStyle(val label: String) {
    DPAD("D-Pad"),
    JOYSTICK("Joy"),
}

enum class HudGroup(val label: String) {
    MOVE("Move"),
    ACTION("Actions"),
    HOTBAR("Hotbar"),
    INV("Inv"),
    DEBUG("Debug"),
}

const val MCW_RUNTIME_ACCESS_TOKEN_PLACEHOLDER = "\${MCW_RUNTIME_ACCESS_TOKEN}"

fun mapSurfaceToFramebuffer(
    touchX: Float,
    touchY: Float,
    viewW: Int,
    viewH: Int,
    fbW: Int,
    fbH: Int,
): Pair<Double, Double> {
    if (viewW <= 0 || viewH <= 0 || fbW <= 0 || fbH <= 0) {
        return touchX.toDouble() to touchY.toDouble()
    }
    val x = (touchX.toDouble() / viewW.toDouble() * fbW.toDouble()).coerceIn(0.0, fbW.toDouble())
    val y = (touchY.toDouble() / viewH.toDouble() * fbH.toDouble()).coerceIn(0.0, fbH.toDouble())
    return x to y
}

fun applyLiveAuthToken(plan: JSONObject, auth: JSONObject?): JSONObject {
    if (auth == null) return plan
    val copy = JSONObject(plan.toString())
    val token = auth.optString("access_token")
    val playerName = auth.optString("player_name")
    val uuid = auth.optString("uuid")
    val xuid = auth.optString("xuid")
    val userType = auth.optString("user_type")

    val origArgs = copy.optJSONArray("game_args") ?: JSONArray()
    val updated = JSONArray()
    var i = 0
    while (i < origArgs.length()) {
        val cur = origArgs.optString(i)
        if (cur == "--accessToken" && i + 1 < origArgs.length() && token.isNotBlank()) {
            updated.put(cur)
            updated.put(token)
            i += 2
            continue
        }
        if (cur == "--username" && i + 1 < origArgs.length() && playerName.isNotBlank()) {
            updated.put(cur)
            updated.put(playerName)
            i += 2
            continue
        }
        if (cur == "--uuid" && i + 1 < origArgs.length() && uuid.isNotBlank()) {
            updated.put(cur)
            updated.put(uuid)
            i += 2
            continue
        }
        if (cur == "--xuid" && i + 1 < origArgs.length() && xuid.isNotBlank()) {
            updated.put(cur)
            updated.put(xuid)
            i += 2
            continue
        }
        if (cur == "--userType" && i + 1 < origArgs.length() && userType.isNotBlank()) {
            updated.put(cur)
            updated.put(userType)
            i += 2
            continue
        }
        updated.put(cur.replace(MCW_RUNTIME_ACCESS_TOKEN_PLACEHOLDER, token))
        i++
    }
    copy.put("game_args", updated)
    return copy
}

private fun sendTapKey(keyCode: Int) {
    McwGameHost.nativePushKey(keyCode, 1)
    McwGameHost.nativePushKey(keyCode, 0)
}

private fun sendTapMouse(button: Int) {
    McwGameHost.nativePushMouseButton(button, 1)
    McwGameHost.nativePushMouseButton(button, 0)
}

private fun HudLayoutConfig.posOf(group: HudGroup): HudControlPos = when (group) {
    HudGroup.MOVE -> movePad
    HudGroup.ACTION -> actionPad
    HudGroup.HOTBAR -> hotbar
    HudGroup.INV -> invStrip
    HudGroup.DEBUG -> debugHud
}

private fun HudLayoutConfig.withPos(group: HudGroup, pos: HudControlPos): HudLayoutConfig =
    when (group) {
        HudGroup.MOVE -> copy(movePad = pos.clamped())
        HudGroup.ACTION -> copy(actionPad = pos.clamped())
        HudGroup.HOTBAR -> copy(hotbar = pos.clamped())
        HudGroup.INV -> copy(invStrip = pos.clamped())
        HudGroup.DEBUG -> copy(debugHud = pos.clamped())
    }

@Composable
fun BedrockTouchHud(
    dataRoot: String,
    cursorGrabbed: Boolean,
    fbWidth: Int,
    fbHeight: Int,
    refreshHz: Int,
    showLogs: Boolean,
    onToggleLogs: () -> Unit,
    onCopyLog: () -> Unit,
    onStopGame: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    var moveStyle by remember { mutableStateOf(MoveControlStyle.DPAD) }
    var invMode by remember { mutableStateOf(InventoryTouchMode.PICK_PLACE) }
    var sneakLocked by remember { mutableStateOf(false) }
    var showKeyboard by remember { mutableStateOf(false) }
    var editMode by remember { mutableStateOf(false) }
    var confirmStop by remember { mutableStateOf(false) }
    var selectedGroup by remember { mutableStateOf(HudGroup.MOVE) }
    var showDebugPanel by remember { mutableStateOf(false) }

    var hudLayout by remember(dataRoot) { mutableStateOf(loadHudLayout(dataRoot)) }
    var debugConfig by remember(dataRoot) { mutableStateOf(loadDebugConfig(dataRoot)) }
    val gameplayConfig = remember(dataRoot) { loadTouchGameplayConfig(dataRoot) }

    var viewSize by remember { mutableStateOf(IntSize(1280, 720)) }
    var cursorX by remember { mutableDoubleStateOf(640.0) }
    var cursorY by remember { mutableDoubleStateOf(360.0) }
    var pointerScreenX by remember { mutableFloatStateOf(-1f) }
    var pointerScreenY by remember { mutableFloatStateOf(-1f) }

    var liveFps by remember { mutableIntStateOf(0) }
    var liveRam by remember { mutableStateOf("") }
    var liveGpu by remember { mutableStateOf("") }

    LaunchedEffect(debugConfig.enabled) {
        if (!debugConfig.enabled) return@LaunchedEffect
        val am = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        while (debugConfig.enabled) {
            liveFps = runCatching { McwGameHost.nativeGetFps() }.getOrDefault(0)
            val mi = ActivityManager.MemoryInfo()
            am.getMemoryInfo(mi)
            val availMb = mi.availMem / (1024 * 1024)
            val totalMb = mi.totalMem / (1024 * 1024)
            val pssMb = Debug.getPss() / 1024
            liveRam = "App ${pssMb}MB | Sys ${availMb}/${totalMb}MB"
            liveGpu = runCatching { McwGameHost.nativeGetGlInfo() }.getOrDefault("OpenGL ES 3.2")
            delay(500)
        }
    }

    fun sendMenuTap(fx: Double, fy: Double, button: Int, withShift: Boolean = false, doubleTap: Boolean = false) {
        scope.launch {
            McwGameHost.nativePushCursorPos(fx, fy)
            if (withShift) McwGameHost.nativePushKey(GameActivity.KEY_LEFT_SHIFT, 1)
            McwGameHost.nativePushMouseButton(button, 1)
            delay(35)
            McwGameHost.nativePushMouseButton(button, 0)
            if (doubleTap) {
                delay(40)
                McwGameHost.nativePushMouseButton(button, 1)
                delay(35)
                McwGameHost.nativePushMouseButton(button, 0)
            }
            if (withShift) McwGameHost.nativePushKey(GameActivity.KEY_LEFT_SHIFT, 0)
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .onSizeChanged { viewSize = it },
    ) {
        if (!editMode) {
            if (cursorGrabbed) {
                // Mode A: Gameplay canvas — drag to look, short tap = place/use, long-press = mine/break.
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(Unit) {
                            awaitEachGesture {
                                val down = awaitFirstDown(requireUnconsumed = false)
                                var moved = false
                                var holdingMine = false
                                val mineJob: Job = scope.launch {
                                    delay(260)
                                    if (!moved) {
                                        holdingMine = true
                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                        McwGameHost.nativePushMouseButton(0, 1)
                                    }
                                }
                                var lastPos = down.position
                                while (true) {
                                    val event = awaitPointerEvent()
                                    val change = event.changes.firstOrNull { it.id == down.id } ?: break
                                    if (!change.pressed) break
                                    val dx = change.position.x - lastPos.x
                                    val dy = change.position.y - lastPos.y
                                    lastPos = change.position
                                    if (hypot(dx, dy) > 2f) {
                                        moved = true
                                        val sens = gameplayConfig.lookSensitivity.toDouble()
                                        cursorX += dx * sens
                                        cursorY += dy * sens
                                        McwGameHost.nativePushCursorPos(cursorX, cursorY)
                                    }
                                }
                                mineJob.cancel()
                                if (holdingMine) {
                                    McwGameHost.nativePushMouseButton(0, 0)
                                } else if (!moved) {
                                    sendTapMouse(1)
                                }
                            }
                        },
                )
            } else {
                // Mode B: Menu / Inventory / Crafting — exact cursor sync before every click.
                var lastTapMs by remember { mutableStateOf(0L) }
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(invMode, viewSize, fbWidth, fbHeight) {
                            awaitEachGesture {
                                val down = awaitFirstDown(requireUnconsumed = false)
                                var lastTouchX = down.position.x
                                var lastTouchY = down.position.y
                                pointerScreenX = lastTouchX
                                pointerScreenY = lastTouchY
                                val (sx, sy) = mapSurfaceToFramebuffer(
                                    lastTouchX,
                                    lastTouchY,
                                    viewSize.width,
                                    viewSize.height,
                                    fbWidth,
                                    fbHeight,
                                )
                                McwGameHost.nativePushCursorPos(sx, sy)
                                var dragged = false
                                var longPressed = false
                                var dragBtn = -1

                                val splitJob: Job? = if (invMode == InventoryTouchMode.PICK_PLACE) {
                                    scope.launch {
                                        delay(320)
                                        if (!dragged) {
                                            longPressed = true
                                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                            val (lx, ly) = mapSurfaceToFramebuffer(
                                                lastTouchX,
                                                lastTouchY,
                                                viewSize.width,
                                                viewSize.height,
                                                fbWidth,
                                                fbHeight,
                                            )
                                            sendMenuTap(lx, ly, 1)
                                        }
                                    }
                                } else {
                                    null
                                }

                                while (true) {
                                    val event = awaitPointerEvent()
                                    val change = event.changes.firstOrNull { it.id == down.id } ?: break
                                    if (!change.pressed) break
                                    lastTouchX = change.position.x
                                    lastTouchY = change.position.y
                                    pointerScreenX = lastTouchX
                                    pointerScreenY = lastTouchY
                                    val (nx, ny) = mapSurfaceToFramebuffer(
                                        lastTouchX,
                                        lastTouchY,
                                        viewSize.width,
                                        viewSize.height,
                                        fbWidth,
                                        fbHeight,
                                    )
                                    val dist = hypot(
                                        lastTouchX - down.position.x,
                                        lastTouchY - down.position.y,
                                    )
                                    if (dist > 10f && !longPressed) {
                                        if (!dragged) {
                                            dragged = true
                                            splitJob?.cancel()
                                            dragBtn = if (invMode == InventoryTouchMode.SINGLE_SPLIT) 1 else 0
                                            McwGameHost.nativePushCursorPos(nx, ny)
                                            McwGameHost.nativePushMouseButton(dragBtn, 1)
                                        } else {
                                            McwGameHost.nativePushCursorPos(nx, ny)
                                        }
                                    } else {
                                        McwGameHost.nativePushCursorPos(nx, ny)
                                    }
                                }

                                splitJob?.cancel()
                                val (fx, fy) = mapSurfaceToFramebuffer(
                                    lastTouchX,
                                    lastTouchY,
                                    viewSize.width,
                                    viewSize.height,
                                    fbWidth,
                                    fbHeight,
                                )
                                if (dragged && dragBtn >= 0) {
                                    McwGameHost.nativePushCursorPos(fx, fy)
                                    McwGameHost.nativePushMouseButton(dragBtn, 0)
                                } else if (!longPressed) {
                                    when (invMode) {
                                        InventoryTouchMode.PICK_PLACE -> {
                                            val now = System.currentTimeMillis()
                                            val isDouble = now - lastTapMs < 260
                                            lastTapMs = now
                                            sendMenuTap(fx, fy, 0, doubleTap = isDouble)
                                        }
                                        InventoryTouchMode.SINGLE_SPLIT -> sendMenuTap(fx, fy, 1)
                                        InventoryTouchMode.QUICK_MOVE -> sendMenuTap(fx, fy, 0, withShift = true)
                                    }
                                }
                            }
                        },
                )

                // Subtle non-blocking pointer dot so exact menu/inventory touch coordinates are visible.
                if (pointerScreenX >= 0f && pointerScreenY >= 0f) {
                    val dotHalfPx = with(LocalDensity.current) { 6.dp.toPx() }
                    Box(
                        modifier = Modifier
                            .offset {
                                IntOffset(
                                    (pointerScreenX - dotHalfPx).roundToInt(),
                                    (pointerScreenY - dotHalfPx).roundToInt(),
                                )
                            }
                            .size(12.dp)
                            .background(Color(0x66FFFFFF), CircleShape)
                            .border(1.dp, Color(0xAA10B981), CircleShape),
                    )
                }
            }
        }

        // Top compact Bedrock utility bar.
        Row(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .padding(top = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            HudPill("ESC") { sendTapKey(GameActivity.KEY_ESC) }
            HudPill("Chat") {
                sendTapKey(GameActivity.KEY_T)
                showKeyboard = true
            }
            HudPill("F5") { sendTapKey(GameActivity.KEY_F5) }
            HudPill("F3") { sendTapKey(GameActivity.KEY_F3) }
            if (cursorGrabbed) {
                HudPill(moveStyle.label) {
                    moveStyle = if (moveStyle == MoveControlStyle.DPAD) {
                        MoveControlStyle.JOYSTICK
                    } else {
                        MoveControlStyle.DPAD
                    }
                }
            }
            HudPill(if (editMode) "Done" else "Edit") {
                editMode = !editMode
                if (!editMode) saveHudLayout(dataRoot, hudLayout)
            }
            HudPill("Debug") { showDebugPanel = !showDebugPanel }
            HudPill(if (showLogs) "Hide" else "Logs", onClick = onToggleLogs)
            HudPill("Copy", onClick = onCopyLog)
            Button(
                onClick = { confirmStop = true },
                colors = ButtonDefaults.buttonColors(containerColor = Color(0xB3DC2626)),
                modifier = Modifier.height(32.dp),
            ) { Text("Stop", fontSize = 11.sp) }
        }

        if (confirmStop) {
            AlertDialog(
                onDismissRequest = { confirmStop = false },
                containerColor = Color(0xFF181B21),
                title = { Text("Force-stop Minecraft?", color = Color.White) },
                text = {
                    Text(
                        "Unsaved world chunks may be lost. Use ESC → Save and Quit whenever possible.",
                        color = Color(0xFFD1D5DB),
                    )
                },
                confirmButton = {
                    Button(
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFFDC2626)),
                        onClick = {
                            confirmStop = false
                            onStopGame()
                        },
                    ) { Text("Force Stop") }
                },
                dismissButton = {
                    TextButton(onClick = { confirmStop = false }) { Text("Cancel") }
                },
            )
        }

        // Move pad (visible in gameplay or Edit HUD mode).
        if (cursorGrabbed || editMode) {
            DraggableHudGroup(
                group = HudGroup.MOVE,
                pos = hudLayout.movePad,
                viewSize = viewSize,
                editMode = editMode,
                selected = selectedGroup == HudGroup.MOVE,
                onSelect = { selectedGroup = HudGroup.MOVE },
                onMove = { next -> hudLayout = hudLayout.withPos(HudGroup.MOVE, next) },
            ) {
                if (moveStyle == MoveControlStyle.DPAD) {
                    BedrockDPad(
                        sneakLocked = sneakLocked,
                        onToggleSneak = {
                            sneakLocked = !sneakLocked
                            McwGameHost.nativePushKey(
                                GameActivity.KEY_LEFT_SHIFT,
                                if (sneakLocked) 1 else 0,
                            )
                        },
                    )
                } else {
                    BedrockJoystick()
                }
            }

            DraggableHudGroup(
                group = HudGroup.ACTION,
                pos = hudLayout.actionPad,
                viewSize = viewSize,
                editMode = editMode,
                selected = selectedGroup == HudGroup.ACTION,
                onSelect = { selectedGroup = HudGroup.ACTION },
                onMove = { next -> hudLayout = hudLayout.withPos(HudGroup.ACTION, next) },
            ) {
                Column(
                    horizontalAlignment = Alignment.End,
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        MouseHoldPad("ATK", 0)
                        MouseHoldPad("USE", 1)
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        KeyHoldPad("Inv", GameActivity.KEY_E, w = 52)
                        KeyHoldPad("Jump", GameActivity.KEY_SPACE, w = 78)
                    }
                }
            }

            // Hotbar 1-9 shown only in gameplay or Edit HUD mode so it never blocks menu buttons.
            DraggableHudGroup(
                group = HudGroup.HOTBAR,
                pos = hudLayout.hotbar,
                viewSize = viewSize,
                editMode = editMode,
                selected = selectedGroup == HudGroup.HOTBAR,
                onSelect = { selectedGroup = HudGroup.HOTBAR },
                onMove = { next -> hudLayout = hudLayout.withPos(HudGroup.HOTBAR, next) },
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                    for (slot in 1..9) {
                        KeyHoldPad(slot.toString(), 48 + slot, w = 32, h = 30)
                    }
                }
            }
        }

        // Inventory / Crafting strip (visible on menus/inventory or Edit HUD mode).
        if (!cursorGrabbed || editMode) {
            DraggableHudGroup(
                group = HudGroup.INV,
                pos = hudLayout.invStrip,
                viewSize = viewSize,
                editMode = editMode,
                selected = selectedGroup == HudGroup.INV,
                onSelect = { selectedGroup = HudGroup.INV },
                onMove = { next -> hudLayout = hudLayout.withPos(HudGroup.INV, next) },
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    InventoryTouchMode.entries.forEach { mode ->
                        Surface(
                            color = if (invMode == mode) Color(0xDD10B981) else Color(0x99111827),
                            shape = RoundedCornerShape(8.dp),
                            modifier = Modifier
                                .size(56.dp, 40.dp)
                                .pointerInput(mode) {
                                    detectTapGestures { invMode = mode }
                                },
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text(mode.badge, color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                    HudPill("Drop") { sendTapKey(GameActivity.KEY_Q) }
                    HudPill("All") {
                        McwGameHost.nativePushKey(GameActivity.KEY_LEFT_CTRL, 1)
                        sendTapKey(GameActivity.KEY_Q)
                        McwGameHost.nativePushKey(GameActivity.KEY_LEFT_CTRL, 0)
                    }
                    HudPill("⌨") { showKeyboard = !showKeyboard }
                }
            }
        }

        // Edit HUD floating toolbar.
        if (editMode) {
            val selPos = hudLayout.posOf(selectedGroup)
            Surface(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 44.dp),
                color = Color(0xE60F172A),
                shape = RoundedCornerShape(10.dp),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        "${selectedGroup.label} (${"%.1f".format(selPos.scale)}x)",
                        color = Color(0xFF34D399),
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    HudPill("-") {
                        hudLayout = hudLayout.withPos(selectedGroup, selPos.copy(scale = selPos.scale - 0.1f))
                    }
                    HudPill("+") {
                        hudLayout = hudLayout.withPos(selectedGroup, selPos.copy(scale = selPos.scale + 0.1f))
                    }
                    HudPill("Reset") {
                        hudLayout = HudLayoutConfig()
                        saveHudLayout(dataRoot, hudLayout)
                    }
                    HudPill("Save") {
                        saveHudLayout(dataRoot, hudLayout)
                        editMode = false
                    }
                }
            }
        }

        // Draggable/scalable Debug Overlay telemetry box (visible when enabled or in Edit HUD mode).
        if (debugConfig.enabled || editMode) {
            val metrics = buildList {
                if (debugConfig.showFps) add("FPS: $liveFps" to Color(0xFF34D399))
                if (debugConfig.showRam) add("RAM: ${liveRam.ifBlank { "--" }}" to Color.White)
                if (debugConfig.showDisplay) {
                    add(
                        "DSP: ${fbWidth}x${fbHeight}@${refreshHz}Hz • ${if (cursorGrabbed) "Game" else "Menu"}" to Color.White,
                    )
                }
                if (debugConfig.showCpu) {
                    val abi = Build.SUPPORTED_ABIS.firstOrNull() ?: "arm64"
                    val cores = Runtime.getRuntime().availableProcessors()
                    add("CPU: $abi • ${cores}c" to Color.White)
                }
                if (debugConfig.showGpu) {
                    add("GPU: ${liveGpu.ifBlank { "OpenGL ES 3.2" }}" to Color(0xFF93C5FD))
                }
                if (isEmpty()) add("Debug HUD" to Color(0xFF9CA3AF))
            }
            DraggableHudGroup(
                group = HudGroup.DEBUG,
                pos = hudLayout.debugHud,
                viewSize = viewSize,
                editMode = editMode,
                selected = selectedGroup == HudGroup.DEBUG,
                onSelect = { selectedGroup = HudGroup.DEBUG },
                onMove = { next -> hudLayout = hudLayout.withPos(HudGroup.DEBUG, next) },
            ) {
                Surface(
                    color = Color(0x990B1120),
                    shape = RoundedCornerShape(6.dp),
                ) {
                    if (debugConfig.horizontal) {
                        Row(
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            metrics.forEach { (text, color) ->
                                Text(text, color = color, fontSize = 10.sp, fontFamily = FontFamily.Monospace, maxLines = 1)
                            }
                        }
                    } else {
                        Column(modifier = Modifier.padding(horizontal = 8.dp, vertical = 5.dp)) {
                            metrics.forEach { (text, color) ->
                                Text(text, color = color, fontSize = 10.sp, fontFamily = FontFamily.Monospace, maxLines = 1)
                            }
                        }
                    }
                }
            }
        }

        // In-game Debug Overlay Settings panel.
        if (showDebugPanel) {
            Surface(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(end = 10.dp, top = 44.dp)
                    .width(230.dp),
                color = Color(0xE60F172A),
                shape = RoundedCornerShape(10.dp),
            ) {
                Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Debug Overlay", color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                        HudPill("✕") { showDebugPanel = false }
                    }
                    fun updateDebug(next: DebugOverlayConfig) {
                        debugConfig = next
                        saveDebugConfig(dataRoot, next)
                    }
                    DebugSwitchRow("Enable HUD", debugConfig.enabled) { updateDebug(debugConfig.copy(enabled = it)) }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Layout", color = Color(0xFFE5E7EB), fontSize = 11.sp)
                        HudPill("Vertical", active = !debugConfig.horizontal) {
                            updateDebug(debugConfig.copy(horizontal = false))
                        }
                        HudPill("Horizontal", active = debugConfig.horizontal) {
                            updateDebug(debugConfig.copy(horizontal = true))
                        }
                    }
                    DebugSwitchRow("FPS", debugConfig.showFps) { updateDebug(debugConfig.copy(showFps = it)) }
                    DebugSwitchRow("RAM", debugConfig.showRam) { updateDebug(debugConfig.copy(showRam = it)) }
                    DebugSwitchRow("DISPLAY", debugConfig.showDisplay) { updateDebug(debugConfig.copy(showDisplay = it)) }
                    DebugSwitchRow("CPU", debugConfig.showCpu) { updateDebug(debugConfig.copy(showCpu = it)) }
                    DebugSwitchRow("GPU", debugConfig.showGpu) { updateDebug(debugConfig.copy(showGpu = it)) }
                    HudPill("Move / Scale HUD") {
                        selectedGroup = HudGroup.DEBUG
                        editMode = true
                        showDebugPanel = false
                    }
                }
            }
        }

        if (showKeyboard) {
            VirtualKeyboardBar(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 46.dp, start = 64.dp, end = 64.dp),
                onClose = { showKeyboard = false },
            )
        }
    }
}

@Composable
private fun DraggableHudGroup(
    group: HudGroup,
    pos: HudControlPos,
    viewSize: IntSize,
    editMode: Boolean,
    selected: Boolean,
    onSelect: () -> Unit,
    onMove: (HudControlPos) -> Unit,
    content: @Composable () -> Unit,
) {
    var boxSize by remember { mutableStateOf(IntSize(100, 100)) }
    val latestPos by rememberUpdatedState(pos)
    val latestOnMove by rememberUpdatedState(onMove)
    val vw = viewSize.width.coerceAtLeast(1)
    val vh = viewSize.height.coerceAtLeast(1)
    val maxX = (vw - boxSize.width).coerceAtLeast(0)
    val maxY = (vh - boxSize.height).coerceAtLeast(0)
    val xPx = (pos.xFrac * vw - boxSize.width / 2f).roundToInt().coerceIn(0, maxX)
    val yPx = (pos.yFrac * vh - boxSize.height / 2f).roundToInt().coerceIn(0, maxY)

    Box(
        modifier = Modifier
            .offset { IntOffset(xPx, yPx) }
            .onSizeChanged { boxSize = it }
            .graphicsLayer {
                scaleX = pos.scale
                scaleY = pos.scale
            }
            .then(
                if (editMode) {
                    Modifier
                        .border(
                            width = 2.dp,
                            color = if (selected) Color(0xFF34D399) else Color(0xAA93C5FD),
                            shape = RoundedCornerShape(8.dp),
                        )
                        .background(Color(0x330F172A), RoundedCornerShape(8.dp))
                        .pointerInput(group, vw, vh) {
                            detectTapGestures { onSelect() }
                        }
                        .pointerInput(group, vw, vh) {
                            detectDragGestures(
                                onDragStart = { onSelect() },
                                onDrag = { change, drag ->
                                    change.consume()
                                    val cur = latestPos
                                    val next = cur.copy(
                                        xFrac = cur.xFrac + drag.x / vw.toFloat(),
                                        yFrac = cur.yFrac + drag.y / vh.toFloat(),
                                    ).clamped()
                                    latestOnMove(next)
                                },
                            )
                        }
                } else {
                    Modifier
                },
            ),
    ) {
        content()
        if (editMode) {
            Text(
                group.label,
                color = if (selected) Color(0xFF34D399) else Color.White,
                fontSize = 9.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .background(Color(0xAA000000), RoundedCornerShape(4.dp))
                    .padding(horizontal = 4.dp, vertical = 1.dp),
            )
        }
    }
}

@Composable
private fun DebugSwitchRow(label: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = Color(0xFFE5E7EB), fontSize = 11.sp)
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun VirtualKeyboardBar(modifier: Modifier = Modifier, onClose: () -> Unit) {
    var text by remember { mutableStateOf("") }
    val focusRequester = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current

    LaunchedEffect(Unit) {
        focusRequester.requestFocus()
        keyboard?.show()
    }

    Surface(
        modifier = modifier.fillMaxWidth(),
        color = Color(0xE6111827),
        shape = RoundedCornerShape(10.dp),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            BasicTextField(
                value = text,
                onValueChange = { next ->
                    if (next.length < text.length) {
                        repeat(text.length - next.length) {
                            sendTapKey(GameActivity.KEY_BACKSPACE)
                        }
                    } else if (next.length > text.length) {
                        val added = next.substring(text.length)
                        var idx = 0
                        while (idx < added.length) {
                            val cp = added.codePointAt(idx)
                            McwGameHost.nativePushChar(cp)
                            idx += Character.charCount(cp)
                        }
                    }
                    text = next
                },
                textStyle = TextStyle(color = Color.White, fontSize = 14.sp),
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                keyboardActions = KeyboardActions(onSend = {
                    sendTapKey(GameActivity.KEY_ENTER)
                    text = ""
                    keyboard?.hide()
                    onClose()
                }),
                modifier = Modifier
                    .weight(1f)
                    .background(Color(0x55374151), RoundedCornerShape(6.dp))
                    .padding(horizontal = 8.dp, vertical = 6.dp)
                    .focusRequester(focusRequester),
            )
            HudPill("Enter") {
                sendTapKey(GameActivity.KEY_ENTER)
                text = ""
                keyboard?.hide()
                onClose()
            }
            HudPill("✕") {
                keyboard?.hide()
                onClose()
            }
        }
    }
}

@Composable
private fun BedrockDPad(sneakLocked: Boolean, onToggleSneak: () -> Unit) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            ComboHoldPad("↖", GameActivity.KEY_W, GameActivity.KEY_A)
            KeyHoldPad("▲", GameActivity.KEY_W)
            ComboHoldPad("↗", GameActivity.KEY_W, GameActivity.KEY_D)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            KeyHoldPad("◀", GameActivity.KEY_A)
            Surface(
                color = if (sneakLocked) Color(0xDD10B981) else Color(0x77111827),
                shape = RoundedCornerShape(8.dp),
                modifier = Modifier
                    .size(46.dp, 46.dp)
                    .pointerInput(Unit) { detectTapGestures { onToggleSneak() } },
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Text(if (sneakLocked) "●" else "◆", color = Color.White, fontSize = 14.sp)
                }
            }
            KeyHoldPad("▶", GameActivity.KEY_D)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Box(modifier = Modifier.size(46.dp))
            KeyHoldPad("▼", GameActivity.KEY_S)
            Box(modifier = Modifier.size(46.dp))
        }
    }
}

@Composable
private fun BedrockJoystick() {
    var knob by remember { mutableStateOf(IntOffset.Zero) }
    val active = remember { mutableSetOf<Int>() }

    fun setKeys(want: Set<Int>) {
        for (k in active - want) McwGameHost.nativePushKey(k, 0)
        for (k in want - active) McwGameHost.nativePushKey(k, 1)
        active.clear()
        active.addAll(want)
    }

    Box(
        modifier = Modifier
            .size(128.dp)
            .background(Color(0x55111827), CircleShape)
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragEnd = {
                        knob = IntOffset.Zero
                        setKeys(emptySet())
                    },
                    onDragCancel = {
                        knob = IntOffset.Zero
                        setKeys(emptySet())
                    },
                    onDrag = { change, _ ->
                        val cx = size.width / 2f
                        val cy = size.height / 2f
                        val dx = (change.position.x - cx).coerceIn(-44f, 44f)
                        val dy = (change.position.y - cy).coerceIn(-44f, 44f)
                        knob = IntOffset(dx.roundToInt(), dy.roundToInt())
                        val want = mutableSetOf<Int>()
                        if (dy < -14f) want.add(GameActivity.KEY_W)
                        if (dy > 14f) want.add(GameActivity.KEY_S)
                        if (dx < -14f) want.add(GameActivity.KEY_A)
                        if (dx > 14f) want.add(GameActivity.KEY_D)
                        setKeys(want)
                    },
                )
            },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .offset { knob }
                .size(48.dp)
                .background(Color(0xAAFFFFFF), CircleShape),
        )
    }
}

@Composable
private fun HudPill(label: String, active: Boolean = false, onClick: () -> Unit) {
    val latestOnClick by rememberUpdatedState(onClick)
    Surface(
        color = if (active) Color(0xDD10B981) else Color(0x881F2937),
        shape = RoundedCornerShape(6.dp),
        modifier = Modifier
            .height(32.dp)
            .pointerInput(label) { detectTapGestures { latestOnClick() } },
    ) {
        Box(modifier = Modifier.padding(horizontal = 8.dp), contentAlignment = Alignment.Center) {
            Text(label, color = Color.White, fontSize = 11.sp)
        }
    }
}

@Composable
private fun KeyHoldPad(label: String, keyCode: Int, w: Int = 46, h: Int = 46) {
    var pressed by remember { mutableStateOf(false) }
    Surface(
        color = if (pressed) Color(0xCC10B981) else Color(0x77111827),
        shape = RoundedCornerShape(8.dp),
        modifier = Modifier
            .size(w.dp, h.dp)
            .pointerInput(keyCode) {
                detectTapGestures(onPress = {
                    pressed = true
                    McwGameHost.nativePushKey(keyCode, 1)
                    tryAwaitRelease()
                    pressed = false
                    McwGameHost.nativePushKey(keyCode, 0)
                })
            },
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(label, color = Color.White, fontSize = 12.sp)
        }
    }
}

@Composable
private fun ComboHoldPad(label: String, keyA: Int, keyB: Int) {
    var pressed by remember { mutableStateOf(false) }
    Surface(
        color = if (pressed) Color(0xCC10B981) else Color(0x55111827),
        shape = RoundedCornerShape(8.dp),
        modifier = Modifier
            .size(46.dp, 46.dp)
            .pointerInput(keyA, keyB) {
                detectTapGestures(onPress = {
                    pressed = true
                    McwGameHost.nativePushKey(keyA, 1)
                    McwGameHost.nativePushKey(keyB, 1)
                    tryAwaitRelease()
                    pressed = false
                    McwGameHost.nativePushKey(keyA, 0)
                    McwGameHost.nativePushKey(keyB, 0)
                })
            },
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(label, color = Color.White, fontSize = 12.sp)
        }
    }
}

@Composable
private fun MouseHoldPad(label: String, button: Int) {
    var pressed by remember { mutableStateOf(false) }
    Surface(
        color = if (pressed) Color(0xCCF59E0B) else Color(0x77111827),
        shape = RoundedCornerShape(8.dp),
        modifier = Modifier
            .width(64.dp)
            .height(44.dp)
            .pointerInput(button) {
                detectTapGestures(onPress = {
                    pressed = true
                    McwGameHost.nativePushMouseButton(button, 1)
                    tryAwaitRelease()
                    pressed = false
                    McwGameHost.nativePushMouseButton(button, 0)
                })
            },
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(label, color = Color.White, fontSize = 11.sp)
        }
    }
}
