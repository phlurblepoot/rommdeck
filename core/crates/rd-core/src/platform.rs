//! The OS services the core uses, chosen at build time (design 01 §1.6):
//! credentials, launching, package queries, the host environment and the
//! default device name.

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
    fn the_default_device_name_names_the_os() {
        let name = default_device_name();
        assert!(!name.is_empty());
        if Os::current() == Os::Linux {
            assert!(name.ends_with("(Linux)"), "{name}");
        }
    }

    #[test]
    fn clean_trims_and_rejects_empty() {
        assert_eq!(clean("  thor\n").as_deref(), Some("thor"));
        assert_eq!(clean(" \n"), None);
    }
}
