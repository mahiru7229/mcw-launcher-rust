package com.mcw.launcher.game

import android.os.Bundle
import android.os.Process
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import kotlinx.coroutines.delay
import org.json.JSONObject
import java.io.File

class GameActivity : ComponentActivity() {
    companion object {
        const val EXTRA_PLAN_JSON = "mcw_plan_json"
        const val EXTRA_LOG_PATH = "mcw_log_path"

        // GLFW key codes forwarded to the native ring buffer.
        const val KEY_SPACE = 32
        const val KEY_ESC = 256
        const val KEY_LEFT_SHIFT = 340
        const val KEY_LEFT_CTRL = 341
        const val KEY_E = 69
        const val KEY_Q = 81
        const val KEY_W = 87
        const val KEY_A = 65
        const val KEY_S = 83
        const val KEY_D = 68
        const val KEY_F3 = 292
    }

    private var jvmStarted = false
    private var jvmExitCode: Int? = null
    private var logFile: File? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }

        val rawPlan = intent.getStringExtra(EXTRA_PLAN_JSON) ?: "{}"
        val plan = JSONObject(rawPlan)
        val logPath = intent.getStringExtra(EXTRA_LOG_PATH)
            ?: File(filesDir, "android-latest.log").absolutePath
        logFile = File(logPath).also { it.parentFile?.mkdirs() }

        setContent {
            MaterialTheme(colorScheme = darkColorScheme()) {
                GameScreen(
                    plan = plan,
                    logFile = logFile!!,
                    onSurfaceReady = { surface, w, h ->
                        McwGameHost.nativeSetSurface(surface, w, h)
                        startJvmOnce(plan, logPath)
                    },
                    onSurfaceDestroyed = {
                        McwGameHost.nativeSetSurface(null, 0, 0)
                    },
                    exitCodeProvider = { jvmExitCode },
                    onStopGame = {
                        finish()
                        Process.killProcess(Process.myPid())
                    },
                )
            }
        }
    }

    private fun startJvmOnce(plan: JSONObject, logPath: String) {
        if (jvmStarted) return
        jvmStarted = true
        val libjli = plan.optString("libjli_path")
        val workDir = plan.optString("working_dir", filesDir.absolutePath)
        val (envKeys, envVals) = extractEnvArrays(plan)
        val argv = buildJvmArgv(plan)
        Thread({
            jvmExitCode = if (libjli.isBlank()) {
                logFile?.appendText("Missing libjli_path in AndroidLaunchPlan. Install an Android JRE in Runtime tab.\n")
                -11
            } else {
                McwGameHost.nativeLaunchJvm(libjli, workDir, logPath, envKeys, envVals, argv)
            }
        }, "mcw-jvm").apply {
            isDaemon = true
            start()
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val action = when (event.action) {
            KeyEvent.ACTION_DOWN -> 1
            KeyEvent.ACTION_UP -> 0
            else -> return super.dispatchKeyEvent(event)
        }
        McwGameHost.nativePushKey(event.keyCode, action)
        return super.dispatchKeyEvent(event)
    }

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.action == MotionEvent.ACTION_SCROLL) {
            McwGameHost.nativePushScroll(
                event.getAxisValue(MotionEvent.AXIS_HSCROLL).toDouble(),
                event.getAxisValue(MotionEvent.AXIS_VSCROLL).toDouble(),
            )
            return true
        }
        return super.dispatchGenericMotionEvent(event)
    }

    override fun onDestroy() {
        McwGameHost.nativeSetSurface(null, 0, 0)
        super.onDestroy()
    }
}

