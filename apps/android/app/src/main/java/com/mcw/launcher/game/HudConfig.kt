package com.mcw.launcher.game

import org.json.JSONObject
import java.io.File

data class HudControlPos(
    val xFrac: Float,
    val yFrac: Float,
    val scale: Float = 1f,
) {
    fun clamped(): HudControlPos = HudControlPos(
        xFrac = xFrac.coerceIn(0.02f, 0.98f),
        yFrac = yFrac.coerceIn(0.08f, 0.96f),
        scale = scale.coerceIn(0.7f, 1.5f),
    )

    fun toJson(): JSONObject = JSONObject()
        .put("x_frac", xFrac.toDouble())
        .put("y_frac", yFrac.toDouble())
        .put("scale", scale.toDouble())

    companion object {
        fun fromJson(obj: JSONObject?, fallback: HudControlPos): HudControlPos {
            if (obj == null) return fallback
            return HudControlPos(
                xFrac = obj.optDouble("x_frac", fallback.xFrac.toDouble()).toFloat(),
                yFrac = obj.optDouble("y_frac", fallback.yFrac.toDouble()).toFloat(),
                scale = obj.optDouble("scale", fallback.scale.toDouble()).toFloat(),
            ).clamped()
        }
    }
}

data class HudLayoutConfig(
    val movePad: HudControlPos = HudControlPos(0.11f, 0.72f, 1f),
    val actionPad: HudControlPos = HudControlPos(0.88f, 0.76f, 1f),
    val hotbar: HudControlPos = HudControlPos(0.50f, 0.92f, 1f),
    val invStrip: HudControlPos = HudControlPos(0.07f, 0.50f, 1f),
    val debugHud: HudControlPos = HudControlPos(0.16f, 0.16f, 1f),
) {
    fun toJson(): JSONObject = JSONObject()
        .put("move_pad", movePad.toJson())
        .put("action_pad", actionPad.toJson())
        .put("hotbar", hotbar.toJson())
        .put("inv_strip", invStrip.toJson())
        .put("debug_hud", debugHud.toJson())

    companion object {
        fun fromJson(obj: JSONObject?): HudLayoutConfig {
            val d = HudLayoutConfig()
            if (obj == null) return d
            return HudLayoutConfig(
                movePad = HudControlPos.fromJson(obj.optJSONObject("move_pad"), d.movePad),
                actionPad = HudControlPos.fromJson(obj.optJSONObject("action_pad"), d.actionPad),
                hotbar = HudControlPos.fromJson(obj.optJSONObject("hotbar"), d.hotbar),
                invStrip = HudControlPos.fromJson(obj.optJSONObject("inv_strip"), d.invStrip),
                debugHud = HudControlPos.fromJson(obj.optJSONObject("debug_hud"), d.debugHud),
            )
        }
    }
}

data class DebugOverlayConfig(
    val enabled: Boolean = false,
    val horizontal: Boolean = false,
    val showFps: Boolean = true,
    val showRam: Boolean = true,
    val showDisplay: Boolean = true,
    val showCpu: Boolean = true,
    val showGpu: Boolean = true,
) {
    fun toJson(): JSONObject = JSONObject()
        .put("enabled", enabled)
        .put("horizontal", horizontal)
        .put("show_fps", showFps)
        .put("show_ram", showRam)
        .put("show_display", showDisplay)
        .put("show_cpu", showCpu)
        .put("show_gpu", showGpu)

    companion object {
        fun fromJson(obj: JSONObject?): DebugOverlayConfig {
            if (obj == null) return DebugOverlayConfig()
            return DebugOverlayConfig(
                enabled = obj.optBoolean("enabled", false),
                horizontal = obj.optBoolean("horizontal", false),
                showFps = obj.optBoolean("show_fps", true),
                showRam = obj.optBoolean("show_ram", true),
                showDisplay = obj.optBoolean("show_display", true),
                showCpu = obj.optBoolean("show_cpu", true),
                showGpu = obj.optBoolean("show_gpu", true),
            )
        }
    }
}

data class TouchGameplayConfig(
    val renderScale: Float = 1.0f,
    val lookSensitivity: Float = 1.4f,
) {
    fun clamped(): TouchGameplayConfig = TouchGameplayConfig(
        renderScale = renderScale.coerceIn(0.5f, 1.0f),
        lookSensitivity = lookSensitivity.coerceIn(0.3f, 3.0f),
    )

    fun toJson(): JSONObject = JSONObject()
        .put("render_scale", renderScale.toDouble())
        .put("look_sensitivity", lookSensitivity.toDouble())

    companion object {
        fun fromJson(obj: JSONObject?): TouchGameplayConfig {
            if (obj == null) return TouchGameplayConfig()
            return TouchGameplayConfig(
                renderScale = obj.optDouble("render_scale", 1.0).toFloat(),
                lookSensitivity = obj.optDouble("look_sensitivity", 1.4).toFloat(),
            ).clamped()
        }
    }
}

fun scaledFramebufferDim(raw: Int, scale: Float): Int {
    val clampedScale = scale.coerceIn(0.5f, 1.0f)
    val scaled = (raw * clampedScale).toInt().coerceAtLeast(320.coerceAtMost(raw.coerceAtLeast(1)))
    return if (scaled > 2 && scaled % 2 == 1) scaled - 1 else scaled
}

private fun hudLayoutFile(dataRoot: String) = File(dataRoot, "config/android-hud-layout.json")
private fun debugConfigFile(dataRoot: String) = File(dataRoot, "config/android-debug-settings.json")
private fun gameplayConfigFile(dataRoot: String) = File(dataRoot, "config/android-gameplay-settings.json")

fun loadHudLayout(dataRoot: String): HudLayoutConfig = runCatching {
    val f = hudLayoutFile(dataRoot)
    if (f.isFile) HudLayoutConfig.fromJson(JSONObject(f.readText())) else HudLayoutConfig()
}.getOrDefault(HudLayoutConfig())

fun saveHudLayout(dataRoot: String, cfg: HudLayoutConfig) {
    runCatching {
        val f = hudLayoutFile(dataRoot)
        f.parentFile?.mkdirs()
        f.writeText(cfg.toJson().toString(2))
    }
}

fun loadDebugConfig(dataRoot: String): DebugOverlayConfig = runCatching {
    val f = debugConfigFile(dataRoot)
    if (f.isFile) DebugOverlayConfig.fromJson(JSONObject(f.readText())) else DebugOverlayConfig()
}.getOrDefault(DebugOverlayConfig())

fun saveDebugConfig(dataRoot: String, cfg: DebugOverlayConfig) {
    runCatching {
        val f = debugConfigFile(dataRoot)
        f.parentFile?.mkdirs()
        f.writeText(cfg.toJson().toString(2))
    }
}

fun loadTouchGameplayConfig(dataRoot: String): TouchGameplayConfig = runCatching {
    val f = gameplayConfigFile(dataRoot)
    if (f.isFile) TouchGameplayConfig.fromJson(JSONObject(f.readText())) else TouchGameplayConfig()
}.getOrDefault(TouchGameplayConfig())

fun saveTouchGameplayConfig(dataRoot: String, cfg: TouchGameplayConfig) {
    runCatching {
        val f = gameplayConfigFile(dataRoot)
        f.parentFile?.mkdirs()
        f.writeText(cfg.clamped().toJson().toString(2))
    }
}
