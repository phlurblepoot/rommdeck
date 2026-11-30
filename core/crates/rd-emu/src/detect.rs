//! Finding installed emulators (design 04 §4.3) and the `emulator_install` table.
//!
//! - **Desktop:** for each emulator with a block for this OS, in order: the
//!   catalog's `executables` (with `{steam}` tried in every Steam library), its
//!   `path_names` on `PATH`, then its Flatpak id among installed Flatpaks.
//! - **Android:** the catalog's package names, through [`PackageQuery`] (JNI).
//!   The first installed package in catalog order wins.
//!
//! Rows the user added by hand (`user_added = 1`, "Browse…") are never replaced
//! or removed by detection.

use std::path::{Path, PathBuf};

use chrono::{DateTime, SecondsFormat, Utc};
use rd_db::rusqlite::{self, Connection, params};
use rd_model::Os;
use rd_platform::PackageQuery;

use crate::catalog::{Catalog, OsSpec};
use crate::host::{HostEnv, HostFs};
use crate::template::{Placeholder, Template};

/// Where an emulator is installed. Stored in `emulator_install.location` as the
/// executable path, `flatpak:<app id>`, or the Android package name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InstallLocation {
    Executable(PathBuf),
    Flatpak(String),
    AndroidPackage(String),
}

const FLATPAK_PREFIX: &str = "flatpak:";

impl InstallLocation {
    pub fn to_db(&self) -> String {
        match self {
            Self::Executable(p) => p.to_string_lossy().into_owned(),
            Self::Flatpak(app) => format!("{FLATPAK_PREFIX}{app}"),
            Self::AndroidPackage(p) => p.clone(),
        }
    }

    /// Reads a stored location. On Android every location is a package name.
    pub fn from_db(s: &str, os: Os) -> Self {
        if let Some(app) = s.strip_prefix(FLATPAK_PREFIX) {
            Self::Flatpak(app.to_owned())
        } else if os == Os::Android {
            Self::AndroidPackage(s.to_owned())
        } else {
            Self::Executable(PathBuf::from(s))
        }
    }

    /// The folder holding the executable (`{install.dir}`).
    pub fn install_dir(&self) -> Option<&Path> {
        match self {
            Self::Executable(p) => p.parent(),
            _ => None,
        }
    }

    pub fn package(&self) -> Option<&str> {
        match self {
            Self::AndroidPackage(p) => Some(p),
            _ => None,
        }
    }

    pub fn flatpak(&self) -> Option<&str> {
        match self {
            Self::Flatpak(app) => Some(app),
            _ => None,
        }
    }
}

/// A row of `emulator_install`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmulatorInstall {
    /// Catalog emulator id, or `custom.<name>`.
    pub id: String,
    pub location: InstallLocation,
    pub version: Option<String>,
    pub detected_at: String,
    /// Chosen by the user ("Browse…") rather than detected.
    pub user_added: bool,
}

/// An emulator found by detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedInstall {
    pub id: String,
    pub location: InstallLocation,
    pub version: Option<String>,
}

/// Values for location templates (`config_files`, `cores_dirs`, `default_dirs`)
/// of an install.
pub fn location_value(
    host: &HostEnv,
    location: &InstallLocation,
    placeholder: &Placeholder,
) -> Option<String> {
    let path = |p: PathBuf| Some(p.to_string_lossy().into_owned());
    match placeholder {
        Placeholder::Home => path(host.home.clone()?),
        Placeholder::InstallDir => path(location.install_dir()?.to_owned()),
        Placeholder::XdgConfig => path(host.xdg_config(location.flatpak())?),
        Placeholder::XdgData => path(host.xdg_data(location.flatpak())?),
        Placeholder::StoragePrimary => path(host.primary_storage.clone()?),
        Placeholder::Package => location.package().map(str::to_owned),
        Placeholder::Env(var) => host.var(var).map(str::to_owned),
        _ => None,
    }
}

/// Renders location templates for an install, skipping those that cannot resolve.
pub fn render_locations(
    templates: &[Template],
    host: &HostEnv,
    location: &InstallLocation,
) -> Vec<PathBuf> {
    templates
        .iter()
        .filter_map(|t| t.render(|p| location_value(host, location, p)).ok())
        .map(PathBuf::from)
        .collect()
}

