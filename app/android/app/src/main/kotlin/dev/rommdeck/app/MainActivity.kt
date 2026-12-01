package dev.rommdeck.app

import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Display
import android.view.KeyEvent
import android.view.MotionEvent
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
    private lateinit var gamepad: GamepadCapture
    private lateinit var deviceStatus: DeviceStatusMonitor

    override fun onCreate(savedInstanceState: Bundle?) {
        // Before Flutter starts, so Rust is initialised before Dart first calls it.
        RommDeckNative.load(this)
        super.onCreate(savedInstanceState)
        gamepad = GamepadCapture(this).also { it.start() }
        deviceStatus = DeviceStatusMonitor(this).also { it.start() }
    }

    override fun onDestroy() {
        deviceStatus.stop()
        gamepad.stop()
        super.onDestroy()
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        PlatformChannel(this).register(flutterEngine.dartExecutor.binaryMessenger)
    }

    // Session-end signals (design 04 §4.7): coming back to RommDeck may mean the game ended.
    override fun onResume() {
        super.onResume()
        resumed = true
        reportResumed()
    }

    override fun onPause() {
        resumed = false
        handler.removeCallbacks(recheckResumed)
        super.onPause()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) reportResumed()
    }

    private val handler = Handler(Looper.getMainLooper())
    private var resumed = false

    // The core ignores a resume in a launch's first seconds (TrackerConfig.resume_grace,
    // 2 s), because some devices bring the launcher back while switching to the game.
    // If RommDeck is still in front once that has passed, the game is not running (it
    // closed at once, or never started), so report again and let its session end.
    private val recheckResumed = Runnable { if (resumed) sendResumed() }

    private fun reportResumed() {
        sendResumed()
        handler.removeCallbacks(recheckResumed)
        handler.postDelayed(recheckResumed, RESUME_RECHECK_MS)
    }

    private fun sendResumed() {
        if (RommDeckNative.isReady) RommDeckNative.launcherResumed(displayId())
    }

    private companion object {
        const val RESUME_RECHECK_MS = 2_500L
    }

    private fun displayId(): Int =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            display?.displayId ?: Display.DEFAULT_DISPLAY
        } else {
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay.displayId
        }

    // Controller input goes to the Rust input hub and is consumed (design 05 §5.6).
    override fun dispatchKeyEvent(event: KeyEvent): Boolean =
        gamepad.onKeyEvent(event) || super.dispatchKeyEvent(event)

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean =
        gamepad.onMotionEvent(event) || super.dispatchGenericMotionEvent(event)
}
