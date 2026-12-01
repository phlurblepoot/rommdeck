//! Which controller is in use and which family it belongs to (design 05
//! §5.1: button hints show the glyphs of the detected controller).
//!
//! Backends describe each pad once with [`crate::identify`]: SDL's gamepad
//! type, vendor and product ids and name on desktop, `InputDevice`'s vendor
//! and product ids and name on Android. [`family_of`] turns that into a
//! [`ControllerFamily`], and [`Controllers`] follows the *active* pad: the
//! one that last pressed a button (or, before any press, the one connected
//! last). Both are pure and table-tested; the hub runs a [`Controllers`]
//! and reports changes to its controller sink.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::PadEvent;

/// Whose button labels to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ControllerFamily {
    /// A, B, X, Y with A at the bottom. Also the default when no pad is known.
    #[default]
    Xbox,
    /// Cross, circle, square, triangle.
    PlayStation,
    /// A, B, X, Y with A on the right.
    Nintendo,
    /// A pad RommDeck does not recognise: hints show button positions.
    Generic,
}

/// The backend's own guess at the pad's type. Mirrors SDL3's
/// `SDL_GamepadType`; Android has no equivalent and reports `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PadKind {
    #[default]
    Unknown,
    /// SDL knows the mapping but not the make.
    Standard,
    Xbox360,
    XboxOne,
    Ps3,
    Ps4,
    Ps5,
    SwitchPro,
    JoyconLeft,
    JoyconRight,
    JoyconPair,
    GameCube,
    /// Steam Controller and Steam Deck: A, B, X, Y in Xbox positions.
    Steam,
}

/// What a backend knows about one pad.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PadInfo {
    /// USB vendor id; 0 when unknown.
    pub vendor_id: u16,
    /// USB product id; 0 when unknown.
    pub product_id: u16,
    pub name: String,
    pub kind: PadKind,
}

/// USB vendor ids whose pads always carry one family's labels.
const MICROSOFT: u16 = 0x045e;
const SONY: u16 = 0x054c;
const NINTENDO: u16 = 0x057e;
const VALVE: u16 = 0x28de;

/// Name fragments (lower case), checked in this order after the type and
/// the vendor: third-party pads usually say whose layout they copy.
///
/// TODO(thor): the AYN Thor's built-in pad is not recognised yet, so its
/// hints show button positions (Generic). Neither its Android input-device
/// name nor its vendor and product ids could be verified from public
/// sources (AYN publishes none; ROCKNIX's Thor page describes the face
/// buttons by position only, with A on the east, which is not a verified
/// statement of the printed labels). On the device round, read the
/// "controller identified" log line (`adb logcat -s RommDeckCore`), check
/// the printed labels and their positions on the unit, and add the name or
/// the vendor id here with the matching family, plus a row in
/// `families_from_type_vendor_and_name`.
const NAME_HINTS: &[(&str, ControllerFamily)] = &[
    ("xbox", ControllerFamily::Xbox),
    ("x-box", ControllerFamily::Xbox),
    ("xinput", ControllerFamily::Xbox),
    ("steam deck", ControllerFamily::Xbox),
    ("steam controller", ControllerFamily::Xbox),
    ("dualsense", ControllerFamily::PlayStation),
    ("dualshock", ControllerFamily::PlayStation),
    ("playstation", ControllerFamily::PlayStation),
    ("ps5", ControllerFamily::PlayStation),
    ("ps4", ControllerFamily::PlayStation),
    ("ps3", ControllerFamily::PlayStation),
    ("nintendo", ControllerFamily::Nintendo),
    ("switch", ControllerFamily::Nintendo),
    ("joy-con", ControllerFamily::Nintendo),
    ("joycon", ControllerFamily::Nintendo),
    ("pro controller", ControllerFamily::Nintendo),
    ("gamecube", ControllerFamily::Nintendo),
];

/// The family of a pad: the backend's type when it names a make, then the
/// vendor id, then the name; anything else is [`ControllerFamily::Generic`].
pub fn family_of(info: &PadInfo) -> ControllerFamily {
    use ControllerFamily as F;
    match info.kind {
        PadKind::Xbox360 | PadKind::XboxOne | PadKind::Steam => return F::Xbox,
        PadKind::Ps3 | PadKind::Ps4 | PadKind::Ps5 => return F::PlayStation,
        PadKind::SwitchPro
        | PadKind::JoyconLeft
        | PadKind::JoyconRight
        | PadKind::JoyconPair
        | PadKind::GameCube => return F::Nintendo,
        PadKind::Unknown | PadKind::Standard => {}
    }
    match info.vendor_id {
        MICROSOFT | VALVE => return F::Xbox,
        SONY => return F::PlayStation,
        NINTENDO => return F::Nintendo,
        _ => {}
    }
    let name = info.name.to_lowercase();
    NAME_HINTS
        .iter()
        .find(|(fragment, _)| name.contains(fragment))
        .map_or(F::Generic, |(_, family)| *family)
}

