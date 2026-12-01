package dev.rommdeck.app

import android.content.Context
import android.util.Log

/**
 * The Rust core's JNI surface (design 01 §1.6). The `external` functions are
 * implemented in `core/crates/rd-bridge/src/android.rs`; Rust in turn calls the
 * static methods of [Launcher], [Packages] and [SecretStore].
 *
 * The same `librd_bridge.so` is also opened by Dart over FFI. Loading it here
 * first, before Flutter starts, means the JavaVM, the application context and
 * the TLS verifier are ready before any Dart code reaches Rust.
 */
object RommDeckNative {
    private const val TAG = "RommDeckNative"

    @Volatile
    private var context: Context? = null

    /** True once the library is loaded and [init] succeeded. Native calls are skipped until then. */
    @Volatile
    var isReady = false
        private set

    /** The application context, for the objects Rust calls. */
    val appContext: Context
        get() = context ?: error("RommDeckNative.load() has not run")

    /** Loads `librd_bridge.so` and initialises it. Safe to call more than once. */
    @Synchronized
    fun load(context: Context) {
        if (this.context != null) return
        val app = context.applicationContext
        this.context = app
        try {
            System.loadLibrary("rd_bridge")
            init(app)
            isReady = true
        } catch (e: Throwable) {
            // UnsatisfiedLinkError, or the RuntimeException Rust throws when init fails.
            Log.e(TAG, "Native core failed to start; gamepad capture and launching are off", e)
        }
    }

    /** Hands Rust the JavaVM and [context]; initialises ndk-context and rustls-platform-verifier. */
    @JvmStatic
    external fun init(context: Context)

    /** RommDeck's activity on [displayId] resumed or regained focus (a game may have ended). */
    @JvmStatic
    external fun launcherResumed(displayId: Int)

    /**
     * A key event from a gamepad, joystick or D-pad source. Returns true when the key is a
     * controller button, which the caller must then consume.
     */
    @JvmStatic
    external fun padKey(deviceId: Int, keyCode: Int, action: Int, repeatCount: Int, eventTimeMs: Long): Boolean

    /** One joystick motion sample: sticks -1..1, triggers 0..1, HAT (D-pad) -1, 0 or 1. */
    @JvmStatic
    external fun padMotion(
        deviceId: Int,
        leftX: Float,
        leftY: Float,
        rightX: Float,
        rightY: Float,
        leftTrigger: Float,
        rightTrigger: Float,
        hatX: Float,
        hatY: Float,
        eventTimeMs: Long,
    )

    /** A controller was connected or disconnected. */
    @JvmStatic
    external fun padConnected(deviceId: Int, connected: Boolean)

    /**
     * What Android knows about a controller ([android.view.InputDevice]'s vendor and product ids
     * and name), so the button hints can draw its family's glyphs (design 05 §5.1).
     */
    @JvmStatic
    external fun padInfo(deviceId: Int, vendorId: Int, productId: Int, name: String)

    /**
     * The status bar's battery and network (design 05 §5.1): [batteryLevel] 0..100 or -1 when
     * unknown, [network] one of [DeviceStatusMonitor]'s `NETWORK_*` codes.
     */
    @JvmStatic
    external fun deviceStatus(batteryLevel: Int, plugged: Boolean, network: Int)
}
