//! Gamepad input hub (design 05 §5.6): every backend (SDL3 on desktop, Kotlin
//! capture on Android) pushes raw [`PadEvent`]s; the hub de-duplicates them,
//! applies the button layout and key repeat, and emits [`NavAction`]s that the
//! core routes to the surface holding the Control role.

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
