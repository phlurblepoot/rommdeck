//! The shell for both backends (`api::shell`): device status, the active
//! controller and its glyphs, and the Sync center. The core's read models
//! are mapped to DTOs; the demo serves a fixed device status and a small
//! sample Sync center of its own.

use std::sync::{Mutex, Once, PoisonError};
use std::time::Duration;

use anyhow::{anyhow, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use rd_core::sync_center::{self as sc, WaitReason};
use rd_core::ConflictAnswer;
use rd_input::glyphs::{self, GlyphShape as G, HintMode};
use rd_input::{ButtonLayout, PadButton};
use rd_platform::device as dev;

use crate::api::app::{backend, emit};
use crate::api::shell::*;
use crate::api::theme::ButtonHintsPref;
use crate::api::types::*;
use crate::backend::Backend;
use crate::core_backend::conflict_info;

fn time(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

// ---------- Watching ----------

/// Forwards controller and device-status changes as app events. Safe to
/// call from every `app_start`; only the first call does anything.
pub(crate) fn start() {
    static START: Once = Once::new();
    START.call_once(|| {
        rd_input::set_controller_sink(|active| {
            emit(AppEvent::ControllerChanged {
                controller: controller(active),
            })
        });
        dev::watch(|status| {
            // The demo shows its own sample.
            if matches!(backend().as_deref(), Ok(Backend::Demo(_))) {
                return;
            }
            emit(AppEvent::DeviceStatusChanged {
                status: device_dto(status),
            })
        });
    });
}

// ---------- Device status ----------

pub(crate) fn device_dto(s: dev::DeviceStatus) -> DeviceStatus {
    DeviceStatus {
        battery: s.battery.map(|b| BatteryInfo {
            percent: b.percent,
            charging: b.charging,
        }),
        network: match s.network {
            dev::NetworkKind::Unknown => NetworkKind::Unknown,
            dev::NetworkKind::None => NetworkKind::Disconnected,
            dev::NetworkKind::Wifi => NetworkKind::Wifi,
            dev::NetworkKind::Ethernet => NetworkKind::Ethernet,
            dev::NetworkKind::Cellular => NetworkKind::Cellular,
            dev::NetworkKind::Other => NetworkKind::Other,
        },
    }
}

/// The demo's battery and network, so screenshots show the whole bar.
pub(crate) const DEMO_DEVICE: DeviceStatus = DeviceStatus {
    battery: Some(BatteryInfo {
        percent: 76,
        charging: false,
    }),
    network: NetworkKind::Wifi,
};

pub fn device_status(b: &Backend) -> DeviceStatus {
    match b {
        Backend::Demo(_) => DEMO_DEVICE,
        Backend::Core(_) => device_dto(dev::current()),
    }
}

// ---------- Controller and glyphs ----------

fn family_dto(f: rd_input::ControllerFamily) -> ControllerFamily {
    match f {
        rd_input::ControllerFamily::Xbox => ControllerFamily::Xbox,
        rd_input::ControllerFamily::PlayStation => ControllerFamily::PlayStation,
        rd_input::ControllerFamily::Nintendo => ControllerFamily::Nintendo,
        rd_input::ControllerFamily::Generic => ControllerFamily::Generic,
    }
}

fn family_core(f: ControllerFamily) -> rd_input::ControllerFamily {
    match f {
        ControllerFamily::Xbox => rd_input::ControllerFamily::Xbox,
        ControllerFamily::PlayStation => rd_input::ControllerFamily::PlayStation,
        ControllerFamily::Nintendo => rd_input::ControllerFamily::Nintendo,
        ControllerFamily::Generic => rd_input::ControllerFamily::Generic,
    }
}

pub(crate) fn controller(a: rd_input::ActiveController) -> ControllerStatus {
    ControllerStatus {
        connected: a.connected,
        family: family_dto(a.family),
        name: a.name,
    }
}

const ACTIONS: [NavAction; 17] = [
    NavAction::Up,
    NavAction::Down,
    NavAction::Left,
    NavAction::Right,
    NavAction::Confirm,
    NavAction::Back,
    NavAction::Options,
    NavAction::Search,
    NavAction::TabPrev,
    NavAction::TabNext,
    NavAction::PanelLeft,
    NavAction::PanelRight,
    NavAction::Start,
    NavAction::Select,
    NavAction::SwapScreens,
    NavAction::LetterPrev,
    NavAction::LetterNext,
];

fn action_core(a: NavAction) -> rd_input::NavAction {
    use rd_input::NavAction as In;
    match a {
        NavAction::Up => In::Up,
        NavAction::Down => In::Down,
        NavAction::Left => In::Left,
        NavAction::Right => In::Right,
        NavAction::Confirm => In::Confirm,
        NavAction::Back => In::Back,
        NavAction::Options => In::Options,
        NavAction::Search => In::Search,
        NavAction::TabPrev => In::TabPrev,
        NavAction::TabNext => In::TabNext,
        NavAction::PanelLeft => In::PanelLeft,
        NavAction::PanelRight => In::PanelRight,
        NavAction::Start => In::Start,
        NavAction::Select => In::Select,
        NavAction::SwapScreens => In::SwapScreens,
        NavAction::LetterPrev => In::LetterPrev,
        NavAction::LetterNext => In::LetterNext,
    }
}

fn shape(s: G) -> GlyphShape {
    match s {
        G::Letter => GlyphShape::Letter,
        G::Cross => GlyphShape::Cross,
        G::Circle => GlyphShape::Circle,
        G::Square => GlyphShape::Square,
        G::Triangle => GlyphShape::Triangle,
        G::Position => GlyphShape::Position,
        G::Bumper => GlyphShape::Bumper,
        G::Trigger => GlyphShape::Trigger,
        G::Menu => GlyphShape::Menu,
        G::View => GlyphShape::View,
        G::Plus => GlyphShape::Plus,
        G::Minus => GlyphShape::Minus,
        G::Pill => GlyphShape::Pill,
        G::Stick => GlyphShape::Stick,
        G::Dpad => GlyphShape::Dpad,
    }
}

fn position(b: PadButton) -> Option<FacePosition> {
    Some(match b {
        PadButton::South => FacePosition::Bottom,
        PadButton::East => FacePosition::Right,
        PadButton::West => FacePosition::Left,
        PadButton::North => FacePosition::Top,
        _ => return None,
    })
}

pub fn glyphs(family: ControllerFamily, nintendo_layout: bool) -> Vec<ButtonGlyph> {
    let layout = if nintendo_layout {
        ButtonLayout::Nintendo
    } else {
        ButtonLayout::Xbox
    };
    let family = family_core(family);
    ACTIONS
        .iter()
        .map(|&action| {
            let g = glyphs::glyph_for_action(action_core(action), family, layout);
            ButtonGlyph {
                action,
                shape: shape(g.shape),
                text: g.text.to_owned(),
                position: g.position.and_then(position),
            }
        })
        .collect()
}

pub fn visible_hints(mode: ButtonHintsPref, offered: &[NavAction]) -> Vec<NavAction> {
    let mode = match mode {
        ButtonHintsPref::Always => HintMode::Always,
        ButtonHintsPref::Contextual => HintMode::Contextual,
        ButtonHintsPref::Off => HintMode::Off,
    };
    let core: Vec<rd_input::NavAction> = offered.iter().map(|a| action_core(*a)).collect();
    let shown = glyphs::visible_hints(mode, &core);
    // Back to the caller's values, in its order.
    offered
        .iter()
        .copied()
        .filter(|a| shown.contains(&action_core(*a)))
        .collect()
}

// ---------- Sync state ----------

pub(crate) fn sync_state(s: sc::SyncState) -> SyncState {
    match s {
        sc::SyncState::Synced => SyncState::Synced,
        sc::SyncState::Syncing => SyncState::Syncing,
        sc::SyncState::Waiting => SyncState::Waiting,
        sc::SyncState::Offline => SyncState::Offline,
        sc::SyncState::Conflict => SyncState::Conflict,
    }
}

fn wait_reason(r: WaitReason) -> SyncWaitReason {
    match r {
        WaitReason::Upload => SyncWaitReason::Upload,
        WaitReason::Offline => SyncWaitReason::Offline,
        WaitReason::Retry => SyncWaitReason::Retry,
        WaitReason::Reconnect => SyncWaitReason::Reconnect,
        WaitReason::Unreadable => SyncWaitReason::Unreadable,
    }
}

pub(crate) fn overview_dto(o: sc::SyncOverview) -> SyncOverview {
    SyncOverview {
        state: sync_state(o.state),
        online: o.online,
        syncing: o.syncing,
        waiting: o
            .waiting
            .into_iter()
            .map(|w| SyncWaitingItem {
                game_id: w.game_id.0,
                game_name: w.game_name,
                reason: wait_reason(w.reason),
                detail: w.detail,
                since: w.since.map(time),
            })
            .collect(),
        conflicts: o.conflicts.into_iter().map(conflict_info).collect(),
        recent: o
            .recent
            .into_iter()
            .map(|r| SyncRecentItem {
                game_id: r.game_id.0,
                game_name: r.game_name,
                at: time(r.at),
            })
            .collect(),
        last_sync: o.last_sync.map(time),
        can_sync_now: o.can_sync_now,
    }
}

// ---------- The demo's Sync center ----------

struct DemoSync {
    waiting: Vec<SyncWaitingItem>,
    recent: Vec<SyncRecentItem>,
    last_sync: String,
    syncing: bool,
}

fn demo_sync() -> std::sync::MutexGuard<'static, Option<DemoSync>> {
    static DEMO: Mutex<Option<DemoSync>> = Mutex::new(None);
    let mut guard = DEMO.lock().unwrap_or_else(PoisonError::into_inner);
    guard.get_or_insert_with(|| DemoSync {
        waiting: vec![
            SyncWaitingItem {
                game_id: demo_id("Sky Garden"),
                game_name: "Sky Garden".into(),
                reason: SyncWaitReason::Upload,
                detail: None,
                since: Some("2026-11-30T19:42:00Z".into()),
            },
            SyncWaitingItem {
                game_id: demo_id("Tiny Dungeon"),
                game_name: "Tiny Dungeon".into(),
                reason: SyncWaitReason::Retry,
                detail: Some("The server answered 503".into()),
                since: Some("2026-11-30T21:05:00Z".into()),
            },
        ],
        recent: ["Lantern Keep", "Ember Saga", "Pocket Farm"]
            .iter()
            .zip([
                "2026-11-30T18:20:00Z",
                "2026-11-29T21:04:00Z",
                "2026-11-28T09:12:00Z",
            ])
            .map(|(name, at)| SyncRecentItem {
                game_id: demo_id(name),
                game_name: (*name).into(),
                at: at.into(),
            })
            .collect(),
        last_sync: "2026-11-30T18:20:00Z".into(),
        syncing: false,
    });
    guard
}

/// Demo game ids are positions in `demo::GAMES`, from 100.
fn demo_id(name: &str) -> i64 {
    crate::demo::demo_game_id(name).unwrap_or(0)
}

/// The demo status's sync fields, given its open conflicts.
pub(crate) fn demo_status_sync(conflicts: u32) -> (SyncState, u32, u32) {
    let guard = demo_sync();
    let s = guard.as_ref().expect("initialised");
    let waiting = s.waiting.len() as u32;
    (
        sync_state(sc::sync_state(true, true, s.syncing, waiting, conflicts)),
        waiting,
        conflicts,
    )
}

fn demo_overview(conflicts: Vec<ConflictInfo>) -> SyncOverview {
    let guard = demo_sync();
    let s = guard.as_ref().expect("initialised");
    SyncOverview {
        state: sync_state(sc::sync_state(
            true,
            true,
            s.syncing,
            s.waiting.len() as u32,
            conflicts.len() as u32,
        )),
        online: true,
        syncing: s.syncing,
        waiting: s.waiting.clone(),
        conflicts,
        recent: s.recent.clone(),
        last_sync: Some(s.last_sync.clone()),
        can_sync_now: !s.syncing,
    }
}

/// How long the demo's "Sync now" takes.
const DEMO_SYNC_TIME: Duration = Duration::from_millis(1500);

fn demo_status_changed() {
    if let Ok(b) = backend() {
        if let Backend::Demo(d) = &*b {
            if let Ok(status) = d.status() {
                emit(AppEvent::StatusChanged { status });
            }
        }
    }
}

fn demo_sync_now() {
    {
        let mut guard = demo_sync();
        let s = guard.as_mut().expect("initialised");
        if s.syncing {
            return;
        }
        s.syncing = true;
    }
    demo_status_changed();
    std::thread::spawn(|| {
        std::thread::sleep(DEMO_SYNC_TIME);
        let synced = {
            let mut guard = demo_sync();
            let s = guard.as_mut().expect("initialised");
            let now = time(Utc::now());
            // Uploads go through; the failing transfer keeps failing.
            let (done, left): (Vec<_>, Vec<_>) = s
                .waiting
                .drain(..)
                .partition(|w| w.reason == SyncWaitReason::Upload);
            s.waiting = left;
            for w in &done {
                s.recent.retain(|r| r.game_id != w.game_id);
                s.recent.insert(
                    0,
                    SyncRecentItem {
                        game_id: w.game_id,
                        game_name: w.game_name.clone(),
                        at: now.clone(),
                    },
                );
            }
            s.last_sync = now;
            s.syncing = false;
            done.len()
        };
        emit(AppEvent::SyncChanged { game_id: None });
        demo_status_changed();
        emit(AppEvent::Notice {
            level: NoticeLevel::Success,
            message: match synced {
                0 => "Everything is in sync".into(),
                1 => "Synced 1 game".into(),
                n => format!("Synced {n} games"),
            },
        });
    });
}

// ---------- Sync center ----------

pub async fn sync_overview(b: &Backend) -> Result<SyncOverview> {
    match b {
        Backend::Demo(d) => Ok(demo_overview(d.pending_conflicts()?)),
        Backend::Core(c) => Ok(overview_dto(c.core().sync_overview()?)),
    }
}

pub async fn sync_now(b: &Backend) -> Result<()> {
    match b {
        Backend::Demo(_) => {
            demo_sync_now();
            Ok(())
        }
        Backend::Core(c) => {
            c.core().sync_now().await?;
            Ok(())
        }
    }
}

pub async fn resolve(b: &Backend, conflict_id: i64, choice: ConflictChoiceDto) -> Result<()> {
    let answer = match choice {
        ConflictChoiceDto::KeepMine => ConflictAnswer::KeepMine,
        ConflictChoiceDto::UseTheirs => ConflictAnswer::UseTheirs,
        ConflictChoiceDto::KeepBoth => ConflictAnswer::KeepBoth,
        ConflictChoiceDto::PlayWithoutSync => {
            return Err(anyhow!("choose Keep mine, Use theirs or Keep both"))
        }
    };
    match b {
        Backend::Demo(d) => {
            let game_id = d
                .pending_conflicts()?
                .into_iter()
                .find(|c| c.id == conflict_id)
                .map(|c| c.game_id);
            d.resolve_conflict(conflict_id, choice)?;
            emit(AppEvent::SyncChanged { game_id });
            demo_status_changed();
            Ok(())
        }
        Backend::Core(c) => {
            c.core().resolve_conflict(conflict_id, answer).await?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_cover_every_action_and_follow_the_layout() {
        let xbox = glyphs(ControllerFamily::Xbox, false);
        assert_eq!(xbox.len(), ACTIONS.len());
        let find = |list: &[ButtonGlyph], a: NavAction| {
            list.iter().find(|g| g.action == a).cloned().unwrap()
        };
        let confirm = find(&xbox, NavAction::Confirm);
        assert_eq!(
            (confirm.shape, confirm.text.as_str(), confirm.position),
            (GlyphShape::Letter, "A", Some(FacePosition::Bottom))
        );
        let swapped = glyphs(ControllerFamily::Xbox, true);
        assert_eq!(find(&swapped, NavAction::Confirm).text, "B");
        let ps = glyphs(ControllerFamily::PlayStation, false);
        assert_eq!(find(&ps, NavAction::Back).shape, GlyphShape::Circle);
        let generic = glyphs(ControllerFamily::Generic, true);
        let c = find(&generic, NavAction::Confirm);
        assert_eq!(
            (c.shape, c.position),
            (GlyphShape::Position, Some(FacePosition::Right))
        );
        assert_eq!(find(&generic, NavAction::Start).text, "Start");
        assert_eq!(find(&xbox, NavAction::TabPrev).position, None);
    }

    #[test]
    fn hints_keep_the_callers_order() {
        let offered = vec![
            NavAction::Back,
            NavAction::Options,
            NavAction::Search,
            NavAction::Confirm,
        ];
        assert_eq!(
            visible_hints(ButtonHintsPref::Contextual, &offered),
            vec![NavAction::Options, NavAction::Search]
        );
        assert_eq!(visible_hints(ButtonHintsPref::Always, &offered), offered);
        assert!(visible_hints(ButtonHintsPref::Off, &offered).is_empty());
    }

    #[test]
    fn device_status_maps_every_network_kind() {
        let table = [
            (dev::NetworkKind::Unknown, NetworkKind::Unknown),
            (dev::NetworkKind::None, NetworkKind::Disconnected),
            (dev::NetworkKind::Wifi, NetworkKind::Wifi),
            (dev::NetworkKind::Ethernet, NetworkKind::Ethernet),
            (dev::NetworkKind::Cellular, NetworkKind::Cellular),
            (dev::NetworkKind::Other, NetworkKind::Other),
        ];
        for (core, dto) in table {
            let s = device_dto(dev::DeviceStatus {
                battery: Some(dev::BatteryStatus {
                    percent: 50,
                    charging: true,
                }),
                network: core,
            });
            assert_eq!(s.network, dto);
            assert_eq!(
                s.battery,
                Some(BatteryInfo {
                    percent: 50,
                    charging: true
                })
            );
        }
    }

    #[test]
    fn the_demo_sync_center_syncs_and_resolves() {
        let dir = tempfile::tempdir().unwrap();
        let demo = crate::demo::DemoBackend::new(rd_platform::AppPaths {
            data_dir: dir.path().join("data"),
            default_library_dir: dir.path().join("library"),
        });
        let b = Backend::Demo(demo);
        let rt = tokio::runtime::Runtime::new().unwrap();
        let o = rt.block_on(sync_overview(&b)).unwrap();
        assert_eq!(o.state, SyncState::Waiting);
        assert_eq!(o.waiting.len(), 2);
        assert!(o.waiting.iter().all(|w| w.game_id >= 100));
        assert!(o.can_sync_now && o.last_sync.is_some() && !o.recent.is_empty());
        assert_eq!(device_status(&b), DEMO_DEVICE);

        rt.block_on(sync_now(&b)).unwrap();
        let o = rt.block_on(sync_overview(&b)).unwrap();
        assert!(o.syncing && !o.can_sync_now);
        assert_eq!(o.state, SyncState::Syncing);
        std::thread::sleep(DEMO_SYNC_TIME + Duration::from_millis(500));
        let o = rt.block_on(sync_overview(&b)).unwrap();
        assert!(!o.syncing);
        assert_eq!(o.waiting.len(), 1, "the failing transfer stays");
        assert_eq!(o.waiting[0].reason, SyncWaitReason::Retry);
        assert_eq!(o.recent[0].game_name, "Sky Garden");

        // A conflict from a launch is answered here without launching.
        let Backend::Demo(d) = &b else { unreachable!() };
        let harbor = crate::demo::demo_game_id("Harbor Lights").unwrap();
        let outcome = d
            .play_game(harbor, &PlayOptions { skip_sync: false })
            .unwrap();
        assert!(matches!(outcome, PlayOutcome::Conflict { .. }));
        let o = rt.block_on(sync_overview(&b)).unwrap();
        assert_eq!(o.state, SyncState::Conflict);
        let id = o.conflicts[0].id;
        assert!(rt
            .block_on(resolve(&b, id, ConflictChoiceDto::PlayWithoutSync))
            .is_err());
        rt.block_on(resolve(&b, id, ConflictChoiceDto::KeepMine))
            .unwrap();
        let o = rt.block_on(sync_overview(&b)).unwrap();
        assert!(o.conflicts.is_empty());
        assert_eq!(o.state, SyncState::Waiting);
    }

    #[test]
    fn controllers_map_to_dtos() {
        let c = controller(rd_input::ActiveController {
            connected: true,
            family: rd_input::ControllerFamily::Nintendo,
            name: Some("Pro Controller".into()),
        });
        assert_eq!(
            c,
            ControllerStatus {
                connected: true,
                family: ControllerFamily::Nintendo,
                name: Some("Pro Controller".into())
            }
        );
        assert!(!controller(rd_input::ActiveController::default()).connected);
    }
}
