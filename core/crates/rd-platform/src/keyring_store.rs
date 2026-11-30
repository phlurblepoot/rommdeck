//! Desktop [`CredentialStore`] over the OS keystore (design 01 §1.5), through
//! the `keyring` crate family: `keyring-core` plus one native store per OS.
//!
//! | OS | Store |
//! |---|---|
//! | Windows | Credential Manager (generic credentials) |
//! | macOS | the user's login Keychain (generic passwords) |
//! | Linux, BSD | Secret Service over D-Bus (GNOME Keyring, KWallet, KeePassXC) |
//!
//! Every secret is filed under the service [`SERVICE`] with the key as the
//! user name. Android has its own store (Keystore, through JNI). Secrets are
//! never logged.

use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Context;
use keyring_core::{CredentialStore as NativeStore, Entry, Error};

use crate::CredentialStore;

/// The service name every RommDeck secret is filed under.
pub const SERVICE: &str = "dev.rommdeck.app";

/// [`CredentialStore`] backed by the OS keystore.
///
/// The keystore is opened on first use, not at construction, and a failed open
/// is retried on the next call: on Linux the Secret Service may start after
/// the app (or not run at all, in which case every call returns an error).
pub struct KeyringCredentialStore {
    service: String,
    store: Mutex<Option<Arc<NativeStore>>>,
}

impl KeyringCredentialStore {
    pub fn new() -> Self {
        Self::with_service(SERVICE)
    }

    /// A store under another service name (tests, side-by-side builds).
    pub fn with_service(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            store: Mutex::new(None),
        }
    }

    /// Whether the OS keystore can be reached now. On Linux this needs a
    /// Secret Service provider on the session bus.
    pub fn is_available(&self) -> bool {
        self.native().is_ok()
    }

    fn native(&self) -> anyhow::Result<Arc<NativeStore>> {
        let mut slot = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(store) = slot.as_ref() {
            return Ok(Arc::clone(store));
        }
        let store = open_native_store().context("the OS credential store is not available")?;
        *slot = Some(Arc::clone(&store));
        Ok(store)
    }

    fn entry(&self, key: &str) -> anyhow::Result<Entry> {
        let store = self.native()?;
        Entry::new_in_store(&store, &self.service, key)
            .with_context(|| format!("invalid credential key {key:?}"))
    }
}

impl Default for KeyringCredentialStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialStore for KeyringCredentialStore {
    fn get(&self, key: &str) -> anyhow::Result<Option<String>> {
        match self.entry(key)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(Error::NoEntry) => Ok(None),
            Err(err) => Err(err).with_context(|| format!("reading credential {key:?}")),
        }
    }

    fn set(&self, key: &str, secret: &str) -> anyhow::Result<()> {
        self.entry(key)?
            .set_password(secret)
            .with_context(|| format!("storing credential {key:?}"))
    }

    /// Deleting a key that is not there succeeds.
    fn delete(&self, key: &str) -> anyhow::Result<()> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(err) => Err(err).with_context(|| format!("deleting credential {key:?}")),
        }
    }
}

#[cfg(target_os = "windows")]
fn open_native_store() -> keyring_core::Result<Arc<NativeStore>> {
    let store: Arc<NativeStore> = windows_native_keyring_store::Store::new()?;
    Ok(store)
}

#[cfg(target_os = "macos")]
fn open_native_store() -> keyring_core::Result<Arc<NativeStore>> {
    let store: Arc<NativeStore> = apple_native_keyring_store::keychain::Store::new()?;
    Ok(store)
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn open_native_store() -> keyring_core::Result<Arc<NativeStore>> {
    let store: Arc<NativeStore> = zbus_secret_service_keyring_store::Store::new()?;
    Ok(store)
}

#[cfg(not(any(
    target_os = "windows",
    target_os = "macos",
    all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    )
)))]
fn open_native_store() -> keyring_core::Result<Arc<NativeStore>> {
    Err(Error::NotSupportedByStore(
        "no OS credential store on this platform".into(),
    ))
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    /// Talks to the real OS keystore, so it is skipped where there is none
    /// (Linux without a Secret Service, e.g. CI and containers).
    #[test]
    fn round_trip_through_the_os_keystore() {
        let store = KeyringCredentialStore::new();
        if !store.is_available() {
            eprintln!(
                "skipped: no OS credential store (Linux: no Secret Service on the session bus)"
            );
            return;
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let key = format!("rd-platform-test-{}-{nanos}", std::process::id());

        assert_eq!(store.get(&key).unwrap(), None);
        store.set(&key, "first secret").unwrap();
        assert_eq!(store.get(&key).unwrap().as_deref(), Some("first secret"));
        store.set(&key, "second secret").unwrap();
        assert_eq!(store.get(&key).unwrap().as_deref(), Some("second secret"));

        // A different service does not see it.
        let other = KeyringCredentialStore::with_service("dev.rommdeck.app.test-other");
        assert_eq!(other.get(&key).unwrap(), None);

        store.delete(&key).unwrap();
        assert_eq!(store.get(&key).unwrap(), None);
        store.delete(&key).unwrap();
    }

    #[test]
    fn service_name_is_the_app_id() {
        assert_eq!(SERVICE, "dev.rommdeck.app");
        assert_eq!(KeyringCredentialStore::new().service, SERVICE);
    }
}
