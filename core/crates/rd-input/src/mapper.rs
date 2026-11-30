//! The hub's pure state machine: raw [`PadEvent`]s in, [`NavAction`]s out.
//!
//! It owns no thread and reads no clock. The caller passes the current time
//! to [`Mapper::handle`] and [`Mapper::tick`], and asks [`Mapper::next_deadline`]
//! when it next needs a tick. [`crate::Hub`] drives it from a timer thread.
//!
//! Model:
//! - Every physical input that can hold something (a button, a stick, an
//!   analog trigger), on a given device, is a *holder*. Holders press and
//!   release logical *controls*: the four directions and the other buttons.
//!   The D-pad and both sticks hold directions; a trigger's digital button and
//!   its analog axis hold the same control.
//! - A control is pressed when its first holder presses and released when a
//!   holder that pressed it genuinely lets go.
//! - Duplicates of one physical press (the same event delivered to two
//!   windows, or by two backends) are recognised and emit nothing: a second
//!   holder within [`DEDUP_WINDOW_MS`] of the control's press, a holder that
//!   already holds the control, or a press carrying the same backend
//!   timestamp as the device's previous press of that button.
//! - While the mapper is *suspended* (a game owns the controller, design 06
//!   §6.5) it keeps tracking what is held but emits nothing. Every hold that
//!   exists while suspended is *muted*: it emits nothing, not even when it
//!   is released, and never repeats, so an input still held when the game
//!   ends stays silent until it is let go.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use crate::{ButtonLayout, NavAction, PadAxis, PadButton, PadEvent};

/// A second press of the same control within this window is a duplicate delivery.
pub const DEDUP_WINDOW_MS: u64 = 10;
/// A held direction first repeats this long after the press.
pub const REPEAT_DELAY_MS: u64 = 350;
/// The gap between the first and second repeats.
pub const REPEAT_START_INTERVAL_MS: u64 = 150;
/// Each later gap is this much shorter than the one before...
pub const REPEAT_ACCEL_STEP_MS: u64 = 30;
/// ...down to this steady rate. Held: 0, 350, 500, 620, 710, 770, 830, 890 ms...
pub const REPEAT_MIN_INTERVAL_MS: u64 = 60;
/// Holding Select this long swaps screens; a shorter press is Select on release.
pub const HOLD_SELECT_MS: u64 = 600;
/// A stick axis or analog trigger engages at this deflection...
pub const AXIS_ENGAGE: f32 = 0.5;
/// ...and stays engaged until it falls below this one (hysteresis).
pub const AXIS_RELEASE: f32 = 0.3;
/// A stick held in one direction switches to the perpendicular one only when
/// that axis exceeds the current one by this much, so a stick resting on the
/// diagonal does not flip between the two.
pub const AXIS_SWITCH_MARGIN: f32 = 0.2;

/// What a button does when pressed, for the given layout. Directions are not
/// listed (they repeat), and Select acts on release ([`Mapper`] docs).
pub fn action_for_button(button: PadButton, layout: ButtonLayout) -> Option<NavAction> {
    let nintendo = layout == ButtonLayout::Nintendo;
    Some(match button {
        PadButton::South if nintendo => NavAction::Back,
        PadButton::South => NavAction::Confirm,
        PadButton::East if nintendo => NavAction::Confirm,
        PadButton::East => NavAction::Back,
        PadButton::West if nintendo => NavAction::Search,
        PadButton::West => NavAction::Options,
        PadButton::North if nintendo => NavAction::Options,
        PadButton::North => NavAction::Search,
        PadButton::LeftShoulder => NavAction::TabPrev,
        PadButton::RightShoulder => NavAction::TabNext,
        PadButton::LeftTrigger => NavAction::PanelLeft,
        PadButton::RightTrigger => NavAction::PanelRight,
        PadButton::Start => NavAction::Start,
        PadButton::Select => NavAction::Select,
        PadButton::LeftStick => NavAction::LetterPrev,
        PadButton::RightStick => NavAction::LetterNext,
        PadButton::DpadUp
        | PadButton::DpadDown
        | PadButton::DpadLeft
        | PadButton::DpadRight
        | PadButton::Guide => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn action(self) -> NavAction {
        match self {
            Dir::Up => NavAction::Up,
            Dir::Down => NavAction::Down,
            Dir::Left => NavAction::Left,
            Dir::Right => NavAction::Right,
        }
    }
}

/// What the user means, whichever physical input produced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Control {
    Dir(Dir),
    /// Any other button. A trigger's digital and analog forms share one.
    Button(PadButton),
}

impl Control {
    fn for_button(button: PadButton) -> Option<Self> {
        Some(match button {
            PadButton::DpadUp => Control::Dir(Dir::Up),
            PadButton::DpadDown => Control::Dir(Dir::Down),
            PadButton::DpadLeft => Control::Dir(Dir::Left),
            PadButton::DpadRight => Control::Dir(Dir::Right),
            PadButton::Guide => return None,
            other => Control::Button(other),
        })
    }
}

/// A physical input that can hold a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    Button(PadButton),
    LeftStick,
    RightStick,
    LeftTriggerAxis,
    RightTriggerAxis,
}

/// A source on a device.
type Holder = (u32, Source);

#[derive(Debug)]
struct Hold {
    /// Holders that pressed the control genuinely. It releases when one lets go.
    holders: Vec<Holder>,
    /// Duplicate deliveries of the same press. Their releases are ignored.
    shadows: Vec<Holder>,
    /// Press order, to pick which held direction repeats.
    seq: u64,
    /// Pressed while suspended, or held across a suspension: it emits
    /// nothing (no repeat, no Select on release, no screen swap).
    muted: bool,
}

#[derive(Debug, Default, Clone, Copy)]
struct Stick {
    x: f32,
    y: f32,
    dir: Option<Dir>,
}

#[derive(Debug, Default)]
struct Device {
    left: Stick,
    right: Stick,
    left_trigger: bool,
    right_trigger: bool,
    /// Backend timestamp of the last press of each button, to spot late duplicates.
    last_press_ts: HashMap<PadButton, u64>,
}

#[derive(Debug, Clone, Copy)]
struct Repeat {
    dir: Dir,
    next_at: u64,
    interval: u64,
}

