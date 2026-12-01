//! Gamepad input hub (design 05 §5.6): every backend (SDL3 on desktop, Kotlin
//! capture on Android) pushes raw [`PadEvent`]s; the hub de-duplicates them,
//! applies the button layout and key repeat, and emits [`NavAction`]s that the
//! core routes to the surface holding the Control role.
//!
//! - [`push`] feeds the process-wide [`Hub`]; [`set_nav_sink`] receives its output.
//! - [`set_suspended`] stops delivery while a game owns the controller (design
//!   06 §6.5). Desktop backends read pads in the background, so without it
//!   the game's input would also drive RommDeck.
//! - [`Mapper`] is the pure state machine (timings and thresholds are the
//!   constants re-exported here); [`Hub`] runs it on a timer thread.
//! - The `sdl` module (feature `sdl`, desktop only) is the SDL3 gamepad backend.
//! - [`identify`] describes a pad; [`active_controller`] and
//!   [`set_controller_sink`] follow the pad in use and its
//!   [`ControllerFamily`] ([`controller`]), whose glyphs the button hints
//!   draw ([`glyphs`]).

use serde::{Deserialize, Serialize};

/// Physical buttons, named by position (Xbox naming: `South` = A).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    Start,
    Select,
    LeftStick,
    RightStick,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    Guide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PadAxis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    LeftTrigger,
    RightTrigger,
}

/// A raw event from a backend. `device` distinguishes controllers.
///
/// Axis values are normalised: sticks -1.0..=1.0 with Y negative upwards,
/// triggers 0.0..=1.0. `timestamp_ms` is the backend's own event time (any
/// origin, 0 if unknown); the hub times everything with its own clock and uses
/// it only to recognise the same press delivered twice.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PadEvent {
    Button {
        device: u32,
        button: PadButton,
        pressed: bool,
        timestamp_ms: u64,
    },
    Axis {
        device: u32,
        axis: PadAxis,
        value: f32,
        timestamp_ms: u64,
    },
    Connected {
        device: u32,
    },
    Disconnected {
        device: u32,
    },
}

/// What the UI acts on. Mirrors `rd_bridge::api::types::NavAction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NavAction {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Options,
    Search,
    TabPrev,
    TabNext,
    PanelLeft,
    PanelRight,
    Start,
    Select,
    SwapScreens,
    LetterPrev,
    LetterNext,
}

/// Face-button convention. `Nintendo` swaps confirm/back and X/Y meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ButtonLayout {
    #[default]
    Xbox,
    Nintendo,
}

// ---------- Hub entry points (stable contract) ----------

mod clock;
pub mod controller;
pub mod glyphs;
mod hub;
mod mapper;
#[cfg(feature = "sdl")]
pub mod sdl;

use std::sync::LazyLock;

pub use clock::{Clock, ManualClock, SystemClock};
pub use controller::{ActiveController, ControllerFamily, PadInfo, PadKind, family_of};
pub use hub::Hub;
pub use mapper::{
    AXIS_ENGAGE, AXIS_RELEASE, AXIS_SWITCH_MARGIN, DEDUP_WINDOW_MS, HOLD_SELECT_MS, Mapper,
    REPEAT_ACCEL_STEP_MS, REPEAT_DELAY_MS, REPEAT_MIN_INTERVAL_MS, REPEAT_START_INTERVAL_MS,
    action_for_button,
};

/// The process-wide hub every backend feeds.
static HUB: LazyLock<Hub> = LazyLock::new(Hub::with_system_clock);

/// Where navigation actions go (set once by the bridge, which forwards them to
/// the surface holding Control). Replaces any earlier sink. The sink is called
/// from the hub's own thread, one action at a time, in order.
pub fn set_nav_sink(sink: impl Fn(NavAction) + Send + Sync + 'static) {
    HUB.set_sink(sink);
}

/// Feed a raw event from any backend. Thread-safe and non-blocking: actions
/// are delivered to the sink from the hub thread, not from the caller.
pub fn push(event: PadEvent) {
    HUB.push(event);
}

/// Choose the face-button convention for presses from now on.
pub fn set_layout(layout: ButtonLayout) {
    HUB.set_layout(layout);
}

pub fn layout() -> ButtonLayout {
    HUB.layout()
}

/// Suspend navigation while a game runs, and resume it when the last one
/// ends (design 06 §6.5: during play the controller belongs to the game).
/// Nothing is delivered while suspended, and inputs still held when it
/// resumes stay silent until released, so the press that quit the game does
/// not act in RommDeck.
pub fn set_suspended(suspended: bool) {
    HUB.set_suspended(suspended);
}

pub fn is_suspended() -> bool {
    HUB.is_suspended()
}

/// Gamepads currently connected, by backend device id, ascending.
pub fn connected_devices() -> Vec<u32> {
    HUB.connected_devices()
}

/// Describe a pad (SDL type, vendor and product ids, name). Backends call it
/// when a pad connects; it may come before or after `Connected`.
pub fn identify(device: u32, info: PadInfo) {
    HUB.identify(device, info);
}

/// The pad in use now: the last to press a button, else the last connected.
pub fn active_controller() -> ActiveController {
    HUB.active_controller()
}

/// Where changes of the active controller go (set once by the bridge).
/// Called from the hub thread. Replaces any earlier sink.
pub fn set_controller_sink(sink: impl Fn(ActiveController) + Send + Sync + 'static) {
    HUB.set_controller_sink(sink);
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;

    /// The only test that touches the process-wide hub.
    #[test]
    fn global_entry_points_drive_the_shared_hub() {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        set_nav_sink(move |a| {
            let _ = tx.lock().unwrap().send(a);
        });
        let wait = Duration::from_secs(5);
        let press = |device, button, pressed| {
            push(PadEvent::Button {
                device,
                button,
                pressed,
                timestamp_ms: 0,
            })
        };

        assert_eq!(layout(), ButtonLayout::Xbox);
        push(PadEvent::Connected { device: 11 });
        assert_eq!(connected_devices(), vec![11]);
        press(11, PadButton::South, true);
        press(11, PadButton::South, false);
        assert_eq!(rx.recv_timeout(wait), Ok(NavAction::Confirm));

        set_layout(ButtonLayout::Nintendo);
        assert_eq!(layout(), ButtonLayout::Nintendo);
        std::thread::sleep(Duration::from_millis(DEDUP_WINDOW_MS + 5));
        press(11, PadButton::South, true);
        press(11, PadButton::South, false);
        assert_eq!(rx.recv_timeout(wait), Ok(NavAction::Back));
        set_layout(ButtonLayout::Xbox);

        // A game runs: the held button and new presses go nowhere.
        std::thread::sleep(Duration::from_millis(DEDUP_WINDOW_MS + 5));
        press(11, PadButton::North, true);
        assert_eq!(rx.recv_timeout(wait), Ok(NavAction::Search));
        set_suspended(true);
        assert!(is_suspended());
        press(11, PadButton::West, true);
        press(11, PadButton::West, false);
        set_suspended(false);
        assert!(!is_suspended());
        press(11, PadButton::North, false);
        std::thread::sleep(Duration::from_millis(DEDUP_WINDOW_MS + 5));
        press(11, PadButton::South, true);
        press(11, PadButton::South, false);
        assert_eq!(rx.recv_timeout(wait), Ok(NavAction::Confirm));

        push(PadEvent::Disconnected { device: 11 });
        assert!(connected_devices().is_empty());
    }
}
