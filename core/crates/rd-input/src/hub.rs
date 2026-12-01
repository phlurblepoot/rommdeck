//! The running hub: a [`Mapper`] behind a lock, fed by any number of backend
//! threads, plus one hub thread that fires timers and delivers actions.
//!
//! Every action reaches the sink from the hub thread, in the order the mapper
//! produced it, never from the caller of [`Hub::push`]. So backends (JNI, the
//! SDL thread) never block on the UI, and the sink may call back into the hub.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::clock::{Clock, SystemClock};
use crate::controller::{ActiveController, Controllers, PadInfo, family_of};
use crate::mapper::Mapper;
use crate::{ButtonLayout, NavAction, PadEvent};

type Sink = Arc<dyn Fn(NavAction) + Send + Sync>;
type ControllerSink = Arc<dyn Fn(ActiveController) + Send + Sync>;

/// A gamepad hub instance. The process-wide one sits behind [`crate::push`];
/// tests build their own with a [`crate::ManualClock`].
pub struct Hub {
    shared: Arc<Shared>,
}

struct Shared {
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
    wake: Condvar,
    sink: Mutex<Option<Sink>>,
    controller_sink: Mutex<Option<ControllerSink>>,
}

struct State {
    mapper: Mapper,
    outbox: Vec<NavAction>,
    /// Which pad is in use (design 05 §5.1: hints follow it).
    controllers: Controllers,
    /// A change of active controller not yet delivered.
    controller_changed: Option<ActiveController>,
    thread_running: bool,
    shutdown: bool,
}

impl Hub {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            shared: Arc::new(Shared {
                clock,
                state: Mutex::new(State {
                    mapper: Mapper::default(),
                    outbox: Vec::new(),
                    controllers: Controllers::default(),
                    controller_changed: None,
                    thread_running: false,
                    shutdown: false,
                }),
                wake: Condvar::new(),
                sink: Mutex::new(None),
                controller_sink: Mutex::new(None),
            }),
        }
    }

    /// A hub on the real clock.
    pub fn with_system_clock() -> Self {
        Self::new(Arc::new(SystemClock::new()))
    }

    /// Where actions go. Replaces any earlier sink. Actions produced while no
    /// sink is set are dropped.
    pub fn set_sink(&self, sink: impl Fn(NavAction) + Send + Sync + 'static) {
        *lock(&self.shared.sink) = Some(Arc::new(sink));
    }

    /// Where changes of the active controller go, from the hub thread.
    /// Replaces any earlier sink.
    pub fn set_controller_sink(&self, sink: impl Fn(ActiveController) + Send + Sync + 'static) {
        *lock(&self.shared.controller_sink) = Some(Arc::new(sink));
    }

    /// Feed one raw event. Returns at once; resulting actions are delivered by
    /// the hub thread.
    pub fn push(&self, event: PadEvent) {
        let now = self.shared.clock.now_ms();
        let mut state = lock(&self.shared.state);
        if let Some(active) = state.controllers.event(&event) {
            state.controller_changed = Some(active);
        }
        let State { mapper, outbox, .. } = &mut *state;
        mapper.handle(event, now, outbox);
        self.ensure_thread(&mut state);
        self.shared.wake.notify_all();
    }

    /// What a backend knows about a pad (any time, before or after it
    /// connects). A change of the active controller is delivered from the
    /// hub thread. Each pad's identity is logged once, so a device's
    /// built-in pad can be added to the family rules from a log.
    pub fn identify(&self, device: u32, info: PadInfo) {
        let mut state = lock(&self.shared.state);
        if !state.controllers.knows(device, &info) {
            tracing::info!(
                device,
                vendor = format_args!("{:04x}", info.vendor_id),
                product = format_args!("{:04x}", info.product_id),
                name = %info.name,
                kind = ?info.kind,
                family = ?family_of(&info),
                "controller identified"
            );
        }
        if let Some(active) = state.controllers.identify(device, info) {
            state.controller_changed = Some(active);
            self.ensure_thread(&mut state);
            self.shared.wake.notify_all();
        }
    }

    /// The pad in use now.
    pub fn active_controller(&self) -> ActiveController {
        lock(&self.shared.state).controllers.active()
    }

    /// Re-check timers now. Only needed after moving a manual clock.
    pub fn wake(&self) {
        let mut state = lock(&self.shared.state);
        self.ensure_thread(&mut state);
        self.shared.wake.notify_all();
    }

    pub fn set_layout(&self, layout: ButtonLayout) {
        lock(&self.shared.state).mapper.set_layout(layout);
    }

    /// Suspend or resume delivery (design 06 §6.5: during play the controller
    /// belongs to the game). Suspending also drops actions not yet delivered.
    /// Inputs are still tracked while suspended; whatever is held when
    /// delivery resumes stays silent until released ([`Mapper::set_suspended`]).
    pub fn set_suspended(&self, suspended: bool) {
        let mut state = lock(&self.shared.state);
        if state.mapper.is_suspended() == suspended {
            return;
        }
        state.mapper.set_suspended(suspended);
        if suspended {
            state.outbox.clear();
            tracing::info!("a game is running: controller navigation suspended");
        } else {
            tracing::info!("controller navigation resumed");
        }
        // Timers were cancelled: let the hub thread re-read its deadline.
        self.shared.wake.notify_all();
    }

    pub fn is_suspended(&self) -> bool {
        lock(&self.shared.state).mapper.is_suspended()
    }

    pub fn layout(&self) -> ButtonLayout {
        lock(&self.shared.state).mapper.layout()
    }

    /// Gamepads currently connected, by backend device id.
    pub fn connected_devices(&self) -> Vec<u32> {
        lock(&self.shared.state).mapper.connected_devices()
    }

    fn ensure_thread(&self, state: &mut State) {
        if state.thread_running {
            return;
        }
        let shared = Arc::clone(&self.shared);
        match std::thread::Builder::new()
            .name("rd-input-hub".into())
            .spawn(move || run(&shared))
        {
            Ok(_) => state.thread_running = true,
            Err(err) => tracing::warn!(%err, "could not start the input hub thread"),
        }
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        lock(&self.shared.state).shutdown = true;
        self.shared.wake.notify_all();
    }
}

