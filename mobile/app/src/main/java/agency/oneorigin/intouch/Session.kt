package agency.oneorigin.intouch

import android.content.Context
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.biometric.BiometricManager
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Small, non-secret preferences that make returning to InTouch feel continuous:
 * whether the welcome flow has been seen, the name to greet, and the wrapped
 * key material used for quick unlock. Vault contents never live here.
 */
class SessionStore(context: Context) {
    private val prefs = context.getSharedPreferences("intouch.session", Context.MODE_PRIVATE)

    var onboardingSeen: Boolean
        get() = prefs.getBoolean("onboarding_seen", false)
        set(value) = prefs.edit().putBoolean("onboarding_seen", value).apply()

    var tourSeen: Boolean
        get() = prefs.getBoolean("tour_seen", false)
        set(value) = prefs.edit().putBoolean("tour_seen", value).apply()

    var quickUnlockPrompted: Boolean
        get() = prefs.getBoolean("quick_unlock_prompted", false)
        set(value) = prefs.edit().putBoolean("quick_unlock_prompted", value).apply()

    var discoverable: Boolean
        get() = prefs.getBoolean("directory_listed", false)
        set(value) = prefs.edit().putBoolean("directory_listed", value).apply()

    var knownName: String?
        get() = prefs.getString("known_name", null)
        private set(value) = prefs.edit().putString("known_name", value).apply()

    var knownHandle: String?
        get() = prefs.getString("known_handle", null)
        private set(value) = prefs.edit().putString("known_handle", value).apply()

    var wrappedKey: String?
        get() = prefs.getString("quick_unlock_key", null)
        private set(value) = prefs.edit().putString("quick_unlock_key", value).apply()

    var wrappedIv: String?
        get() = prefs.getString("quick_unlock_iv", null)
        private set(value) = prefs.edit().putString("quick_unlock_iv", value).apply()

    fun rememberIdentity(displayName: String?, handle: String?) {
        val name = displayName?.trim()?.takeIf { it.isNotBlank() } ?: return
        val cleanHandle = handle?.trim()?.takeIf { it.isNotBlank() } ?: return
        if (name == knownName && cleanHandle == knownHandle) return
        knownName = name
        knownHandle = cleanHandle
    }

    fun hasQuickUnlock(): Boolean = !wrappedKey.isNullOrBlank() && !wrappedIv.isNullOrBlank()

    fun saveQuickUnlock(iv: String, wrapped: String) {
        wrappedIv = iv
        wrappedKey = wrapped
    }

    fun clearQuickUnlock() {
        wrappedKey = null
        wrappedIv = null
    }

    fun forgetIdentity() {
        prefs.edit()
            .remove("known_name")
            .remove("known_handle")
            .apply()
    }

    fun resetForFreshStart() {
        prefs.edit().clear().apply()
    }
}

/**
 * Two-tap re-entry: the 256-bit vault key is wrapped with an Android Keystore
 * AES-GCM key that requires biometric or device-credential authentication for
 * every use. The passphrase itself is never stored.
 */
class QuickUnlock(private val session: SessionStore) {

    fun isSupported(context: Context): Boolean {
        val manager = BiometricManager.from(context)
        return manager.canAuthenticate(allowedAuthenticators()) ==
            BiometricManager.BIOMETRIC_SUCCESS
    }

    fun hasWrappedKey(): Boolean = session.hasQuickUnlock() && keyOrNull() != null

    /** A cipher ready for the authentication prompt to authorise a new wrap. */
    fun encryptCipher(): Cipher {
        val key = keyOrNull()
        val candidate = Cipher.getInstance(TRANSFORMATION)
        return try {
            candidate.init(Cipher.ENCRYPT_MODE, key ?: createKey())
            candidate
        } catch (_: KeyPermanentlyInvalidatedException) {
            // Biometrics were re-enrolled; the old alias can never be used again.
            deleteKey()
            session.clearQuickUnlock()
            Cipher.getInstance(TRANSFORMATION).apply { init(Cipher.ENCRYPT_MODE, createKey()) }
        }
    }

    /** A cipher ready for the authentication prompt to unwrap an existing key. */
    fun decryptCipher(): Cipher? {
        val key = keyOrNull() ?: return null
        val iv = session.wrappedIv
            ?.let { Base64.decode(it, Base64.NO_WRAP) }
            ?: return null
        return try {
            Cipher.getInstance(TRANSFORMATION).apply {
                init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, iv))
            }
        } catch (_: KeyPermanentlyInvalidatedException) {
            clear()
            null
        }
    }

    fun save(cipher: Cipher, plaintext: ByteArray) {
        val wrapped = cipher.doFinal(plaintext)
        session.saveQuickUnlock(
            Base64.encodeToString(cipher.iv, Base64.NO_WRAP),
            Base64.encodeToString(wrapped, Base64.NO_WRAP),
        )
    }

    fun load(cipher: Cipher): ByteArray {
        val wrapped = session.wrappedKey
            ?.let { Base64.decode(it, Base64.NO_WRAP) }
            ?: error("Quick unlock is not set up.")
        return cipher.doFinal(wrapped)
    }

    fun clear() {
        deleteKey()
        session.clearQuickUnlock()
    }

    private fun deleteKey() {
        runCatching {
            val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
            if (store.containsAlias(ALIAS)) store.deleteEntry(ALIAS)
        }
    }

    private fun keyOrNull(): SecretKey? = runCatching {
        val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        store.getKey(ALIAS, null) as? SecretKey
    }.getOrNull()

    private fun createKey(): SecretKey {
        val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        if (store.containsAlias(ALIAS)) store.deleteEntry(ALIAS)
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        val builder = KeyGenParameterSpec.Builder(
            ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setUserAuthenticationRequired(true)
            .setInvalidatedByBiometricEnrollment(true)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            builder.setUserAuthenticationParameters(0, allowedAuthenticators())
        } else {
            @Suppress("DEPRECATION")
            builder.setUserAuthenticationValidityDurationSeconds(-1)
        }
        generator.init(builder.build())
        return generator.generateKey()
    }

    companion object {
        const val KEYSTORE = "AndroidKeyStore"
        private const val ALIAS = "intouch.quick_unlock"
        private const val TRANSFORMATION = "AES/GCM/NoPadding"

        fun allowedAuthenticators(): Int = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            BiometricManager.Authenticators.BIOMETRIC_STRONG or
                BiometricManager.Authenticators.DEVICE_CREDENTIAL
        } else {
            BiometricManager.Authenticators.BIOMETRIC_STRONG
        }
    }
}
