package com.mcw.launcher.game

import androidx.compose.foundation.background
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
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.TextStyle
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

@Composable
fun BedrockTouchHud(
    cursorGrabbed: Boolean,
    fbWidth: Int,
    fbHeight: Int,
    showLogs: Boolean,
    onToggleLogs: () -> Unit,
    onCopyLog: () -> Unit,
    onStopGame: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    var moveStyle by remember { mutableStateOf(MoveControlStyle.DPAD) }
    var invMode by remember { mutableStateOf(InventoryTouchMode.PICK_PLACE) }
    var sneakLocked by remember { mutableStateOf(false) }
    var showKeyboard by remember { mutableStateOf(false) }
    var viewSize by remember { mutableStateOf(IntSize(1280, 720)) }
    var cursorX by remember { mutableDoubleStateOf(640.0) }
    var cursorY by remember { mutableDoubleStateOf(360.0) }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .onSizeChanged { viewSize = it },
    ) {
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
                                    cursorX += dx * 1.4
                                    cursorY += dy * 1.4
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
            // Mode B: Inventory / Chest / Crafting Table — direct touch-to-slot gestures.
            var lastTapMs by remember { mutableStateOf(0L) }
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(invMode, viewSize, fbWidth, fbHeight) {
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            val (sx, sy) = mapSurfaceToFramebuffer(
                                down.position.x,
                                down.position.y,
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
                                        sendTapMouse(1)
                                    }
                                }
                            } else {
                                null
                            }

                            while (true) {
                                val event = awaitPointerEvent()
                                val change = event.changes.firstOrNull { it.id == down.id } ?: break
                                if (!change.pressed) break
                                val dist = hypot(
                                    change.position.x - down.position.x,
                                    change.position.y - down.position.y,
                                )
                                if (dist > 10f && !longPressed) {
                                    if (!dragged) {
                                        dragged = true
                                        splitJob?.cancel()
                                        dragBtn = when (invMode) {
                                            InventoryTouchMode.SINGLE_SPLIT -> 1
                                            else -> 0
                                        }
                                        McwGameHost.nativePushMouseButton(dragBtn, 1)
                                    }
                                    val (nx, ny) = mapSurfaceToFramebuffer(
                                        change.position.x,
                                        change.position.y,
                                        viewSize.width,
                                        viewSize.height,
                                        fbWidth,
                                        fbHeight,
                                    )
                                    McwGameHost.nativePushCursorPos(nx, ny)
                                }
                            }

                            splitJob?.cancel()
                            if (dragged && dragBtn >= 0) {
                                McwGameHost.nativePushMouseButton(dragBtn, 0)
                            } else if (!longPressed) {
                                when (invMode) {
                                    InventoryTouchMode.PICK_PLACE -> {
                                        val now = System.currentTimeMillis()
                                        sendTapMouse(0)
                                        if (now - lastTapMs < 260) {
                                            sendTapMouse(0)
                                        }
                                        lastTapMs = now
                                    }
                                    InventoryTouchMode.SINGLE_SPLIT -> sendTapMouse(1)
                                    InventoryTouchMode.QUICK_MOVE -> {
                                        McwGameHost.nativePushKey(GameActivity.KEY_LEFT_SHIFT, 1)
                                        sendTapMouse(0)
                                        McwGameHost.nativePushKey(GameActivity.KEY_LEFT_SHIFT, 0)
                                    }
                                }
                            }
                        }
                    },
            )
        }

        // Top compact Bedrock utility bar.
        Row(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .padding(top = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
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
            HudPill(if (showLogs) "Hide Logs" else "Logs", onClick = onToggleLogs)
            HudPill("Copy", onClick = onCopyLog)
            Button(
                onClick = onStopGame,
                colors = ButtonDefaults.buttonColors(containerColor = Color(0xB3DC2626)),
                modifier = Modifier.height(32.dp),
            ) { Text("Stop", fontSize = 11.sp) }
        }

        if (cursorGrabbed) {
            // Left movement cluster (Bedrock D-Pad or Joystick).
            Box(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .padding(14.dp),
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

            // Right Bedrock action buttons.
            Column(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(14.dp),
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
        } else {
            // Left Bedrock Inventory & Crafting Action Strip.
            Column(
                modifier = Modifier
                    .align(Alignment.CenterStart)
                    .padding(start = 10.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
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

        // Bottom Hotbar 1-9 strip.
        Row(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            for (slot in 1..9) {
                KeyHoldPad(slot.toString(), 48 + slot, w = 32, h = 30)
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
private fun HudPill(label: String, onClick: () -> Unit) {
    Surface(
        color = Color(0x881F2937),
        shape = RoundedCornerShape(6.dp),
        modifier = Modifier
            .height(32.dp)
            .pointerInput(label) { detectTapGestures { onClick() } },
    ) {
        Box(modifier = Modifier.padding(horizontal = 10.dp), contentAlignment = Alignment.Center) {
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