/// The pad the user is holding, as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ActiveController {
    /// False when no pad is connected; `family` is then the default.
    pub connected: bool,
    pub family: ControllerFamily,
    /// The pad's name, when the backend gave one.
    pub name: Option<String>,
}

/// Follows connected pads and which one is in use. A pad becomes active when
/// it connects or presses a button; when the active pad goes away, the pad
/// used most recently before it takes over.
#[derive(Debug, Default)]
pub struct Controllers {
    infos: HashMap<u32, PadInfo>,
    /// Connected pads, least recently used first.
    order: Vec<u32>,
}

impl Controllers {
    /// The active pad's description.
    pub fn active(&self) -> ActiveController {
        match self.order.last() {
            None => ActiveController::default(),
            Some(device) => {
                let info = self.infos.get(device);
                ActiveController {
                    connected: true,
                    family: info.map_or(ControllerFamily::Generic, family_of),
                    name: info.map(|i| i.name.clone()).filter(|n| !n.is_empty()),
                }
            }
        }
    }

    /// Whether `device` is already recorded with exactly `info`.
    pub fn knows(&self, device: u32, info: &PadInfo) -> bool {
        self.infos.get(&device) == Some(info)
    }

    /// Records what a backend knows about `device`. Returns the new active
    /// controller when that changed what the UI shows.
    pub fn identify(&mut self, device: u32, info: PadInfo) -> Option<ActiveController> {
        let before = self.active();
        self.infos.insert(device, info);
        self.changed(before)
    }

    /// Follows one raw event. Returns the new active controller when it
    /// changed. Axis motion never switches pads: a resting stick drifts.
    pub fn event(&mut self, event: &PadEvent) -> Option<ActiveController> {
        let before = self.active();
        match *event {
            PadEvent::Connected { device } => self.touch(device),
            PadEvent::Button {
                device,
                pressed: true,
                ..
            } => self.touch(device),
            PadEvent::Disconnected { device } => {
                self.order.retain(|d| *d != device);
                self.infos.remove(&device);
            }
            PadEvent::Button { .. } | PadEvent::Axis { .. } => {}
        }
        self.changed(before)
    }

    fn touch(&mut self, device: u32) {
        if self.order.last() == Some(&device) {
            return;
        }
        self.order.retain(|d| *d != device);
        self.order.push(device);
    }

