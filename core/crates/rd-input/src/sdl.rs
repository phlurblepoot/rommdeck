//! Desktop gamepad backend (design 05 §5.6): SDL3's gamepad API, with its
//! built-in GameControllerDB mappings, on a dedicated thread.
//!
//! SDL is built from source and linked statically (`sdl3-sys` with
//! `build-from-source-static`), with only the joystick, HIDAPI and sensor
//! subsystems; no video, audio or rendering. Background events are on, so pads
//! work whichever window (or no window) has focus. Extra mappings can be given
//! the usual SDL ways: the `SDL_GAMECONTROLLERCONFIG` environment variable, or
//! a file named by `SDL_GAMECONTROLLERCONFIG_FILE`.
//!
//! Building (SDL's CMake build runs inside `cargo build`, about a minute):
//! - All: CMake (3.16+, 3.24+ on macOS) and a C compiler.
//! - Linux: install `libudev-dev` for udev hot-plug (loaded at run time);
//!   without it SDL falls back to watching `/dev/input`.
//! - Windows: MSVC (Visual Studio Build Tools) or MinGW-w64; the system
//!   libraries SDL needs are linked into `rd_bridge.dll` by rustc.
//! - macOS: Xcode command-line tools. The app links `librd_bridge.a` as a
//!   static library, and rustc does not pass native link flags through a
//!   staticlib, so the app target must link what SDL needs itself:
//!   `-framework IOKit -framework ForceFeedback -framework GameController
//!   -framework Carbon -framework Cocoa -framework Foundation -framework CoreVideo
//!   -framework CoreMedia -weak_framework CoreHaptics
//!   -weak_framework UniformTypeIdentifiers -liconv`
//!   (in `app/rust_builder/macos/rd_bridge.podspec`).

use std::collections::HashMap;
use std::ffi::CStr;
use std::sync::Once;
use std::time::Duration;

use sdl3_sys::events::{
    SDL_EVENT_GAMEPAD_ADDED, SDL_EVENT_GAMEPAD_AXIS_MOTION, SDL_EVENT_GAMEPAD_BUTTON_DOWN,
    SDL_EVENT_GAMEPAD_BUTTON_UP, SDL_EVENT_GAMEPAD_REMOVED, SDL_Event, SDL_PollEvent,
};
use sdl3_sys::gamepad::{
    SDL_CloseGamepad, SDL_Gamepad, SDL_GamepadAxis, SDL_GamepadButton, SDL_GamepadType,
    SDL_GetGamepadName, SDL_GetGamepadProduct, SDL_GetGamepadType, SDL_GetGamepadVendor,
    SDL_OpenGamepad,
};
use sdl3_sys::hints::{
    SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, SDL_HINT_JOYSTICK_ENHANCED_REPORTS,
    SDL_HINT_NO_SIGNAL_HANDLERS, SDL_SetHint,
};
use sdl3_sys::init::{SDL_INIT_GAMEPAD, SDL_Init};

use crate::{PadAxis, PadButton, PadEvent, PadInfo, PadKind};

/// How often the SDL thread polls while a gamepad is open.
const ACTIVE_POLL: Duration = Duration::from_millis(4);
/// How often it polls for hot-plugged gamepads while none is open.
const IDLE_POLL: Duration = Duration::from_millis(50);

/// Start the SDL gamepad thread, feeding the process-wide hub ([`crate::push`]).
/// Idempotent and non-blocking; if SDL cannot initialise, the failure is
/// logged and the app carries on without desktop gamepads.
pub fn start() {
    static START: Once = Once::new();
    START.call_once(|| {
        if let Err(err) = std::thread::Builder::new()
            .name("rd-input-sdl".into())
            .spawn(run)
        {
            tracing::warn!(%err, "could not start the SDL gamepad thread");
        }
    });
}

