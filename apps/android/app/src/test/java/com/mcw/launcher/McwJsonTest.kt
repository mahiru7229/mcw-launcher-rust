package com.mcw.launcher

import com.mcw.launcher.core.parseBridgeResponse
import com.mcw.launcher.game.buildJvmArgv
import com.mcw.launcher.game.extractEnvArrays
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class McwJsonTest {
    @Test
    fun parsesOkObjectAndArray() {
        val objRes = parseBridgeResponse("""{"ok":true,"data":{"app_version":"1.4.0"}}""")
        assertTrue(objRes.isSuccess)
        assertEquals("1.4.0", (objRes.getOrThrow() as JSONObject).getString("app_version"))

        val arrRes = parseBridgeResponse("""{"ok":true,"data":[{"id":"a"}]}""")
        assertTrue(arrRes.isSuccess)
        assertEquals(1, (arrRes.getOrThrow() as JSONArray).length())

        val nullRes = parseBridgeResponse("""{"ok":true,"data":null}""")
        assertTrue(nullRes.isSuccess)
        assertNull(nullRes.getOrThrow())
    }

    @Test
    fun rejectsErrorEnvelopeAndMalformedJson() {
        val errRes = parseBridgeResponse("""{"ok":false,"error":"boom"}""")
        assertTrue(errRes.isFailure)
        assertEquals("boom", errRes.exceptionOrNull()?.message)

        assertTrue(parseBridgeResponse("not json").isFailure)
    }

    @Test
    fun buildsJvmArgvAndEnvArraysFromPlan() {
        val plan = JSONObject(
            """
            {
              "main_class": "net.minecraft.client.main.Main",
              "jvm_args": ["-Xmx2048M", "-Dos.name=Linux"],
              "game_args": ["--username", "Steve"],
              "env_vars": [["JAVA_HOME", "/rt/jre-17"], ["LIBGL_ES", "3"]]
            }
            """.trimIndent(),
        )
        assertArrayEquals(
            arrayOf("java", "-Xmx2048M", "-Dos.name=Linux", "net.minecraft.client.main.Main", "--username", "Steve"),
            buildJvmArgv(plan),
        )
        val (keys, vals) = extractEnvArrays(plan)
        assertArrayEquals(arrayOf("JAVA_HOME", "LIBGL_ES"), keys)
        assertArrayEquals(arrayOf("/rt/jre-17", "3"), vals)
    }
}
