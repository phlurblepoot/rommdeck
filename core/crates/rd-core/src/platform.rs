//! The OS services the core uses, chosen at build time (design 01 §1.6):
//! credentials, launching, package queries, the host environment and the
//! default device name.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rd_emu::host::HostEnv;
use rd_model::Os;
use rd_platform::{AppLauncher, CredentialStore, PackageQuery};

/// The OS keystore: Credential Manager, Keychain or Secret Service on
/// desktop; an Android Keystore-backed store on Android.
pub fn credential_store() -> Arc<dyn CredentialStore> {
    #[cfg(target_os = "android")]
    {
        Arc::new(rd_platform::android::AndroidCredentialStore)
    }
    #[cfg(not(target_os = "android"))]
    {
        Arc::new(rd_platform::keyring_store::KeyringCredentialStore::new())
    }
}

/// Starts emulators: desktop processes, or Android intents.
pub fn launcher() -> Arc<dyn AppLauncher> {
    #[cfg(target_os = "android")]
    {
        Arc::new(rd_platform::android::AndroidLauncher)
    }
    #[cfg(not(target_os = "android"))]
    {
        Arc::new(rd_platform::desktop::DesktopLauncher::new())
    }
}

/// Which Android packages are installed. `None` on desktop.
pub fn package_query() -> Option<Arc<dyn PackageQuery>> {
    #[cfg(target_os = "android")]
    {
        Some(Arc::new(rd_platform::android::AndroidPackageQuery))
    }
    #[cfg(not(target_os = "android"))]
    {
        None
    }
}

/// The machine facts catalog locations resolve against.
pub fn host_env() -> HostEnv {
    match Os::current() {
        Os::Android => HostEnv::new(Os::Android),
        _ => HostEnv::from_system(),
    }
}

/// Where games are installed when the user has not picked a folder (design 02
/// §2.5). On Android that is shared storage, `/storage/emulated/0/RommDeck/Library`:
/// the folder the UI suggests is app-private there (`getApplicationDocumentsDirectory`
/// is `/data/user/0/<app>/app_flutter`), and emulators cannot read it.
/// Elsewhere the suggestion stands.
pub fn default_library_dir(os: Os, suggested: &Path) -> PathBuf {
    match (os, HostEnv::new(os).primary_storage) {
        (Os::Android, Some(storage)) => storage.join("RommDeck").join("Library"),
        _ => suggested.to_owned(),
    }
}

/// Whether other apps, the emulators, can read files under `path`. On
/// Android they cannot read an app's private folders (`/data/...`) or any
/// app's folders under `Android/data` and `Android/obb` in shared storage.
/// Every desktop path counts as readable.
pub fn readable_by_emulators(os: Os, path: &Path) -> bool {
    if os != Os::Android {
        return true;
    }
    let p = path.to_string_lossy();
    !(p.starts_with("/data/") || p.contains("/Android/data/") || p.contains("/Android/obb/"))
}

/// The device name RomM shows by default (design 02 §2.3): the hardware
/// model on Android ("AYN Thor"), the computer name plus OS on desktop
/// ("DESKTOP-ABC (Windows)").
pub fn default_device_name() -> String {
    match Os::current() {
        Os::Android => android_model().unwrap_or_else(|| "Android device".into()),
        os => {
            let os_name = match os {
                Os::Windows => "Windows",
                Os::Macos => "macOS",
                _ => "Linux",
            };
            match host_name() {
                Some(h) => format!("{h} ({os_name})"),
                None => format!("RommDeck ({os_name})"),
            }
        }
    }
}

/// The OS, its version and the CPU, for diagnostics: "Windows 11
/// (10.0.22631.4460), x86_64", "Android 14 (API 34), AYN Thor, aarch64",
/// "Ubuntu 24.04.1 LTS, x86_64". Falls back to the OS family.
pub fn os_description() -> String {
    let os = match Os::current() {
        Os::Android => android_version(),
        Os::Windows => windows_version(),
        Os::Linux => std::fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|t| os_release_name(&t)),
        Os::Macos => command_output("sw_vers", &["-productVersion"]).map(|v| format!("macOS {v}")),
        Os::Ios => None,
    };
    format!(
        "{}, {}",
        os.unwrap_or_else(|| std::env::consts::OS.to_owned()),
        std::env::consts::ARCH
    )
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let mut command = std::process::Command::new(program);
    command.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console window flashes up from the GUI app.
        command.creation_flags(0x0800_0000);
    }
    let out = command.output().ok()?;
    clean(&String::from_utf8_lossy(&out.stdout))
}

fn windows_version() -> Option<String> {
    windows_name(&command_output("cmd", &["/c", "ver"])?)
}

/// `ver`'s "Microsoft Windows [Version 10.0.22631.4460]" (the word is
/// localised) as "Windows 11 (10.0.22631.4460)": Windows 11 still reports
/// 10.0, with builds from 22000.
fn windows_name(ver: &str) -> Option<String> {
    let inner = ver.split_once('[')?.1.split_once(']')?.0;
    let version = inner.split_whitespace().last()?;
    let build: u32 = version.split('.').nth(2)?.parse().ok()?;
    let name = if build >= 22000 { "11" } else { "10" };
    Some(format!("Windows {name} ({version})"))
}

/// `PRETTY_NAME` from `/etc/os-release`.
fn os_release_name(text: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| v.trim().trim_matches('"').to_owned())
        .filter(|v| !v.is_empty())
}

