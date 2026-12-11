package agency.oneorigin.intouch

/**
 * The only JNI entry point. All crypto, storage and networking lives in the
 * Rust core; Kotlin receives plain JSON command responses.
 */
object NativeCore {
    /**
     * Non-null when `libintouch_jni.so` could not be loaded (wrong ABI, or a
     * build that forgot to run cargo-ndk). Callers turn this into a clear error
     * instead of a process-killing `UnsatisfiedLinkError`.
     */
    val loadError: String? = runCatching { System.loadLibrary("intouch_jni") }
        .exceptionOrNull()
        ?.let { it.message ?: it::class.java.simpleName }

    external fun execute(request: String): String
}
