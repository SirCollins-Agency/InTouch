package agency.oneorigin.intouch

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.Uri

/**
 * Product decision: InTouch is UnifiedPush-only. There is deliberately no FCM
 * or Google Play Services path in this build. The receiver accepts content-free
 * wake hints, validates/distributor endpoint metadata, and schedules one
 * short-lived headless sync. A real distributor is still required on-device;
 * see docs/adr/0007-push-unifiedpush-only.md.
 */
object PushPolicy {
    const val UNIFIEDPUSH_ONLY: Boolean = true
    const val FCM_ENABLED: Boolean = false

    fun isAcceptableEndpoint(endpoint: String): Boolean {
        val uri = runCatching { Uri.parse(endpoint.trim()) }.getOrNull() ?: return false
        if (uri.scheme != "https") return false
        return !uri.host.isNullOrBlank()
    }
}

class UnifiedPushReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val session = SessionStore(context)
        when (intent.action) {
            ACTION_NEW_ENDPOINT -> {
                val endpoint = intent.getStringExtra("endpoint")?.trim().orEmpty()
                if (!PushPolicy.isAcceptableEndpoint(endpoint)) {
                    session.clearPushRegistration()
                    return
                }
                val instance = intent.getStringExtra("instance")
                    ?.takeIf { it.isNotBlank() }
                    ?: session.ensurePushInstance()
                val distributor = intent.getStringExtra("distributor")
                    ?: intent.`package`
                session.savePushRegistration(instance, endpoint, distributor)
            }
            ACTION_UNREGISTERED -> session.clearPushRegistration()
            ACTION_MESSAGE -> {
                // Never parse or display payload content here: a wake hint is
                // only a cue to sync, and the relay/envelopes stay authoritative.
                val now = System.currentTimeMillis()
                if (now - session.lastPushWakeAt < WAKE_COOLDOWN_MS) return
                session.lastPushWakeAt = now
                val pending = goAsync()
                HeadlessSync.run(context.applicationContext) { _, _ ->
                    runCatching { pending.finish() }
                }
            }
        }
    }

    companion object {
        const val ACTION_MESSAGE = "org.unifiedpush.android.connector.MESSAGE"
        const val ACTION_NEW_ENDPOINT = "org.unifiedpush.android.connector.NEW_ENDPOINT"
        const val ACTION_UNREGISTERED = "org.unifiedpush.android.connector.UNREGISTERED"
        private const val WAKE_COOLDOWN_MS = 5_000L
    }
}