fn android_version() -> Option<String> {
    let release = command_output("getprop", &["ro.build.version.release"])?;
    let sdk = command_output("getprop", &["ro.build.version.sdk"]);
    let mut out = format!("Android {release}");
    if let Some(sdk) = sdk {
        out.push_str(&format!(" (API {sdk})"));
    }
    if let Some(model) = android_model() {
        out.push_str(&format!(", {model}"));
    }
    Some(out)
}

fn clean(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn host_name() -> Option<String> {
    for var in ["COMPUTERNAME", "HOSTNAME"] {
        if let Some(v) = std::env::var(var).ok().as_deref().and_then(clean) {
            return Some(v);
        }
    }
    for file in ["/proc/sys/kernel/hostname", "/etc/hostname"] {
        if let Some(v) = std::fs::read_to_string(file)
            .ok()
            .as_deref()
            .and_then(clean)
        {
            return Some(v);
        }
    }
    if Os::current() == Os::Macos {
        let out = std::process::Command::new("scutil")
            .args(["--get", "ComputerName"])
            .output()
            .ok()?;
        return clean(&String::from_utf8_lossy(&out.stdout));
    }
    None
}

/// `Build.MANUFACTURER` + `Build.MODEL`, read from the system properties
/// (`getprop`), which needs no JNI.
fn android_model() -> Option<String> {
    let prop = |name: &str| -> Option<String> {
        let out = std::process::Command::new("getprop")
            .arg(name)
            .output()
            .ok()?;
        clean(&String::from_utf8_lossy(&out.stdout))
    };
    let model = prop("ro.product.model")?;
    match prop("ro.product.manufacturer") {
        Some(maker) if !model.to_lowercase().starts_with(&maker.to_lowercase()) => {
            Some(format!("{maker} {model}"))
        }
        _ => Some(model),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_installs_into_shared_storage() {
        let private = Path::new("/data/user/0/dev.rommdeck.app/app_flutter/RommDeck/Library");
        assert_eq!(
            default_library_dir(Os::Android, private),
            Path::new("/storage/emulated/0/RommDeck/Library")
        );
        let desktop = Path::new(r"C:\Users\someone\Documents\RommDeck\Library");
        assert_eq!(default_library_dir(Os::Windows, desktop), desktop);
        assert_eq!(
            default_library_dir(Os::Linux, Path::new("/home/someone/RommDeck/Library")),
            Path::new("/home/someone/RommDeck/Library")
        );
    }

    #[test]
    fn emulators_cannot_read_android_private_folders() {
        let cases = [
            (
                Os::Android,
                "/storage/emulated/0/RommDeck/Library/snes/Game.zip",
                true,
            ),
            (Os::Android, "/storage/emulated/0/ROMs/snes/Game.sfc", true),
            (Os::Android, "/storage/1234-ABCD/Games/Game.sfc", true),
            (
                Os::Android,
                "/data/user/0/dev.rommdeck.app/app_flutter/RommDeck/Library/Game.zip",
                false,
            ),
            (
                Os::Android,
                "/data/data/dev.rommdeck.app/files/Game.zip",
                false,
            ),
            (
                Os::Android,
                "/storage/emulated/0/Android/data/dev.rommdeck.app/files/Game.zip",
                false,
            ),
            (
                Os::Android,
                "/storage/emulated/0/Android/obb/dev.rommdeck.app/Game.zip",
                false,
            ),
            (
                Os::Android,
                "/storage/emulated/0/Android/media/dev.rommdeck.app/Game.zip",
                true,
            ),
            (
                Os::Windows,
                r"C:\Users\someone\AppData\Roaming\Game.zip",
                true,
            ),
            (Os::Linux, "/data/games/Game.zip", true),
        ];
        for (os, path, readable) in cases {
            assert_eq!(
                readable_by_emulators(os, Path::new(path)),
                readable,
                "{os:?} {path}"
            );
        }
    }

    #[test]
    fn the_default_device_name_names_the_os() {
        let name = default_device_name();
        assert!(!name.is_empty());
        if Os::current() == Os::Linux {
            assert!(name.ends_with("(Linux)"), "{name}");
        }
    }

    #[test]
    fn os_versions_are_read_from_the_system_text() {
        // (`ver` output, name)
        let table = [
            (
                "\r\nMicrosoft Windows [Version 10.0.22631.4460]\r\n",
                Some("Windows 11 (10.0.22631.4460)"),
            ),
            (
                "Microsoft Windows [Version 10.0.19045.3803]",
                Some("Windows 10 (10.0.19045.3803)"),
            ),
            (
                "Microsoft Windows [Versión 10.0.26100.1]",
                Some("Windows 11 (10.0.26100.1)"),
            ),
            ("Microsoft Windows", None),
        ];
        for (ver, name) in table {
            assert_eq!(windows_name(ver).as_deref(), name, "{ver}");
        }
        let release = "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nID=ubuntu\n";
        assert_eq!(
            os_release_name(release).as_deref(),
            Some("Ubuntu 24.04.1 LTS")
        );
        assert_eq!(os_release_name("ID=arch\n"), None);
        let here = os_description();
        assert!(here.ends_with(std::env::consts::ARCH), "{here}");
    }

    #[test]
    fn clean_trims_and_rejects_empty() {
        assert_eq!(clean("  thor\n").as_deref(), Some("thor"));
        assert_eq!(clean(" \n"), None);
    }
}
