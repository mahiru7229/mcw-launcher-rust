package com.mcw.launcher.game

import android.os.Build
import android.os.Bundle
import android.os.Process
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.mcw.launcher.core.collectInstanceLogFromFiles
import com.mcw.launcher.core.copyToClipboard
import com.mcw.launcher.core.optNonNullString
import kotlinx.coroutines.delay
import org.json.JSONObject
import java.io.File
import kotlin.math.roundToInt

class GameActivity : ComponentActivity() {
    companion object {
        const val EXTRA_PLAN_JSON = "mcw_plan_json"
        const val EXTRA_AUTH_JSON = "mcw_auth_json"
        const val EXTRA_LOG_PATH = "mcw_log_path"
        const val EXTRA_DATA_ROOT = "mcw_data_root"

        const val KEY_SPACE = 32
        const val KEY_ESC = 256
        const val KEY_ENTER = 257
        const val KEY_BACKSPACE = 259
        const val KEY_LEFT_SHIFT = 340
        const val KEY_LEFT_CTRL = 341
        const val KEY_E = 69
        const val KEY_Q = 81
        const val KEY_T = 84
        const val KEY_W = 87
        const val KEY_A = 65
        const val KEY_S = 83
        const val KEY_D = 68
        const val KEY_F3 = 292
        const val KEY_F5 = 294
    }

    private var jvmStarted = false
    private var jvmExitCode: Int? = null
    private var logFile: File? = null
    private val cursorGrabbedState = mutableStateOf(false)

    private fun hideSystemBars() {
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemBars()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }
        hideSystemBars()
        GameKeepAliveService.start(this)

        val rawPlan = JSONObject(intent.getStringExtra(EXTRA_PLAN_JSON) ?: "{}")
        val liveAuth = intent.getStringExtra(EXTRA_AUTH_JSON)?.let { runCatching { JSONObject(it) }.getOrNull() }
        // Inject live Microsoft access_token strictly in memory; never persisted to disk.
        val plan = applyLiveAuthToken(rawPlan, liveAuth)
        val dataRoot = intent.getStringExtra(EXTRA_DATA_ROOT)
            ?: File(filesDir, "mcw").absolutePath
        val gameplayCfg = loadTouchGameplayConfig(dataRoot)
        val logPath = intent.getStringExtra(EXTRA_LOG_PATH)
            ?: File(filesDir, "android-latest.log").absolutePath
        logFile = File(logPath).also { it.parentFile?.mkdirs() }

