//! The files and folders of an installed player: its config, cores, BIOS folder
//! and default save folders. They fill the `{retroarch.config}`,
//! `{retroarch.cores}` and `{bios.dir}` placeholders and the save profile.
//!
//! Discovery renders the catalog's `config_files` and picks the first that exists,
//! then prefers what that config says (`libretro_directory`, `libretro_info_path`,
//! `system_directory`) over the catalog's `cores_dirs` guesses.
//!
//! On Android, RetroArch's private folders cannot be probed, and `Android/data` may
//! not be readable: the setup wizard (design 04 §4.4, P11) confirms the config and
//! save folders, and the integration passes them in a [`Locations`] directly.

use std::path::{Path, PathBuf};

use rd_model::Os;

use crate::catalog::{DefaultDirs, Emulator, OsSpec};
use crate::detect::{InstallLocation, location_value, render_locations};
use crate::host::{HostEnv, HostFs};
use crate::retroarch::{PathContext, RetroArchConfig};
use crate::template::Template;

/// Paths of an installed player. Every field is optional: a missing one only
/// matters when a launch or save lookup needs it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locations {
    /// The config file to use (`{retroarch.config}`): the first catalog candidate
    /// that exists, else the first candidate, where the player creates its default.
    pub config_file: Option<PathBuf>,
    /// `{retroarch.cores}`.
    pub cores_dir: Option<PathBuf>,
    /// Folder of the cores' `.info` files.
    pub info_dir: Option<PathBuf>,
    /// `{bios.dir}`.
    pub bios_dir: Option<PathBuf>,
    /// Where saves go when the config does not say.
    pub default_saves: Option<PathBuf>,
    /// Where states go when the config does not say.
    pub default_states: Option<PathBuf>,
}

/// What discovery found: the locations, and the parsed config when it could be read.
#[derive(Debug, Clone, Default)]
pub struct Discovered {
    pub locations: Locations,
    pub config: Option<RetroArchConfig>,
}

struct LocationTemplates<'a> {
    config_files: &'a [Template],
    cores_dirs: &'a [Template],
    default_dirs: &'a DefaultDirs,
}

fn templates(emulator: &Emulator, os: Os) -> Option<LocationTemplates<'_>> {
    Some(match emulator.os_spec(os)? {
        OsSpec::Android(a) => LocationTemplates {
            config_files: &a.config_files,
            cores_dirs: &[],
            default_dirs: &a.default_dirs,
        },
        OsSpec::Desktop(d) => LocationTemplates {
            config_files: &d.config_files,
            cores_dirs: &d.cores_dirs,
            default_dirs: &d.default_dirs,
        },
    })
}

/// The catalog's candidate config files for an install, most likely first.
pub fn config_candidates(
    emulator: &Emulator,
    os: Os,
    install: &InstallLocation,
    host: &HostEnv,
) -> Vec<PathBuf> {
    templates(emulator, os)
        .map(|t| render_locations(t.config_files, host, install))
        .unwrap_or_default()
}

/// Finds an installed player's files on this machine.
pub fn discover(
    emulator: &Emulator,
    install: &InstallLocation,
    host: &HostEnv,
    fs: &dyn HostFs,
) -> Discovered {
    let Some(t) = templates(emulator, host.os) else {
        return Discovered::default();
    };
    let candidates = render_locations(t.config_files, host, install);
    let found = candidates.iter().find(|p| fs.is_file(p)).cloned();
    let config = found.as_ref().and_then(|path| match fs.read_to_string(path) {
        Ok(text) => Some(RetroArchConfig::parse(&text).with_paths(PathContext {
            config_dir: path.parent().map(Path::to_owned),
            app_dir: install.install_dir().map(Path::to_owned),
            home: host.home.clone(),
        })),
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "could not read the player's config");
            None
        }
    });
    let existing_dir = |p: Option<PathBuf>| p.filter(|p| fs.is_dir(p));
    let cores_dir =
        existing_dir(config.as_ref().and_then(RetroArchConfig::cores_dir)).or_else(|| {
            render_locations(t.cores_dirs, host, install)
                .into_iter()
                .find(|p| fs.is_dir(p))
        });
    let render_one = |t: &Option<Template>| {
        t.as_ref()
            .and_then(|t| t.render(|p| location_value(host, install, p)).ok())
            .map(PathBuf::from)
    };
    let locations = Locations {
        config_file: found.or_else(|| candidates.first().cloned()),
        cores_dir,
        info_dir: existing_dir(config.as_ref().and_then(RetroArchConfig::info_dir)),
        bios_dir: config.as_ref().and_then(RetroArchConfig::system_dir),
        default_saves: render_one(&t.default_dirs.saves),
        default_states: render_one(&t.default_dirs.states),
    };
    Discovered { locations, config }
}

