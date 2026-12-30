package com.mcw.launcher.core

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.Process
import android.widget.Toast
import org.json.JSONObject
import java.io.File

fun copyToClipboard(context: Context, label: String, text: String): Int {
    val lines = if (text.isEmpty()) 0 else text.lines().size
    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    cm.setPrimaryClip(ClipData.newPlainText(label, text))
    Toast.makeText(context, "Copied $lines lines", Toast.LENGTH_SHORT).show()
    return lines
}

fun collectLauncherLog(
    context: Context,
    dataRoot: String,
    systemInfo: JSONObject?,
    statusHistory: List<String>,
): String {
    val sb = StringBuilder()
    sb.appendLine("=== MCW Launcher Android Diagnostic Log ===")
    sb.appendLine("Device: ${Build.MANUFACTURER} ${Build.MODEL}")
    sb.appendLine("Android: ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
    sb.appendLine("ABIs: ${Build.SUPPORTED_ABIS.joinToString(", ")}")
    sb.appendLine("Data root: $dataRoot")
    sb.appendLine("Native lib dir: ${context.applicationInfo.nativeLibraryDir}")
    if (systemInfo != null) {
        sb.appendLine()
        sb.appendLine("=== System Info ===")
        sb.appendLine(systemInfo.toString(2))
    }
    if (statusHistory.isNotEmpty()) {
        sb.appendLine()
        sb.appendLine("=== Recent Launcher Status ===")
        statusHistory.forEach { sb.appendLine(it) }
    }
    sb.appendLine()
    sb.appendLine("=== Logcat (pid=${Process.myPid()}) ===")
    val logcat = runCatching {
        val proc = ProcessBuilder("logcat", "-d", "-t", "400", "--pid=${Process.myPid()}")
            .redirectErrorStream(true)
            .start()
        proc.inputStream.bufferedReader().use { it.readText() }
    }.getOrElse { "(logcat unavailable: ${it.message})" }
    sb.appendLine(logcat.ifBlank { "(empty)" })
    return sb.toString()
}

fun collectInstanceLogFromFiles(logFile: File?, crashDir: File?): String {
    val sb = StringBuilder()
    val logText = if (logFile != null && logFile.isFile) {
        runCatching { logFile.readText() }.getOrElse { "(failed reading log: ${it.message})" }
    } else {
        ""
    }
    if (logText.isNotBlank()) {
        sb.appendLine(logText.trimEnd())
    } else {
        sb.appendLine("(no game log yet)")
    }
    val latestCrash = crashDir
        ?.takeIf { it.isDirectory }
        ?.listFiles { f -> f.isFile && f.name.endsWith(".txt") }
        ?.maxByOrNull { it.lastModified() }
    if (latestCrash != null) {
        val crashText = runCatching { latestCrash.readText() }.getOrDefault("")
        if (crashText.isNotBlank() && !logText.contains(latestCrash.name)) {
            sb.appendLine()
            sb.appendLine("=== Latest Crash Report: ${latestCrash.name} ===")
            sb.appendLine(crashText.trimEnd())
        } else if (crashText.isNotBlank() && !logText.contains(crashText.take(120))) {
            sb.appendLine()
            sb.appendLine("=== Latest Crash Report: ${latestCrash.name} ===")
            sb.appendLine(crashText.trimEnd())
        }
    }
    return sb.toString()
}

fun collectInstanceLog(dataRoot: String, instanceId: String): String =
    collectInstanceLogFromFiles(
        File(dataRoot, "instances/$instanceId/logs/android-latest.log"),
        File(dataRoot, "instances/$instanceId/.minecraft/crash-reports"),
    )