/// The hub thread: fire due timers, deliver, sleep until the next deadline.
fn run(shared: &Shared) {
    let mut state = lock(&shared.state);
    loop {
        if state.shutdown {
            return;
        }
        let now = shared.clock.now_ms();
        let State { mapper, outbox, .. } = &mut *state;
        mapper.tick(now, outbox);
        if !state.outbox.is_empty() || state.controller_changed.is_some() {
            let actions = std::mem::take(&mut state.outbox);
            let controller = state.controller_changed.take();
            drop(state);
            if let Some(active) = controller {
                deliver_controller(shared, active);
            }
            deliver(shared, &actions);
            state = lock(&shared.state);
            continue;
        }
        state = match state.mapper.next_deadline() {
            Some(deadline) => {
                let wait = Duration::from_millis(deadline.saturating_sub(now).max(1));
                shared
                    .wake
                    .wait_timeout(state, wait)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            }
            None => shared
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner),
        };
    }
}

fn deliver(shared: &Shared, actions: &[NavAction]) {
    let Some(sink) = lock(&shared.sink).clone() else {
        tracing::trace!(?actions, "no navigation sink; dropped");
        return;
    };
    for action in actions {
        if catch_unwind(AssertUnwindSafe(|| sink(*action))).is_err() {
            tracing::error!(?action, "navigation sink panicked");
        }
    }
}

fn deliver_controller(shared: &Shared, active: ActiveController) {
    let Some(sink) = lock(&shared.controller_sink).clone() else {
        return;
    };
    if catch_unwind(AssertUnwindSafe(|| sink(active))).is_err() {
        tracing::error!("controller sink panicked");
    }
}

