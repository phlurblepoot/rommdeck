//! Android entry points called from Kotlin (`RommDeckNative.kt`), design 01 §1.6.
//!
//! | Kotlin (`dev.rommdeck.app.RommDeckNative`) | Rust |
//! |---|---|
//! | `init(context)` | stores the JavaVM and Context, initialises `ndk-context`, `rustls-platform-verifier` and `rd_platform::android` |
//! | `launcherResumed(displayId)` | `rd_platform::signals::publish(LauncherResumed)` |
//! | `padKey(...)` | [`translate_key`], then `rd_input::push` |
//! | `padMotion(...)` | [`MotionTranslator`], then `rd_input::push` |
//! | `padConnected(deviceId, connected)` | `rd_input::push(Connected / Disconnected)` |
//! | `padInfo(deviceId, vendorId, productId, name)` | [`pad_info`], then `rd_input::identify` (the controller family for button glyphs) |
//! | `deviceStatus(batteryLevel, plugged, network)` | `rd_platform::device::push` (the status bar's battery and network) |
//!
//! The gamepad calls run on the UI thread for every event, so they take
//! primitive arguments only and never touch JNI themselves. Translating Android
//! key codes and axes into [`PadEvent`]s is plain Rust, tested on any OS.

use std::collections::HashMap;

use rd_input::{PadAxis, PadButton, PadEvent, PadInfo, PadKind};

/// `android.view.KeyEvent` key codes RommDeck reads from controllers.
mod keycode {
    pub const BACK: i32 = 4;
    pub const DPAD_UP: i32 = 19;
    pub const DPAD_DOWN: i32 = 20;
    pub const DPAD_LEFT: i32 = 21;
    pub const DPAD_RIGHT: i32 = 22;
    pub const DPAD_CENTER: i32 = 23;
    pub const BUTTON_A: i32 = 96;
    pub const BUTTON_B: i32 = 97;
    pub const BUTTON_X: i32 = 99;
    pub const BUTTON_Y: i32 = 100;
    pub const BUTTON_L1: i32 = 102;
    pub const BUTTON_R1: i32 = 103;
    pub const BUTTON_L2: i32 = 104;
    pub const BUTTON_R2: i32 = 105;
    pub const BUTTON_THUMBL: i32 = 106;
    pub const BUTTON_THUMBR: i32 = 107;
    pub const BUTTON_START: i32 = 108;
    pub const BUTTON_SELECT: i32 = 109;
    pub const BUTTON_MODE: i32 = 110;
}

/// `KeyEvent.ACTION_DOWN` / `ACTION_UP`.
const ACTION_DOWN: i32 = 0;
const ACTION_UP: i32 = 1;

/// The positional button for an Android key code from a controller.
///
/// Android names face buttons by Xbox position (`BUTTON_A` is the bottom one),
/// which is what [`PadButton`] uses too. A vendor "Nintendo layout" switch
/// swaps the key codes before they reach us. `KEYCODE_BACK` from a controller
/// (some pads and remotes send it for their back key) counts as `East`, the
/// Back button.
pub(crate) fn button_for_keycode(code: i32) -> Option<PadButton> {
    use keycode::*;
    Some(match code {
        BUTTON_A | DPAD_CENTER => PadButton::South,
        BUTTON_B | BACK => PadButton::East,
        BUTTON_X => PadButton::West,
        BUTTON_Y => PadButton::North,
        BUTTON_L1 => PadButton::LeftShoulder,
        BUTTON_R1 => PadButton::RightShoulder,
        BUTTON_L2 => PadButton::LeftTrigger,
        BUTTON_R2 => PadButton::RightTrigger,
        BUTTON_THUMBL => PadButton::LeftStick,
        BUTTON_THUMBR => PadButton::RightStick,
        BUTTON_START => PadButton::Start,
        BUTTON_SELECT => PadButton::Select,
        BUTTON_MODE => PadButton::Guide,
        DPAD_UP => PadButton::DpadUp,
        DPAD_DOWN => PadButton::DpadDown,
        DPAD_LEFT => PadButton::DpadLeft,
        DPAD_RIGHT => PadButton::DpadRight,
        _ => return None,
    })
}

/// What Kotlin does with a key event from a controller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum KeyOutcome {
    /// Not a controller button: Flutter gets the event.
    PassThrough,
    /// A controller button: Kotlin consumes the event, and this event (if any)
    /// goes to the input hub. Key repeats are consumed without an event,
    /// because the hub runs its own repeat.
    Consume(Option<PadEvent>),
}