        val refreshHz = runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                display?.refreshRate?.roundToInt() ?: 60
            } else {
                @Suppress("DEPRECATION")
                windowManager.defaultDisplay.refreshRate.roundToInt()
            }
        }.getOrDefault(60)

        McwGameHost.nativeRegisterCallback(object : McwGameHost.CursorGrabListener {
            override fun onCursorGrabChanged(grabbed: Boolean) {
                runOnUiThread { cursorGrabbedState.value = grabbed }
            }
        })

        setContent {
            MaterialTheme(colorScheme = darkColorScheme()) {
                var showLogs by remember { mutableStateOf(!plan.optBoolean("android_runtime_ready", false)) }
                var logText by remember { mutableStateOf("Starting JVM host...") }
                var exitCode by remember { mutableStateOf<Int?>(null) }
                var fbW by remember { mutableIntStateOf(1280) }
                var fbH by remember { mutableIntStateOf(720) }

                LaunchedEffect(showLogs) {
                    while (true) {
                        exitCode = jvmExitCode
                        if (showLogs && logFile!!.isFile) {
                            val raw = runCatching { logFile!!.readText() }.getOrDefault("")
                            logText = raw.lines().takeLast(80).joinToString("\n").ifBlank { "Waiting for JVM output..." }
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
                                    private var fixedSizeApplied = false

                                    override fun surfaceCreated(holder: SurfaceHolder) {
                                        val sf = holder.surfaceFrame
                                        val rawW = (if (sf.width() > 0) sf.width() else width).coerceAtLeast(1)
                                        val rawH = (if (sf.height() > 0) sf.height() else height).coerceAtLeast(1)
                                        if (!fixedSizeApplied && gameplayCfg.renderScale < 0.99f) {
                                            fixedSizeApplied = true
                                            val sw = scaledFramebufferDim(rawW, gameplayCfg.renderScale)
                                            val sh = scaledFramebufferDim(rawH, gameplayCfg.renderScale)
                                            holder.setFixedSize(sw, sh)
                                            fbW = sw
                                            fbH = sh
                                        } else {
                                            fbW = rawW
                                            fbH = rawH
                                        }
                                        McwGameHost.nativeSetSurface(holder.surface, fbW, fbH)
                                        startJvmOnce(plan, logPath)
                                    }

                                    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                                        val sf = holder.surfaceFrame
                                        fbW = (if (sf.width() > 0) sf.width() else width).coerceAtLeast(1)
                                        fbH = (if (sf.height() > 0) sf.height() else height).coerceAtLeast(1)
                                        McwGameHost.nativeSetSurface(holder.surface, fbW, fbH)
                                    }

                                    override fun surfaceDestroyed(holder: SurfaceHolder) {
                                        McwGameHost.nativeSetSurface(null, 0, 0)
                                    }
                                })
                            }
                        },
                    )

                    val copyFullInstanceLog = {
                        val workDir = plan.optNonNullString("working_dir", filesDir.absolutePath)
                        val full = collectInstanceLogFromFiles(logFile, File(workDir, "crash-reports"))
                        copyToClipboard(this@GameActivity, "MCW Instance Log", full)
                        Unit
                    }

                    BedrockTouchHud(
                        dataRoot = dataRoot,
                        cursorGrabbed = cursorGrabbedState.value,
                        fbWidth = fbW,
                        fbHeight = fbH,
                        refreshHz = refreshHz,
                        showLogs = showLogs,
                        onToggleLogs = { showLogs = !showLogs },
                        onCopyLog = copyFullInstanceLog,
                        onStopGame = {
                            GameKeepAliveService.stop(this@GameActivity)
                            finish()
                            Process.killProcess(Process.myPid())
                        },
                    )

                    if (showLogs) {
                        Surface(
                            modifier = Modifier
                                .align(Alignment.TopCenter)
                                .padding(top = 48.dp, start = 80.dp, end = 80.dp)
                                .fillMaxWidth()
                                .height(200.dp),
                            color = Color(0xCC0D1117),
                            shape = RoundedCornerShape(8.dp),
                        ) {
                            Column(modifier = Modifier.padding(10.dp)) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        if (exitCode != null) "JVM exited with code $exitCode" else "Instance Log",
                                        color = if (exitCode != null) Color(0xFFF87171) else Color(0xFF93C5FD),
                                        fontSize = 11.sp,
                                        fontFamily = FontFamily.Monospace,
                                    )
                                    TextButton(onClick = copyFullInstanceLog) {
                                        Text("Copy Full Log", fontSize = 11.sp)
                                    }
                                }
                                Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
                                    Text(
                                        logText,
                                        color = Color(0xFFE5E7EB),
                                        fontSize = 10.sp,
                                        fontFamily = FontFamily.Monospace,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    private fun startJvmOnce(plan: JSONObject, logPath: String) {
        if (jvmStarted) return
        jvmStarted = true
        val libjli = plan.optNonNullString("libjli_path")
        val workDir = plan.optNonNullString("working_dir", filesDir.absolutePath)
        val (envKeys, envVals) = extractEnvArrays(plan)
        val argv = buildJvmArgv(plan, applicationInfo.nativeLibraryDir)
        Thread({
            jvmExitCode = if (libjli.isBlank() || !File(libjli).isFile) {
                logFile?.appendText("Missing or invalid libjli_path ('$libjli') in AndroidLaunchPlan. Install an Android JRE in Runtime tab, then re-run Download.\n")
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
        GameKeepAliveService.stop(this)
        McwGameHost.nativeRegisterCallback(null)
        McwGameHost.nativeSetSurface(null, 0, 0)
        super.onDestroy()
    }
}