/// The SDL thread. Every SDL call happens here, so SDL treats this thread as
/// its event thread.
fn run() {
    // SAFETY: plain C calls with NUL-terminated static strings; SDL is used from
    // this thread only.
    let ok = unsafe {
        SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr());
        // SDL must not take over SIGINT/SIGTERM in a Flutter app.
        SDL_SetHint(SDL_HINT_NO_SIGNAL_HANDLERS, c"1".as_ptr());
        // Do not switch PlayStation/Switch pads into enhanced report mode: it
        // breaks DirectInput for emulators that read the pad themselves.
        SDL_SetHint(SDL_HINT_JOYSTICK_ENHANCED_REPORTS, c"auto".as_ptr());
        SDL_Init(SDL_INIT_GAMEPAD)
    };
    if !ok {
        tracing::warn!(error = %sdl_error(), "SDL gamepad init failed; desktop gamepads disabled");
        return;
    }
    tracing::info!("SDL gamepad backend started");

    let mut open: HashMap<u32, *mut SDL_Gamepad> = HashMap::new();
    loop {
        // SAFETY: SDL_Event is a plain C union; all-zero is a valid (empty) value.
        let mut event: SDL_Event = unsafe { std::mem::zeroed() };
        // SAFETY: `event` is a valid out-pointer; SDL was initialised on this thread.
        while unsafe { SDL_PollEvent(&mut event) } {
            // SAFETY: `type` is valid for every event, and each arm reads the
            // union member that SDL documents for that event type.
            unsafe {
                let kind = event.r#type;
                if kind == SDL_EVENT_GAMEPAD_ADDED.0 {
                    let id = event.gdevice.which;
                    let pad = SDL_OpenGamepad(id);
                    if pad.is_null() {
                        tracing::warn!(device = id.0, error = %sdl_error(), "could not open gamepad");
                        continue;
                    }
                    let info = PadInfo {
                        vendor_id: SDL_GetGamepadVendor(pad),
                        product_id: SDL_GetGamepadProduct(pad),
                        name: c_str(SDL_GetGamepadName(pad)),
                        kind: map_kind(SDL_GetGamepadType(pad)),
                    };
                    tracing::info!(
                        device = id.0,
                        name = %info.name,
                        vendor = info.vendor_id,
                        product = info.product_id,
                        kind = ?info.kind,
                        "gamepad added"
                    );
                    open.insert(id.0, pad);
                    crate::identify(id.0, info);
                    crate::push(PadEvent::Connected { device: id.0 });
                } else if kind == SDL_EVENT_GAMEPAD_REMOVED.0 {
                    let id = event.gdevice.which;
                    if let Some(pad) = open.remove(&id.0) {
                        SDL_CloseGamepad(pad);
                    }
                    crate::push(PadEvent::Disconnected { device: id.0 });
                } else if kind == SDL_EVENT_GAMEPAD_BUTTON_DOWN.0
                    || kind == SDL_EVENT_GAMEPAD_BUTTON_UP.0
                {
                    let e = event.gbutton;
                    if let Some(button) = map_button(SDL_GamepadButton(i32::from(e.button))) {
                        crate::push(PadEvent::Button {
                            device: e.which.0,
                            button,
                            pressed: e.down,
                            timestamp_ms: ns_to_ms(e.timestamp),
                        });
                    }
                } else if kind == SDL_EVENT_GAMEPAD_AXIS_MOTION.0 {
                    let e = event.gaxis;
                    if let Some((axis, value)) =
                        map_axis(SDL_GamepadAxis(i32::from(e.axis)), e.value)
                    {
                        crate::push(PadEvent::Axis {
                            device: e.which.0,
                            axis,
                            value,
                            timestamp_ms: ns_to_ms(e.timestamp),
                        });
                    }
                }
            }
        }
        std::thread::sleep(if open.is_empty() {
            IDLE_POLL
        } else {
            ACTIVE_POLL
        });
    }
}