/// Translates one `KeyEvent` from a gamepad, joystick or D-pad source.
pub(crate) fn translate_key(
    device: i32,
    key_code: i32,
    action: i32,
    repeat_count: i32,
    time_ms: i64,
) -> KeyOutcome {
    let Some(button) = button_for_keycode(key_code) else {
        return KeyOutcome::PassThrough;
    };
    let pressed = match action {
        ACTION_DOWN if repeat_count == 0 => true,
        ACTION_UP => false,
        // Repeats and the deprecated ACTION_MULTIPLE.
        _ => return KeyOutcome::Consume(None),
    };
    KeyOutcome::Consume(Some(PadEvent::Button {
        device: device as u32,
        button,
        pressed,
        timestamp_ms: time_ms.max(0) as u64,
    }))
}

/// One `MotionEvent` from a joystick source, already read by Kotlin.
///
/// Sticks run from -1 to 1 (down and right positive), triggers from 0 to 1.
/// The HAT axes carry the D-pad on most controllers: -1, 0 or 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct MotionSample {
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub hat_x: f32,
    pub hat_y: f32,
}

const AXES: [PadAxis; 6] = [
    PadAxis::LeftX,
    PadAxis::LeftY,
    PadAxis::RightX,
    PadAxis::RightY,
    PadAxis::LeftTrigger,
    PadAxis::RightTrigger,
];

