package com.mcw.launcher.game

import com.mcw.launcher.core.optNonNullString
import org.json.JSONArray
import org.json.JSONObject

fun buildJvmArgv(plan: JSONObject, nativeLibDir: String = ""): Array<String> {
    val args = mutableListOf("java")
    val jvmArgs = plan.optJSONArray("jvm_args")
    val rendererLib = plan.optNonNullString("renderer_lib")
    val rendererDir = if (rendererLib.isNotBlank()) {
        rendererLib.replace('\\', '/').substringBeforeLast('/', "")
    } else {
        ""
    }
    var hasJnaPath = false
    if (jvmArgs != null) {
        for (i in 0 until jvmArgs.length()) {
            val v = jvmArgs.getString(i)
            if (v.startsWith("-Djna.boot.library.path=")) {
                hasJnaPath = true
            }
        }
    }
    if (nativeLibDir.isNotBlank() && !hasJnaPath) {
        args.add("-Djna.boot.library.path=$nativeLibDir")
        args.add("-Djna.nosys=false")
        args.add("-Djna.nounpack=true")
    }
    if (jvmArgs != null) {
        for (i in 0 until jvmArgs.length()) {
            val raw = jvmArgs.getString(i)
            val rewritten = when {
                rendererLib.isNotBlank() && raw.startsWith("-Dorg.lwjgl.opengl.libname=") ->
                    "-Dorg.lwjgl.opengl.libname=$rendererLib"
                rendererDir.isNotBlank() && raw.startsWith("-Dorg.lwjgl.librarypath=") -> {
                    val cur = raw.removePrefix("-Dorg.lwjgl.librarypath=")
                    if (cur.split(':').any { it == rendererDir }) raw else "$raw:$rendererDir"
                }
                else -> raw
            }
            args.add(rewritten)
        }
    }
    val mainClass = plan.optString("main_class")
    if (mainClass.isNotBlank()) {
        args.add(mainClass)
    }
    plan.optJSONArray("game_args")?.let { arr ->
        for (i in 0 until arr.length()) {
            args.add(arr.getString(i))
        }
    }
    return args.toTypedArray()
}

fun extractEnvArrays(plan: JSONObject): Pair<Array<String>, Array<String>> {
    val keys = mutableListOf<String>()
    val vals = mutableListOf<String>()
    val arr: JSONArray? = plan.optJSONArray("env_vars")
    if (arr != null) {
        for (i in 0 until arr.length()) {
            val pair = arr.optJSONArray(i) ?: continue
            if (pair.length() >= 2) {
                keys.add(pair.optString(0))
                vals.add(pair.optString(1))
            }
        }
    }
    return keys.toTypedArray() to vals.toTypedArray()
}

object McwGameHost {
    init {
        runCatching { System.loadLibrary("c++_shared") }
        System.loadLibrary("mcw_gamehost")
    }

    interface CursorGrabListener {
        fun onCursorGrabChanged(grabbed: Boolean)
    }

    external fun nativeSetSurface(surface: Any?, width: Int, height: Int)
    external fun nativeRegisterCallback(listener: CursorGrabListener?)
    external fun nativePushKey(keyCode: Int, action: Int)
    external fun nativePushChar(codepoint: Int)
    external fun nativePushMouseButton(button: Int, action: Int)
    external fun nativePushCursorPos(x: Double, y: Double)
    external fun nativePushScroll(dx: Double, dy: Double)
    external fun nativeLaunchJvm(
        libjliPath: String,
        workingDir: String,
        logFilePath: String,
        envKeys: Array<String>,
        envVals: Array<String>,
        argv: Array<String>,
    ): Int
}