/// Candidate paths of a desktop `executables` template: one per Steam library when it uses `{steam}`.
fn executable_candidates(template: &Template, host: &HostEnv) -> Vec<PathBuf> {
    let base = |p: &Placeholder| -> Option<String> {
        let path = |p: PathBuf| Some(p.to_string_lossy().into_owned());
        match p {
            Placeholder::Home => path(host.home.clone()?),
            Placeholder::XdgConfig => path(host.xdg_config(None)?),
            Placeholder::XdgData => path(host.xdg_data(None)?),
            Placeholder::Env(var) => host.var(var).map(str::to_owned),
            _ => None,
        }
    };
    if template.placeholders().any(|p| *p == Placeholder::Steam) {
        host.steam_libraries
            .iter()
            .filter_map(|lib| {
                template
                    .render(|p| match p {
                        Placeholder::Steam => Some(lib.to_string_lossy().into_owned()),
                        other => base(other),
                    })
                    .ok()
            })
            .map(PathBuf::from)
            .collect()
    } else {
        template
            .render(base)
            .ok()
            .map(PathBuf::from)
            .into_iter()
            .collect()
    }
}

/// Finds desktop emulators of the catalog on this machine.
pub fn detect_desktop(catalog: &Catalog, host: &HostEnv, fs: &dyn HostFs) -> Vec<DetectedInstall> {
    let mut found = Vec::new();
    for emulator in catalog.emulators() {
        let Some(spec) = emulator.desktop(host.os) else {
            continue;
        };
        let executable = spec
            .executables
            .iter()
            .flat_map(|t| executable_candidates(t, host))
            .find(|p| fs.is_file(p))
            .or_else(|| {
                spec.path_names.iter().find_map(|name| {
                    host.path_dirs
                        .iter()
                        .map(|dir| dir.join(name))
                        .find(|p| fs.is_file(p))
                })
            })
            .or_else(|| find_registered(&emulator.name, &spec.path_names, host, fs))
            .or_else(|| search_folders(&emulator.id, &spec.path_names, host, fs));
        let location = match executable {
            Some(path) => Some(InstallLocation::Executable(path)),
            None => spec
                .flatpak
                .as_ref()
                .filter(|app| host.flatpak_apps.contains(app))
                .map(|app| InstallLocation::Flatpak(app.clone())),
        };
        if let Some(location) = location {
            tracing::debug!(emulator = %emulator.id, location = %location.to_db(), "found emulator");
            found.push(DetectedInstall {
                id: emulator.id.clone(),
                location,
                version: None,
            });
        }
    }
    found
}

/// Finds Android emulators of the catalog through the package manager.
pub fn detect_android(
    catalog: &Catalog,
    query: &dyn PackageQuery,
) -> anyhow::Result<Vec<DetectedInstall>> {
    let wanted: Vec<String> = catalog
        .emulators()
        .iter()
        .filter_map(|e| match e.os_spec(Os::Android)? {
            OsSpec::Android(a) => Some(a.packages.iter().cloned()),
            OsSpec::Desktop(_) => None,
        })
        .flatten()
        .collect();
    let installed = query.installed(&wanted)?;
    let mut found = Vec::new();
    for emulator in catalog.emulators() {
        let Some(OsSpec::Android(spec)) = emulator.os_spec(Os::Android) else {
            continue;
        };
        if let Some(package) = spec.packages.iter().find(|p| installed.contains(p)) {
            found.push(DetectedInstall {
                id: emulator.id.clone(),
                location: InstallLocation::AndroidPackage(package.clone()),
                version: None,
            });
        }
    }
    Ok(found)
}

fn timestamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Every row of `emulator_install`.
pub fn load_installs(conn: &Connection, os: Os) -> rusqlite::Result<Vec<EmulatorInstall>> {
    let mut stmt = conn.prepare(
        "SELECT id, location, version, detected_at, user_added FROM emulator_install ORDER BY id",
    )?;
    stmt.query_map([], |r| {
        let location: String = r.get(1)?;
        Ok(EmulatorInstall {
            id: r.get(0)?,
            location: InstallLocation::from_db(&location, os),
            version: r.get(2)?,
            detected_at: r.get(3)?,
            user_added: r.get::<_, i64>(4)? != 0,
        })
    })?
    .collect()
}

