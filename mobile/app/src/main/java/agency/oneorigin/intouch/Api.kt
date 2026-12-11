package agency.oneorigin.intouch

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

class InTouchException(message: String) : Exception(message)

/**
 * Typed wrapper around the JNI bridge. Every call is executed on an IO thread
 * because sealing envelopes and talking to relays can block.
 */
class InTouchApi(private val home: String) {

    suspend fun call(
        op: String,
        payload: JSONObject.() -> Unit = {},
    ): JSONObject = withContext(Dispatchers.IO) {
        NativeCore.loadError?.let { reason ->
            throw InTouchException(
                "The InTouch native core failed to load ($reason). " +
                    "This build is missing its arm64 library.",
            )
        }
        val request = JSONObject().apply {
            put("op", op)
            put("home", home)
            payload()
        }
        val raw = runCatching { NativeCore.execute(request.toString()) }
            .getOrElse { throw InTouchException("The InTouch core is unavailable: ${it.message}") }
        val response = runCatching { JSONObject(raw) }
            .getOrElse { throw InTouchException("The InTouch core returned an invalid response") }
        if (!response.optBoolean("ok", false)) {
            throw InTouchException(response.optString("error", "The request could not be completed"))
        }
        response.getJSONObject("data")
    }
}
