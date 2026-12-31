package com.mcw.launcher.ui

import android.content.Context
import android.content.res.Resources
import android.net.Uri
import android.provider.OpenableColumns
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mcw.launcher.ui.theme.McwElevated
import com.mcw.launcher.ui.theme.McwJetBrainsMono
import com.mcw.launcher.ui.theme.McwText
import com.mcw.launcher.ui.theme.McwTextMuted
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

internal val LocalMcwResources = staticCompositionLocalOf<Resources> {
    error("LocalMcwResources not provided")
}

@Composable
internal fun tr(@StringRes id: Int): String = LocalMcwResources.current.getString(id)

internal fun loadLanguagePref(dataRoot: String): String = runCatching {
    val raw = File(dataRoot, "config/android-language.txt").readText().trim().lowercase()
    if (raw == "en" || raw == "vi") raw else "system"
}.getOrDefault("system")

internal fun saveLanguagePref(dataRoot: String, lang: String) {
    runCatching {
        val clean = if (lang == "en" || lang == "vi") lang else "system"
        val f = File(dataRoot, "config/android-language.txt")
        f.parentFile?.mkdirs()
        f.writeText(clean)
    }
}

internal fun JSONArray.toObjectList(): List<JSONObject> =
    (0 until length()).map { getJSONObject(it) }

internal fun formatDownloads(count: Long): String = when {
    count >= 1_000_000L -> "${"%.1f".format(count / 1_000_000.0)}M"
    count >= 1_000L -> "${"%.1f".format(count / 1_000.0)}K"
    else -> count.toString()
}

internal fun formatBytes(bytes: Long): String = when {
    bytes >= 1024L * 1024L -> "${"%.1f".format(bytes / (1024.0 * 1024.0))} MB"
    bytes >= 1024L -> "${"%.0f".format(bytes / 1024.0)} KB"
    bytes > 0L -> "$bytes B"
    else -> ""
}

internal fun sanitizeTempFileName(raw: String, fallback: String = "import.bin"): String {
    val clean = raw.substringAfterLast('/').substringAfterLast('\\').trim()
    return clean.ifBlank { fallback }
}

internal fun copyUriToCache(context: Context, uri: Uri, prefix: String = "rt-"): File {
    var displayName = "import.bin"
    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
        if (c.moveToFirst()) {
            displayName = c.getString(0) ?: displayName
        }
    }
    val safeName = sanitizeTempFileName(displayName)
    val out = File(context.cacheDir, "$prefix$safeName")
    context.contentResolver.openInputStream(uri)?.use { input ->
        out.outputStream().use { output -> input.copyTo(output) }
    } ?: error("Cannot open selected file")
    return out
}

@Composable
internal fun McwBadge(
    text: String,
    color: Color = McwTextMuted,
    containerColor: Color = McwElevated,
) {
    Surface(
        color = containerColor,
        shape = RoundedCornerShape(6.dp),
    ) {
        Text(
            text = text,
            color = color,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
            fontFamily = McwJetBrainsMono,
            modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
        )
    }
}

@Composable
internal fun DebugSettingRow(label: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = McwText, fontSize = 13.sp, modifier = Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
