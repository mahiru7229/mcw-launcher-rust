package com.mcw.launcher.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

fun JSONObject.optNonNullString(key: String, fallback: String = ""): String =
    if (isNull(key)) fallback else optString(key, fallback)

fun parseBridgeResponse(raw: String): Result<Any?> = runCatching {
    val root = JSONObject(raw)
    if (!root.optBoolean("ok", false)) {
        throw IllegalStateException(root.optString("error", "Unknown core error"))
    }
    if (root.isNull("data")) null else root.get("data")
}

object McwNative {
    init {
        System.loadLibrary("mcw_android")
    }

    interface ProgressCallback {
        fun onProgress(stage: String, message: String, current: Long, total: Long)
    }

    external fun init(rootPath: String): String
    external fun call(action: String, payloadJson: String): String
    external fun prepareInstance(instanceId: String, callback: ProgressCallback): String
    external fun installModpack(payloadJson: String, callback: ProgressCallback): String

    suspend fun initAsync(rootPath: String): Result<Any?> = withContext(Dispatchers.IO) {
        parseBridgeResponse(init(rootPath))
    }

    suspend fun callAsync(action: String, payload: JSONObject = JSONObject()): Result<Any?> =
        withContext(Dispatchers.IO) {
            parseBridgeResponse(call(action, payload.toString()))
        }

    suspend fun prepareAsync(
        instanceId: String,
        onProgress: (String, String, Long, Long) -> Unit,
    ): Result<Any?> = withContext(Dispatchers.IO) {
        val cb = object : ProgressCallback {
            override fun onProgress(stage: String, message: String, current: Long, total: Long) {
                onProgress(stage, message, current, total)
            }
        }
        parseBridgeResponse(prepareInstance(instanceId, cb))
    }

    suspend fun installModpackAsync(
        payload: JSONObject,
        onProgress: (String, String, Long, Long) -> Unit,
    ): Result<Any?> = withContext(Dispatchers.IO) {
        val cb = object : ProgressCallback {
            override fun onProgress(stage: String, message: String, current: Long, total: Long) {
                onProgress(stage, message, current, total)
            }
        }
        parseBridgeResponse(installModpack(payload.toString(), cb))
    }
}