    fn changed(&self, before: ActiveController) -> Option<ActiveController> {
        let now = self.active();
        (now != before).then_some(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PadButton;
    use ControllerFamily as F;

    fn pad(vendor_id: u16, product_id: u16, name: &str, kind: PadKind) -> PadInfo {
        PadInfo {
            vendor_id,
            product_id,
            name: name.into(),
            kind,
        }
    }

    #[test]
    fn families_from_type_vendor_and_name() {
        let table = [
            // SDL's type wins.
            (pad(0, 0, "", PadKind::XboxOne), F::Xbox),
            (
                pad(0x0f0d, 0x0092, "HORI Pad", PadKind::SwitchPro),
                F::Nintendo,
            ),
            (
                pad(0x2dc8, 0x6001, "8BitDo SN30 Pro", PadKind::Ps4),
                F::PlayStation,
            ),
            (pad(0x28de, 0x1205, "Steam Deck", PadKind::Steam), F::Xbox),
            (pad(0, 0, "", PadKind::GameCube), F::Nintendo),
            (pad(0, 0, "", PadKind::JoyconPair), F::Nintendo),
            // Then the vendor (Android reports no type).
            (pad(0x045e, 0x0b13, "Controller", PadKind::Unknown), F::Xbox),
            (
                pad(0x054c, 0x0ce6, "Wireless Controller", PadKind::Unknown),
                F::PlayStation,
            ),
            (
                pad(0x057e, 0x2009, "Pro Controller", PadKind::Standard),
                F::Nintendo,
            ),
            (
                pad(0x28de, 0x11ff, "Steam Virtual Gamepad", PadKind::Unknown),
                F::Xbox,
            ),
            // Then the name.
            (
                pad(
                    0x0e6f,
                    0x02a8,
                    "PDP Xbox Wired Controller",
                    PadKind::Unknown,
                ),
                F::Xbox,
            ),
            (
                pad(0x24c6, 0x581a, "PowerA XINPUT pad", PadKind::Standard),
                F::Xbox,
            ),
            (
                pad(0x1532, 0x100a, "Razer Raiju for PS4", PadKind::Unknown),
                F::PlayStation,
            ),
            (
                pad(0x2dc8, 0x3106, "8BitDo Switch Pro", PadKind::Unknown),
                F::Nintendo,
            ),
            (
                pad(0x20d6, 0xa711, "Core Joy-Con Grip", PadKind::Unknown),
                F::Nintendo,
            ),
            // Unknown pads, including handheld built-ins that name nobody.
            (
                pad(0x2020, 0x3001, "Retro Handheld Gamepad", PadKind::Unknown),
                F::Generic,
            ),
            (pad(0, 0, "", PadKind::Standard), F::Generic),
            (pad(0, 0, "", PadKind::Unknown), F::Generic),
        ];
        for (info, expected) in table {
            assert_eq!(family_of(&info), expected, "{info:?}");
        }
    }

    fn press(device: u32) -> PadEvent {
        PadEvent::Button {
            device,
            button: PadButton::South,
            pressed: true,
            timestamp_ms: 0,
        }
    }

    #[test]
    fn the_last_pad_used_is_active() {
        let mut c = Controllers::default();
        assert_eq!(c.active(), ActiveController::default());
        assert!(!c.active().connected);

        // A pad connects before the backend names it: generic until then.
        let first = c.event(&PadEvent::Connected { device: 1 }).unwrap();
        assert_eq!((first.connected, first.family), (true, F::Generic));
        let named = c
            .identify(1, pad(0x054c, 0x0ce6, "DualSense", PadKind::Ps5))
            .unwrap();
        assert_eq!(named.family, F::PlayStation);
        assert_eq!(named.name.as_deref(), Some("DualSense"));
        // Naming it again with the same answer changes nothing.
        assert_eq!(
            c.identify(1, pad(0x054c, 0x0ce6, "DualSense", PadKind::Ps5)),
            None
        );

        // A second pad is named before it connects, then connects: active.
        assert_eq!(
            c.identify(2, pad(0x045e, 0, "Xbox", PadKind::XboxOne)),
            None
        );
        assert_eq!(
            c.event(&PadEvent::Connected { device: 2 })
                .map(|a| a.family),
            Some(F::Xbox)
        );
        // Pressing on the first pad switches back; axis motion and releases
        // never switch.
        assert_eq!(c.event(&press(1)).map(|a| a.family), Some(F::PlayStation));
        assert_eq!(c.event(&press(1)), None);
        let drift = PadEvent::Axis {
            device: 2,
            axis: crate::PadAxis::LeftX,
            value: 0.3,
            timestamp_ms: 0,
        };
        assert_eq!(c.event(&drift), None);
        let release = PadEvent::Button {
            device: 2,
            button: PadButton::South,
            pressed: false,
            timestamp_ms: 0,
        };
        assert_eq!(c.event(&release), None);

        // The active pad leaves: the other one takes over, then none.
        assert_eq!(
            c.event(&PadEvent::Disconnected { device: 1 })
                .map(|a| a.family),
            Some(F::Xbox)
        );
        assert_eq!(
            c.event(&PadEvent::Disconnected { device: 2 }),
            Some(ActiveController::default())
        );
        // Unknown devices leaving change nothing.
        assert_eq!(c.event(&PadEvent::Disconnected { device: 9 }), None);
    }

    #[test]
    fn a_pad_is_known_once_identified_with_the_same_description() {
        let mut c = Controllers::default();
        let ds = pad(0x054c, 0x0ce6, "DualSense", PadKind::Ps5);
        // (description given, known before identify)
        let table = [(ds.clone(), false), (ds.clone(), true)];
        for (info, known) in table {
            assert_eq!(c.knows(1, &info), known);
            c.identify(1, info);
        }
        let renamed = pad(0x054c, 0x0ce6, "DualSense Edge", PadKind::Ps5);
        assert!(!c.knows(1, &renamed));
        assert!(!c.knows(2, &ds));
    }

    #[test]
    fn a_press_from_an_unannounced_pad_makes_it_active() {
        let mut c = Controllers::default();
        let a = c.event(&press(5)).unwrap();
        assert!(a.connected);
        assert_eq!(a.family, F::Generic);
        assert_eq!(a.name, None);
    }
}