/// The hub's state machine. See the module docs.
///
/// Behaviour:
/// - Directions (D-pad, either stick) emit on press, then repeat while held:
///   first after [`REPEAT_DELAY_MS`], then every [`REPEAT_START_INTERVAL_MS`],
///   shrinking by [`REPEAT_ACCEL_STEP_MS`] per repeat to [`REPEAT_MIN_INTERVAL_MS`].
///   Only the most recently pressed direction repeats; releasing it resumes the
///   previous one still held, after a fresh delay.
/// - Sticks pick their dominant axis with hysteresis ([`AXIS_ENGAGE`],
///   [`AXIS_RELEASE`], [`AXIS_SWITCH_MARGIN`]). Y is negative upwards.
/// - Select emits [`NavAction::SwapScreens`] once held for [`HOLD_SELECT_MS`],
///   or [`NavAction::Select`] when released sooner.
/// - Triggers emit their panel action as a digital button or past
///   [`AXIS_ENGAGE`] (released below [`AXIS_RELEASE`]).
/// - Every other button emits [`action_for_button`] on press.
/// - A disconnected device releases everything it held without emitting.
/// - While suspended ([`Mapper::set_suspended`]) nothing is emitted and no
///   timer runs. Inputs held when suspension starts or ends stay silent until
///   released; other inputs work as soon as it ends.
#[derive(Debug, Default)]
pub struct Mapper {
    layout: ButtonLayout,
    devices: HashMap<u32, Device>,
    holds: HashMap<Control, Hold>,
    /// Presses recognised as late duplicates; their releases are swallowed.
    ghosts: HashSet<(Control, Holder)>,
    last_press_at: HashMap<Control, u64>,
    repeat: Option<Repeat>,
    select_swap_at: Option<u64>,
    seq: u64,
    suspended: bool,
}

impl Mapper {
    pub fn new(layout: ButtonLayout) -> Self {
        Self {
            layout,
            ..Self::default()
        }
    }

    pub fn layout(&self) -> ButtonLayout {
        self.layout
    }

    /// Applies to presses from now on.
    pub fn set_layout(&mut self, layout: ButtonLayout) {
        self.layout = layout;
    }

    /// Suspend or resume emitting (design 06 §6.5: during play the controller
    /// belongs to the game). Suspending mutes every held input and cancels
    /// pending repeats and hold-Select; inputs are still tracked meanwhile,
    /// so whatever is held when emitting resumes stays muted until released.
    pub fn set_suspended(&mut self, suspended: bool) {
        if suspended == self.suspended {
            return;
        }
        self.suspended = suspended;
        // Resuming changes nothing else: every hold is already muted.
        if suspended {
            for hold in self.holds.values_mut() {
                hold.muted = true;
            }
            self.repeat = None;
            self.select_swap_at = None;
        }
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended
    }

