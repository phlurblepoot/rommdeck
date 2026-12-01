//! Button hints (design 05 §5.1): which hints show, and the glyph to draw for
//! each action on the active controller.
//!
//! A hint names an action ("Back"), and its glyph is the label printed on
//! the physical button that performs it. So the glyph depends on two
//! things: the button layout, which decides the button ([`button_for`], the
//! inverse of [`crate::action_for_button`]), and the controller family,
//! which decides that button's label ([`glyph_for`]). With the Nintendo
//! layout on, Confirm is the right-hand face button: "A" on a Nintendo pad,
//! "B" on an Xbox pad, the circle on a PlayStation pad.
//!
//! Glyphs are RommDeck's own simple drawings: letters, the four
//! PlayStation shapes, pills and a position diamond. No vendor artwork.

use serde::{Deserialize, Serialize};

use crate::{ButtonLayout, ControllerFamily, NavAction, PadButton};

/// How a glyph is drawn. The UI draws each shape; `Glyph::text` is the
/// letter or word inside (and what a screen reader says).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GlyphShape {
    /// A round face button with a letter.
    Letter,
    /// The PlayStation face buttons.
    Cross,
    Circle,
    Square,
    Triangle,
    /// An unrecognised pad's face button: four dots in a diamond with the
    /// button's position filled (`Glyph::position`).
    Position,
    /// A shoulder button: a wide pill.
    Bumper,
    /// A trigger: a pill with a rounded top.
    Trigger,
    /// Three short lines (the Xbox Menu button).
    Menu,
    /// Two overlapping rectangles (the Xbox View button).
    View,
    /// A plus or minus in a circle (Nintendo's + and −).
    Plus,
    Minus,
    /// A small text pill ("Start", "Options").
    Pill,
    /// A stick press: a ring with the stick's name.
    Stick,
    /// The D-pad: a cross.
    Dpad,
}

/// One button's glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glyph {
    pub shape: GlyphShape,
    pub text: &'static str,
    /// For face buttons: which one (by position), so a [`GlyphShape::Position`]
    /// glyph knows which dot to fill.
    pub position: Option<PadButton>,
}

/// The physical button that performs `action` with `layout`. Directions map
/// to the D-pad; screen swap is a held Select.
pub fn button_for(action: NavAction, layout: ButtonLayout) -> PadButton {
    let nintendo = layout == ButtonLayout::Nintendo;
    match action {
        NavAction::Confirm if nintendo => PadButton::East,
        NavAction::Confirm => PadButton::South,
        NavAction::Back if nintendo => PadButton::South,
        NavAction::Back => PadButton::East,
        NavAction::Options if nintendo => PadButton::North,
        NavAction::Options => PadButton::West,
        NavAction::Search if nintendo => PadButton::West,
        NavAction::Search => PadButton::North,
        NavAction::TabPrev => PadButton::LeftShoulder,
        NavAction::TabNext => PadButton::RightShoulder,
        NavAction::PanelLeft => PadButton::LeftTrigger,
        NavAction::PanelRight => PadButton::RightTrigger,
        NavAction::Start => PadButton::Start,
        NavAction::Select | NavAction::SwapScreens => PadButton::Select,
        NavAction::LetterPrev => PadButton::LeftStick,
        NavAction::LetterNext => PadButton::RightStick,
        NavAction::Up => PadButton::DpadUp,
        NavAction::Down => PadButton::DpadDown,
        NavAction::Left => PadButton::DpadLeft,
        NavAction::Right => PadButton::DpadRight,
    }
}

const fn g(shape: GlyphShape, text: &'static str) -> Glyph {
    Glyph {
        shape,
        text,
        position: None,
    }
}

const fn face(shape: GlyphShape, text: &'static str, position: PadButton) -> Glyph {
    Glyph {
        shape,
        text,
        position: Some(position),
    }
}

