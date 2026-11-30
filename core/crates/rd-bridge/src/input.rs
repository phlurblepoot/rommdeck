//! Gamepad wiring (design 05 §5.6, 06 §6.5): the rd-input hub's navigation
//! actions go to Flutter as `AppEvent::Nav`. On desktop the SDL3 backend
//! feeds the hub; on Android the Kotlin glue calls `rd_input::push` over JNI.
//! While a game runs the hub is suspended ([`set_game_running`]).

use std::sync::Once;

use crate::api::app::emit;
use crate::api::types::{AppEvent, NavAction};

/// Connect the hub to the event stream and start the desktop backend. Safe to
/// call from every `app_start`; only the first call does anything.
pub(crate) fn start() {
    static START: Once = Once::new();
    START.call_once(|| {
        rd_input::set_nav_sink(|action| {
            emit(AppEvent::Nav {
                action: to_bridge(action),
            })
        });
        #[cfg(not(target_os = "android"))]
        rd_input::sdl::start();
    });
}

/// During play the controller belongs to the game (design 06 §6.5). On
/// desktop SDL reads pads in the background, so that they work whichever
/// RommDeck window has focus; the hub therefore also sees every press meant
/// for the game. So it is suspended while any game session runs, on every OS,
/// and resumes when the last one ends; inputs still held then stay silent
/// until released. Nothing is reserved for RommDeck during play: touch, mouse
/// and keyboard on its own windows still work. Each backend calls this after
/// every session start or end with whether a game is still running.
pub(crate) fn set_game_running(running: bool) {
    rd_input::set_suspended(running);
}

fn to_bridge(action: rd_input::NavAction) -> NavAction {
    use rd_input::NavAction as In;
    match action {
        In::Up => NavAction::Up,
        In::Down => NavAction::Down,
        In::Left => NavAction::Left,
        In::Right => NavAction::Right,
        In::Confirm => NavAction::Confirm,
        In::Back => NavAction::Back,
        In::Options => NavAction::Options,
        In::Search => NavAction::Search,
        In::TabPrev => NavAction::TabPrev,
        In::TabNext => NavAction::TabNext,
        In::PanelLeft => NavAction::PanelLeft,
        In::PanelRight => NavAction::PanelRight,
        In::Start => NavAction::Start,
        In::Select => NavAction::Select,
        In::SwapScreens => NavAction::SwapScreens,
        In::LetterPrev => NavAction::LetterPrev,
        In::LetterNext => NavAction::LetterNext,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_keeps_its_name_across_the_bridge() {
        use rd_input::NavAction as In;
        let all = [
            In::Up,
            In::Down,
            In::Left,
            In::Right,
            In::Confirm,
            In::Back,
            In::Options,
            In::Search,
            In::TabPrev,
            In::TabNext,
            In::PanelLeft,
            In::PanelRight,
            In::Start,
            In::Select,
            In::SwapScreens,
            In::LetterPrev,
            In::LetterNext,
        ];
        for action in all {
            assert_eq!(format!("{action:?}"), format!("{:?}", to_bridge(action)));
        }
    }
}
