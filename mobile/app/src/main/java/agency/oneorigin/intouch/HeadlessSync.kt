package agency.oneorigin.intouch

import android.content.Context
import android.util.Base64
import org.json.JSONObject
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Process-local marker so a headless background sync never locks a vault that
 * the foreground UI currently has open (and vice versa). It carries no secrets.
 */
object SessionState {
    @Volatile
    var foregroundUnlocked: Boolean = false
}

/**
 * Headless wake-up worker used by the UnifiedPush receiver.
 *
 * It unwraps the Keystore-backed background key, opens a strictly short-lived
 * session through the JNI bridge, runs one sync, wipes the plaintext key array
 * and locks again. No UI state, message content or key material is logged or
 * persisted by this path.
 */
object HeadlessSync {
    private val running = AtomicBoolean(false)
    const val DEFAULT_TTL_SECONDS = 120L

    fun run(
        context: Context,
        ttlSeconds: Long = DEFAULT_TTL_SECONDS,
        onFinished: (Int, String?) -> Unit = { _, _ -> },
    ) {
        if (!running.compareAndSet(false, true)) {
            onFinished(0, null)
            return
        }
        Thread({
            val app = context.applicationContext
            val session = SessionStore(app)
            val home = File(app.filesDir, "vault").absolutePath
            var key: ByteArray? = null
            var received = 0
            var error: String? = null
            var unlockedHeadless = false
            try {
                if (!File(home, "vault.json").exists() || !File(home, "intouch.db").exists()) {
                    error = "No local vault is configured."
                    return@Thread
                }
                if (SessionState.foregroundUnlocked) {
                    // Foreground session owns the vault; just sync under it.
                    val report = execute("sync", JSONObject().apply { put("home", home) })
                    received = report.optInt("received")
                } else {
                    val wrapper = BackgroundUnlock(session)
                    if (!wrapper.hasWrappedKey()) {
                        error = "Background sync is not enabled."
                        return@Thread
                    }
                    key = wrapper.load()
                    if (key == null) {
                        error = "Background key could not be unwrapped."
                        return@Thread
                    }
                    val encoded = Base64.encodeToString(
                        key,
                        Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP,
                    )
                    val ttl = ttlSeconds.coerceIn(1L, 900L)
                    execute(
                        "unlock_key_headless",
                        JSONObject().apply {
                            put("home", home)
                            put("key", encoded)
                            put("ttl_seconds", ttl)
                        },
                    )
                    unlockedHeadless = true
                    session.backgroundSessionExpiresAt =
                        System.currentTimeMillis() + ttl * 1000L
                    val report = execute("sync", JSONObject().apply { put("home", home) })
                    received = report.optInt("received")
                    if (received > 0 && !AppVisibility.foreground) {
                        Notifications.incoming(app, received)
                    }
                }
            } catch (failure: Throwable) {
                error = failure.message ?: "Background sync failed."
            } finally {
                key?.fill(0)
                session.backgroundSessionExpiresAt = 0L
                if (unlockedHeadless && !SessionState.foregroundUnlocked) {
                    runCatching { execute("lock", JSONObject().apply { put("home", home) }) }
                }
                running.set(false)
                onFinished(received, error)
            }
        }, "intouch-headless-sync").start()
    }

    private fun execute(op: String, request: JSONObject): JSONObject {
        NativeCore.loadError?.let { reason ->
            throw IllegalStateException("The InTouch native core failed to load ($reason).")
        }
        request.put("op", op)
        val raw = NativeCore.execute(request.toString())
        val response = JSONObject(raw)
        if (!response.optBoolean("ok", false)) {
            throw IllegalStateException(
                response.optString("error", "The background request could not be completed"),
            )
        }
        return response.getJSONObject("data")
    }
}