/// SDL's gamepad type (which respects SDL's type override hint) to ours.
fn map_kind(kind: SDL_GamepadType) -> PadKind {
    match kind {
        SDL_GamepadType::STANDARD => PadKind::Standard,
        SDL_GamepadType::XBOX360 => PadKind::Xbox360,
        SDL_GamepadType::XBOXONE => PadKind::XboxOne,
        SDL_GamepadType::PS3 => PadKind::Ps3,
        SDL_GamepadType::PS4 => PadKind::Ps4,
        SDL_GamepadType::PS5 => PadKind::Ps5,
        SDL_GamepadType::NINTENDO_SWITCH_PRO => PadKind::SwitchPro,
        SDL_GamepadType::NINTENDO_SWITCH_JOYCON_LEFT => PadKind::JoyconLeft,
        SDL_GamepadType::NINTENDO_SWITCH_JOYCON_RIGHT => PadKind::JoyconRight,
        SDL_GamepadType::NINTENDO_SWITCH_JOYCON_PAIR => PadKind::JoyconPair,
        SDL_GamepadType::GAMECUBE => PadKind::GameCube,
        SDL_GamepadType::STEAM => PadKind::Steam,
        _ => PadKind::Unknown,
    }
}

/// SDL's positional gamepad buttons to ours. Paddles, touchpad and misc buttons
/// have no navigation meaning.
fn map_button(button: SDL_GamepadButton) -> Option<PadButton> {
    Some(match button {
        SDL_GamepadButton::SOUTH => PadButton::South,
        SDL_GamepadButton::EAST => PadButton::East,
        SDL_GamepadButton::WEST => PadButton::West,
        SDL_GamepadButton::NORTH => PadButton::North,
        SDL_GamepadButton::BACK => PadButton::Select,
        SDL_GamepadButton::GUIDE => PadButton::Guide,
        SDL_GamepadButton::START => PadButton::Start,
        SDL_GamepadButton::LEFT_STICK => PadButton::LeftStick,
        SDL_GamepadButton::RIGHT_STICK => PadButton::RightStick,
        SDL_GamepadButton::LEFT_SHOULDER => PadButton::LeftShoulder,
        SDL_GamepadButton::RIGHT_SHOULDER => PadButton::RightShoulder,
        SDL_GamepadButton::DPAD_UP => PadButton::DpadUp,
        SDL_GamepadButton::DPAD_DOWN => PadButton::DpadDown,
        SDL_GamepadButton::DPAD_LEFT => PadButton::DpadLeft,
        SDL_GamepadButton::DPAD_RIGHT => PadButton::DpadRight,
        _ => return None,
    })
}

/// SDL's axis and raw value to ours, normalised: sticks -1..=1 with Y negative
/// upwards (SDL's convention too), triggers 0..=1.
fn map_axis(axis: SDL_GamepadAxis, raw: i16) -> Option<(PadAxis, f32)> {
    let stick = (f32::from(raw) / 32767.0).clamp(-1.0, 1.0);
    let trigger = stick.max(0.0);
    Some(match axis {
        SDL_GamepadAxis::LEFTX => (PadAxis::LeftX, stick),
        SDL_GamepadAxis::LEFTY => (PadAxis::LeftY, stick),
        SDL_GamepadAxis::RIGHTX => (PadAxis::RightX, stick),
        SDL_GamepadAxis::RIGHTY => (PadAxis::RightY, stick),
        SDL_GamepadAxis::LEFT_TRIGGER => (PadAxis::LeftTrigger, trigger),
        SDL_GamepadAxis::RIGHT_TRIGGER => (PadAxis::RightTrigger, trigger),
        _ => return None,
    })
}

/// SDL timestamps are nanoseconds since SDL started.
fn ns_to_ms(ns: u64) -> u64 {
    ns / 1_000_000
}

fn sdl_error() -> String {
    c_str(sdl3_sys::error::SDL_GetError())
}

