package agency.oneorigin.intouch

import android.os.Build
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import javax.crypto.Cipher

/**
 * One place for the fingerprint/face conversation. Wraps [QuickUnlock] in the
 * system prompt so the rest of the app can stay declarative: the gate asks for
 * an unlock, the profile asks to turn it on.
 */
class Biometrics(
    private val activity: FragmentActivity,
    private val session: SessionStore,
) {
    private val quickUnlock = QuickUnlock(session)

    fun supported(): Boolean = quickUnlock.isSupported(activity)

    fun enrolled(): Boolean = quickUnlock.hasWrappedKey()

    /** Wrap an unlocked vault key behind a fresh authentication. */
    fun enroll(vaultKey: ByteArray, onResult: (Boolean, String?) -> Unit) {
        val cipher = runCatching { quickUnlock.encryptCipher() }.getOrElse {
            vaultKey.fill(0)
            onResult(false, "Quick unlock is not available on this device.")
            return
        }
        prompt(
            title = "Quick unlock",
            subtitle = "Seal your vault key behind your fingerprint or face.",
            cipher = cipher,
            deviceCredential = false,
            negative = "Cancel",
            onSuccess = { authorised ->
                val authCipher = authorised.cryptoObject?.cipher ?: cipher
                runCatching {
                    quickUnlock.save(authCipher, vaultKey)
                }.onSuccess {
                    vaultKey.fill(0)
                    session.quickUnlockPrompted = true
                    onResult(true, null)
                }.onFailure {
                    vaultKey.fill(0)
                    quickUnlock.clear()
                    onResult(false, "Your key could not be sealed. Try again.")
                }
            },
            onError = { code, message ->
                vaultKey.fill(0)
                if (code == BiometricPrompt.ERROR_NEGATIVE_BUTTON ||
                    code == BiometricPrompt.ERROR_USER_CANCELED
                ) {
                    onResult(false, null)
                } else {
                    onResult(false, message)
                }
            },
        )
    }

    /** Unwrap the vault key after authentication, with a quiet passphrase fallback. */
    fun unlock(onKey: (ByteArray) -> Unit, onFallback: (String?) -> Unit) {
        val cipher = runCatching { quickUnlock.decryptCipher() }.getOrNull()
        if (cipher == null) {
            quickUnlock.clear()
            onFallback(null)
            return
        }
        prompt(
            title = "Welcome back",
            subtitle = "Unlock with your fingerprint or face.",
            cipher = cipher,
            deviceCredential = true,
            negative = "Use passphrase",
            onSuccess = { authorised ->
                val authCipher = authorised.cryptoObject?.cipher ?: cipher
                runCatching { quickUnlock.load(authCipher) }
                    .onSuccess(onKey)
                    .onFailure {
                        quickUnlock.clear()
                        onFallback("Quick unlock needs to be set up again. Use your passphrase.")
                    }
            },
            onError = { code, message ->
                when (code) {
                    BiometricPrompt.ERROR_NEGATIVE_BUTTON,
                    BiometricPrompt.ERROR_USER_CANCELED,
                    -> onFallback(null)

                    BiometricPrompt.ERROR_LOCKOUT ->
                        onFallback("Too many attempts. Try again in 30 seconds, or use your passphrase.")

                    BiometricPrompt.ERROR_LOCKOUT_PERMANENT ->
                        onFallback("Biometrics are locked. Use your passphrase to unlock.")

                    else -> onFallback(message)
                }
            },
        )
    }

    fun disable() {
        quickUnlock.clear()
        BackgroundUnlock(session).clear()
        session.quickUnlockPrompted = true
    }

    private fun prompt(
        title: String,
        subtitle: String,
        cipher: Cipher,
        deviceCredential: Boolean,
        negative: String,
        onSuccess: (BiometricPrompt.AuthenticationResult) -> Unit,
        onError: (Int, String) -> Unit,
    ) {
        val callback = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                onSuccess(result)
            }

            override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                onError(errorCode, errString.toString())
            }
        }
        val prompt = BiometricPrompt(
            activity,
            ContextCompat.getMainExecutor(activity),
            callback,
        )
        val builder = BiometricPrompt.PromptInfo.Builder()
            .setTitle(title)
            .setSubtitle(subtitle)
            .setConfirmationRequired(false)
        if (deviceCredential && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            builder.setAllowedAuthenticators(
                BiometricManager.Authenticators.BIOMETRIC_STRONG or
                    BiometricManager.Authenticators.DEVICE_CREDENTIAL,
            )
        } else {
            builder.setNegativeButtonText(negative)
        }
        runCatching { prompt.authenticate(builder.build(), BiometricPrompt.CryptoObject(cipher)) }
            .onFailure { onError(BiometricPrompt.ERROR_UNABLE_TO_PROCESS, it.message ?: "Unavailable.") }
    }
}
