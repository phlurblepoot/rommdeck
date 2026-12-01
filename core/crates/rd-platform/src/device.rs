//! Battery and network status for the status bar (design 05 §5.1), where
//! the OS tells. Anything RommDeck cannot read is unknown, and the UI hides
//! it.
//!
//! | OS | Battery | Network |
//! |---|---|---|
//! | Linux | `/sys/class/power_supply` (system batteries; mains or USB supplies for "plugged in") | the default route's interface in `/proc/net/route`, its kind from `/sys/class/net` |
//! | Windows | `GetSystemPowerStatus` | `GetAdaptersAddresses`: an adapter that is up and has a gateway |
//! | Android | pushed by the Kotlin glue (`BatteryManager`'s sticky broadcast) | pushed (`ConnectivityManager`'s default-network callback) |
//! | macOS, iOS | unknown | unknown |
//!
//! [`current`] reads the status now. [`watch`] calls back when it changes:
//! desktops are polled every [`POLL_INTERVAL`] (reads are a few small file
//! reads or one system call); Android pushes changes through [`push`]. The
//! pure parsers below are tested on every OS.

use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// How often desktops re-read the status.
pub const POLL_INTERVAL: Duration = Duration::from_secs(20);

/// The battery, when the device has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryStatus {
    /// 0–100.
    pub percent: u8,
    /// On external power: charging, or full while plugged in.
    pub charging: bool,
}

/// How the device reaches the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetworkKind {
    /// The OS does not say (the UI hides the icon).
    #[default]
    Unknown,
    /// Not connected.
    None,
    Wifi,
    Ethernet,
    Cellular,
    /// Connected some other way (Bluetooth tethering, a VPN only).
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeviceStatus {
    pub battery: Option<BatteryStatus>,
    pub network: NetworkKind,
}

// ---------------------------------------------------------------- reading

/// The status now.
pub fn current() -> DeviceStatus {
    #[cfg(target_os = "android")]
    {
        lock(&PUSHED).unwrap_or_default()
    }
    #[cfg(not(target_os = "android"))]
    {
        read_os()
    }
}

#[cfg(target_os = "linux")]
fn read_os() -> DeviceStatus {
    DeviceStatus {
        battery: linux::battery(Path::new("/sys/class/power_supply")),
        network: linux::network(
            std::fs::read_to_string("/proc/net/route").ok().as_deref(),
            Path::new("/sys/class/net"),
        ),
    }
}