impl MotionSample {
    fn axes(&self) -> [f32; 6] {
        [
            self.left_x,
            self.left_y,
            self.right_x,
            self.right_y,
            self.left_trigger,
            self.right_trigger,
        ]
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct PadState {
    axes: [f32; 6],
    /// D-pad direction from the HAT axes: -1, 0 or 1 on each axis.
    hat: (i8, i8),
}

fn hat_direction(value: f32) -> i8 {
    if value <= -0.5 {
        -1
    } else if value >= 0.5 {
        1
    } else {
        0
    }
}

fn hat_button(axis_is_x: bool, direction: i8) -> Option<PadButton> {
    match (axis_is_x, direction) {
        (true, -1) => Some(PadButton::DpadLeft),
        (true, 1) => Some(PadButton::DpadRight),
        (false, -1) => Some(PadButton::DpadUp),
        (false, 1) => Some(PadButton::DpadDown),
        _ => None,
    }
}

/// Turns joystick samples into [`PadEvent`]s: HAT axes become D-pad presses
/// and releases, and each stick or trigger axis that moved becomes an `Axis`
/// event. Keeps the last sample per device so unchanged axes send nothing.
#[derive(Debug, Default)]
pub(crate) struct MotionTranslator {
    pads: HashMap<u32, PadState>,
}

impl MotionTranslator {
    pub(crate) fn translate(
        &mut self,
        device: u32,
        sample: MotionSample,
        time_ms: u64,
        mut emit: impl FnMut(PadEvent),
    ) {
        let state = self.pads.entry(device).or_default();
        let hat = (hat_direction(sample.hat_x), hat_direction(sample.hat_y));
        for (axis_is_x, old, new) in [(true, state.hat.0, hat.0), (false, state.hat.1, hat.1)] {
            if old == new {
                continue;
            }
            for (direction, pressed) in [(old, false), (new, true)] {
                if let Some(button) = hat_button(axis_is_x, direction) {
                    emit(PadEvent::Button {
                        device,
                        button,
                        pressed,
                        timestamp_ms: time_ms,
                    });
                }
            }
        }
        state.hat = hat;

        let axes = sample.axes();
        for ((axis, old), new) in AXES.iter().zip(state.axes.iter_mut()).zip(axes) {
            // NaN never equals itself; treat it as "no reading".
            if new.is_nan() || *old == new {
                continue;
            }
            *old = new;
            emit(PadEvent::Axis {
                device,
                axis: *axis,
                value: new,
                timestamp_ms: time_ms,
            });
        }
    }

    /// Drops a controller's state when it disconnects.
    pub(crate) fn forget(&mut self, device: u32) {
        self.pads.remove(&device);
    }
}

/// What `InputDevice` says about a controller. Android has no gamepad type,
/// so the family comes from the vendor id and the name
/// (`rd_input::family_of`). Ids outside 0..=65535 read as unknown (0).
pub(crate) fn pad_info(vendor_id: i32, product_id: i32, name: String) -> PadInfo {
    let id = |v: i32| u16::try_from(v).unwrap_or(0);
    PadInfo {
        vendor_id: id(vendor_id),
        product_id: id(product_id),
        name,
        kind: PadKind::Unknown,
    }
}

#[cfg(target_os = "android")]
mod jni_exports {
    use std::ffi::c_void;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::{Mutex, Once, PoisonError};

    use jni::errors::{LogErrorAndDefault, ThrowRuntimeExAndDefault};
    use jni::objects::{JClass, JObject, JString};
    use jni::sys::{jboolean, jclass, jfloat, jint, jlong, JNIEnv};
    use jni::{Env, EnvUnowned};
    use rd_input::PadEvent;
    use rd_platform::SessionSignal;

    use super::{pad_info, translate_key, KeyOutcome, MotionSample, MotionTranslator};

    static MOTION: Mutex<Option<MotionTranslator>> = Mutex::new(None);
    static NDK_CONTEXT: Once = Once::new();

    /// Runs `f`, turning a panic into `default`: a panic must never unwind into the JVM.
    fn guarded<T>(default: T, f: impl FnOnce() -> T) -> T {
        catch_unwind(AssertUnwindSafe(f)).unwrap_or(default)
    }

    /// Most critical first: without the TLS verifier, every HTTPS request
    /// would panic. The Kotlin class lookups come last, because a class
    /// stripped by a misconfigured R8 fails there.
    fn init(env: &mut Env, context: JObject) -> jni::errors::Result<()> {
        let mut result: jni::errors::Result<()> = Ok(());
        NDK_CONTEXT.call_once(|| {
            result = (|| {
                let vm = env.get_java_vm()?;
                // Leaked on purpose: ndk-context hands this reference out for the
                // life of the process.
                let context = env.new_global_ref(&context)?.into_raw();
                // SAFETY: both pointers are valid for the life of the process, and
                // `Once` makes this the only initialisation.
                unsafe {
                    ndk_context::initialize_android_context(
                        vm.get_raw().cast::<c_void>(),
                        context.cast::<c_void>(),
                    );
                }
                Ok(())
            })();
        });
        result?;

        // Idempotent: later calls keep the first context.
        rustls_platform_verifier::android::init_with_env(env, context)?;

        rd_platform::android::init(env)
    }

    /// `RommDeckNative.init(context: Context)`: called once from
    /// `MainActivity.onCreate` with the application context, before Flutter
    /// starts. Throws `RuntimeException` on failure.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_rommdeck_app_RommDeckNative_init<'local>(
        mut env: EnvUnowned<'local>,
        _class: JClass<'local>,
        context: JObject<'local>,
    ) {
        env.with_env(|env| init(env, context))
            .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// `RommDeckNative.launcherResumed(displayId: Int)`: RommDeck's activity on
    /// `display_id` resumed or regained focus (design 04 §4.7).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_rommdeck_app_RommDeckNative_launcherResumed(
        _env: *mut JNIEnv,
        _class: jclass,
        display_id: jint,
    ) {
        guarded((), || {
            rd_platform::signals::publish(SessionSignal::LauncherResumed { display_id })
        })
    }

    /// `RommDeckNative.padKey(deviceId, keyCode, action, repeatCount,
    /// eventTimeMs): Boolean`. Returns true when Kotlin must consume the event.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_rommdeck_app_RommDeckNative_padKey(
        _env: *mut JNIEnv,
        _class: jclass,
        device: jint,
        key_code: jint,
        action: jint,
        repeat_count: jint,
        time_ms: jlong,
    ) -> jboolean {
        guarded(false, || {
            match translate_key(device, key_code, action, repeat_count, time_ms) {
                KeyOutcome::PassThrough => false,
                KeyOutcome::Consume(event) => {
                    if let Some(event) = event {
                        rd_input::push(event);
                    }
                    true
                }
            }
        })
    }

    /// `RommDeckNative.padMotion(deviceId, leftX, leftY, rightX, rightY,
    /// leftTrigger, rightTrigger, hatX, hatY, eventTimeMs)`.
    #[unsafe(no_mangle)]
    #[allow(clippy::too_many_arguments)]
    pub extern "system" fn Java_dev_rommdeck_app_RommDeckNative_padMotion(
        _env: *mut JNIEnv,
        _class: jclass,
        device: jint,
        left_x: jfloat,
        left_y: jfloat,
        right_x: jfloat,
        right_y: jfloat,
        left_trigger: jfloat,
        right_trigger: jfloat,
        hat_x: jfloat,
        hat_y: jfloat,
        time_ms: jlong,
    ) {
        guarded((), || {
            let sample = MotionSample {
                left_x,
                left_y,
                right_x,
                right_y,
                left_trigger,
                right_trigger,
                hat_x,
                hat_y,
            };
            let mut motion = MOTION.lock().unwrap_or_else(PoisonError::into_inner);
            motion
                .get_or_insert_with(MotionTranslator::default)
                .translate(device as u32, sample, time_ms.max(0) as u64, rd_input::push);
        })
    }