    /// Devices seen connected (or sending input) and not since disconnected, ascending.
    pub fn connected_devices(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = self.devices.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// When [`Mapper::tick`] next has something to do, if anything.
    pub fn next_deadline(&self) -> Option<u64> {
        match (self.select_swap_at, self.repeat.map(|r| r.next_at)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Fire timers due at `now` (repeats, hold-Select), in time order. A
    /// repeat that is late fires once and does not try to catch up.
    pub fn tick(&mut self, now: u64, out: &mut Vec<NavAction>) {
        loop {
            let swap = self.select_swap_at.filter(|t| *t <= now);
            let repeat = self.repeat.map(|r| r.next_at).filter(|t| *t <= now);
            match (swap, repeat) {
                (None, None) => break,
                (Some(s), Some(r)) if r < s => self.fire_repeat(now, out),
                (Some(_), _) => {
                    self.select_swap_at = None;
                    out.push(NavAction::SwapScreens);
                }
                (None, Some(_)) => self.fire_repeat(now, out),
            }
        }
    }

    /// Process one event at time `now`, after firing any timers due by then.
    pub fn handle(&mut self, event: PadEvent, now: u64, out: &mut Vec<NavAction>) {
        self.tick(now, out);
        match event {
            PadEvent::Connected { device } => {
                if let Entry::Vacant(slot) = self.devices.entry(device) {
                    tracing::info!(device, "gamepad connected");
                    slot.insert(Device::default());
                }
            }
            PadEvent::Disconnected { device } => self.disconnect(device, now, out),
            PadEvent::Button {
                device,
                button,
                pressed,
                timestamp_ms,
            } => {
                let dev = self.devices.entry(device).or_default();
                let Some(control) = Control::for_button(button) else {
                    return;
                };
                let holder = (device, Source::Button(button));
                if pressed {
                    let late_dup =
                        timestamp_ms != 0 && dev.last_press_ts.get(&button) == Some(&timestamp_ms);
                    dev.last_press_ts.insert(button, timestamp_ms);
                    self.press(control, holder, late_dup, now, out);
                } else {
                    self.release(control, holder, now, out);
                }
            }
            PadEvent::Axis {
                device,
                axis,
                value,
                ..
            } => self.axis(device, axis, value, now, out),
        }
    }

    fn fire_repeat(&mut self, now: u64, out: &mut Vec<NavAction>) {
        let Some(r) = self.repeat.as_mut() else {
            return;
        };
        out.push(r.dir.action());
        let mut next = r.next_at + r.interval;
        if next <= now {
            next = now + r.interval;
        }
        r.next_at = next;
        r.interval = r
            .interval
            .saturating_sub(REPEAT_ACCEL_STEP_MS)
            .max(REPEAT_MIN_INTERVAL_MS);
    }

    fn axis(&mut self, device: u32, axis: PadAxis, value: f32, now: u64, out: &mut Vec<NavAction>) {
        let value = if value.is_finite() { value } else { 0.0 };
        let dev = self.devices.entry(device).or_default();
        match axis {
            PadAxis::LeftX | PadAxis::LeftY | PadAxis::RightX | PadAxis::RightY => {
                let (stick, source) = match axis {
                    PadAxis::LeftX | PadAxis::LeftY => (&mut dev.left, Source::LeftStick),
                    _ => (&mut dev.right, Source::RightStick),
                };
                match axis {
                    PadAxis::LeftX | PadAxis::RightX => stick.x = value,
                    _ => stick.y = value,
                }
                let old = stick.dir;
                let new = stick_direction(old, stick.x, stick.y);
                if new == old {
                    return;
                }
                stick.dir = new;
                if let Some(d) = old {
                    self.release(Control::Dir(d), (device, source), now, out);
                }
                if let Some(d) = new {
                    self.press(Control::Dir(d), (device, source), false, now, out);
                }
            }
            PadAxis::LeftTrigger | PadAxis::RightTrigger => {
                let (engaged, source, button) = if axis == PadAxis::LeftTrigger {
                    (
                        &mut dev.left_trigger,
                        Source::LeftTriggerAxis,
                        PadButton::LeftTrigger,
                    )
                } else {
                    (
                        &mut dev.right_trigger,
                        Source::RightTriggerAxis,
                        PadButton::RightTrigger,
                    )
                };
                let threshold = if *engaged { AXIS_RELEASE } else { AXIS_ENGAGE };
                let now_engaged = value >= threshold;
                if now_engaged == *engaged {
                    return;
                }
                *engaged = now_engaged;
                let control = Control::Button(button);
                if now_engaged {
                    self.press(control, (device, source), false, now, out);
                } else {
                    self.release(control, (device, source), now, out);
                }
            }
        }
    }

    fn press(
        &mut self,
        control: Control,
        holder: Holder,
        late_dup: bool,
        now: u64,
        out: &mut Vec<NavAction>,
    ) {
        let recent = self
            .last_press_at
            .get(&control)
            .is_some_and(|t| now.saturating_sub(*t) <= DEDUP_WINDOW_MS);
        if let Some(hold) = self.holds.get_mut(&control) {
            if hold.holders.contains(&holder) || hold.shadows.contains(&holder) {
                return;
            }
            if late_dup || recent {
                hold.shadows.push(holder);
            } else {
                hold.holders.push(holder);
            }
            return;
        }
        if self.ghosts.contains(&(control, holder)) {
            return;
        }
        if late_dup || recent {
            self.ghosts.insert((control, holder));
            return;
        }
        self.seq += 1;
        self.holds.insert(
            control,
            Hold {
                holders: vec![holder],
                shadows: Vec::new(),
                seq: self.seq,
                muted: self.suspended,
            },
        );
        self.last_press_at.insert(control, now);
        if self.suspended {
            return;
        }
        match control {
            Control::Dir(dir) => {
                out.push(dir.action());
                self.repeat = Some(Repeat {
                    dir,
                    next_at: now + REPEAT_DELAY_MS,
                    interval: REPEAT_START_INTERVAL_MS,
                });
            }
            Control::Button(PadButton::Select) => {
                self.select_swap_at = Some(now + HOLD_SELECT_MS);
            }
            Control::Button(button) => out.extend(action_for_button(button, self.layout)),
        }
    }

    fn release(&mut self, control: Control, holder: Holder, now: u64, out: &mut Vec<NavAction>) {
        if self.ghosts.remove(&(control, holder)) {
            return;
        }
        let Some(hold) = self.holds.get_mut(&control) else {
            return;
        };
        if let Some(i) = hold.shadows.iter().position(|h| *h == holder) {
            hold.shadows.swap_remove(i);
            return;
        }
        let Some(i) = hold.holders.iter().position(|h| *h == holder) else {
            return;
        };
        hold.holders.swap_remove(i);
        if hold.holders.is_empty() {
            let muted = hold.muted;
            self.holds.remove(&control);
            if !muted {
                self.released(control, now, true, out);
            }
        }
    }

    /// An unmuted control's last genuine holder let go (`emit`) or vanished
    /// (`!emit`). A muted one has no timer to stop and nothing to emit.
    fn released(&mut self, control: Control, now: u64, emit: bool, out: &mut Vec<NavAction>) {
        match control {
            Control::Dir(dir) => {
                if self.repeat.is_some_and(|r| r.dir == dir) {
                    self.repeat = self.resume_repeat(now);
                }
            }
            Control::Button(PadButton::Select) => {
                if self.select_swap_at.take().is_some() && emit {
                    out.push(NavAction::Select);
                }
            }
            Control::Button(_) => {}
        }
    }

    /// The most recently pressed direction still held (and not muted) repeats
    /// again, after a fresh delay.
    fn resume_repeat(&self, now: u64) -> Option<Repeat> {
        self.holds
            .iter()
            .filter_map(|(control, hold)| match control {
                Control::Dir(dir) if !hold.muted => Some((hold.seq, *dir)),
                Control::Dir(_) | Control::Button(_) => None,
            })
            .max_by_key(|(seq, _)| *seq)
            .map(|(_, dir)| Repeat {
                dir,
                next_at: now + REPEAT_DELAY_MS,
                interval: REPEAT_START_INTERVAL_MS,
            })
    }

    fn disconnect(&mut self, device: u32, now: u64, out: &mut Vec<NavAction>) {
        if self.devices.remove(&device).is_some() {
            tracing::info!(device, "gamepad disconnected");
        }
        self.ghosts.retain(|(_, (d, _))| *d != device);
        let mut gone = Vec::new();
        for (control, hold) in &mut self.holds {
            hold.shadows.retain(|(d, _)| *d != device);
            hold.holders.retain(|(d, _)| *d != device);
            if hold.holders.is_empty() {
                gone.push((*control, hold.muted));
            }
        }
        for (control, _) in &gone {
            self.holds.remove(control);
        }
        for (control, muted) in gone {
            if !muted {
                self.released(control, now, false, out);
            }
        }
    }
}

/// The direction a stick points, given where it pointed before (hysteresis).
fn stick_direction(current: Option<Dir>, x: f32, y: f32) -> Option<Dir> {
    if let Some(dir) = current {
        let (along, across) = match dir {
            Dir::Left => (-x, y.abs()),
            Dir::Right => (x, y.abs()),
            Dir::Up => (-y, x.abs()),
            Dir::Down => (y, x.abs()),
        };
        let overtaken = across >= AXIS_ENGAGE && across > along + AXIS_SWITCH_MARGIN;
        if along >= AXIS_RELEASE && !overtaken {
            return Some(dir);
        }
    }
    let (ax, ay) = (x.abs(), y.abs());
    if ax >= ay && ax >= AXIS_ENGAGE {
        Some(if x > 0.0 { Dir::Right } else { Dir::Left })
    } else if ay > ax && ay >= AXIS_ENGAGE {
        Some(if y > 0.0 { Dir::Down } else { Dir::Up })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use NavAction as N;

    /// A mapper plus a clock the test moves by hand.
    struct Rig {
        m: Mapper,
        now: u64,
    }

    impl Rig {
        fn new() -> Self {
            Self {
                m: Mapper::new(ButtonLayout::Xbox),
                now: 0,
            }
        }

        fn at(&mut self, now: u64) -> &mut Self {
            assert!(now >= self.now, "time runs forwards");
            self.now = now;
            self
        }

        fn ev(&mut self, event: PadEvent) -> Vec<NavAction> {
            let mut out = Vec::new();
            self.m.handle(event, self.now, &mut out);
            out
        }

        fn button_ts(
            &mut self,
            device: u32,
            button: PadButton,
            pressed: bool,
            ts: u64,
        ) -> Vec<NavAction> {
            self.ev(PadEvent::Button {
                device,
                button,
                pressed,
                timestamp_ms: ts,
            })
        }

        /// Backends that do not stamp events send 0, which disables the timestamp check.
        fn press(&mut self, button: PadButton) -> Vec<NavAction> {
            self.button_ts(1, button, true, 0)
        }

        fn release(&mut self, button: PadButton) -> Vec<NavAction> {
            self.button_ts(1, button, false, 0)
        }

        fn axis(&mut self, device: u32, axis: PadAxis, value: f32) -> Vec<NavAction> {
            self.ev(PadEvent::Axis {
                device,
                axis,
                value,
                timestamp_ms: 0,
            })
        }

        fn tick(&mut self, now: u64) -> Vec<NavAction> {
            self.at(now);
            let mut out = Vec::new();
            self.m.tick(now, &mut out);
            out
        }

        /// Tick every millisecond up to `until`; return (time, action) for each emission.
        fn run_until(&mut self, until: u64) -> Vec<(u64, NavAction)> {
            let mut log = Vec::new();
            for t in self.now + 1..=until {
                for a in self.tick(t) {
                    log.push((t, a));
                }
            }
            log
        }
    }

    fn times(log: &[(u64, NavAction)]) -> Vec<u64> {
        log.iter().map(|(t, _)| *t).collect()
    }

    // ---------- Button map and layout ----------

    #[test]
    fn default_button_map_xbox() {
        let table = [
            (PadButton::South, Some(N::Confirm)),
            (PadButton::East, Some(N::Back)),
            (PadButton::West, Some(N::Options)),
            (PadButton::North, Some(N::Search)),
            (PadButton::LeftShoulder, Some(N::TabPrev)),
            (PadButton::RightShoulder, Some(N::TabNext)),
            (PadButton::LeftTrigger, Some(N::PanelLeft)),
            (PadButton::RightTrigger, Some(N::PanelRight)),
            (PadButton::Start, Some(N::Start)),
            (PadButton::LeftStick, Some(N::LetterPrev)),
            (PadButton::RightStick, Some(N::LetterNext)),
            (PadButton::Guide, None),
        ];
        for (button, expected) in table {
            let mut r = Rig::new();
            assert_eq!(
                r.press(button),
                expected.into_iter().collect::<Vec<_>>(),
                "{button:?} press"
            );
            assert_eq!(
                r.at(50).release(button),
                vec![],
                "{button:?} release emits nothing"
            );
        }
    }

    #[test]
    fn nintendo_layout_swaps_confirm_back_and_options_search() {
        let table = [
            (PadButton::South, N::Back),
            (PadButton::East, N::Confirm),
            (PadButton::West, N::Search),
            (PadButton::North, N::Options),
            // Unchanged by the layout:
            (PadButton::LeftShoulder, N::TabPrev),
            (PadButton::RightTrigger, N::PanelRight),
            (PadButton::Start, N::Start),
        ];
        for (button, expected) in table {
            let mut r = Rig::new();
            r.m.set_layout(ButtonLayout::Nintendo);
            assert_eq!(r.m.layout(), ButtonLayout::Nintendo);
            assert_eq!(r.press(button), vec![expected], "{button:?}");
        }
    }

    #[test]
    fn layout_change_applies_to_the_next_press() {
        let mut r = Rig::new();
        assert_eq!(r.press(PadButton::South), vec![N::Confirm]);
        r.at(50).release(PadButton::South);
        r.m.set_layout(ButtonLayout::Nintendo);
        assert_eq!(r.at(100).press(PadButton::South), vec![N::Back]);
        r.at(150).release(PadButton::South);
        r.m.set_layout(ButtonLayout::Xbox);
        assert_eq!(r.at(200).press(PadButton::South), vec![N::Confirm]);
    }

    #[test]
    fn dpad_maps_to_directions() {
        let table = [
            (PadButton::DpadUp, N::Up),
            (PadButton::DpadDown, N::Down),
            (PadButton::DpadLeft, N::Left),
            (PadButton::DpadRight, N::Right),
        ];
        for (button, expected) in table {
            let mut r = Rig::new();
            assert_eq!(r.press(button), vec![expected]);
            assert_eq!(r.at(10).release(button), vec![]);
        }
    }

    // ---------- Repeat ----------

    #[test]
    fn held_direction_repeats_after_350ms_and_accelerates_to_60ms() {
        let mut r = Rig::new();
        assert_eq!(r.press(PadButton::DpadDown), vec![N::Down]);
        let log = r.run_until(1100);
        assert!(log.iter().all(|(_, a)| *a == N::Down));
        assert_eq!(
            times(&log),
            vec![350, 500, 620, 710, 770, 830, 890, 950, 1010, 1070]
        );
    }

    #[test]
    fn repeat_gaps_shrink_then_hold_steady() {
        let mut r = Rig::new();
        r.press(PadButton::DpadRight);
        let t = times(&r.run_until(3000));
        let gaps: Vec<u64> = t.windows(2).map(|w| w[1] - w[0]).collect();
        assert_eq!(gaps[..4], [150, 120, 90, 60]);
        assert!(gaps[4..].iter().all(|g| *g == REPEAT_MIN_INTERVAL_MS));
    }

    #[test]
    fn release_stops_repeat() {
        let mut r = Rig::new();
        r.press(PadButton::DpadUp);
        assert_eq!(times(&r.run_until(400)), vec![350]);
        assert_eq!(r.release(PadButton::DpadUp), vec![]);
        assert_eq!(r.m.next_deadline(), None);
        assert!(r.run_until(2000).is_empty());
    }

    #[test]
    fn short_tap_does_not_repeat() {
        let mut r = Rig::new();
        r.press(PadButton::DpadLeft);
        r.at(349).release(PadButton::DpadLeft);
        assert!(r.run_until(2000).is_empty());
    }

    #[test]
    fn late_tick_fires_once_without_catching_up() {
        let mut r = Rig::new();
        r.press(PadButton::DpadDown);
        assert_eq!(r.tick(1000), vec![N::Down]);
        assert_eq!(r.m.next_deadline(), Some(1000 + REPEAT_START_INTERVAL_MS));
    }

    #[test]
    fn next_deadline_tracks_pending_timers() {
        let mut r = Rig::new();
        assert_eq!(r.m.next_deadline(), None);
        r.at(100).press(PadButton::DpadDown);
        assert_eq!(r.m.next_deadline(), Some(450));
        r.at(200).press(PadButton::Select);
        assert_eq!(r.m.next_deadline(), Some(450));
        r.at(300).release(PadButton::DpadDown);
        assert_eq!(r.m.next_deadline(), Some(800));
    }

    #[test]
    fn newest_direction_repeats_and_older_one_resumes() {
        let mut r = Rig::new();
        assert_eq!(r.press(PadButton::DpadDown), vec![N::Down]);
        assert_eq!(r.at(100).press(PadButton::DpadRight), vec![N::Right]);
        // Right repeats from its own press; Down is silent meanwhile.
        let log = r.run_until(500);
        assert_eq!(log, vec![(450, N::Right)]);
        // Releasing Right resumes Down after a fresh delay, without an immediate move.
        assert_eq!(r.at(500).release(PadButton::DpadRight), vec![]);
        let log = r.run_until(900);
        assert_eq!(log, vec![(850, N::Down)]);
    }

    #[test]
    fn releasing_a_non_repeating_direction_keeps_the_current_repeat() {
        let mut r = Rig::new();
        r.press(PadButton::DpadDown);
        r.at(100).press(PadButton::DpadRight);
        r.at(200).release(PadButton::DpadDown);
        assert_eq!(r.run_until(500), vec![(450, N::Right)]);
    }

    // ---------- Sticks ----------

    #[test]
    fn stick_engages_at_half_and_releases_below_0_3() {
        let mut r = Rig::new();
        assert_eq!(r.axis(1, PadAxis::LeftX, 0.45), vec![]);
        assert_eq!(r.at(20).axis(1, PadAxis::LeftX, 0.5), vec![N::Right]);
        // Inside the hysteresis band: still held, so it repeats.
        assert_eq!(r.at(40).axis(1, PadAxis::LeftX, 0.35), vec![]);
        assert_eq!(times(&r.run_until(400)), vec![370]);
        assert_eq!(r.at(400).axis(1, PadAxis::LeftX, 0.29), vec![]);
        assert_eq!(r.m.next_deadline(), None);
        // Released: the band no longer engages it.
        assert_eq!(r.at(420).axis(1, PadAxis::LeftX, 0.45), vec![]);
        assert_eq!(r.at(440).axis(1, PadAxis::LeftX, 0.5), vec![N::Right]);
    }

    #[test]
    fn stick_axes_map_to_all_four_directions() {
        let table = [
            (PadAxis::LeftX, -0.8, N::Left),
            (PadAxis::LeftX, 0.8, N::Right),
            (PadAxis::LeftY, -0.8, N::Up),
            (PadAxis::LeftY, 0.8, N::Down),
            (PadAxis::RightX, -0.8, N::Left),
            (PadAxis::RightY, 0.8, N::Down),
        ];
        for (axis, value, expected) in table {
            let mut r = Rig::new();
            assert_eq!(r.axis(1, axis, value), vec![expected], "{axis:?} {value}");
        }
    }

    #[test]
    fn stick_follows_the_dominant_axis_with_a_switch_margin() {
        let mut r = Rig::new();
        assert_eq!(r.axis(1, PadAxis::LeftX, 0.6), vec![N::Right]);
        // Y passes X but not by the margin: still Right.
        assert_eq!(r.at(20).axis(1, PadAxis::LeftY, 0.75), vec![]);
        // Y clearly dominates: switch to Down.
        assert_eq!(r.at(40).axis(1, PadAxis::LeftY, 0.85), vec![N::Down]);
        // Back near the diagonal: stays Down.
        assert_eq!(r.at(60).axis(1, PadAxis::LeftY, 0.62), vec![]);
        assert_eq!(r.at(80).axis(1, PadAxis::LeftX, 0.7), vec![]);
    }

    #[test]
    fn stick_flick_to_the_opposite_side_moves_once() {
        let mut r = Rig::new();
        assert_eq!(r.axis(1, PadAxis::LeftX, 0.9), vec![N::Right]);
        assert_eq!(r.at(30).axis(1, PadAxis::LeftX, -0.9), vec![N::Left]);
        assert_eq!(r.run_until(400), vec![(380, N::Left)]);
    }

    #[test]
    fn stick_and_dpad_holding_the_same_direction_count_once() {
        let mut r = Rig::new();
        assert_eq!(r.press(PadButton::DpadDown), vec![N::Down]);
        assert_eq!(r.at(100).axis(1, PadAxis::LeftY, 0.9), vec![]);
        // The D-pad lets go first; the stick still holds Down, so it keeps repeating.
        assert_eq!(r.at(200).release(PadButton::DpadDown), vec![]);
        assert_eq!(times(&r.run_until(500)), vec![350, 500]);
        assert_eq!(r.at(500).axis(1, PadAxis::LeftY, 0.0), vec![]);
        assert!(r.run_until(1500).is_empty());
    }

    #[test]
    fn non_finite_axis_values_read_as_centred() {
        let mut r = Rig::new();
        assert_eq!(r.axis(1, PadAxis::LeftX, f32::NAN), vec![]);
        assert_eq!(r.at(20).axis(1, PadAxis::LeftX, 0.9), vec![N::Right]);
        assert_eq!(r.at(40).axis(1, PadAxis::LeftX, f32::INFINITY), vec![]);
        assert_eq!(r.m.next_deadline(), None);
    }

    // ---------- Select ----------

    #[test]
    fn short_select_emits_on_release() {
        let mut r = Rig::new();
        assert_eq!(r.press(PadButton::Select), vec![]);
        assert!(r.run_until(200).is_empty());
        assert_eq!(r.at(200).release(PadButton::Select), vec![N::Select]);
        assert!(r.run_until(1000).is_empty());
    }

    #[test]
    fn holding_select_600ms_swaps_screens_once() {
        let mut r = Rig::new();
        assert_eq!(r.press(PadButton::Select), vec![]);
        assert_eq!(r.run_until(1500), vec![(600, N::SwapScreens)]);
        assert_eq!(r.at(1500).release(PadButton::Select), vec![]);
    }

    #[test]
    fn select_hold_is_judged_at_release_even_without_ticks() {
        let mut r = Rig::new();
        r.press(PadButton::Select);
        assert_eq!(r.at(599).release(PadButton::Select), vec![N::Select]);
        r.at(1000).press(PadButton::Select);
        assert_eq!(r.at(1600).release(PadButton::Select), vec![N::SwapScreens]);
    }

    #[test]
    fn select_does_not_disturb_a_repeating_direction() {
        let mut r = Rig::new();
        r.press(PadButton::DpadDown);
        r.at(100).press(PadButton::Select);
        let log = r.run_until(720);
        assert_eq!(
            log,
            vec![
                (350, N::Down),
                (500, N::Down),
                (620, N::Down),
                (700, N::SwapScreens),
                (710, N::Down)
            ]
        );
    }

    // ---------- Triggers ----------

    #[test]
    fn analog_triggers_use_the_same_hysteresis_and_do_not_repeat() {
        let mut r = Rig::new();
        assert_eq!(r.axis(1, PadAxis::RightTrigger, 0.4), vec![]);
        assert_eq!(
            r.at(20).axis(1, PadAxis::RightTrigger, 0.6),
            vec![N::PanelRight]
        );
        assert_eq!(r.at(40).axis(1, PadAxis::RightTrigger, 0.35), vec![]);
        assert!(r.run_until(2000).is_empty());
        assert_eq!(r.at(2000).axis(1, PadAxis::RightTrigger, 0.2), vec![]);
        assert_eq!(r.at(2100).axis(1, PadAxis::RightTrigger, 0.45), vec![]);
        assert_eq!(
            r.at(2200).axis(1, PadAxis::LeftTrigger, 1.0),
            vec![N::PanelLeft]
        );
        assert_eq!(
            r.at(2300).axis(1, PadAxis::RightTrigger, 0.5),
            vec![N::PanelRight]
        );
    }

    #[test]
    fn trigger_reported_as_button_and_axis_counts_once() {
        let mut r = Rig::new();
        assert_eq!(r.press(PadButton::LeftTrigger), vec![N::PanelLeft]);
        assert_eq!(r.at(2).axis(1, PadAxis::LeftTrigger, 1.0), vec![]);
        assert_eq!(r.at(100).release(PadButton::LeftTrigger), vec![]);
        assert_eq!(r.at(101).axis(1, PadAxis::LeftTrigger, 0.0), vec![]);
        assert_eq!(
            r.at(300).axis(1, PadAxis::LeftTrigger, 1.0),
            vec![N::PanelLeft]
        );
    }

    // ---------- De-duplication ----------

    #[test]
    fn same_press_delivered_to_two_windows_is_emitted_once() {
        // Both windows forward the same device's events: down, down, up, up.
        let mut r = Rig::new();
        assert_eq!(r.press(PadButton::South), vec![N::Confirm]);
        assert_eq!(r.at(1).press(PadButton::South), vec![]);
        assert_eq!(r.at(80).release(PadButton::South), vec![]);
        assert_eq!(r.at(81).release(PadButton::South), vec![]);
        // The next real press still works.
        assert_eq!(r.at(200).press(PadButton::South), vec![N::Confirm]);
    }

    #[test]
    fn same_press_from_two_backends_within_the_window_is_emitted_once() {
        let mut r = Rig::new();
        assert_eq!(r.button_ts(1, PadButton::North, true, 0), vec![N::Search]);
        assert_eq!(
            r.at(DEDUP_WINDOW_MS)
                .button_ts(2, PadButton::North, true, 0),
            vec![]
        );
        assert_eq!(r.at(90).button_ts(1, PadButton::North, false, 0), vec![]);
        assert_eq!(r.at(92).button_ts(2, PadButton::North, false, 0), vec![]);
    }

    #[test]
    fn duplicate_arriving_after_the_release_is_dropped() {
        let mut r = Rig::new();
        assert_eq!(r.button_ts(1, PadButton::East, true, 0), vec![N::Back]);
        assert_eq!(r.at(2).button_ts(1, PadButton::East, false, 0), vec![]);
        assert_eq!(r.at(5).button_ts(2, PadButton::East, true, 0), vec![]);
        assert_eq!(r.at(7).button_ts(2, PadButton::East, false, 0), vec![]);
        assert_eq!(
            r.at(300).button_ts(2, PadButton::East, true, 0),
            vec![N::Back]
        );
    }

    #[test]
    fn late_duplicate_with_the_same_backend_timestamp_is_dropped() {
        let mut r = Rig::new();
        assert_eq!(
            r.button_ts(1, PadButton::South, true, 5000),
            vec![N::Confirm]
        );
        assert_eq!(r.at(50).button_ts(1, PadButton::South, false, 5050), vec![]);
        // The second window's copy arrives 80 ms late, outside the time window.
        assert_eq!(r.at(80).button_ts(1, PadButton::South, true, 5000), vec![]);
        assert_eq!(r.at(90).button_ts(1, PadButton::South, false, 5050), vec![]);
        // A genuine new press has a new timestamp.
        assert_eq!(
            r.at(200).button_ts(1, PadButton::South, true, 5200),
            vec![N::Confirm]
        );
    }

    #[test]
    fn duplicate_select_gives_one_select() {
        let mut r = Rig::new();
        assert_eq!(r.button_ts(1, PadButton::Select, true, 0), vec![]);
        assert_eq!(r.at(3).button_ts(2, PadButton::Select, true, 0), vec![]);
        assert_eq!(
            r.at(100).button_ts(1, PadButton::Select, false, 0),
            vec![N::Select]
        );
        assert_eq!(r.at(103).button_ts(2, PadButton::Select, false, 0), vec![]);
        assert!(r.run_until(1000).is_empty());
    }

    #[test]
    fn rapid_genuine_presses_outside_the_window_all_count() {
        let mut r = Rig::new();
        let mut out = r.press(PadButton::DpadDown);
        out.extend(r.at(30).release(PadButton::DpadDown));
        out.extend(r.at(60).press(PadButton::DpadDown));
        out.extend(r.at(90).release(PadButton::DpadDown));
        assert_eq!(out, vec![N::Down, N::Down]);
    }

    #[test]
    fn a_lost_duplicate_release_does_not_leave_a_direction_stuck() {
        let mut r = Rig::new();
        assert_eq!(r.button_ts(1, PadButton::DpadDown, true, 0), vec![N::Down]);
        assert_eq!(r.at(2).button_ts(2, PadButton::DpadDown, true, 0), vec![]);
        // Device 1 releases; device 2's release never arrives.
        assert_eq!(
            r.at(100).button_ts(1, PadButton::DpadDown, false, 0),
            vec![]
        );
        assert!(r.run_until(2000).is_empty());
    }

    #[test]
    fn repeated_down_events_for_a_held_button_are_ignored() {
        // e.g. OS key-repeat events forwarded by mistake.
        let mut r = Rig::new();
        assert_eq!(r.press(PadButton::DpadDown), vec![N::Down]);
        assert_eq!(r.at(200).press(PadButton::DpadDown), vec![]);
        assert_eq!(times(&r.run_until(500)), vec![350, 500]);
    }

    #[test]
    fn release_without_press_is_ignored() {
        let mut r = Rig::new();
        assert_eq!(r.release(PadButton::Select), vec![]);
        assert_eq!(r.release(PadButton::DpadUp), vec![]);
        assert_eq!(r.m.next_deadline(), None);
    }

    // ---------- Connect / disconnect ----------

    #[test]
    fn tracks_connected_devices() {
        let mut r = Rig::new();
        assert!(r.m.connected_devices().is_empty());
        r.ev(PadEvent::Connected { device: 7 });
        r.ev(PadEvent::Connected { device: 3 });
        r.ev(PadEvent::Connected { device: 7 });
        assert_eq!(r.m.connected_devices(), vec![3, 7]);
        r.ev(PadEvent::Disconnected { device: 7 });
        assert_eq!(r.m.connected_devices(), vec![3]);
        // Input from a device never announced counts as connected.
        r.button_ts(9, PadButton::South, true, 0);
        assert_eq!(r.m.connected_devices(), vec![3, 9]);
        // Disconnecting an unknown device is harmless.
        r.ev(PadEvent::Disconnected { device: 42 });
        assert_eq!(r.m.connected_devices(), vec![3, 9]);
    }

    #[test]
    fn disconnect_releases_held_inputs_silently() {
        let mut r = Rig::new();
        r.ev(PadEvent::Connected { device: 1 });
        r.press(PadButton::DpadDown);
        r.at(10).press(PadButton::Select);
        r.at(20).axis(1, PadAxis::LeftX, 0.9);
        assert_eq!(r.at(100).ev(PadEvent::Disconnected { device: 1 }), vec![]);
        assert_eq!(r.m.next_deadline(), None);
        assert!(r.run_until(2000).is_empty());
        // Reconnected, its stick starts from centre.
        r.ev(PadEvent::Connected { device: 1 });
        assert_eq!(r.at(2100).axis(1, PadAxis::LeftX, 0.9), vec![N::Right]);
    }

    #[test]
    fn disconnect_of_one_pad_keeps_the_others_hold() {
        let mut r = Rig::new();
        assert_eq!(r.button_ts(1, PadButton::DpadDown, true, 0), vec![N::Down]);
        assert_eq!(r.at(100).button_ts(2, PadButton::DpadDown, true, 0), vec![]);
        assert_eq!(r.at(200).ev(PadEvent::Disconnected { device: 2 }), vec![]);
        assert_eq!(times(&r.run_until(500)), vec![350, 500]);
    }

    // ---------- Suspension (a game owns the controller) ----------

    /// One step of a suspension scenario, at a time in ms. Buttons and axes
    /// are on device 1 unless the step names a device.
    #[derive(Debug, Clone, Copy)]
    enum Step {
        Down(u64, PadButton),
        Up(u64, PadButton),
        /// A press or release from another device, with a backend timestamp.
        DeviceButton(u64, u32, PadButton, bool),
        Axis(u64, PadAxis, f32),
        Disconnect(u64, u32),
        /// A game session starts: the controller belongs to the game.
        Suspend(u64),
        /// The last session ends.
        Resume(u64),
    }

    /// A named scenario: its steps, when to stop ticking, and what it emits.
    type Scenario = (
        &'static str,
        &'static [Step],
        u64,
        &'static [(u64, NavAction)],
    );

    /// Runs `steps` in order, ticking every millisecond in between and up to
    /// `until`, and returns every emission with its time.
    fn run_steps(steps: &[Step], until: u64) -> Vec<(u64, NavAction)> {
        let mut r = Rig::new();
        let mut log = Vec::new();
        for step in steps {
            let t = match *step {
                Step::Down(t, _)
                | Step::Up(t, _)
                | Step::DeviceButton(t, ..)
                | Step::Axis(t, ..)
                | Step::Disconnect(t, _)
                | Step::Suspend(t)
                | Step::Resume(t) => t,
            };
            log.extend(r.run_until(t));
            let out = match *step {
                Step::Down(_, b) => r.press(b),
                Step::Up(_, b) => r.release(b),
                Step::DeviceButton(_, device, b, pressed) => r.button_ts(device, b, pressed, 0),
                Step::Axis(_, axis, value) => r.axis(1, axis, value),
                Step::Disconnect(_, device) => r.ev(PadEvent::Disconnected { device }),
                Step::Suspend(_) => {
                    r.m.set_suspended(true);
                    vec![]
                }
                Step::Resume(_) => {
                    r.m.set_suspended(false);
                    vec![]
                }
            };
            log.extend(out.into_iter().map(|a| (t, a)));
        }
        log.extend(r.run_until(until));
        log
    }

    #[test]
    fn suspension_scenarios() {
        use PadAxis as A;
        use PadButton as B;
        use Step::*;
        let table: &[Scenario] = &[
            (
                "nothing reaches the UI while a game runs",
                &[
                    Suspend(0),
                    Down(10, B::South),
                    Up(50, B::South),
                    Down(100, B::DpadDown),
                    Up(900, B::DpadDown),
                    Down(1000, B::Select),
                    Up(1100, B::Select),
                    Down(1200, B::Select),
                    Up(2000, B::Select),
                    Axis(2100, A::LeftX, 0.9),
                    Axis(2900, A::LeftX, 0.0),
                    Axis(3000, A::RightTrigger, 1.0),
                    Axis(3100, A::RightTrigger, 0.0),
                    Down(3200, B::Start),
                    Up(3300, B::Start),
                ],
                4000,
                &[],
            ),
            (
                "a press released during the game leaves nothing behind",
                &[
                    Suspend(0),
                    Down(10, B::South),
                    Up(60, B::South),
                    Resume(100),
                    Down(200, B::South),
                ],
                300,
                &[(200, N::Confirm)],
            ),
            (
                "the button that quit the game is swallowed until released",
                &[
                    Suspend(0),
                    Down(1000, B::East),
                    Resume(1100),
                    Up(1200, B::East),
                    Down(1300, B::East),
                ],
                1400,
                &[(1300, N::Back)],
            ),
            (
                "a direction held across the end neither moves nor repeats",
                &[
                    Suspend(0),
                    Down(100, B::DpadDown),
                    Resume(200),
                    Up(1500, B::DpadDown),
                    Down(1600, B::DpadDown),
                ],
                1700,
                &[(1600, N::Down)],
            ),
            (
                "Select held across the end neither swaps nor selects",
                &[
                    Suspend(0),
                    Down(100, B::Select),
                    Resume(200),
                    Up(1500, B::Select),
                    Down(1600, B::Select),
                    Up(1700, B::Select),
                ],
                2000,
                &[(1700, N::Select)],
            ),
            (
                "a stick held across the end stays silent until centred",
                &[
                    Suspend(0),
                    Axis(100, A::LeftX, 0.9),
                    Resume(200),
                    Axis(300, A::LeftX, 0.95),
                    Axis(400, A::LeftX, 0.0),
                    Axis(500, A::LeftX, 0.9),
                ],
                600,
                &[(500, N::Right)],
            ),
            (
                "a stick pushed a new way after the end is a new press",
                &[
                    Suspend(0),
                    Axis(100, A::LeftX, 0.6),
                    Resume(200),
                    Axis(300, A::LeftY, 0.95),
                ],
                400,
                &[(300, N::Down)],
            ),
            (
                "a trigger held across the end stays silent until released",
                &[
                    Suspend(0),
                    Axis(100, A::RightTrigger, 1.0),
                    Resume(200),
                    Axis(300, A::RightTrigger, 0.0),
                    Axis(400, A::RightTrigger, 1.0),
                ],
                500,
                &[(400, N::PanelRight)],
            ),
            (
                "a direction held when the game starts stops repeating",
                &[
                    Down(0, B::DpadDown),
                    Suspend(100),
                    Resume(2000),
                    Up(2100, B::DpadDown),
                ],
                3000,
                &[(0, N::Down)],
            ),
            (
                "a direction held from before the launch is not revived after the game",
                &[
                    Down(0, B::DpadDown),
                    Suspend(100),
                    Resume(2000),
                    Down(2100, B::DpadRight),
                    Up(2200, B::DpadRight),
                ],
                3500,
                &[(0, N::Down), (2100, N::Right)],
            ),
            (
                "Select pressed before the launch does nothing when released in the game",
                &[Down(0, B::Select), Suspend(100), Up(200, B::Select)],
                1000,
                &[],
            ),
            (
                "Select held from before the launch never swaps",
                &[Down(0, B::Select), Suspend(100), Resume(1000)],
                2000,
                &[],
            ),
            (
                "other buttons work at once while a stale one is held",
                &[
                    Suspend(0),
                    Down(100, B::East),
                    Resume(200),
                    Down(300, B::South),
                    Up(350, B::East),
                ],
                400,
                &[(300, N::Confirm)],
            ),
            (
                "a new direction repeats; releasing it does not revive the stale one",
                &[
                    Suspend(0),
                    Down(100, B::DpadDown),
                    Resume(200),
                    Down(300, B::DpadRight),
                    Up(700, B::DpadRight),
                ],
                2000,
                &[(300, N::Right), (650, N::Right)],
            ),
            (
                "repeated suspends and resumes are harmless",
                &[
                    Resume(0),
                    Down(10, B::South),
                    Suspend(20),
                    Suspend(30),
                    Up(40, B::South),
                    Resume(50),
                    Resume(60),
                    Down(70, B::DpadUp),
                ],
                100,
                &[(10, N::Confirm), (70, N::Up)],
            ),
            (
                "duplicate deliveries during the game are still recognised",
                &[
                    Suspend(0),
                    DeviceButton(10, 1, B::South, true),
                    DeviceButton(13, 2, B::South, true),
                    Resume(50),
                    DeviceButton(60, 1, B::South, false),
                    DeviceButton(62, 2, B::South, false),
                    Down(200, B::South),
                ],
                300,
                &[(200, N::Confirm)],
            ),
            (
                "a pad disconnected during the game starts fresh",
                &[
                    Suspend(0),
                    Down(10, B::DpadDown),
                    Disconnect(20, 1),
                    Resume(30),
                    Down(40, B::DpadDown),
                ],
                100,
                &[(40, N::Down)],
            ),
        ];
        for (name, steps, until, expected) in table {
            assert_eq!(run_steps(steps, *until), expected.to_vec(), "{name}");
        }
    }

    #[test]
    fn suspension_cancels_timers_and_reports_its_state() {
        let mut r = Rig::new();
        assert!(!r.m.is_suspended());
        r.press(PadButton::DpadDown);
        r.at(10).press(PadButton::Select);
        assert_eq!(r.m.next_deadline(), Some(REPEAT_DELAY_MS));
        r.m.set_suspended(true);
        assert!(r.m.is_suspended());
        assert_eq!(r.m.next_deadline(), None);
        // Held or newly pressed while suspended: still no timer.
        r.at(20).press(PadButton::DpadLeft);
        assert_eq!(r.m.next_deadline(), None);
        r.m.set_suspended(false);
        assert!(!r.m.is_suspended());
        assert_eq!(r.m.next_deadline(), None);
        // A fresh press after the end arms its timers again.
        r.at(30).release(PadButton::Select);
        r.at(40).press(PadButton::Select);
        assert_eq!(r.m.next_deadline(), Some(40 + HOLD_SELECT_MS));
    }

    #[test]
    fn layout_and_devices_are_tracked_while_suspended() {
        let mut r = Rig::new();
        r.m.set_suspended(true);
        r.ev(PadEvent::Connected { device: 5 });
        r.m.set_layout(ButtonLayout::Nintendo);
        assert_eq!(r.m.connected_devices(), vec![5]);
        r.m.set_suspended(false);
        assert_eq!(
            r.at(10).button_ts(5, PadButton::South, true, 0),
            vec![N::Back]
        );
    }
}