#[cfg(windows)]
fn read_os() -> DeviceStatus {
    DeviceStatus {
        battery: windows::battery(),
        network: windows::network(),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
fn read_os() -> DeviceStatus {
    DeviceStatus::default()
}

// --------------------------------------------------------------- watching

type Listener = Box<dyn Fn(DeviceStatus) + Send>;

static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);
static LAST: Mutex<Option<DeviceStatus>> = Mutex::new(None);
#[cfg(target_os = "android")]
static PUSHED: Mutex<Option<DeviceStatus>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Calls `on_change` whenever the status changes (not for the first
/// reading: ask [`current`] for that). Replaces any earlier listener. On
/// desktops the first call starts the polling thread.
pub fn watch(on_change: impl Fn(DeviceStatus) + Send + 'static) {
    *lock(&LISTENER) = Some(Box::new(on_change));
    *lock(&LAST) = Some(current());
    #[cfg(not(target_os = "android"))]
    {
        static START: std::sync::Once = std::sync::Once::new();
        START.call_once(|| {
            let spawned = std::thread::Builder::new()
                .name("rd-device-status".into())
                .spawn(|| {
                    loop {
                        std::thread::sleep(POLL_INTERVAL);
                        changed(read_os());
                    }
                });
            if let Err(e) = spawned {
                tracing::warn!(error = %e, "could not start the device status thread");
            }
        });
    }
}

/// The Android glue's report (Kotlin calls it on every battery or network
/// change).
pub fn push(status: DeviceStatus) {
    #[cfg(target_os = "android")]
    {
        *lock(&PUSHED) = Some(status);
    }
    changed(status);
}

fn changed(status: DeviceStatus) {
    {
        let mut last = lock(&LAST);
        if *last == Some(status) {
            return;
        }
        *last = Some(status);
    }
    if let Some(listener) = lock(&LISTENER).as_ref() {
        listener(status);
    }
}

// ---------------------------------------------------------------- Android

/// Android's report as Kotlin passes it: the battery level (0–100, or -1 when
/// unknown), whether it is plugged in, and the network as one of
/// [`network_code`]'s values.
pub fn from_android(level: i32, plugged: bool, network: i32) -> DeviceStatus {
    DeviceStatus {
        battery: (0..=100).contains(&level).then_some(BatteryStatus {
            percent: level as u8,
            charging: plugged,
        }),
        network: match network {
            0 => NetworkKind::None,
            1 => NetworkKind::Wifi,
            2 => NetworkKind::Ethernet,
            3 => NetworkKind::Cellular,
            4 => NetworkKind::Other,
            _ => NetworkKind::Unknown,
        },
    }
}

/// The code Kotlin sends for a network kind (`DeviceStatusMonitor.kt`).
pub fn network_code(kind: NetworkKind) -> i32 {
    match kind {
        NetworkKind::None => 0,
        NetworkKind::Wifi => 1,
        NetworkKind::Ethernet => 2,
        NetworkKind::Cellular => 3,
        NetworkKind::Other => 4,
        NetworkKind::Unknown => -1,
    }
}

// ------------------------------------------------------------------ Linux

/// Linux's sysfs and procfs, read from any root (tests use a temp folder).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod linux {
    use super::*;

    fn read(path: &Path) -> Option<String> {
        std::fs::read_to_string(path)
            .ok()
            .map(|s| s.trim().to_owned())
    }

    /// System batteries under `root` (`/sys/class/power_supply`), averaged;
    /// peripheral batteries (`scope` = Device: mice, pads) do not count.
    /// Plugged in when a battery says it charges or is full, or a mains or
    /// USB supply is online.
    pub fn battery(root: &Path) -> Option<BatteryStatus> {
        let mut levels = Vec::new();
        let mut charging = false;
        let mut powered = false;
        for entry in std::fs::read_dir(root).ok()?.flatten() {
            let dir = entry.path();
            let kind = read(&dir.join("type")).unwrap_or_default();
            if read(&dir.join("scope")).is_some_and(|s| s.eq_ignore_ascii_case("device")) {
                continue;
            }
            match kind.as_str() {
                "Battery" => {
                    if read(&dir.join("present")).is_some_and(|p| p == "0") {
                        continue;
                    }
                    let Some(level) =
                        read(&dir.join("capacity")).and_then(|c| c.parse::<u32>().ok())
                    else {
                        continue;
                    };
                    levels.push(level.min(100));
                    let status = read(&dir.join("status")).unwrap_or_default();
                    charging |= matches!(status.as_str(), "Charging" | "Full");
                }
                "Mains" | "USB" | "USB_C" | "USB_PD" => {
                    powered |= read(&dir.join("online")).is_some_and(|o| o == "1");
                }
                _ => {}
            }
        }
        if levels.is_empty() {
            return None;
        }
        let sum: u32 = levels.iter().sum();
        Some(BatteryStatus {
            percent: (sum as f32 / levels.len() as f32).round() as u8,
            charging: charging || powered,
        })
    }

    /// The interface of the default IPv4 route in `route` (the text of
    /// `/proc/net/route`), and its kind from `net` (`/sys/class/net`).
    /// No default route: not connected. No route table: unknown.
    pub fn network(route: Option<&str>, net: &Path) -> NetworkKind {
        let Some(route) = route else {
            return NetworkKind::Unknown;
        };
        // Iface Destination Gateway Flags ...; the default route has
        // destination 0 and the UP flag (0x1).
        let iface = route.lines().skip(1).find_map(|line| {
            let mut cols = line.split_whitespace();
            let iface = cols.next()?;
            let destination = cols.next()?;
            let _gateway = cols.next()?;
            let flags = u32::from_str_radix(cols.next()?, 16).ok()?;
            (destination == "00000000" && flags & 1 == 1).then(|| iface.to_owned())
        });
        let Some(iface) = iface else {
            return NetworkKind::None;
        };
        let dir = net.join(&iface);
        let uevent = read(&dir.join("uevent")).unwrap_or_default();
        let devtype = uevent
            .lines()
            .find_map(|l| l.strip_prefix("DEVTYPE="))
            .unwrap_or_default();
        if dir.join("wireless").exists() || dir.join("phy80211").exists() || devtype == "wlan" {
            return NetworkKind::Wifi;
        }
        if devtype == "wwan" || iface.starts_with("wwan") || iface.starts_with("rmnet") {
            return NetworkKind::Cellular;
        }
        // ARPHRD_ETHER.
        if read(&dir.join("type")).as_deref() == Some("1") && devtype.is_empty() {
            return NetworkKind::Ethernet;
        }
        NetworkKind::Other
    }
}

// ---------------------------------------------------------------- Windows

/// `IfType` values (`ipifcons.h`).
pub mod if_type {
    pub const ETHERNET: u32 = 6;
    pub const WIFI: u32 = 71;
    pub const WWAN_GSM: u32 = 243;
    pub const WWAN_CDMA: u32 = 244;
    pub const LOOPBACK: u32 = 24;
    pub const TUNNEL: u32 = 131;
}

/// `GetSystemPowerStatus`'s fields to a battery: none when the system has
/// no battery (flag 128) or does not know (255).
pub fn battery_from_power_status(ac_line: u8, flag: u8, percent: u8) -> Option<BatteryStatus> {
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    if flag == UNKNOWN || flag & NO_BATTERY != 0 || percent > 100 {
        return None;
    }
    const CHARGING: u8 = 8;
    Some(BatteryStatus {
        percent,
        charging: ac_line == 1 || flag & CHARGING != 0,
    })
}

/// Picks the network from adapters that are up and have a gateway, as
/// `(IfType, up, has_gateway)`: wired first, then Wi-Fi, then cellular.
/// Loopback and tunnels never count.
pub fn network_from_adapters(adapters: &[(u32, bool, bool)]) -> NetworkKind {
    let usable: Vec<u32> = adapters
        .iter()
        .filter(|(kind, up, gateway)| {
            *up && *gateway && *kind != if_type::LOOPBACK && *kind != if_type::TUNNEL
        })
        .map(|(kind, _, _)| *kind)
        .collect();
    let has = |k: &[u32]| usable.iter().any(|u| k.contains(u));
    if has(&[if_type::ETHERNET]) {
        NetworkKind::Ethernet
    } else if has(&[if_type::WIFI]) {
        NetworkKind::Wifi
    } else if has(&[if_type::WWAN_GSM, if_type::WWAN_CDMA]) {
        NetworkKind::Cellular
    } else if usable.is_empty() {
        NetworkKind::None
    } else {
        NetworkKind::Other
    }
}

#[cfg(windows)]
mod windows {
    use ::windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR};
    use ::windows::Win32::NetworkManagement::IpHelper::{
        GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
    };
    use ::windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use ::windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    use super::*;

    pub fn battery() -> Option<BatteryStatus> {
        let mut s = SYSTEM_POWER_STATUS::default();
        // SAFETY: `s` is a valid out-pointer for the call.
        unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
        battery_from_power_status(s.ACLineStatus, s.BatteryFlag, s.BatteryLifePercent)
    }

    pub fn network() -> NetworkKind {
        const AF_UNSPEC: u32 = 0;
        let flags = GAA_FLAG_INCLUDE_GATEWAYS
            | GAA_FLAG_SKIP_ANYCAST
            | GAA_FLAG_SKIP_MULTICAST
            | GAA_FLAG_SKIP_DNS_SERVER;
        let mut size: u32 = 16 * 1024;
        for _ in 0..3 {
            // u64 elements keep the buffer aligned for the struct.
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let first = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
            // SAFETY: `buf` holds `size` bytes, aligned for the struct.
            let rc =
                unsafe { GetAdaptersAddresses(AF_UNSPEC, flags, None, Some(first), &mut size) };
            if rc == ERROR_BUFFER_OVERFLOW.0 {
                continue;
            }
            if rc != NO_ERROR.0 {
                return NetworkKind::Unknown;
            }
            let mut adapters = Vec::new();
            let mut next = first;
            while !next.is_null() {
                // SAFETY: the list lives in `buf`, which outlives this loop.
                let a = unsafe { &*next };
                adapters.push((
                    a.IfType,
                    a.OperStatus == IfOperStatusUp,
                    !a.FirstGatewayAddress.is_null(),
                ));
                next = a.Next;
            }
            return network_from_adapters(&adapters);
        }
        NetworkKind::Unknown
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, format!("{text}\n")).unwrap();
    }

    #[test]
    fn linux_batteries() {
        type Supply<'a> = (&'a str, &'a [(&'a str, &'a str)]);
        type Case<'a> = (Vec<Supply<'a>>, Option<(u8, bool)>);
        let bat = |cap: &'static str, status: &'static str| -> Vec<(&'static str, &'static str)> {
            vec![("type", "Battery"), ("capacity", cap), ("status", status)]
        };
        let ac_on = [("type", "Mains"), ("online", "1")];
        let ac_off = [("type", "Mains"), ("online", "0")];
        let mouse = [
            ("type", "Battery"),
            ("scope", "Device"),
            ("capacity", "5"),
            ("status", "Discharging"),
        ];
        let b80 = bat("80", "Discharging");
        let b60 = bat("61", "Charging");
        let full = bat("100", "Full");
        let limit = bat("79", "Not charging");
        let table: Vec<Case> = vec![
            (vec![], None),
            (vec![("AC", &ac_on)], None),
            (vec![("hidpp_battery_0", &mouse)], None),
            (vec![("BAT0", &b80), ("AC", &ac_off)], Some((80, false))),
            (vec![("BAT0", &b60)], Some((61, true))),
            (vec![("BAT0", &full)], Some((100, true))),
            // A charge limit: not charging, but plugged in.
            (vec![("BAT0", &limit), ("ADP1", &ac_on)], Some((79, true))),
            // Two batteries average; the mouse is ignored.
            (
                vec![("BAT0", &b80), ("BAT1", &b60), ("m", &mouse)],
                Some((71, true)),
            ),
        ];
        for (supplies, expected) in table {
            let dir = tempfile::tempdir().unwrap();
            for (name, files) in &supplies {
                for (file, text) in *files {
                    write(dir.path(), &format!("{name}/{file}"), text);
                }
            }
            let got = linux::battery(dir.path()).map(|b| (b.percent, b.charging));
            assert_eq!(got, expected, "{supplies:?}");
        }
        assert_eq!(linux::battery(Path::new("/nonexistent/power")), None);
    }

    const ROUTE_HEADER: &str =
        "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT";

    #[test]
    fn linux_network_from_the_default_route() {
        let dir = tempfile::tempdir().unwrap();
        let net = dir.path();
        write(net, "eth0/type", "1");
        write(net, "eth0/uevent", "INTERFACE=eth0\nIFINDEX=2");
        write(net, "wlan0/type", "1");
        write(net, "wlan0/uevent", "DEVTYPE=wlan\nINTERFACE=wlan0");
        write(net, "wlp2s0/type", "1");
        fs::create_dir_all(net.join("wlp2s0/wireless")).unwrap();
        write(net, "wwan0/type", "65534");
        write(net, "usb0/type", "1");
        write(net, "usb0/uevent", "DEVTYPE=gadget");
        write(net, "tun0/type", "65534");
        let route = |iface: &str, flags: &str| {
            format!(
                "{ROUTE_HEADER}\n{iface}\t000200C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0\n\
                 {iface}\t00000000\t010200C0\t{flags}\t0\t0\t0\t00000000\t0\t0\t0\n"
            )
        };
        let table = [
            (Some(route("eth0", "0003")), NetworkKind::Ethernet),
            (Some(route("wlan0", "0003")), NetworkKind::Wifi),
            (Some(route("wlp2s0", "0003")), NetworkKind::Wifi),
            (Some(route("wwan0", "0003")), NetworkKind::Cellular),
            (Some(route("usb0", "0003")), NetworkKind::Other),
            (Some(route("tun0", "0003")), NetworkKind::Other),
            // A default route that is down does not count.
            (Some(route("eth0", "0002")), NetworkKind::None),
            (Some(ROUTE_HEADER.to_owned()), NetworkKind::None),
            (None, NetworkKind::Unknown),
        ];
        for (route, expected) in table {
            assert_eq!(linux::network(route.as_deref(), net), expected, "{route:?}");
        }
    }

    #[test]
    fn windows_power_status() {
        let table = [
            // (ACLineStatus, BatteryFlag, BatteryLifePercent)
            ((0, 1, 80), Some((80, false))),
            ((1, 1, 80), Some((80, true))),
            ((0, 8, 45), Some((45, true))),
            ((255, 2, 20), Some((20, false))),
            ((1, 128, 255), None),
            ((1, 255, 255), None),
            ((0, 4, 255), None),
        ];
        for ((ac, flag, pct), expected) in table {
            assert_eq!(
                battery_from_power_status(ac, flag, pct).map(|b| (b.percent, b.charging)),
                expected,
                "{ac} {flag} {pct}"
            );
        }
    }

    #[test]
    fn windows_adapters() {
        use if_type::*;
        type Case<'a> = (&'a [(u32, bool, bool)], NetworkKind);
        let table: [Case; 7] = [
            (&[], NetworkKind::None),
            (&[(LOOPBACK, true, false)], NetworkKind::None),
            (
                &[(WIFI, true, true), (ETHERNET, true, false)],
                NetworkKind::Wifi,
            ),
            (
                &[(WIFI, true, true), (ETHERNET, true, true)],
                NetworkKind::Ethernet,
            ),
            (
                &[(WIFI, false, true), (WWAN_GSM, true, true)],
                NetworkKind::Cellular,
            ),
            (
                &[(TUNNEL, true, true), (53, true, true)],
                NetworkKind::Other,
            ),
            (&[(ETHERNET, false, true)], NetworkKind::None),
        ];
        for (adapters, expected) in table {
            assert_eq!(network_from_adapters(adapters), expected, "{adapters:?}");
        }
    }

    #[test]
    fn android_reports() {
        let table = [
            ((82, false, 1), (Some((82, false)), NetworkKind::Wifi)),
            ((100, true, 2), (Some((100, true)), NetworkKind::Ethernet)),
            ((-1, false, 3), (None, NetworkKind::Cellular)),
            ((50, true, 0), (Some((50, true)), NetworkKind::None)),
            ((50, false, 4), (Some((50, false)), NetworkKind::Other)),
            ((101, false, -1), (None, NetworkKind::Unknown)),
        ];
        for ((level, plugged, net), (battery, network)) in table {
            let s = from_android(level, plugged, net);
            assert_eq!(s.battery.map(|b| (b.percent, b.charging)), battery);
            assert_eq!(s.network, network);
            if network != NetworkKind::Unknown {
                assert_eq!(network_code(network), net);
            }
        }
        assert_eq!(network_code(NetworkKind::Unknown), -1);
    }

    #[test]
    fn watch_reports_changes_only() {
        use std::sync::mpsc::channel;
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        watch(move |s| {
            let _ = tx.lock().unwrap().send(s);
        });
        let status = from_android(42, true, 1);
        push(status);
        push(status);
        let other = from_android(41, true, 1);
        push(other);
        let got: Vec<_> = rx.try_iter().collect();
        assert_eq!(got, vec![status, other]);
    }
}
