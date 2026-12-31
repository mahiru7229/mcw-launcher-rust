package com.mcw.launcher

import com.mcw.launcher.core.optNonNullString
import com.mcw.launcher.core.parseBridgeResponse
import com.mcw.launcher.game.DebugOverlayConfig
import com.mcw.launcher.game.HudControlPos
import com.mcw.launcher.game.HudLayoutConfig
import com.mcw.launcher.game.MCW_RUNTIME_ACCESS_TOKEN_PLACEHOLDER
import com.mcw.launcher.game.TouchGameplayConfig
import com.mcw.launcher.game.applyLiveAuthToken
import com.mcw.launcher.game.buildJvmArgv
import com.mcw.launcher.game.extractEnvArrays
import com.mcw.launcher.game.mapAndroidKeyToGlfw
import com.mcw.launcher.game.mapSurfaceToFramebuffer
import com.mcw.launcher.game.scaledFramebufferDim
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
        assertArrayEquals(
            arrayOf(
                "java",
                "-Xmx2048M",
                "-Dos.name=Linux",
                "-Dmcw.native.dir=/app/lib/arm64",
                "-Djna.boot.library.path=/app/lib/arm64",
                "-Djna.nosys=false",
                "-Djna.nounpack=true",
                "-Djava.library.path=/app/lib/arm64",
                "-Dorg.lwjgl.librarypath=/app/lib/arm64",
                "net.minecraft.client.main.Main",
                "--username",
                "Steve",
            ),
            buildJvmArgv(plan, "/app/lib/arm64"),
        )
        val rendererPlan = JSONObject(
            """
            {
              "renderer_lib": "/rt/renderers/mobileglues/libmobileglues.so",
              "natives_dir": "/cache/natives",
              "main_class": "net.minecraft.client.main.Main",
              "jvm_args": [
                "-Djava.library.path=/data/app/old/lib/arm64:/cache/natives",
                "-Dorg.lwjgl.opengl.libname=libmobileglues.so",
                "-Dorg.lwjgl.librarypath=/data/app/old/lib/arm64",
                "-Djava.library.path=/cache/natives"
              ],
              "game_args": []
            }
            """.trimIndent(),
        )
        val upgraded = buildJvmArgv(rendererPlan, "/data/app/new/lib/arm64")
        assertEquals(1, upgraded.count { it.startsWith("-Djava.library.path=") })
        assertTrue(upgraded.contains("-Dmcw.native.dir=/data/app/new/lib/arm64"))
        assertTrue(upgraded.contains("-Dorg.lwjgl.opengl.libname=/rt/renderers/mobileglues/libmobileglues.so"))
        assertTrue(
            upgraded.contains(
                "-Djava.library.path=/rt/renderers/mobileglues:/data/app/new/lib/arm64:/cache/natives",
            ),
        )
        assertTrue(
            upgraded.contains(
                "-Dorg.lwjgl.librarypath=/rt/renderers/mobileglues:/data/app/new/lib/arm64:/cache/natives",
            ),
        )
        val (keys, vals) = extractEnvArrays(plan)
        assertArrayEquals(arrayOf("JAVA_HOME", "LIBGL_ES"), keys)
        assertArrayEquals(arrayOf("/rt/jre-17", "3"), vals)
    }

    @Test
    fun mapsSurfaceCoordsAndAppliesLiveAuthTokenInMemory() {
        val (fx, fy) = mapSurfaceToFramebuffer(540f, 360f, 1080, 720, 1920, 1080)
        assertEquals(960.0, fx, 0.01)
        assertEquals(540.0, fy, 0.01)

        val plan = JSONObject(
            """
            {
              "game_args": ["--username", "Old", "--accessToken", "$MCW_RUNTIME_ACCESS_TOKEN_PLACEHOLDER", "--uuid", "0"]
            }
            """.trimIndent(),
        )
        val auth = JSONObject("""{"player_name":"Steve","access_token":"live-tok","uuid":"abc123"}""")
        val patched = applyLiveAuthToken(plan, auth)
        val args = patched.getJSONArray("game_args")
        assertEquals("Steve", args.getString(1))
        assertEquals("live-tok", args.getString(3))
        assertEquals("abc123", args.getString(5))
        assertEquals(MCW_RUNTIME_ACCESS_TOKEN_PLACEHOLDER, plan.getJSONArray("game_args").getString(3))
    }

    @Test
    fun optNonNullStringTreatsJsonNullAsEmptyFallback() {
        val obj = JSONObject("""{"libjli_path":null,"renderer_lib":"/tmp/gl.so"}""")
        assertEquals("", obj.optNonNullString("libjli_path"))
        assertEquals("/tmp/gl.so", obj.optNonNullString("renderer_lib"))
    }

    @Test
    fun roundtripsHudLayoutAndDebugOverlayConfigJson() {
        val layout = HudLayoutConfig(
            movePad = HudControlPos(0.18f, 0.70f, 1.2f),
            actionPad = HudControlPos(0.84f, 0.65f, 0.9f),
            hotbar = HudControlPos(0.50f, 0.90f, 1.0f),
            invStrip = HudControlPos(0.08f, 0.45f, 1.1f),
            debugHud = HudControlPos(0.22f, 0.20f, 1.05f),
        )
        val parsedLayout = HudLayoutConfig.fromJson(layout.toJson())
        assertEquals(0.18f, parsedLayout.movePad.xFrac, 0.001f)
        assertEquals(1.2f, parsedLayout.movePad.scale, 0.001f)
        assertEquals(0.84f, parsedLayout.actionPad.xFrac, 0.001f)
        assertEquals(0.08f, parsedLayout.invStrip.xFrac, 0.001f)
        assertEquals(0.22f, parsedLayout.debugHud.xFrac, 0.001f)
        assertEquals(1.05f, parsedLayout.debugHud.scale, 0.001f)

        val dbg = DebugOverlayConfig(
            enabled = true,
            horizontal = true,
            showFps = true,
            showRam = false,
            showDisplay = true,
            showCpu = false,
            showGpu = true,
        )
        val parsedDbg = DebugOverlayConfig.fromJson(dbg.toJson())
        assertEquals(dbg, parsedDbg)
    }

    @Test
    fun clampsGameplayConfigAndMapsTouchAtScaledResolution() {
        val clamped = TouchGameplayConfig.fromJson(
            JSONObject("""{"render_scale":0.1,"look_sensitivity":9.0}"""),
        )
        assertEquals(0.5f, clamped.renderScale, 0.001f)
        assertEquals(3.0f, clamped.lookSensitivity, 0.001f)

        val valid = TouchGameplayConfig(renderScale = 0.65f, lookSensitivity = 1.8f)
        val roundtrip = TouchGameplayConfig.fromJson(valid.toJson())
        assertEquals(0.65f, roundtrip.renderScale, 0.001f)
        assertEquals(1.8f, roundtrip.lookSensitivity, 0.001f)

        val fbW = scaledFramebufferDim(2400, 0.5f)
        val fbH = scaledFramebufferDim(1080, 0.5f)
        assertEquals(1200, fbW)
        assertEquals(540, fbH)

        val (cx, cy) = mapSurfaceToFramebuffer(1200f, 540f, 2400, 1080, fbW, fbH)
        assertEquals(600.0, cx, 0.01)
        assertEquals(270.0, cy, 0.01)

        val (ex, ey) = mapSurfaceToFramebuffer(2400f, 1080f, 2400, 1080, fbW, fbH)
        assertEquals(1200.0, ex, 0.01)
        assertEquals(540.0, ey, 0.01)
    }

    @Test
    fun mapsHardwareAndroidKeysToGlfw() {
        assertEquals(87, mapAndroidKeyToGlfw(android.view.KeyEvent.KEYCODE_W))
        assertEquals(65, mapAndroidKeyToGlfw(android.view.KeyEvent.KEYCODE_A))
        assertEquals(48, mapAndroidKeyToGlfw(android.view.KeyEvent.KEYCODE_0))
        assertEquals(256, mapAndroidKeyToGlfw(android.view.KeyEvent.KEYCODE_ESCAPE))
        assertEquals(257, mapAndroidKeyToGlfw(android.view.KeyEvent.KEYCODE_ENTER))
        assertEquals(292, mapAndroidKeyToGlfw(android.view.KeyEvent.KEYCODE_F3))
        assertEquals(294, mapAndroidKeyToGlfw(android.view.KeyEvent.KEYCODE_F5))
        assertEquals(340, mapAndroidKeyToGlfw(android.view.KeyEvent.KEYCODE_SHIFT_LEFT))
        assertNull(mapAndroidKeyToGlfw(android.view.KeyEvent.KEYCODE_VOLUME_UP))
    }
}
