//! Android implementations of the platform traits (design 01 §1.6), over JNI.
//!
//! `rd_bridge` calls [`init`] once, from the native method
//! `RommDeckNative.init(context)` on the main thread. After that, every call
//! attaches the calling thread to the JVM (permanently, so a tokio worker pays
//! the attach cost once) and calls a static method on one of the Kotlin objects
//! in `app/android/app/src/main/kotlin/dev/rommdeck/app/`:
//!
//! | Rust | Kotlin |
//! |---|---|
//! | [`AndroidLauncher`] | `Launcher.launch(json: String): String` |
//! | [`AndroidPackageQuery`] | `Packages.installed(packages: Array<String>): Array<String>` |
//! | [`AndroidCredentialStore`] | `SecretStore.get` / `set` / `delete` |
//!
//! The Kotlin classes are looked up during [`init`] and kept as global
//! references: `FindClass` on a thread that Rust attached itself only sees
//! system classes, never the app's.
//!
//! The constants and error types at the top of this module compile on every OS,
//! so code that builds Android launch specs (`rd-emu`) can use them anywhere.

use std::path::Path;

/// Prefix of a local file that the Kotlin launcher turns into a `content://`
/// URI from RommDeck's FileProvider (authority `dev.rommdeck.app.files`),
/// granting the started app read access to it (`FLAG_GRANT_READ_URI_PERMISSION`
/// plus `ClipData`).
///
/// Recognised in `LaunchSpec::AndroidIntent::data_uri` and in string extras.
/// Everything after the prefix is the absolute path, verbatim (no percent
/// decoding): `rommdeck-file:///storage/emulated/0/ROMs/snes/Game.sfc`.
pub const FILE_URI_PREFIX: &str = "rommdeck-file://";

/// Marks `path` (absolute) for conversion to a FileProvider `content://` URI at
/// launch time. See [`FILE_URI_PREFIX`].
pub fn file_uri(path: &Path) -> String {
    format!("{FILE_URI_PREFIX}{}", path.display())
}

/// Why the Kotlin launcher could not start an activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchErrorCode {
    /// No activity matches: the package or activity is missing, or nothing
    /// handles the action, data and MIME type. A standalone emulator that
    /// rejects a `content://` URI shows up here; the caller may retry with a
    /// plain path (design 04 §4.4).
    ActivityNotFound,
    /// Android refused the start (`SecurityException`): for example a
    /// non-exported activity, or a background-start restriction.
    PermissionDenied,
    /// The spec could not be turned into an intent: an unknown flag, a file the
    /// FileProvider does not cover, or malformed JSON.
    InvalidSpec,
    /// Anything else.
    #[serde(other)]
    Failed,
}

/// A failed Android launch. Returned inside the `anyhow::Error` from
/// [`AndroidLauncher`]'s `launch`; callers can `downcast_ref` it to decide on
/// a fallback.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("could not start {package}: {message} ({code:?})")]
pub struct AndroidLaunchError {
    pub package: String,
    pub code: LaunchErrorCode,
    pub message: String,
}

/// The JSON object `Launcher.launch` returns.
#[cfg(any(target_os = "android", test))]
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum LaunchReply {
    Started {
        package: String,
        /// The display the activity was sent to; `None` when launched on the
        /// default display, including after a refused display launch.
        display_id: Option<i32>,
    },
    Failed {
        code: LaunchErrorCode,
        message: String,
    },
}

/// Turns `Launcher.launch`'s reply into a handle or an [`AndroidLaunchError`].
#[cfg(any(target_os = "android", test))]
fn parse_launch_reply(
    spec: &crate::LaunchSpec,
    reply: &str,
) -> anyhow::Result<crate::LaunchHandle> {
    let requested_display = match spec {
        crate::LaunchSpec::AndroidIntent { display_id, .. } => *display_id,
        crate::LaunchSpec::Process { .. } => None,
    };
    let reply: LaunchReply = serde_json::from_str(reply)
        .map_err(|e| anyhow::anyhow!("unreadable reply from Launcher.launch: {e}"))?;
    match reply {
        LaunchReply::Started {
            package,
            display_id,
        } => {
            if requested_display.is_some() && display_id != requested_display {
                tracing::warn!(
                    "{package} could not start on display {requested_display:?}; started on the default display"
                );
            }
            Ok(crate::LaunchHandle::AndroidPackage { package })
        }
        LaunchReply::Failed { code, message } => {
            let package = match spec {
                crate::LaunchSpec::AndroidIntent { package, .. } => package.clone(),
                crate::LaunchSpec::Process { program, .. } => program.display().to_string(),
            };
            Err(AndroidLaunchError {
                package,
                code,
                message,
            }
            .into())
        }
    }
}

#[cfg(target_os = "android")]
pub use self::jni_glue::{AndroidCredentialStore, AndroidLauncher, AndroidPackageQuery, init};

#[cfg(target_os = "android")]
mod jni_glue {
    use std::sync::OnceLock;

    use anyhow::{anyhow, bail};
    use jni::objects::{Global, JClass, JObject, JObjectArray, JString};
    use jni::{Env, JValue, JavaVM, jni_sig, jni_str};