@Composable
private fun GameScreen(
    plan: JSONObject,
    logFile: File,
    onSurfaceReady: (Any, Int, Int) -> Unit,
    onSurfaceDestroyed: () -> Unit,
    exitCodeProvider: () -> Int?,
    onStopGame: () -> Unit,
) {
    var showLogs by remember { mutableStateOf(!plan.optBoolean("android_runtime_ready", false)) }
    var logText by remember { mutableStateOf("Starting JVM host...") }
    var cursorMode by remember { mutableStateOf(false) }
    var cursorX by remember { mutableDoubleStateOf(640.0) }
    var cursorY by remember { mutableDoubleStateOf(360.0) }
    var exitCode by remember { mutableStateOf<Int?>(null) }

    LaunchedEffect(showLogs) {
        while (true) {
            exitCode = exitCodeProvider()
            if (showLogs && logFile.isFile) {
                val raw = runCatching { logFile.readText() }.getOrDefault("")
                val lines = raw.lines()
                logText = lines.takeLast(80).joinToString("\n").ifBlank { "Waiting for JVM output..." }
            }
            delay(500)
        }
    }

    Box(modifier = Modifier.fillMaxSize().background(Color.Black)) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                SurfaceView(ctx).apply {
                    holder.addCallback(object : SurfaceHolder.Callback {
                        override fun surfaceCreated(holder: SurfaceHolder) {
                            onSurfaceReady(holder.surface, width, height)
                        }

                        override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                            onSurfaceReady(holder.surface, width, height)
                        }

                        override fun surfaceDestroyed(holder: SurfaceHolder) {
                            onSurfaceDestroyed()
                        }
                    })
                }
            },
        )

        // Fullscreen touch-look / cursor layer behind HUD controls.
        Box(
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(cursorMode) {
                    detectTapGestures { pos ->
                        if (cursorMode) {
                            McwGameHost.nativePushCursorPos(pos.x.toDouble(), pos.y.toDouble())
                            McwGameHost.nativePushMouseButton(0, 1)
                            McwGameHost.nativePushMouseButton(0, 0)
                        }
                    }
                }
                .pointerInput(Unit) {
                    detectDragGestures { _, drag ->
                        cursorX += drag.x.toDouble()
                        cursorY += drag.y.toDouble()
                        McwGameHost.nativePushCursorPos(cursorX, cursorY)
                    }
                },
        )

        if (showLogs) {
            Surface(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 48.dp, start = 80.dp, end = 80.dp)
                    .fillMaxWidth()
                    .height(210.dp),
                color = Color(0xCC0D1117),
                shape = RoundedCornerShape(8.dp),
            ) {
                Column(modifier = Modifier.padding(10.dp).verticalScroll(rememberScrollState())) {
                    if (exitCode != null) {
                        Text(
                            "JVM exited with code $exitCode",
                            color = Color(0xFFF87171),
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                        )
                    }
                    Text(
                        logText,
                        color = Color(0xFFE5E7EB),
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                    )
                }
            }
        }

        // Top utility bar.
        Row(
            modifier = Modifier.align(Alignment.TopEnd).padding(8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            HudButton(if (cursorMode) "Mouse" else "Look") { cursorMode = !cursorMode }
            HudButton(if (showLogs) "Hide Logs" else "Logs") { showLogs = !showLogs }
            Button(
                onClick = onStopGame,
                colors = ButtonDefaults.buttonColors(containerColor = Color(0xB3DC2626)),
                modifier = Modifier.height(34.dp),
            ) { Text("Stop", fontSize = 11.sp) }
        }

        // Left WASD + modifiers cluster.
        Column(
            modifier = Modifier.align(Alignment.BottomStart).padding(12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            KeyHoldButton("W", GameActivity.KEY_W)
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                KeyHoldButton("A", GameActivity.KEY_A)
                KeyHoldButton("S", GameActivity.KEY_S)
                KeyHoldButton("D", GameActivity.KEY_D)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                KeyHoldButton("Shift", GameActivity.KEY_LEFT_SHIFT, width = 62)
                KeyHoldButton("Ctrl", GameActivity.KEY_LEFT_CTRL, width = 62)
            }
        }

        // Right action cluster.
        Column(
            modifier = Modifier.align(Alignment.BottomEnd).padding(12.dp),
            horizontalAlignment = Alignment.End,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                KeyHoldButton("F3", GameActivity.KEY_F3)
                KeyHoldButton("Q", GameActivity.KEY_Q)
                KeyHoldButton("ESC", GameActivity.KEY_ESC, width = 56)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                MouseHoldButton("ATK", 0)
                MouseHoldButton("USE", 1)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                KeyHoldButton("Inv", GameActivity.KEY_E, width = 56)
                KeyHoldButton("Jump", GameActivity.KEY_SPACE, width = 76)
            }
        }

        // Bottom hotbar 1-9.
        Row(
            modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            for (slot in 1..9) {
                KeyHoldButton(slot.toString(), 48 + slot, width = 32, height = 30)
            }
        }
    }
}

@Composable
private fun HudButton(label: String, onClick: () -> Unit) {
    Surface(
        color = Color(0x881F2937),
        shape = RoundedCornerShape(6.dp),
        modifier = Modifier.height(34.dp).pointerInput(label) {
            detectTapGestures { onClick() }
        },
    ) {
        Box(modifier = Modifier.padding(horizontal = 10.dp), contentAlignment = Alignment.Center) {
            Text(label, color = Color.White, fontSize = 11.sp)
        }
    }
}

@Composable
private fun KeyHoldButton(label: String, keyCode: Int, width: Int = 46, height: Int = 42) {
    var pressed by remember { mutableStateOf(false) }
    Surface(
        color = if (pressed) Color(0xCC10B981) else Color(0x77111827),
        shape = RoundedCornerShape(8.dp),
        modifier = Modifier
            .size(width.dp, height.dp)
            .pointerInput(keyCode) {
                detectTapGestures(
                    onPress = {
                        pressed = true
                        McwGameHost.nativePushKey(keyCode, 1)
                        tryAwaitRelease()
                        pressed = false
                        McwGameHost.nativePushKey(keyCode, 0)
                    },
                )
            },
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(label, color = Color.White, fontSize = 11.sp)
        }
    }
}

@Composable
private fun MouseHoldButton(label: String, button: Int) {
    var pressed by remember { mutableStateOf(false) }
    Surface(
        color = if (pressed) Color(0xCCF59E0B) else Color(0x77111827),
        shape = RoundedCornerShape(8.dp),
        modifier = Modifier
            .size(64.dp, 42.dp)
            .pointerInput(button) {
                detectTapGestures(
                    onPress = {
                        pressed = true
                        McwGameHost.nativePushMouseButton(button, 1)
                        tryAwaitRelease()
                        pressed = false
                        McwGameHost.nativePushMouseButton(button, 0)
                    },
                )
            },
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(label, color = Color.White, fontSize = 11.sp)
        }
    }
}