/// The label printed on `button` on a pad of `family`.
pub fn glyph_for(button: PadButton, family: ControllerFamily) -> Glyph {
    use ControllerFamily as F;
    use GlyphShape as S;
    use PadButton as B;
    match (family, button) {
        // Face buttons, by position.
        (F::Xbox, B::South) => face(S::Letter, "A", B::South),
        (F::Xbox, B::East) => face(S::Letter, "B", B::East),
        (F::Xbox, B::West) => face(S::Letter, "X", B::West),
        (F::Xbox, B::North) => face(S::Letter, "Y", B::North),
        (F::PlayStation, B::South) => face(S::Cross, "Cross", B::South),
        (F::PlayStation, B::East) => face(S::Circle, "Circle", B::East),
        (F::PlayStation, B::West) => face(S::Square, "Square", B::West),
        (F::PlayStation, B::North) => face(S::Triangle, "Triangle", B::North),
        (F::Nintendo, B::South) => face(S::Letter, "B", B::South),
        (F::Nintendo, B::East) => face(S::Letter, "A", B::East),
        (F::Nintendo, B::West) => face(S::Letter, "Y", B::West),
        (F::Nintendo, B::North) => face(S::Letter, "X", B::North),
        (F::Generic, B::South) => face(S::Position, "Bottom", B::South),
        (F::Generic, B::East) => face(S::Position, "Right", B::East),
        (F::Generic, B::West) => face(S::Position, "Left", B::West),
        (F::Generic, B::North) => face(S::Position, "Top", B::North),
        // Shoulders and triggers.
        (F::Xbox, B::LeftShoulder) => g(S::Bumper, "LB"),
        (F::Xbox, B::RightShoulder) => g(S::Bumper, "RB"),
        (F::Xbox, B::LeftTrigger) => g(S::Trigger, "LT"),
        (F::Xbox, B::RightTrigger) => g(S::Trigger, "RT"),
        (F::Nintendo, B::LeftShoulder) => g(S::Bumper, "L"),
        (F::Nintendo, B::RightShoulder) => g(S::Bumper, "R"),
        (F::Nintendo, B::LeftTrigger) => g(S::Trigger, "ZL"),
        (F::Nintendo, B::RightTrigger) => g(S::Trigger, "ZR"),
        (F::PlayStation | F::Generic, B::LeftShoulder) => g(S::Bumper, "L1"),
        (F::PlayStation | F::Generic, B::RightShoulder) => g(S::Bumper, "R1"),
        (F::PlayStation | F::Generic, B::LeftTrigger) => g(S::Trigger, "L2"),
        (F::PlayStation | F::Generic, B::RightTrigger) => g(S::Trigger, "R2"),
        // Start and Select.
        (F::Xbox, B::Start) => g(S::Menu, "Menu"),
        (F::Xbox, B::Select) => g(S::View, "View"),
        (F::PlayStation, B::Start) => g(S::Pill, "Options"),
        (F::PlayStation, B::Select) => g(S::Pill, "Share"),
        (F::Nintendo, B::Start) => g(S::Plus, "+"),
        (F::Nintendo, B::Select) => g(S::Minus, "−"),
        (F::Generic, B::Start) => g(S::Pill, "Start"),
        (F::Generic, B::Select) => g(S::Pill, "Select"),
        // Stick presses.
        (F::Xbox | F::Nintendo, B::LeftStick) => g(S::Stick, "LS"),
        (F::Xbox | F::Nintendo, B::RightStick) => g(S::Stick, "RS"),
        (F::PlayStation | F::Generic, B::LeftStick) => g(S::Stick, "L3"),
        (F::PlayStation | F::Generic, B::RightStick) => g(S::Stick, "R3"),
        (_, B::DpadUp | B::DpadDown | B::DpadLeft | B::DpadRight) => g(S::Dpad, "D-pad"),
        (_, B::Guide) => g(S::Pill, "Home"),
    }
}

/// The glyph of the button that performs `action`.
pub fn glyph_for_action(
    action: NavAction,
    family: ControllerFamily,
    layout: ButtonLayout,
) -> Glyph {
    glyph_for(button_for(action, layout), family)
}

