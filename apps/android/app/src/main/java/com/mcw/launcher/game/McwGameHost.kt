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
    val nativesDir = plan.optNonNullString("natives_dir")

    val existingExtraPaths = LinkedHashSet<String>()
    var existingOpenGlLib = ""
    var hasLibraryPathProp = false
    var hasJnaPathProp = false

    fun collectPathEntries(rawValue: String) {
        rawValue.split(':').forEach { entry ->
            val trimmed = entry.trim()
            if (trimmed.isEmpty()) return@forEach
            if (nativeLibDir.isNotBlank() && trimmed.startsWith("/data/app/") && trimmed != nativeLibDir) {
                return@forEach
            }
            existingExtraPaths.add(trimmed)
        }
    }

    if (jvmArgs != null) {
        for (i in 0 until jvmArgs.length()) {
            val raw = jvmArgs.getString(i)
            when {
                raw.startsWith("-Djava.library.path=") -> {
                    hasLibraryPathProp = true
                    collectPathEntries(raw.removePrefix("-Djava.library.path="))
                }
                raw.startsWith("-Dorg.lwjgl.librarypath=") -> {
                    hasLibraryPathProp = true
                    collectPathEntries(raw.removePrefix("-Dorg.lwjgl.librarypath="))
                }
                raw.startsWith("-Djna.boot.library.path=") -> hasJnaPathProp = true
                raw.startsWith("-Djna.nosys=") -> {}
                raw.startsWith("-Djna.nounpack=") -> {}
                raw.startsWith("-Dmcw.native.dir=") -> {}
                raw.startsWith("-Dorg.lwjgl.opengl.libname=") -> {
                    existingOpenGlLib = raw.removePrefix("-Dorg.lwjgl.opengl.libname=")
                }
                else -> args.add(raw)
            }
        }
    }

    val searchSet = LinkedHashSet<String>()
    if (rendererDir.isNotBlank()) searchSet.add(rendererDir)
    if (nativeLibDir.isNotBlank()) searchSet.add(nativeLibDir)
    searchSet.addAll(existingExtraPaths)
    if (nativesDir.isNotBlank()) searchSet.add(nativesDir)
    val searchPath = searchSet.joinToString(":")

    if (nativeLibDir.isNotBlank()) {
        args.add("-Dmcw.native.dir=$nativeLibDir")
        args.add("-Djna.boot.library.path=$nativeLibDir")
        args.add("-Djna.nosys=false")
        args.add("-Djna.nounpack=true")
    } else if (hasJnaPathProp && jvmArgs != null) {
        for (i in 0 until jvmArgs.length()) {
            val raw = jvmArgs.getString(i)
            if (raw.startsWith("-Djna.boot.library.path=") || raw.startsWith("-Djna.nosys=") || raw.startsWith("-Djna.nounpack=")) {
                args.add(raw)
            }
        }
    }

    if ((hasLibraryPathProp || searchSet.isNotEmpty()) && searchPath.isNotEmpty()) {
        args.add("-Djava.library.path=$searchPath")
        args.add("-Dorg.lwjgl.librarypath=$searchPath")
    }

    val finalOpenGlLib = if (rendererLib.isNotBlank()) rendererLib else existingOpenGlLib
    if (finalOpenGlLib.isNotBlank()) {
        args.add("-Dorg.lwjgl.opengl.libname=$finalOpenGlLib")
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
    external fun nativeGetFps(): Int
    external fun nativeGetGlInfo(): String
    external fun nativeLaunchJvm(
        libjliPath: String,
        workingDir: String,
        logFilePath: String,
        envKeys: Array<String>,
        envVals: Array<String>,
        argv: Array<String>,
    ): Int
}