/// RetroArch's per-core save folder name for `core_id`: the `.info` file's
/// `corename` when it can be read, else the catalog's.
pub fn core_name(
    emulator: &Emulator,
    core_id: &str,
    info_dir: Option<&Path>,
    fs: &dyn HostFs,
) -> Option<String> {
    let from_info = info_dir.and_then(|dir| {
        let text = fs
            .read_to_string(&dir.join(crate::retroarch::info_file_name(core_id)))
            .ok()?;
        crate::retroarch::info_core_name(&text)
    });
    from_info.or_else(|| emulator.core(core_id).map(|c| c.name.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::host::MemFs;

    fn retroarch() -> &'static Emulator {
        Catalog::bundled().unwrap().emulator("retroarch").unwrap()
    }

    #[test]
    fn linux_native_install_reads_the_xdg_config() {
        let mut host = HostEnv::new(Os::Linux);
        host.home = Some("/home/u".into());
        let fs = MemFs::new()
            .file(
                "/home/u/.config/retroarch/retroarch.cfg",
                "libretro_directory = \"~/.config/retroarch/cores\"\nlibretro_info_path = \"/usr/share/libretro/info\"\nsystem_directory = \"~/bios\"\n",
            )
            .dir("/home/u/.config/retroarch/cores")
            .dir("/usr/share/libretro/info");
        let d = discover(
            retroarch(),
            &InstallLocation::Executable("/usr/bin/retroarch".into()),
            &host,
            &fs,
        );
        assert!(d.config.is_some());
        assert_eq!(
            d.locations,
            Locations {
                config_file: Some("/home/u/.config/retroarch/retroarch.cfg".into()),
                cores_dir: Some("/home/u/.config/retroarch/cores".into()),
                info_dir: Some("/usr/share/libretro/info".into()),
                bios_dir: Some("/home/u/bios".into()),
                default_saves: Some("/home/u/.config/retroarch/saves".into()),
                default_states: Some("/home/u/.config/retroarch/states".into()),
            }
        );
    }

    #[test]
    fn flatpak_install_uses_its_sandbox_folders() {
        let mut host = HostEnv::new(Os::Linux);
        host.home = Some("/home/u".into());
        let base = "/home/u/.var/app/org.libretro.RetroArch/config/retroarch";
        let fs = MemFs::new()
            .file(format!("{base}/retroarch.cfg"), "")
            .dir(format!("{base}/cores"));
        let d = discover(
            retroarch(),
            &InstallLocation::Flatpak("org.libretro.RetroArch".into()),
            &host,
            &fs,
        );
        assert_eq!(
            d.locations.config_file,
            Some(format!("{base}/retroarch.cfg").into())
        );
        assert_eq!(d.locations.cores_dir, Some(format!("{base}/cores").into()));
        assert_eq!(
            d.locations.default_saves,
            Some(format!("{base}/saves").into())
        );
    }

    #[test]
    fn windows_portable_install_resolves_colon_paths_next_to_the_exe() {
        let host = HostEnv::new(Os::Windows);
        let fs = MemFs::new()
            .file(
                "C:/RetroArch-Win64/retroarch.cfg",
                "savefile_directory = \":\\saves\"\nlibretro_directory = \":\\cores\"\n",
            )
            .dir("C:/RetroArch-Win64/cores");
        let d = discover(
            retroarch(),
            &InstallLocation::Executable("C:/RetroArch-Win64/retroarch.exe".into()),
            &host,
            &fs,
        );
        let cfg = d.config.unwrap();
        assert_eq!(
            cfg.save_settings().savefile_directory,
            Some(PathBuf::from("C:/RetroArch-Win64/saves"))
        );
        assert_eq!(
            d.locations.cores_dir,
            Some("C:/RetroArch-Win64/cores".into())
        );
    }

    #[test]
    fn android_falls_back_to_the_default_config_path() {
        let host = HostEnv::new(Os::Android);
        let install = InstallLocation::AndroidPackage("com.retroarch.aarch64".into());
        let d = discover(retroarch(), &install, &host, &MemFs::new());
        assert!(d.config.is_none());
        assert_eq!(
            d.locations.config_file,
            Some(
                "/storage/emulated/0/Android/data/com.retroarch.aarch64/files/retroarch.cfg".into()
            )
        );
        assert_eq!(
            config_candidates(retroarch(), Os::Android, &install, &host).len(),
            6
        );
        assert_eq!(
            d.locations.default_saves,
            Some("/storage/emulated/0/RetroArch/saves".into())
        );
    }

    #[test]
    fn core_names_prefer_info_files() {
        let fs = MemFs::new().file(
            "/info/snes9x_libretro.info",
            "corename = \"Snes9x (info)\"\n",
        );
        assert_eq!(
            core_name(retroarch(), "snes9x", Some(Path::new("/info")), &fs).as_deref(),
            Some("Snes9x (info)")
        );
        assert_eq!(
            core_name(retroarch(), "mgba", Some(Path::new("/info")), &fs).as_deref(),
            Some("mGBA")
        );
        assert_eq!(
            core_name(retroarch(), "mednafen_psx_hw", None, &fs).as_deref(),
            Some("Beetle PSX HW")
        );
        assert_eq!(core_name(retroarch(), "nope", None, &fs), None);
    }
}
