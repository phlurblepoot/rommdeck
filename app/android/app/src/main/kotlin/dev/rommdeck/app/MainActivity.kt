package dev.rommdeck.app

import android.os.Build
import android.os.Bundle
import android.view.Display
import android.view.KeyEvent
import android.view.MotionEvent
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
    private lateinit var gamepad: GamepadCapture

    override fun onCreate(savedInstanceState: Bundle?) {
        // Before Flutter starts, so Rust is initialised before Dart first calls it.
        RommDeckNative.load(this)
        super.onCreate(savedInstanceState)
        gamepad = GamepadCapture(this).also { it.start() }
    }

    override fun onDestroy() {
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
        reportResumed()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) reportResumed()
    }

    private fun reportResumed() {
        if (RommDeckNative.isReady) RommDeckNative.launcherResumed(displayId())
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
