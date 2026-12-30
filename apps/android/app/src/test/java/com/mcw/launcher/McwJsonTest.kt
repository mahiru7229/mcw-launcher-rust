package com.mcw.launcher

import com.mcw.launcher.core.parseBridgeResponse
import org.json.JSONArray
import org.json.JSONObject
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
}