/// Replaces the detected rows with `detected`. Rows the user added are kept as they are.
pub fn store_detected(
    conn: &mut Connection,
    detected: &[DetectedInstall],
    now: DateTime<Utc>,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    {
        let ids: Vec<&str> = detected.iter().map(|d| d.id.as_str()).collect();
        let mut existing = tx.prepare("SELECT id FROM emulator_install WHERE user_added = 0")?;
        let stale: Vec<String> = existing
            .query_map([], |r| r.get::<_, String>(0))?
            .filter_map(Result::ok)
            .filter(|id| !ids.contains(&id.as_str()))
            .collect();
        for id in stale {
            tx.execute("DELETE FROM emulator_install WHERE id = ?1", [id])?;
        }
        let mut upsert = tx.prepare(
            "INSERT INTO emulator_install (id, location, version, detected_at, user_added)
             VALUES (?1, ?2, ?3, ?4, 0)
             ON CONFLICT (id) DO UPDATE SET
                 detected_at = CASE WHEN location = excluded.location THEN detected_at ELSE excluded.detected_at END,
                 location = excluded.location,
                 version = excluded.version
             WHERE user_added = 0",
        )?;
        for d in detected {
            upsert.execute(params![d.id, d.location.to_db(), d.version, timestamp(now)])?;
        }
    }
    tx.commit()
}

/// Records an install the user chose by hand ("Browse…"). Detection keeps it.
pub fn set_manual_install(
    conn: &Connection,
    id: &str,
    location: &InstallLocation,
    now: DateTime<Utc>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO emulator_install (id, location, version, detected_at, user_added)
         VALUES (?1, ?2, NULL, ?3, 1)
         ON CONFLICT (id) DO UPDATE SET location = excluded.location, version = NULL,
             detected_at = excluded.detected_at, user_added = 1",
        params![id, location.to_db(), timestamp(now)],
    )?;
    Ok(())
}

/// Forgets an install (for example a manual one the user removed).
pub fn remove_install(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM emulator_install WHERE id = ?1", [id])?;
    Ok(())
}

/// Lowercase letters and digits only, for loose name matching ("RetroArch 1.21" → "retroarch121").
fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// An emulator registered with the OS's installed-programs list (Windows), found by name.
fn find_registered(
    name: &str,
    path_names: &[String],
    host: &HostEnv,
    fs: &dyn HostFs,
) -> Option<PathBuf> {
    let wanted = squash(name);
    if wanted.is_empty() {
        return None;
    }
    host.installed_programs
        .iter()
        .filter(|p| squash(&p.name).contains(&wanted))
        .filter_map(|p| p.location.as_ref())
        .flat_map(|dir| path_names.iter().map(move |n| dir.join(n)))
        .find(|p| fs.is_file(p))
}

/// Folder names never searched for portable installs.
const SKIP_DIRS: &[&str] = &[
    "windows",
    "$recycle.bin",
    "system volume information",
    "recovery",
    "perflogs",
];
/// Upper bound on folders listed per search, so a huge drive cannot stall start-up.
const MAX_LISTINGS: usize = 4000;