fn c_str(p: *const std::ffi::c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: SDL returns NUL-terminated strings that stay valid until the next
    // SDL call on this thread; we copy immediately.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_navigation_button() {
        let table = [
            (SDL_GamepadButton::SOUTH, PadButton::South),
            (SDL_GamepadButton::EAST, PadButton::East),
            (SDL_GamepadButton::WEST, PadButton::West),
            (SDL_GamepadButton::NORTH, PadButton::North),
            (SDL_GamepadButton::BACK, PadButton::Select),
            (SDL_GamepadButton::GUIDE, PadButton::Guide),
            (SDL_GamepadButton::START, PadButton::Start),
            (SDL_GamepadButton::LEFT_STICK, PadButton::LeftStick),
            (SDL_GamepadButton::RIGHT_STICK, PadButton::RightStick),
            (SDL_GamepadButton::LEFT_SHOULDER, PadButton::LeftShoulder),
            (SDL_GamepadButton::RIGHT_SHOULDER, PadButton::RightShoulder),
            (SDL_GamepadButton::DPAD_UP, PadButton::DpadUp),
            (SDL_GamepadButton::DPAD_DOWN, PadButton::DpadDown),
            (SDL_GamepadButton::DPAD_LEFT, PadButton::DpadLeft),
            (SDL_GamepadButton::DPAD_RIGHT, PadButton::DpadRight),
        ];
        for (sdl, ours) in table {
            assert_eq!(map_button(sdl), Some(ours), "{}", sdl.0);
        }
        assert_eq!(map_button(SDL_GamepadButton::MISC1), None);
        assert_eq!(map_button(SDL_GamepadButton::TOUCHPAD), None);
        assert_eq!(map_button(SDL_GamepadButton::INVALID), None);
    }

    #[test]
    fn normalises_axes() {
        assert_eq!(
            map_axis(SDL_GamepadAxis::LEFTX, i16::MAX),
            Some((PadAxis::LeftX, 1.0))
        );
        assert_eq!(
            map_axis(SDL_GamepadAxis::LEFTY, i16::MIN),
            Some((PadAxis::LeftY, -1.0))
        );
        assert_eq!(
            map_axis(SDL_GamepadAxis::RIGHTX, 0),
            Some((PadAxis::RightX, 0.0))
        );
        let (axis, v) = map_axis(SDL_GamepadAxis::RIGHTY, 16384).unwrap();
        assert_eq!(axis, PadAxis::RightY);
        assert!((v - 0.5).abs() < 0.001);
        assert_eq!(
            map_axis(SDL_GamepadAxis::LEFT_TRIGGER, i16::MAX),
            Some((PadAxis::LeftTrigger, 1.0))
        );
        assert_eq!(
            map_axis(SDL_GamepadAxis::RIGHT_TRIGGER, 0),
            Some((PadAxis::RightTrigger, 0.0))
        );
        assert_eq!(map_axis(SDL_GamepadAxis::INVALID, 100), None);
    }

    #[test]
    fn maps_gamepad_types() {
        let table = [
            (SDL_GamepadType::UNKNOWN, PadKind::Unknown),
            (SDL_GamepadType::STANDARD, PadKind::Standard),
            (SDL_GamepadType::XBOX360, PadKind::Xbox360),
            (SDL_GamepadType::XBOXONE, PadKind::XboxOne),
            (SDL_GamepadType::PS3, PadKind::Ps3),
            (SDL_GamepadType::PS4, PadKind::Ps4),
            (SDL_GamepadType::PS5, PadKind::Ps5),
            (SDL_GamepadType::NINTENDO_SWITCH_PRO, PadKind::SwitchPro),
            (
                SDL_GamepadType::NINTENDO_SWITCH_JOYCON_LEFT,
                PadKind::JoyconLeft,
            ),
            (
                SDL_GamepadType::NINTENDO_SWITCH_JOYCON_RIGHT,
                PadKind::JoyconRight,
            ),
            (
                SDL_GamepadType::NINTENDO_SWITCH_JOYCON_PAIR,
                PadKind::JoyconPair,
            ),
            (SDL_GamepadType::GAMECUBE, PadKind::GameCube),
            (SDL_GamepadType::STEAM, PadKind::Steam),
            (SDL_GamepadType::COUNT, PadKind::Unknown),
        ];
        for (sdl, ours) in table {
            assert_eq!(map_kind(sdl), ours, "{}", sdl.0);
        }
    }

    #[test]
    fn converts_sdl_timestamps() {
        assert_eq!(ns_to_ms(1_234_567_890), 1234);
    }
}
