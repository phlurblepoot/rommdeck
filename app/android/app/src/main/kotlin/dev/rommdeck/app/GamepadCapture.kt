package dev.rommdeck.app

import android.content.Context
import android.hardware.input.InputManager
import android.util.SparseBooleanArray
import android.view.InputDevice
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.MotionEvent
import kotlin.math.max

/**
 * Forwards controller input to the Rust input hub (design 05 §5.6, design 08
 * "Gamepads"). Every activity that shows RommDeck UI calls [onKeyEvent] and
 * [onMotionEvent] first from `dispatchKeyEvent` / `dispatchGenericMotionEvent`,
 * and consumes the event when they return true, so Flutter never sees a
 * controller event twice. Keyboard, mouse and touch input passes through.
 *
 * Calls into Rust take primitive arguments only; mapping key codes and axes to
 * `rd_input::PadEvent` happens in `rd-bridge/src/android.rs`. Main thread only.
 */
class GamepadCapture(context: Context) : InputManager.InputDeviceListener {
    private val inputManager = context.getSystemService(InputManager::class.java)
    private val pads = HashSet<Int>()

    /** Per device: right stick on AXIS_Z/RZ (Android's default) or on AXIS_RX/RY. */
    private val rightStickOnZ = SparseBooleanArray()

    /** Starts watching controllers and reports the ones already connected. */
    fun start() {
        inputManager.registerInputDeviceListener(this, null)
        InputDevice.getDeviceIds().forEach(::onInputDeviceAdded)
    }

    fun stop() {
        inputManager.unregisterInputDeviceListener(this)
    }

    /** True when [event] came from a controller button and has been forwarded; consume it. */
    fun onKeyEvent(event: KeyEvent): Boolean {
        if (!RommDeckNative.isReady || !isControllerKey(event)) return false
        return RommDeckNative.padKey(
            event.deviceId,
            event.keyCode,
            event.action,
            event.repeatCount,
            event.eventTime,
        )
    }

    /** True when [event] is joystick motion and has been forwarded; consume it. */
    fun onMotionEvent(event: MotionEvent): Boolean {
        if (!RommDeckNative.isReady) return false
        if (!event.isFromSource(InputDevice.SOURCE_JOYSTICK)) return false
        if (event.actionMasked != MotionEvent.ACTION_MOVE) return false
        val onZ = rightStickOnZ(event)
        RommDeckNative.padMotion(
            event.deviceId,
            event.getAxisValue(MotionEvent.AXIS_X),
            event.getAxisValue(MotionEvent.AXIS_Y),
            event.getAxisValue(if (onZ) MotionEvent.AXIS_Z else MotionEvent.AXIS_RX),
            event.getAxisValue(if (onZ) MotionEvent.AXIS_RZ else MotionEvent.AXIS_RY),
            // Some controllers report the triggers as brake and gas.
            max(event.getAxisValue(MotionEvent.AXIS_LTRIGGER), event.getAxisValue(MotionEvent.AXIS_BRAKE)),
            max(event.getAxisValue(MotionEvent.AXIS_RTRIGGER), event.getAxisValue(MotionEvent.AXIS_GAS)),
            event.getAxisValue(MotionEvent.AXIS_HAT_X),
            event.getAxisValue(MotionEvent.AXIS_HAT_Y),
            event.eventTime,
        )
        return true
    }

    private fun isControllerKey(event: KeyEvent): Boolean {
        if (event.deviceId == KeyCharacterMap.VIRTUAL_KEYBOARD) return false
        if (event.isFromSource(InputDevice.SOURCE_GAMEPAD) || event.isFromSource(InputDevice.SOURCE_JOYSTICK)) {
            return true
        }
        if (!event.isFromSource(InputDevice.SOURCE_DPAD)) return false
        // Full keyboards report their arrow keys as SOURCE_DPAD too. Those stay with
        // Flutter, which needs them in text fields; remotes and D-pad-only devices do not.
        return event.device?.keyboardType != InputDevice.KEYBOARD_TYPE_ALPHABETIC
    }

    private fun rightStickOnZ(event: MotionEvent): Boolean {
        val id = event.deviceId
        val index = rightStickOnZ.indexOfKey(id)
        if (index >= 0) return rightStickOnZ.valueAt(index)
        val device = event.device
        val onZ = device == null ||
            device.getMotionRange(MotionEvent.AXIS_Z, InputDevice.SOURCE_JOYSTICK) != null ||
            device.getMotionRange(MotionEvent.AXIS_RX, InputDevice.SOURCE_JOYSTICK) == null
        rightStickOnZ.put(id, onZ)
        return onZ
    }

    private fun isController(deviceId: Int): Boolean {
        val device = InputDevice.getDevice(deviceId) ?: return false
        return !device.isVirtual &&
            (device.supportsSource(InputDevice.SOURCE_GAMEPAD) || device.supportsSource(InputDevice.SOURCE_JOYSTICK))
    }

    private fun report(deviceId: Int, connected: Boolean) {
        if (!RommDeckNative.isReady) return
        if (connected) {
            // Before Connected, so the hub knows the family when the pad becomes active.
            InputDevice.getDevice(deviceId)?.let { device ->
                RommDeckNative.padInfo(deviceId, device.vendorId, device.productId, device.name ?: "")
            }
        }
        RommDeckNative.padConnected(deviceId, connected)
    }

    override fun onInputDeviceAdded(deviceId: Int) {
        if (isController(deviceId) && pads.add(deviceId)) report(deviceId, true)
    }

    override fun onInputDeviceRemoved(deviceId: Int) {
        rightStickOnZ.delete(deviceId)
        if (pads.remove(deviceId)) report(deviceId, false)
    }

    override fun onInputDeviceChanged(deviceId: Int) {
        rightStickOnZ.delete(deviceId)
        val controller = isController(deviceId)
        if (controller && pads.add(deviceId)) {
            report(deviceId, true)
        } else if (!controller && pads.remove(deviceId)) {
            report(deviceId, false)
        }
    }
}