/// When hints show (05 §5.1). Mirrors the `ButtonHints` preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum HintMode {
    /// Every hint the page offers.
    Always,
    /// Only actions a player would not guess (Argosy's rule).
    #[default]
    Contextual,
    Off,
}

/// Actions everyone knows: confirm, back, moving and switching tabs (the tab
/// bar shows its own bumpers).
pub fn is_obvious(action: NavAction) -> bool {
    matches!(
        action,
        NavAction::Confirm
            | NavAction::Back
            | NavAction::Up
            | NavAction::Down
            | NavAction::Left
            | NavAction::Right
            | NavAction::TabPrev
            | NavAction::TabNext
    )
}

/// The hints to show of those a page offers, in the page's order.
pub fn visible_hints(mode: HintMode, offered: &[NavAction]) -> Vec<NavAction> {
    match mode {
        HintMode::Off => Vec::new(),
        HintMode::Always => offered.to_vec(),
        HintMode::Contextual => offered
            .iter()
            .copied()
            .filter(|a| !is_obvious(*a))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_for_button;
    use ButtonLayout as L;
    use ControllerFamily as F;
    use NavAction as A;

    const ALL_ACTIONS: [NavAction; 17] = [
        A::Up,
        A::Down,
        A::Left,
        A::Right,
        A::Confirm,
        A::Back,
        A::Options,
        A::Search,
        A::TabPrev,
        A::TabNext,
        A::PanelLeft,
        A::PanelRight,
        A::Start,
        A::Select,
        A::SwapScreens,
        A::LetterPrev,
        A::LetterNext,
    ];

    #[test]
    fn button_for_inverts_the_mapper() {
        for layout in [L::Xbox, L::Nintendo] {
            for action in ALL_ACTIONS {
                let button = button_for(action, layout);
                match action_for_button(button, layout) {
                    // Directions and screen swap are not single presses.
                    None => assert!(matches!(action, A::Up | A::Down | A::Left | A::Right)),
                    Some(A::Select) if action == A::SwapScreens => {}
                    Some(back) => assert_eq!(back, action, "{action:?} {layout:?}"),
                }
            }
        }
    }

    #[test]
    fn face_glyphs_follow_family_and_layout() {
        // (action, family, layout) -> (shape, text)
        use GlyphShape as S;
        let table = [
            (A::Confirm, F::Xbox, L::Xbox, S::Letter, "A"),
            (A::Back, F::Xbox, L::Xbox, S::Letter, "B"),
            (A::Options, F::Xbox, L::Xbox, S::Letter, "X"),
            (A::Search, F::Xbox, L::Xbox, S::Letter, "Y"),
            // Nintendo layout on an Xbox pad: confirm is the right button.
            (A::Confirm, F::Xbox, L::Nintendo, S::Letter, "B"),
            (A::Back, F::Xbox, L::Nintendo, S::Letter, "A"),
            (A::Options, F::Xbox, L::Nintendo, S::Letter, "Y"),
            (A::Search, F::Xbox, L::Nintendo, S::Letter, "X"),
            // A Nintendo pad with the Nintendo layout reads as printed.
            (A::Confirm, F::Nintendo, L::Nintendo, S::Letter, "A"),
            (A::Back, F::Nintendo, L::Nintendo, S::Letter, "B"),
            (A::Options, F::Nintendo, L::Nintendo, S::Letter, "X"),
            (A::Search, F::Nintendo, L::Nintendo, S::Letter, "Y"),
            // ... and without it, the letters are crossed over.
            (A::Confirm, F::Nintendo, L::Xbox, S::Letter, "B"),
            (A::Back, F::Nintendo, L::Xbox, S::Letter, "A"),
            (A::Options, F::Nintendo, L::Xbox, S::Letter, "Y"),
            (A::Search, F::Nintendo, L::Xbox, S::Letter, "X"),
            (A::Confirm, F::PlayStation, L::Xbox, S::Cross, "Cross"),
            (A::Back, F::PlayStation, L::Xbox, S::Circle, "Circle"),
            (A::Options, F::PlayStation, L::Xbox, S::Square, "Square"),
            (A::Search, F::PlayStation, L::Xbox, S::Triangle, "Triangle"),
            (A::Confirm, F::PlayStation, L::Nintendo, S::Circle, "Circle"),
            (A::Back, F::PlayStation, L::Nintendo, S::Cross, "Cross"),
            (A::Confirm, F::Generic, L::Xbox, S::Position, "Bottom"),
            (A::Confirm, F::Generic, L::Nintendo, S::Position, "Right"),
            (A::Options, F::Generic, L::Xbox, S::Position, "Left"),
            (A::Search, F::Generic, L::Xbox, S::Position, "Top"),
        ];
        for (action, family, layout, shape, text) in table {
            let glyph = glyph_for_action(action, family, layout);
            assert_eq!(
                (glyph.shape, glyph.text),
                (shape, text),
                "{action:?} on {family:?} with {layout:?}"
            );
            assert_eq!(glyph.position, Some(button_for(action, layout)));
        }
    }

    #[test]
    fn other_buttons_per_family() {
        use GlyphShape as S;
        let table = [
            (A::TabPrev, F::Xbox, S::Bumper, "LB"),
            (A::TabNext, F::PlayStation, S::Bumper, "R1"),
            (A::TabNext, F::Nintendo, S::Bumper, "R"),
            (A::TabPrev, F::Generic, S::Bumper, "L1"),
            (A::PanelLeft, F::Xbox, S::Trigger, "LT"),
            (A::PanelRight, F::PlayStation, S::Trigger, "R2"),
            (A::PanelLeft, F::Nintendo, S::Trigger, "ZL"),
            (A::PanelRight, F::Generic, S::Trigger, "R2"),
            (A::Start, F::Xbox, S::Menu, "Menu"),
            (A::Select, F::Xbox, S::View, "View"),
            (A::Start, F::PlayStation, S::Pill, "Options"),
            (A::Select, F::PlayStation, S::Pill, "Share"),
            (A::Start, F::Nintendo, S::Plus, "+"),
            (A::Select, F::Nintendo, S::Minus, "−"),
            (A::Start, F::Generic, S::Pill, "Start"),
            (A::SwapScreens, F::Generic, S::Pill, "Select"),
            (A::LetterPrev, F::Xbox, S::Stick, "LS"),
            (A::LetterNext, F::PlayStation, S::Stick, "R3"),
            (A::Up, F::Nintendo, S::Dpad, "D-pad"),
        ];
        for (action, family, shape, text) in table {
            for layout in [L::Xbox, L::Nintendo] {
                let glyph = glyph_for_action(action, family, layout);
                assert_eq!(
                    (glyph.shape, glyph.text),
                    (shape, text),
                    "{action:?} {family:?}"
                );
                assert_eq!(glyph.position, None);
            }
        }
    }

    #[test]
    fn hint_modes() {
        let offered = [A::Back, A::Options, A::Search, A::Confirm, A::Select];
        let table: [(HintMode, &[NavAction]); 3] = [
            (HintMode::Always, &offered),
            (HintMode::Contextual, &[A::Options, A::Search, A::Select]),
            (HintMode::Off, &[]),
        ];
        for (mode, expected) in table {
            assert_eq!(visible_hints(mode, &offered), expected, "{mode:?}");
        }
        assert!(visible_hints(HintMode::Contextual, &[A::Confirm, A::Back]).is_empty());
        for action in ALL_ACTIONS {
            let obvious = matches!(
                action,
                A::Confirm
                    | A::Back
                    | A::Up
                    | A::Down
                    | A::Left
                    | A::Right
                    | A::TabPrev
                    | A::TabNext
            );
            assert_eq!(is_obvious(action), obvious, "{action:?}");
        }
    }
}