/// The hub's state stays consistent across a panic elsewhere, so a poisoned
/// lock is still usable.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};

    use super::*;
    use crate::clock::ManualClock;
    use crate::{PadAxis, PadButton};

    const WAIT: Duration = Duration::from_secs(5);

    fn rig() -> (Hub, Arc<ManualClock>, Receiver<NavAction>) {
        let clock = Arc::new(ManualClock::new(0));
        let hub = Hub::new(clock.clone());
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        hub.set_sink(move |a| {
            let _ = tx.lock().unwrap().send(a);
        });
        (hub, clock, rx)
    }

    fn button(button: PadButton, pressed: bool) -> PadEvent {
        PadEvent::Button {
            device: 1,
            button,
            pressed,
            timestamp_ms: 0,
        }
    }

    fn assert_quiet(rx: &Receiver<NavAction>) {
        assert_eq!(rx.recv_timeout(Duration::from_millis(100)).ok(), None);
    }

    #[test]
    fn delivers_presses_and_timer_driven_repeats_from_its_thread() {
        let (hub, clock, rx) = rig();
        hub.push(button(PadButton::DpadDown, true));
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Down));
        assert_quiet(&rx);

        clock.set(349);
        hub.wake();
        assert_quiet(&rx);

        clock.set(350);
        hub.wake();
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Down));

        clock.set(400);
        hub.push(button(PadButton::DpadDown, false));
        clock.set(5000);
        hub.wake();
        assert_quiet(&rx);
    }

    #[test]
    fn delivers_in_order_and_runs_hold_select() {
        let (hub, clock, rx) = rig();
        hub.push(button(PadButton::Select, true));
        hub.push(button(PadButton::South, true));
        hub.push(PadEvent::Axis {
            device: 1,
            axis: PadAxis::LeftX,
            value: 1.0,
            timestamp_ms: 0,
        });
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Confirm));
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Right));
        // Both timers are overdue: they fire in deadline order (repeat at 350, swap at 600).
        clock.set(600);
        hub.wake();
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Right));
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::SwapScreens));
    }

    #[test]
    fn layout_and_devices_are_queryable() {
        let (hub, _clock, rx) = rig();
        assert_eq!(hub.layout(), ButtonLayout::Xbox);
        hub.set_layout(ButtonLayout::Nintendo);
        assert_eq!(hub.layout(), ButtonLayout::Nintendo);
        hub.push(PadEvent::Connected { device: 4 });
        assert_eq!(hub.connected_devices(), vec![4]);
        hub.push(PadEvent::Button {
            device: 4,
            button: PadButton::East,
            pressed: true,
            timestamp_ms: 0,
        });
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Confirm));
        hub.push(PadEvent::Disconnected { device: 4 });
        assert!(hub.connected_devices().is_empty());
    }

    #[test]
    fn controller_changes_are_delivered_from_the_hub_thread() {
        use crate::controller::{ControllerFamily, PadKind};
        let (hub, _clock, _rx) = rig();
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        hub.set_controller_sink(move |c| {
            let _ = tx.lock().unwrap().send(c);
        });
        assert!(!hub.active_controller().connected);
        hub.push(PadEvent::Connected { device: 3 });
        let first = rx.recv_timeout(WAIT).unwrap();
        assert_eq!(
            (first.connected, first.family),
            (true, ControllerFamily::Generic)
        );
        hub.identify(
            3,
            PadInfo {
                vendor_id: 0x054c,
                product_id: 0x0ce6,
                name: "DualSense".into(),
                kind: PadKind::Ps5,
            },
        );
        assert_eq!(
            rx.recv_timeout(WAIT).map(|c| c.family),
            Ok(ControllerFamily::PlayStation)
        );
        assert_eq!(hub.active_controller().name.as_deref(), Some("DualSense"));
        // Presses on the active pad change nothing.
        hub.push(PadEvent::Button {
            device: 3,
            button: PadButton::South,
            pressed: true,
            timestamp_ms: 0,
        });
        assert_eq!(rx.recv_timeout(Duration::from_millis(100)).ok(), None);
        hub.push(PadEvent::Disconnected { device: 3 });
        assert_eq!(rx.recv_timeout(WAIT).map(|c| c.connected), Ok(false));
    }

    #[test]
    fn a_panicking_sink_does_not_stop_the_hub() {
        let (hub, _clock, _rx) = rig();
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        hub.set_sink(move |a| {
            if a == NavAction::Back {
                panic!("sink failure");
            }
            let _ = tx.lock().unwrap().send(a);
        });
        hub.push(button(PadButton::East, true));
        hub.push(button(PadButton::South, true));
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Confirm));
    }

    #[test]
    fn sink_may_call_back_into_the_hub() {
        let clock = Arc::new(ManualClock::new(0));
        let hub = Arc::new(Hub::new(clock));
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let weak = Arc::downgrade(&hub);
        hub.set_sink(move |a| {
            if let Some(hub) = weak.upgrade() {
                let _ = tx.lock().unwrap().send((a, hub.layout()));
            }
        });
        hub.push(button(PadButton::South, true));
        assert_eq!(
            rx.recv_timeout(WAIT),
            Ok((NavAction::Confirm, ButtonLayout::Xbox))
        );
    }

    #[test]
    fn suspended_hub_delivers_nothing_and_resumes_without_stale_presses() {
        let (hub, clock, rx) = rig();
        assert!(!hub.is_suspended());
        // A direction held when the game starts stops at once.
        hub.push(button(PadButton::DpadDown, true));
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Down));
        hub.set_suspended(true);
        assert!(hub.is_suspended());
        clock.set(2000);
        hub.wake();
        assert_quiet(&rx);
        // Presses meant for the game reach nobody.
        hub.push(button(PadButton::DpadDown, false));
        hub.push(button(PadButton::South, true));
        hub.push(button(PadButton::South, false));
        clock.set(2100);
        hub.push(button(PadButton::East, true));
        assert_quiet(&rx);
        // The game ends with East still held: its release does nothing, and
        // the next presses work.
        hub.set_suspended(false);
        assert!(!hub.is_suspended());
        clock.set(2200);
        hub.push(button(PadButton::East, false));
        assert_quiet(&rx);
        clock.set(2300);
        hub.push(button(PadButton::East, true));
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Back));
    }

    #[test]
    fn suspending_drops_actions_not_yet_delivered() {
        let clock = Arc::new(ManualClock::new(0));
        let hub = Hub::new(clock);
        // An action the hub thread has not delivered yet.
        {
            let mut state = lock(&hub.shared.state);
            state.outbox.push(NavAction::Confirm);
        }
        hub.set_suspended(true);
        assert!(lock(&hub.shared.state).outbox.is_empty());
    }

    #[test]
    fn real_clock_repeats_a_held_direction() {
        let hub = Hub::with_system_clock();
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        hub.set_sink(move |a| {
            let _ = tx.lock().unwrap().send(a);
        });
        hub.push(button(PadButton::DpadUp, true));
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Up));
        // The first repeat comes from the hub's own timer, about 350 ms later.
        assert_eq!(rx.recv_timeout(WAIT), Ok(NavAction::Up));
        hub.push(button(PadButton::DpadUp, false));
    }
}