/// A portable install: a folder whose name contains the emulator id, up to two
/// levels below a search root (for example `C:/RetroArch-Win64`,
/// `D:/Emulators/RetroArch` or `~/Desktop/RetroArch`).
fn search_folders(
    id: &str,
    path_names: &[String],
    host: &HostEnv,
    fs: &dyn HostFs,
) -> Option<PathBuf> {
    let wanted = squash(id);
    if wanted.is_empty() || path_names.is_empty() {
        return None;
    }
    let mut listings = 0usize;
    let mut list = |dir: &Path| -> Vec<PathBuf> {
        if listings >= MAX_LISTINGS {
            return Vec::new();
        }
        listings += 1;
        let mut dirs: Vec<PathBuf> = fs
            .list_dirs(dir)
            .into_iter()
            .filter(|d| {
                let name = d
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_str())
            })
            .collect();
        dirs.sort();
        dirs
    };
    let matches = |d: &Path| {
        d.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| squash(n).contains(&wanted))
    };
    let has_exe = |d: &Path| path_names.iter().map(|n| d.join(n)).find(|p| fs.is_file(p));
    for root in &host.search_roots {
        let level1 = list(root);
        if let Some(found) = level1
            .iter()
            .filter(|d| matches(d))
            .find_map(|d| has_exe(d))
        {
            return Some(found);
        }
        for parent in &level1 {
            if let Some(found) = list(parent)
                .iter()
                .filter(|d| matches(d))
                .find_map(|d| has_exe(d))
            {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use chrono::TimeZone;

    use super::*;
    use crate::host::MemFs;

    fn catalog() -> &'static Catalog {
        Catalog::bundled().unwrap()
    }

    fn found(list: &[DetectedInstall], id: &str) -> Option<InstallLocation> {
        list.iter().find(|d| d.id == id).map(|d| d.location.clone())
    }

    #[test]
    fn windows_finds_a_portable_retroarch_two_levels_below_a_drive() {
        let mut host = HostEnv::new(Os::Windows);
        host.search_roots = vec![PathBuf::from("C:/"), PathBuf::from("C:/Users/me")];
        for (exe, why) in [
            (
                "C:/Apps/RetroArch/retroarch.exe",
                "a folder under a top-level folder",
            ),
            (
                "C:/RetroArch-Win64-1.21/retroarch.exe",
                "a versioned top-level folder",
            ),
            (
                "C:/Users/me/Desktop/retroarch_portable/retroarch.exe",
                "under the home folder",
            ),
        ] {
            let fs = MemFs::new()
                .file(exe, "")
                .dir("C:/Windows/System32")
                .dir("C:/Games/Other");
            assert_eq!(
                found(&detect_desktop(catalog(), &host, &fs), "retroarch"),
                Some(InstallLocation::Executable(exe.into())),
                "{why}"
            );
        }
        // Three levels down is out of reach, and a folder without the exe is ignored.
        let fs = MemFs::new()
            .file("C:/a/b/RetroArch/retroarch.exe", "")
            .dir("C:/Apps/RetroArch");
        assert_eq!(
            found(&detect_desktop(catalog(), &host, &fs), "retroarch"),
            None
        );
    }

    #[test]
    fn windows_finds_retroarch_from_the_installed_programs_list() {
        let mut host = HostEnv::new(Os::Windows);
        host.installed_programs = vec![
            crate::host::InstalledProgram {
                name: "Some Game".into(),
                location: Some("E:/Game".into()),
            },
            crate::host::InstalledProgram {
                name: "RetroArch 1.21.0".into(),
                location: Some("E:/Tools/Emulation/RA".into()),
            },
        ];
        let fs = MemFs::new().file("E:/Tools/Emulation/RA/retroarch.exe", "");
        assert_eq!(
            found(&detect_desktop(catalog(), &host, &fs), "retroarch"),
            Some(InstallLocation::Executable(
                "E:/Tools/Emulation/RA/retroarch.exe".into()
            ))
        );
    }

    #[test]
    fn windows_finds_retroarch_in_a_steam_library() {
        let mut host = HostEnv::new(Os::Windows);
        host.steam_libraries = vec![PathBuf::from("D:/SteamLibrary")];
        let fs = MemFs::new().file(
            "D:/SteamLibrary/steamapps/common/RetroArch/retroarch.exe",
            "",
        );
        assert_eq!(
            found(&detect_desktop(catalog(), &host, &fs), "retroarch"),
            Some(InstallLocation::Executable(
                "D:/SteamLibrary/steamapps/common/RetroArch/retroarch.exe".into()
            ))
        );
    }

    #[test]
    fn windows_prefers_the_standard_install_folder() {
        let mut host = HostEnv::new(Os::Windows);
        host.steam_libraries = vec![PathBuf::from("D:/SteamLibrary")];
        let fs = MemFs::new()
            .file("C:/RetroArch-Win64/retroarch.exe", "")
            .file(
                "D:/SteamLibrary/steamapps/common/RetroArch/retroarch.exe",
                "",
            );
        assert_eq!(
            found(&detect_desktop(catalog(), &host, &fs), "retroarch"),
            Some(InstallLocation::Executable(
                "C:/RetroArch-Win64/retroarch.exe".into()
            ))
        );
    }

    #[test]
    fn linux_uses_path_then_flatpak() {
        let mut host = HostEnv::new(Os::Linux);
        host.home = Some("/home/u".into());
        host.path_dirs = vec!["/usr/local/bin".into(), "/usr/bin".into()];
        host.flatpak_apps = vec!["org.libretro.RetroArch".into()];
        let on_path = MemFs::new().file("/usr/bin/retroarch", "");
        assert_eq!(
            found(&detect_desktop(catalog(), &host, &on_path), "retroarch"),
            Some(InstallLocation::Executable("/usr/bin/retroarch".into()))
        );
        assert_eq!(
            found(
                &detect_desktop(catalog(), &host, &MemFs::new()),
                "retroarch"
            ),
            Some(InstallLocation::Flatpak("org.libretro.RetroArch".into()))
        );
        host.flatpak_apps.clear();
        assert_eq!(
            found(
                &detect_desktop(catalog(), &host, &MemFs::new()),
                "retroarch"
            ),
            None
        );
    }

    #[test]
    fn macos_finds_the_app_bundle() {
        let mut host = HostEnv::new(Os::Macos);
        host.home = Some("/Users/u".into());
        let fs = MemFs::new().file(
            "/Users/u/Applications/RetroArch.app/Contents/MacOS/RetroArch",
            "",
        );
        assert_eq!(
            found(&detect_desktop(catalog(), &host, &fs), "retroarch"),
            Some(InstallLocation::Executable(
                "/Users/u/Applications/RetroArch.app/Contents/MacOS/RetroArch".into()
            ))
        );
    }

    #[test]
    fn android_detection_prefers_catalog_package_order() {
        struct Fake(Mutex<Vec<String>>);
        impl PackageQuery for Fake {
            fn installed(&self, packages: &[String]) -> anyhow::Result<Vec<String>> {
                *self.0.lock().unwrap() = packages.to_vec();
                Ok(vec![
                    "com.retroarch".into(),
                    "com.retroarch.aarch64".into(),
                    "me.magnum.melonds".into(),
                ])
            }
        }
        let q = Fake(Mutex::new(Vec::new()));
        let list = detect_android(catalog(), &q).unwrap();
        assert!(
            q.0.lock()
                .unwrap()
                .contains(&"org.mupen64plusae.v3.fzurita".to_owned())
        );
        assert_eq!(
            found(&list, "retroarch"),
            Some(InstallLocation::AndroidPackage(
                "com.retroarch.aarch64".into()
            ))
        );
        assert_eq!(
            found(&list, "melonds"),
            Some(InstallLocation::AndroidPackage("me.magnum.melonds".into()))
        );
        assert_eq!(found(&list, "mupen64plus_fz"), None);
    }

    #[test]
    fn stored_locations_round_trip() {
        for (loc, os) in [
            (
                InstallLocation::Executable("C:/RA/retroarch.exe".into()),
                Os::Windows,
            ),
            (
                InstallLocation::Flatpak("org.libretro.RetroArch".into()),
                Os::Linux,
            ),
            (
                InstallLocation::AndroidPackage("com.retroarch".into()),
                Os::Android,
            ),
        ] {
            assert_eq!(InstallLocation::from_db(&loc.to_db(), os), loc);
        }
    }

    #[test]
    fn detection_keeps_manual_installs() {
        let mut conn = rd_db::open_in_memory().unwrap();
        let t0 = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let t1 = Utc.with_ymd_and_hms(2026, 1, 2, 0, 0, 0).unwrap();
        let exe = |p: &str| InstallLocation::Executable(p.into());
        let det = |id: &str, p: &str| DetectedInstall {
            id: id.into(),
            location: exe(p),
            version: None,
        };
        set_manual_install(&conn, "custom.my-emu", &exe("/opt/my-emu"), t0).unwrap();
        store_detected(
            &mut conn,
            &[
                det("retroarch", "/usr/bin/retroarch"),
                det("custom.my-emu", "/x"),
            ],
            t0,
        )
        .unwrap();
        let rows = load_installs(&conn, Os::Linux).unwrap();
        assert_eq!(rows.len(), 2);
        let custom = rows.iter().find(|r| r.id == "custom.my-emu").unwrap();
        assert!(custom.user_added);
        assert_eq!(custom.location, exe("/opt/my-emu"));

        // Same location again: the first detection time is kept.
        store_detected(&mut conn, &[det("retroarch", "/usr/bin/retroarch")], t1).unwrap();
        let ra = load_installs(&conn, Os::Linux)
            .unwrap()
            .into_iter()
            .find(|r| r.id == "retroarch")
            .unwrap();
        assert_eq!(ra.detected_at, "2026-01-01T00:00:00.000Z");
        // Gone from the machine: the detected row goes, the manual one stays.
        store_detected(&mut conn, &[], t1).unwrap();
        let rows = load_installs(&conn, Os::Linux).unwrap();
        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["custom.my-emu"]
        );
        remove_install(&conn, "custom.my-emu").unwrap();
        assert!(load_installs(&conn, Os::Linux).unwrap().is_empty());
    }
}