    /// `RommDeckNative.padConnected(deviceId: Int, connected: Boolean)`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_rommdeck_app_RommDeckNative_padConnected(
        _env: *mut JNIEnv,
        _class: jclass,
        device: jint,
        connected: jboolean,
    ) {
        guarded((), || {
            let device = device as u32;
            if connected {
                rd_input::push(PadEvent::Connected { device });
            } else {
                if let Some(motion) = MOTION
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .as_mut()
                {
                    motion.forget(device);
                }
                rd_input::push(PadEvent::Disconnected { device });
            }
        })
    }

    /// `RommDeckNative.padInfo(deviceId, vendorId, productId, name)`: what
    /// Android knows about a controller, so the button hints can draw its
    /// family's glyphs. Called when the controller connects.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_rommdeck_app_RommDeckNative_padInfo<'local>(
        mut env: EnvUnowned<'local>,
        _class: JClass<'local>,
        device: jint,
        vendor_id: jint,
        product_id: jint,
        name: JString<'local>,
    ) {
        let name = env
            .with_env(|env| name.try_to_string(env))
            .resolve::<LogErrorAndDefault>();
        guarded((), || {
            rd_input::identify(device as u32, pad_info(vendor_id, product_id, name))
        })
    }

    /// `RommDeckNative.deviceStatus(batteryLevel, plugged, network)`: the
    /// battery (0–100, -1 unknown) and network (`rd_platform::device::
    /// network_code`), sent by `DeviceStatusMonitor` on every change.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_rommdeck_app_RommDeckNative_deviceStatus(
        _env: *mut JNIEnv,
        _class: jclass,
        battery_level: jint,
        plugged: jboolean,
        network: jint,
    ) {
        guarded((), || {
            rd_platform::device::push(rd_platform::device::from_android(
                battery_level,
                plugged,
                network,
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(button: PadButton, pressed: bool, time: u64) -> PadEvent {
        PadEvent::Button {
            device: 7,
            button,
            pressed,
            timestamp_ms: time,
        }
    }

    #[test]
    fn controller_key_codes_map_to_positional_buttons() {
        let table = [
            (96, PadButton::South),
            (23, PadButton::South),
            (97, PadButton::East),
            (4, PadButton::East),
            (99, PadButton::West),
            (100, PadButton::North),
            (102, PadButton::LeftShoulder),
            (103, PadButton::RightShoulder),
            (104, PadButton::LeftTrigger),
            (105, PadButton::RightTrigger),
            (106, PadButton::LeftStick),
            (107, PadButton::RightStick),
            (108, PadButton::Start),
            (109, PadButton::Select),
            (110, PadButton::Guide),
            (19, PadButton::DpadUp),
            (20, PadButton::DpadDown),
            (21, PadButton::DpadLeft),
            (22, PadButton::DpadRight),
        ];
        for (code, expected) in table {
            assert_eq!(button_for_keycode(code), Some(expected), "key code {code}");
        }
    }

    #[test]
    fn controller_descriptions_become_pad_info() {
        let table = [
            ((0x054c, 0x0ce6, "DualSense"), (0x054c, 0x0ce6)),
            (
                (0x045e, 0x0b13, "Xbox Wireless Controller"),
                (0x045e, 0x0b13),
            ),
            ((-1, 70000, "Built-in"), (0, 0)),
        ];
        for ((vendor, product, name), (v, p)) in table {
            let info = pad_info(vendor, product, name.into());
            assert_eq!((info.vendor_id, info.product_id), (v, p));
            assert_eq!(info.name, name);
            assert_eq!(info.kind, PadKind::Unknown);
        }
        assert_eq!(
            rd_input::family_of(&pad_info(0x057e, 0x2009, "Pro Controller".into())),
            rd_input::ControllerFamily::Nintendo
        );
    }

    #[test]
    fn other_key_codes_pass_through() {
        // Letters, Enter, volume, BUTTON_C/Z, BUTTON_1, MENU.
        for code in [29, 66, 24, 25, 98, 101, 188, 82] {
            assert_eq!(button_for_keycode(code), None, "key code {code}");
            assert_eq!(
                translate_key(7, code, ACTION_DOWN, 0, 1),
                KeyOutcome::PassThrough
            );
        }
    }

    #[test]
    fn presses_and_releases_become_button_events() {
        assert_eq!(
            translate_key(7, 96, ACTION_DOWN, 0, 1000),
            KeyOutcome::Consume(Some(button(PadButton::South, true, 1000)))
        );
        assert_eq!(
            translate_key(7, 96, ACTION_UP, 0, 1100),
            KeyOutcome::Consume(Some(button(PadButton::South, false, 1100)))
        );
    }

    #[test]
    fn repeats_are_consumed_without_an_event() {
        assert_eq!(
            translate_key(7, 19, ACTION_DOWN, 3, 1),
            KeyOutcome::Consume(None)
        );
        // ACTION_MULTIPLE
        assert_eq!(translate_key(7, 19, 2, 0, 1), KeyOutcome::Consume(None));
    }

    fn run(t: &mut MotionTranslator, sample: MotionSample, time: u64) -> Vec<PadEvent> {
        let mut out = Vec::new();
        t.translate(7, sample, time, |e| out.push(e));
        out
    }

    #[test]
    fn hat_axes_become_dpad_presses_and_releases() {
        let mut t = MotionTranslator::default();
        let left = MotionSample {
            hat_x: -1.0,
            ..Default::default()
        };
        assert_eq!(
            run(&mut t, left, 1),
            vec![button(PadButton::DpadLeft, true, 1)]
        );
        // Same direction again: nothing new.
        assert_eq!(run(&mut t, left, 2), vec![]);
        // Straight from left to right releases left first.
        let right = MotionSample {
            hat_x: 1.0,
            ..Default::default()
        };
        assert_eq!(
            run(&mut t, right, 3),
            vec![
                button(PadButton::DpadLeft, false, 3),
                button(PadButton::DpadRight, true, 3)
            ]
        );
        // Diagonal down-right, then centre.
        let diagonal = MotionSample {
            hat_x: 1.0,
            hat_y: 1.0,
            ..Default::default()
        };
        assert_eq!(
            run(&mut t, diagonal, 4),
            vec![button(PadButton::DpadDown, true, 4)]
        );
        assert_eq!(
            run(&mut t, MotionSample::default(), 5),
            vec![
                button(PadButton::DpadRight, false, 5),
                button(PadButton::DpadDown, false, 5)
            ]
        );
    }

    #[test]
    fn only_moved_axes_are_sent() {
        let mut t = MotionTranslator::default();
        assert_eq!(run(&mut t, MotionSample::default(), 1), vec![]);
        let sample = MotionSample {
            left_x: 0.5,
            right_trigger: 1.0,
            ..Default::default()
        };
        let axis = |axis, value, time| PadEvent::Axis {
            device: 7,
            axis,
            value,
            timestamp_ms: time,
        };
        assert_eq!(
            run(&mut t, sample, 2),
            vec![
                axis(PadAxis::LeftX, 0.5, 2),
                axis(PadAxis::RightTrigger, 1.0, 2)
            ]
        );
        assert_eq!(run(&mut t, sample, 3), vec![]);
        let sample = MotionSample {
            left_y: -0.25,
            right_x: 0.1,
            ..sample
        };
        assert_eq!(
            run(&mut t, sample, 4),
            vec![
                axis(PadAxis::LeftY, -0.25, 4),
                axis(PadAxis::RightX, 0.1, 4)
            ]
        );
        let sample = MotionSample {
            right_y: f32::NAN,
            left_trigger: 0.3,
            ..sample
        };
        assert_eq!(
            run(&mut t, sample, 5),
            vec![axis(PadAxis::LeftTrigger, 0.3, 5)]
        );
    }

    #[test]
    fn devices_are_tracked_separately_and_forgotten() {
        let mut t = MotionTranslator::default();
        let up = MotionSample {
            hat_y: -1.0,
            ..Default::default()
        };
        assert_eq!(run(&mut t, up, 1).len(), 1);
        let mut other = Vec::new();
        t.translate(8, up, 1, |e| other.push(e));
        assert_eq!(
            other,
            vec![PadEvent::Button {
                device: 8,
                button: PadButton::DpadUp,
                pressed: true,
                timestamp_ms: 1
            }]
        );
        t.forget(7);
        assert_eq!(run(&mut t, up, 2), vec![button(PadButton::DpadUp, true, 2)]);
    }
}