    use crate::{AppLauncher, CredentialStore, LaunchHandle, LaunchSpec, PackageQuery};

    struct Runtime {
        vm: JavaVM,
        launcher: Global<JClass<'static>>,
        packages: Global<JClass<'static>>,
        secrets: Global<JClass<'static>>,
    }

    static RUNTIME: OnceLock<Runtime> = OnceLock::new();

    /// Keeps the JavaVM and global references to the Kotlin classes Rust calls.
    ///
    /// Must run inside a native method called from the app (where `FindClass`
    /// sees the app's class loader), before any other function in this module.
    /// Later calls do nothing.
    pub fn init(env: &mut Env) -> jni::errors::Result<()> {
        if RUNTIME.get().is_some() {
            return Ok(());
        }
        let vm = env.get_java_vm()?;
        let launcher = class(env, jni_str!("dev/rommdeck/app/Launcher"))?;
        let packages = class(env, jni_str!("dev/rommdeck/app/Packages"))?;
        let secrets = class(env, jni_str!("dev/rommdeck/app/SecretStore"))?;
        // A concurrent init may have won the race; its references are equivalent.
        let _ = RUNTIME.set(Runtime {
            vm,
            launcher,
            packages,
            secrets,
        });
        Ok(())
    }

    fn class(
        env: &mut Env,
        name: &jni::strings::JNIStr,
    ) -> jni::errors::Result<Global<JClass<'static>>> {
        let local = env.find_class(name)?;
        env.new_global_ref(local)
    }

    /// Runs `f` with a JNI environment for the current thread. A Kotlin
    /// exception comes back as an error carrying its class and message.
    fn with_env<T>(
        f: impl FnOnce(&mut Env, &Runtime) -> jni::errors::Result<T>,
    ) -> anyhow::Result<T> {
        let rt = RUNTIME
            .get()
            .ok_or_else(|| anyhow!("Android platform glue is not initialised"))?;
        rt.vm
            .attach_current_thread(|env| f(env, rt))
            .map_err(|e| match e {
                jni::errors::Error::CaughtJavaException { name, msg, .. } => {
                    anyhow!("{name}: {msg}")
                }
                other => anyhow!("JNI error: {other}"),
            })
    }

    fn to_string(env: &mut Env, obj: JObject) -> jni::errors::Result<Option<String>> {
        if obj.is_null() {
            return Ok(None);
        }
        let s = env.cast_local::<JString>(obj)?;
        s.try_to_string(env).map(Some)
    }

    /// Starts activities through `Launcher.launch`.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct AndroidLauncher;

    impl AppLauncher for AndroidLauncher {
        fn launch(&self, spec: &LaunchSpec) -> anyhow::Result<LaunchHandle> {
            let LaunchSpec::AndroidIntent { package, .. } = spec else {
                bail!("the Android launcher only starts AndroidIntent specs");
            };
            let json = serde_json::to_string(spec)?;
            let reply = with_env(|env, rt| {
                let arg = env.new_string(&json)?;
                let out = env
                    .call_static_method(
                        &rt.launcher,
                        jni_str!("launch"),
                        jni_sig!((json: JString) -> JString),
                        &[JValue::Object(&arg)],
                    )?
                    .l()?;
                to_string(env, out)
            })?
            .ok_or_else(|| anyhow!("Launcher.launch returned null for {package}"))?;
            super::parse_launch_reply(spec, &reply)
        }

        fn request_quit(&self, handle: &LaunchHandle, _force: bool) -> anyhow::Result<()> {
            // Android offers no way to close another app without root or Shizuku,
            // both out of scope for v1 (design 04 §4.4).
            bail!("closing {handle:?} is not supported on Android")
        }
    }

    /// Asks `Packages.installed` which packages are installed and enabled.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct AndroidPackageQuery;

    impl PackageQuery for AndroidPackageQuery {
        fn installed(&self, packages: &[String]) -> anyhow::Result<Vec<String>> {
            if packages.is_empty() {
                return Ok(Vec::new());
            }
            with_env(|env, rt| {
                let empty = env.new_string("")?;
                let names = JObjectArray::<JString>::new(env, packages.len(), &empty)?;
                for (i, name) in packages.iter().enumerate() {
                    let s = env.new_string(name)?;
                    names.set_element(env, i, &s)?;
                    env.delete_local_ref(s);
                }
                let out = env
                    .call_static_method(
                        &rt.packages,
                        jni_str!("installed"),
                        jni_sig!("([Ljava/lang/String;)[Ljava/lang/String;"),
                        &[JValue::Object(&names)],
                    )?
                    .l()?;
                if out.is_null() {
                    return Ok(Vec::new());
                }
                let out = env.cast_local::<JObjectArray<JString>>(out)?;
                let len = out.len(env)?;
                let mut installed = Vec::with_capacity(len);
                for i in 0..len {
                    let s = out.get_element(env, i)?;
                    if let Some(name) = to_string(env, s.into())? {
                        installed.push(name);
                    }
                }
                Ok(installed)
            })
        }
    }

    /// Secrets encrypted with an Android Keystore AES-GCM key, stored in
    /// app-private SharedPreferences (`SecretStore.kt`).
    #[derive(Debug, Default, Clone, Copy)]
    pub struct AndroidCredentialStore;

    impl CredentialStore for AndroidCredentialStore {
        fn get(&self, key: &str) -> anyhow::Result<Option<String>> {
            with_env(|env, rt| {
                let key = env.new_string(key)?;
                let out = env
                    .call_static_method(
                        &rt.secrets,
                        jni_str!("get"),
                        jni_sig!((key: JString) -> JString),
                        &[JValue::Object(&key)],
                    )?
                    .l()?;
                to_string(env, out)
            })
        }

        fn set(&self, key: &str, secret: &str) -> anyhow::Result<()> {
            with_env(|env, rt| {
                let key = env.new_string(key)?;
                let secret = env.new_string(secret)?;
                env.call_static_method(
                    &rt.secrets,
                    jni_str!("set"),
                    jni_sig!((key: JString, secret: JString) -> void),
                    &[JValue::Object(&key), JValue::Object(&secret)],
                )?;
                Ok(())
            })
        }

        fn delete(&self, key: &str) -> anyhow::Result<()> {
            with_env(|env, rt| {
                let key = env.new_string(key)?;
                env.call_static_method(
                    &rt.secrets,
                    jni_str!("delete"),
                    jni_sig!((key: JString) -> void),
                    &[JValue::Object(&key)],
                )?;
                Ok(())
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IntentExtra, LaunchHandle, LaunchSpec};

    fn spec(display_id: Option<i32>) -> LaunchSpec {
        LaunchSpec::AndroidIntent {
            package: "com.retroarch.aarch64".into(),
            activity: Some("com.retroarch.browser.retroactivity.RetroActivityFuture".into()),
            action: None,
            data_uri: None,
            mime_type: None,
            extras: vec![(
                "ROM".into(),
                IntentExtra::String(file_uri(Path::new("/storage/emulated/0/ROMs/a b.sfc"))),
            )],
            flags: vec!["new-task".into()],
            display_id,
        }
    }

    #[test]
    fn file_uri_keeps_the_path_verbatim() {
        assert_eq!(
            file_uri(Path::new("/storage/emulated/0/ROMs/a b#1.sfc")),
            "rommdeck-file:///storage/emulated/0/ROMs/a b#1.sfc"
        );
    }

    #[test]
    fn spec_json_matches_what_the_kotlin_launcher_reads() {
        let json: serde_json::Value = serde_json::to_value(spec(Some(1))).unwrap();
        assert_eq!(json["kind"], "android_intent");
        assert_eq!(json["package"], "com.retroarch.aarch64");
        assert_eq!(json["display_id"], 1);
        assert_eq!(json["flags"][0], "new-task");
        assert_eq!(json["extras"][0][0], "ROM");
        assert_eq!(json["extras"][0][1]["type"], "string");
        assert_eq!(
            json["extras"][0][1]["value"],
            "rommdeck-file:///storage/emulated/0/ROMs/a b.sfc"
        );
        let arr = serde_json::to_value(IntentExtra::StringArray(vec!["x".into()])).unwrap();
        assert_eq!(
            arr,
            serde_json::json!({"type": "string_array", "value": ["x"]})
        );
        let long = serde_json::to_value(IntentExtra::Long(1 << 40)).unwrap();
        assert_eq!(
            long,
            serde_json::json!({"type": "long", "value": 1_099_511_627_776_i64})
        );
    }

    #[test]
    fn started_reply_gives_a_package_handle() {
        for reply in [
            r#"{"status":"started","package":"com.retroarch.aarch64","display_id":1}"#,
            r#"{"status":"started","package":"com.retroarch.aarch64","display_id":null}"#,
        ] {
            assert_eq!(
                parse_launch_reply(&spec(Some(1)), reply).unwrap(),
                LaunchHandle::AndroidPackage {
                    package: "com.retroarch.aarch64".into()
                }
            );
        }
    }

    #[test]
    fn failed_reply_gives_a_typed_error() {
        let cases = [
            ("activity_not_found", LaunchErrorCode::ActivityNotFound),
            ("permission_denied", LaunchErrorCode::PermissionDenied),
            ("invalid_spec", LaunchErrorCode::InvalidSpec),
            ("failed", LaunchErrorCode::Failed),
            ("something_new", LaunchErrorCode::Failed),
        ];
        for (code, expected) in cases {
            let reply = format!(r#"{{"status":"failed","code":"{code}","message":"nope"}}"#);
            let err = parse_launch_reply(&spec(None), &reply).unwrap_err();
            let err = err.downcast_ref::<AndroidLaunchError>().unwrap();
            assert_eq!(err.code, expected, "{code}");
            assert_eq!(err.package, "com.retroarch.aarch64");
            assert_eq!(err.message, "nope");
        }
    }

    #[test]
    fn garbage_reply_is_an_error() {
        assert!(parse_launch_reply(&spec(None), "not json").is_err());
        assert!(parse_launch_reply(&spec(None), r#"{"status":"maybe"}"#).is_err());
    }
}
