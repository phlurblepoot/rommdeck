//! Launch planning (design 04 §4.1, §4.4, §4.5): from the catalog, the player's
//! install, the game's files and the session options, build the
//! [`rd_platform::LaunchSpec`] an [`rd_platform::AppLauncher`] runs, plus the
//! per-session files to write first.
//!
//! - **Desktop RetroArch:** `-L <core> <content>`, and when a monitor is requested,
//!   `--appendconfig <file>` with `video_monitor_index` and `video_fullscreen`.
//! - **Android RetroArch:** `RetroActivityFuture` with the `ROM`, `LIBRETRO` and
//!   `CONFIGFILE` extras.
//! - **Standalone Android emulators:** usually `ACTION_VIEW` with the game as a
//!   `rommdeck-file://<absolute path>` URI in `data_uri`. The Android launcher turns
//!   that into a FileProvider content URI and grants read access.
//! - **Multi-disc games:** the `.m3u` playlist when the player wants one.
//!
//! Planning is pure: nothing is written or started here.

use std::path::{Path, PathBuf};

use rd_model::Os;
use rd_platform::{IntentExtra, LaunchSpec, MonitorRect};

use crate::catalog::{
    AndroidSpec, Arg, Catalog, DesktopSpec, DisplaySelection, Emulator, ExtraValue, OsSpec,
    OverrideFormat, OverrideWhen,
};
use crate::detect::InstallLocation;
use crate::locations::Locations;
use crate::player::PlayerRef;
use crate::template::{Placeholder, Template};

/// Scheme of the game URIs handed to the Android launcher, which converts them to
/// FileProvider content URIs: `rommdeck-file://` followed by the absolute path.
pub const ROMMDECK_FILE_SCHEME: &str = "rommdeck-file://";

/// Archive extensions a player may or may not open itself.
pub const ARCHIVE_EXTENSIONS: &[&str] = &["zip", "7z"];

/// The game's files on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFiles {
    /// The file to open: the ROM, the archive, or the first disc.
    pub rom: PathBuf,
    /// Every disc in order, for multi-disc games; empty otherwise.
    pub discs: Vec<PathBuf>,
    /// The game's `.m3u` playlist, when one was generated.
    pub m3u: Option<PathBuf>,
}

impl GameFiles {
    pub fn single(rom: impl Into<PathBuf>) -> Self {
        Self {
            rom: rom.into(),
            discs: Vec::new(),
            m3u: None,
        }
    }
}

/// The display the game should open on (resolved by `rd-display`, design 06 §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayRequest {
    /// A desktop monitor: its 1-based number in the OS's order (RetroArch's
    /// `video_monitor_index`) and its rectangle in virtual-screen coordinates.
    Monitor { index: u32, rect: MonitorRect },
    /// An Android display id (`Display.getDisplayId()`).
    Android { display_id: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionOptions {
    /// `None`: wherever the player opens by default.
    pub display: Option<DisplayRequest>,
    /// A folder for this session's files, such as RetroArch's override config.
    pub session_dir: PathBuf,
}

/// A file to write before launching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFile {
    pub path: PathBuf,
    pub contents: String,
}

/// What to start, and what to prepare first.
#[derive(Debug, Clone, PartialEq)]
pub struct LaunchPlan {
    pub player: PlayerRef,
    pub spec: LaunchSpec,
    /// The file the player opens. Save lookups use it (`save::game_save_files`).
    pub content: PathBuf,
    /// Files to write before starting ([`LaunchPlan::write_session_files`]).
    pub session_files: Vec<SessionFile>,
}

impl LaunchPlan {
    pub fn write_session_files(&self) -> std::io::Result<()> {
        for f in &self.session_files {
            if let Some(dir) = f.path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&f.path, &f.contents)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("{0}")]
    Player(String),
    #[error("{emulator} is installed as {location}, which cannot be launched on this OS")]
    WrongInstall { emulator: String, location: String },
    #[error("{field} needs {placeholder}, which has no value for this launch")]
    Unresolved { field: String, placeholder: String },
    #[error("{player} cannot open archives; extract {} first", .file.display())]
    NeedsExtraction { player: String, file: PathBuf },
    #[error("{0} launches multi-disc games through an .m3u playlist, and this game has none")]
    NeedsM3u(String),
}

/// Whether `path` is an archive (`.zip`, `.7z`).
pub fn is_archive(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ARCHIVE_EXTENSIONS.iter().any(|a| e.eq_ignore_ascii_case(a)))
}

/// Placeholder values for one launch.
struct Vars<'a> {
    content: &'a Path,
    m3u: Option<&'a Path>,
    package: Option<&'a str>,
    core: Option<&'a str>,
    locations: &'a Locations,
    overrides: Option<&'a Path>,
    monitor: Option<(u32, MonitorRect)>,
    install_dir: Option<&'a Path>,
}

impl Vars<'_> {
    fn value(&self, p: &Placeholder) -> Option<String> {
        let path = |p: &Path| Some(p.to_string_lossy().into_owned());
        match p {
            Placeholder::RomPath => path(self.content),
            Placeholder::RomUri => Some(format!(
                "{ROMMDECK_FILE_SCHEME}{}",
                self.content.to_string_lossy()
            )),
            Placeholder::RomDir => path(self.content.parent()?),
            Placeholder::RomStem => Some(self.content.file_stem()?.to_string_lossy().into_owned()),
            Placeholder::RomM3u => path(self.m3u?),
            Placeholder::Package => self.package.map(str::to_owned),
            Placeholder::Core => self.core.map(str::to_owned),
            Placeholder::RetroarchConfig => path(self.locations.config_file.as_deref()?),
            Placeholder::RetroarchCores => path(self.locations.cores_dir.as_deref()?),
            Placeholder::BiosDir => path(self.locations.bios_dir.as_deref()?),
            Placeholder::SessionOverrides => path(self.overrides?),
            Placeholder::DisplayIndex => self.monitor.map(|(i, _)| i.to_string()),
            Placeholder::DisplayX => self.monitor.map(|(_, r)| r.x.to_string()),
            Placeholder::DisplayY => self.monitor.map(|(_, r)| r.y.to_string()),
            Placeholder::InstallDir => path(self.install_dir?),
            _ => None,
        }
    }

    fn render(&self, field: &str, t: &Template) -> Result<String, PlanError> {
        t.render(|p| self.value(p))
            .map_err(|p| PlanError::Unresolved {
                field: field.to_owned(),
                placeholder: p.to_string(),
            })
    }
}

/// Builds the launch for `player`, installed at `install`, to open `game` on `os`.
pub fn plan_launch(
    catalog: &Catalog,
    player: &PlayerRef,
    os: Os,
    install: &InstallLocation,
    game: &GameFiles,
    locations: &Locations,
    session: &SessionOptions,
) -> Result<LaunchPlan, PlanError> {
    let emulator = catalog
        .check_player(player, os)
        .map_err(PlanError::Player)?;
    let core = player.core.as_deref();

    let wants_m3u = emulator.wants_m3u(core);
    let content: &Path = match (&game.m3u, wants_m3u) {
        (Some(m3u), true) => m3u,
        (None, true) if game.discs.len() > 1 => return Err(PlanError::NeedsM3u(player.id())),
        _ => &game.rom,
    };
    if is_archive(content) && !emulator.accepts_archives(core) {
        return Err(PlanError::NeedsExtraction {
            player: player.id(),
            file: content.to_owned(),
        });
    }

    let wrong_install = || PlanError::WrongInstall {
        emulator: emulator.id.clone(),
        location: install.to_db(),
    };
    let monitor = match session.display {
        Some(DisplayRequest::Monitor { index, rect }) => Some((index, rect)),
        _ => None,
    };
    let mut vars = Vars {
        content,
        m3u: game.m3u.as_deref(),
        package: install.package(),
        core,
        locations,
        overrides: None,
        monitor,
        install_dir: install.install_dir(),
    };

    let (spec, session_files) = match emulator
        .os_spec(os)
        .ok_or_else(|| PlanError::Player(format!("{} does not run on {os:?}", emulator.id)))?
    {
        OsSpec::Android(spec) => {
            if install.package().is_none() {
                return Err(wrong_install());
            }
            (android_spec(emulator, spec, &vars, session)?, Vec::new())
        }
        OsSpec::Desktop(spec) => {
            let overrides_path;
            let mut files = Vec::new();
            if let Some(o) = &emulator.session_overrides
                && (o.when == OverrideWhen::Always || monitor.is_some())
            {
                overrides_path = session
                    .session_dir
                    .join(format!("{}-overrides.cfg", emulator.id));
                let mut contents = String::new();
                for (key, value) in &o.values {
                    let value = vars.render(&format!("session_overrides.values.{key}"), value)?;
                    match o.format {
                        OverrideFormat::RetroArchCfg => {
                            contents.push_str(&format!("{key} = \"{value}\"\n"));
                        }
                    }
                }
                files.push(SessionFile {
                    path: overrides_path.clone(),
                    contents,
                });
                vars.overrides = Some(&overrides_path);
                (desktop_spec(emulator, os, spec, install, &vars)?, files)
            } else {
                (desktop_spec(emulator, os, spec, install, &vars)?, files)
            }
        }
    };
    Ok(LaunchPlan {
        player: player.clone(),
        spec,
        content: content.to_owned(),
        session_files,
    })
}

fn desktop_spec(
    emulator: &Emulator,
    os: Os,
    spec: &DesktopSpec,
    install: &InstallLocation,
    vars: &Vars<'_>,
) -> Result<LaunchSpec, PlanError> {
    let mut args = Vec::new();
    let program = match install {
        InstallLocation::Executable(path) => path.clone(),
        InstallLocation::Flatpak(app) => {
            args.extend(["run".to_owned(), app.clone()]);
            PathBuf::from("flatpak")
        }
        InstallLocation::AndroidPackage(_) => {
            return Err(PlanError::WrongInstall {
                emulator: emulator.id.clone(),
                location: install.to_db(),
            });
        }
    };
    for (i, arg) in spec.args.iter().enumerate() {
        match arg {
            Arg::Plain(t) => args.push(vars.render(&format!("args[{i}]"), t)?),
            Arg::Group {
                condition,
                args: group,
            } => {
                if vars.value(condition).is_some() {
                    for t in group {
                        args.push(vars.render(&format!("args[{i}]"), t)?);
                    }
                }
            }
        }
    }
    let env = spec
        .env
        .iter()
        .map(|(k, t)| Ok((k.clone(), vars.render(&format!("env.{k}"), t)?)))
        .collect::<Result<Vec<_>, PlanError>>()?;
    // The working folder is a convenience: when it cannot be resolved (a Flatpak
    // has no install folder) the process starts in RommDeck's.
    let cwd = spec
        .cwd
        .as_ref()
        .and_then(|t| t.render(|p| vars.value(p)).ok())
        .map(PathBuf::from);
    let target_monitor = match emulator.display_selection(os) {
        DisplaySelection::WindowMove => vars.monitor.map(|(_, rect)| rect),
        _ => None,
    };
    Ok(LaunchSpec::Process {
        program,
        args,
        cwd,
        env,
        target_monitor,
    })
}

fn android_spec(
    emulator: &Emulator,
    spec: &AndroidSpec,
    vars: &Vars<'_>,
    session: &SessionOptions,
) -> Result<LaunchSpec, PlanError> {
    let package = vars.package.unwrap_or_default().to_owned();
    let render_opt =
        |field: &str, t: &Option<Template>| t.as_ref().map(|t| vars.render(field, t)).transpose();
    let mut extras = Vec::new();
    for extra in &spec.extras {
        if let Some(cond) = &extra.condition
            && vars.value(cond).is_none()
        {
            continue;
        }
        let field = format!("android.extras.{}", extra.key);
        let value = match &extra.value {
            ExtraValue::String(t) => IntentExtra::String(vars.render(&field, t)?),
            ExtraValue::Bool(b) => IntentExtra::Bool(*b),
            ExtraValue::Int(n) => IntentExtra::Int(*n),
            ExtraValue::Long(n) => IntentExtra::Long(*n),
            ExtraValue::StringArray(ts) => IntentExtra::StringArray(
                ts.iter()
                    .map(|t| vars.render(&field, t))
                    .collect::<Result<_, _>>()?,
            ),
        };
        extras.push((extra.key.clone(), value));
    }
    let display_id = match (emulator.display_selection(Os::Android), session.display) {
        (DisplaySelection::LaunchDisplay, Some(DisplayRequest::Android { display_id })) => {
            Some(display_id)
        }
        _ => None,
    };
    Ok(LaunchSpec::AndroidIntent {
        package,
        activity: render_opt("android.activity", &spec.activity)?,
        action: render_opt("android.action", &spec.action)?,
        data_uri: render_opt("android.data", &spec.data)?,
        mime_type: spec.mime_type.clone(),
        extras,
        flags: spec.flags.clone(),
        display_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> &'static Catalog {
        Catalog::bundled().unwrap()
    }

    fn p(s: &str) -> PlayerRef {
        s.parse().unwrap()
    }

    fn session(display: Option<DisplayRequest>) -> SessionOptions {
        SessionOptions {
            display,
            session_dir: "/data/rommdeck/tmp/session-42".into(),
        }
    }

    fn s(v: &str) -> IntentExtra {
        IntentExtra::String(v.into())
    }

    #[test]
    fn android_retroarch() {
        let locations = Locations {
            config_file: Some(
                "/storage/emulated/0/Android/data/com.retroarch.aarch64/files/retroarch.cfg".into(),
            ),
            ..Default::default()
        };
        let plan = plan_launch(
            catalog(),
            &p("retroarch:snes9x"),
            Os::Android,
            &InstallLocation::AndroidPackage("com.retroarch.aarch64".into()),
            &GameFiles::single("/storage/emulated/0/RommDeck/snes/Chrono Trigger (USA).sfc"),
            &locations,
            &session(Some(DisplayRequest::Android { display_id: 2 })),
        )
        .unwrap();
        assert_eq!(
            plan.spec,
            LaunchSpec::AndroidIntent {
                package: "com.retroarch.aarch64".into(),
                activity: Some("com.retroarch.browser.retroactivity.RetroActivityFuture".into()),
                action: Some("android.intent.action.MAIN".into()),
                data_uri: None,
                mime_type: None,
                extras: vec![
                    (
                        "CONFIGFILE".into(),
                        s(
                            "/storage/emulated/0/Android/data/com.retroarch.aarch64/files/retroarch.cfg"
                        )
                    ),
                    (
                        "LIBRETRO".into(),
                        s("/data/data/com.retroarch.aarch64/cores/snes9x_libretro_android.so")
                    ),
                    (
                        "ROM".into(),
                        s("/storage/emulated/0/RommDeck/snes/Chrono Trigger (USA).sfc")
                    ),
                ],
                flags: vec!["new-task".into(), "clear-task".into()],
                display_id: Some(2),
            }
        );
        assert!(plan.session_files.is_empty());
        assert_eq!(
            plan.content,
            PathBuf::from("/storage/emulated/0/RommDeck/snes/Chrono Trigger (USA).sfc")
        );
    }

    #[test]
    fn android_retroarch_without_a_known_config_omits_configfile() {
        let plan = plan_launch(
            catalog(),
            &p("retroarch:mgba"),
            Os::Android,
            &InstallLocation::AndroidPackage("com.retroarch".into()),
            &GameFiles::single("/sdcard/gba/Game.gba"),
            &Locations::default(),
            &session(None),
        )
        .unwrap();
        let LaunchSpec::AndroidIntent {
            extras, display_id, ..
        } = plan.spec
        else {
            panic!("not an intent");
        };
        let keys: Vec<&str> = extras.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["LIBRETRO", "ROM"]);
        assert_eq!(display_id, None);
    }

    #[test]
    fn android_standalone_uses_a_view_intent_with_the_game_uri() {
        let plan = plan_launch(
            catalog(),
            &p("mupen64plus_fz"),
            Os::Android,
            &InstallLocation::AndroidPackage("org.mupen64plusae.v3.fzurita".into()),
            &GameFiles::single("/storage/emulated/0/RommDeck/n64/Space Game (USA).z64"),
            &Locations::default(),
            &session(Some(DisplayRequest::Android { display_id: 0 })),
        )
        .unwrap();
        assert_eq!(
            plan.spec,
            LaunchSpec::AndroidIntent {
                package: "org.mupen64plusae.v3.fzurita".into(),
                activity: Some("paulscode.android.mupen64plusae.SplashActivity".into()),
                action: Some("android.intent.action.VIEW".into()),
                data_uri: Some(
                    "rommdeck-file:///storage/emulated/0/RommDeck/n64/Space Game (USA).z64".into()
                ),
                mime_type: None,
                extras: vec![],
                flags: vec![
                    "new-task".into(),
                    "clear-task".into(),
                    "grant-read-uri".into()
                ],
                display_id: Some(0),
            }
        );
    }

    #[test]
    fn android_melonds_uses_its_own_action_per_package() {
        let plan = plan_launch(
            catalog(),
            &p("melonds"),
            Os::Android,
            &InstallLocation::AndroidPackage("me.magnum.melonds.nightly".into()),
            &GameFiles::single("/sdcard/nds/Game.nds"),
            &Locations::default(),
            &session(None),
        )
        .unwrap();
        let LaunchSpec::AndroidIntent {
            activity,
            action,
            data_uri,
            ..
        } = plan.spec
        else {
            panic!("not an intent");
        };
        assert_eq!(
            activity.as_deref(),
            Some("me.magnum.melonds.ui.emulator.EmulatorActivity")
        );
        assert_eq!(
            action.as_deref(),
            Some("me.magnum.melonds.nightly.LAUNCH_ROM")
        );
        assert_eq!(
            data_uri.as_deref(),
            Some("rommdeck-file:///sdcard/nds/Game.nds")
        );
    }

    #[test]
    fn desktop_retroarch_on_a_chosen_monitor() {
        let locations = Locations {
            cores_dir: Some("C:/RetroArch-Win64/cores".into()),
            ..Default::default()
        };
        let rect = MonitorRect {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
        };
        let plan = plan_launch(
            catalog(),
            &p("retroarch:snes9x"),
            Os::Windows,
            &InstallLocation::Executable("C:/RetroArch-Win64/retroarch.exe".into()),
            &GameFiles::single("D:/Games/snes/Chrono Trigger (USA).sfc"),
            &locations,
            &SessionOptions {
                display: Some(DisplayRequest::Monitor { index: 2, rect }),
                session_dir: "C:/rommdeck/tmp/session-42".into(),
            },
        )
        .unwrap();
        assert_eq!(
            plan.spec,
            LaunchSpec::Process {
                program: "C:/RetroArch-Win64/retroarch.exe".into(),
                args: vec![
                    "-L".into(),
                    "C:/RetroArch-Win64/cores/snes9x_libretro.dll".into(),
                    "D:/Games/snes/Chrono Trigger (USA).sfc".into(),
                    "--appendconfig".into(),
                    "C:/rommdeck/tmp/session-42/retroarch-overrides.cfg".into(),
                ],
                cwd: Some("C:/RetroArch-Win64".into()),
                env: vec![],
                // RetroArch places itself (config-option): RommDeck does not move it.
                target_monitor: None,
            }
        );
        assert_eq!(
            plan.session_files,
            vec![SessionFile {
                path: "C:/rommdeck/tmp/session-42/retroarch-overrides.cfg".into(),
                contents: "video_fullscreen = \"true\"\nvideo_monitor_index = \"2\"\n".into(),
            }]
        );
    }

    #[test]
    fn desktop_retroarch_without_a_monitor_has_no_override_file() {
        let plan = plan_launch(
            catalog(),
            &p("retroarch:genesis_plus_gx"),
            Os::Macos,
            &InstallLocation::Executable(
                "/Applications/RetroArch.app/Contents/MacOS/RetroArch".into(),
            ),
            &GameFiles::single("/Users/u/Games/genesis/Game.zip"),
            &Locations {
                cores_dir: Some("/Users/u/Library/Application Support/RetroArch/cores".into()),
                ..Default::default()
            },
            &session(None),
        )
        .unwrap();
        let LaunchSpec::Process { args, .. } = &plan.spec else {
            panic!("not a process");
        };
        assert_eq!(
            args,
            &[
                "-L",
                "/Users/u/Library/Application Support/RetroArch/cores/genesis_plus_gx_libretro.dylib",
                "/Users/u/Games/genesis/Game.zip"
            ]
        );
        assert!(plan.session_files.is_empty());
    }

    #[test]
    fn multi_disc_game_launches_its_m3u_through_flatpak() {
        let game = GameFiles {
            rom: "/roms/psx/Game/Game (Disc 1).cue".into(),
            discs: vec![
                "/roms/psx/Game/Game (Disc 1).cue".into(),
                "/roms/psx/Game/Game (Disc 2).cue".into(),
            ],
            m3u: Some("/roms/psx/Game/Game.m3u".into()),
        };
        let cores = "/home/u/.var/app/org.libretro.RetroArch/config/retroarch/cores";
        let plan = plan_launch(
            catalog(),
            &p("retroarch:swanstation"),
            Os::Linux,
            &InstallLocation::Flatpak("org.libretro.RetroArch".into()),
            &game,
            &Locations {
                cores_dir: Some(cores.into()),
                ..Default::default()
            },
            &session(None),
        )
        .unwrap();
        assert_eq!(
            plan.spec,
            LaunchSpec::Process {
                program: "flatpak".into(),
                args: vec![
                    "run".into(),
                    "org.libretro.RetroArch".into(),
                    "-L".into(),
                    format!("{cores}/swanstation_libretro.so"),
                    "/roms/psx/Game/Game.m3u".into(),
                ],
                cwd: None,
                env: vec![],
                target_monitor: None,
            }
        );
        assert_eq!(plan.content, PathBuf::from("/roms/psx/Game/Game.m3u"));

        // Without the playlist, a player that wants one refuses...
        let no_m3u = GameFiles {
            m3u: None,
            ..game.clone()
        };
        let err = plan_launch(
            catalog(),
            &p("retroarch:swanstation"),
            Os::Linux,
            &InstallLocation::Flatpak("org.libretro.RetroArch".into()),
            &no_m3u,
            &Locations {
                cores_dir: Some(cores.into()),
                ..Default::default()
            },
            &session(None),
        )
        .unwrap_err();
        assert_eq!(err, PlanError::NeedsM3u("retroarch:swanstation".into()));
    }

    #[test]
    fn archives_need_extraction_for_disc_cores_only() {
        let locations = Locations {
            cores_dir: Some("/cores".into()),
            ..Default::default()
        };
        let install = InstallLocation::Executable("/usr/bin/retroarch".into());
        let plan = |player: &str, rom: &str| {
            plan_launch(
                catalog(),
                &p(player),
                Os::Linux,
                &install,
                &GameFiles::single(rom),
                &locations,
                &session(None),
            )
        };
        assert!(plan("retroarch:snes9x", "/roms/snes/Game.zip").is_ok());
        assert!(matches!(
            plan("retroarch:pcsx_rearmed", "/roms/psx/Game.7z"),
            Err(PlanError::NeedsExtraction { .. })
        ));
        assert!(plan("retroarch:pcsx_rearmed", "/roms/psx/Game.chd").is_ok());
    }

    #[test]
    fn missing_locations_and_wrong_installs_are_errors() {
        let err = plan_launch(
            catalog(),
            &p("retroarch:snes9x"),
            Os::Linux,
            &InstallLocation::Executable("/usr/bin/retroarch".into()),
            &GameFiles::single("/roms/Game.sfc"),
            &Locations::default(),
            &session(None),
        )
        .unwrap_err();
        assert_eq!(
            err,
            PlanError::Unresolved {
                field: "args[1]".into(),
                placeholder: "{retroarch.cores}".into()
            }
        );
        let err = plan_launch(
            catalog(),
            &p("retroarch:snes9x"),
            Os::Android,
            &InstallLocation::Executable("/usr/bin/retroarch".into()),
            &GameFiles::single("/roms/Game.sfc"),
            &Locations::default(),
            &session(None),
        )
        .unwrap_err();
        assert!(matches!(err, PlanError::WrongInstall { .. }));
        let err = plan_launch(
            catalog(),
            &p("melonds"),
            Os::Windows,
            &InstallLocation::Executable("C:/melonDS/melonDS.exe".into()),
            &GameFiles::single("C:/roms/Game.nds"),
            &Locations::default(),
            &session(None),
        )
        .unwrap_err();
        assert!(matches!(err, PlanError::Player(_)));
    }

    #[test]
    fn window_move_players_get_a_target_monitor() {
        let catalog = Catalog::from_yaml(&[
            (
                "platforms/psx.yaml",
                "id: psx\nname: PlayStation\nplayers:\n  - player: custom.duck\n",
            ),
            (
                "emulators/custom.duck.yaml",
                r#"
id: custom.duck
name: Duck
save_label: emulator
save_profile: none
save_extension: mcd
windows:
  executables: ["C:/Duck/duck.exe"]
  args: ["-fullscreen", "--", "{rom.path}"]
  env: { DUCK_HOME: "{install.dir}" }
capabilities:
  accepts_archives: false
  wants_m3u: true
  display_selection: { windows: window-move }
"#,
            ),
        ])
        .unwrap();
        let rect = MonitorRect {
            x: -1280,
            y: 0,
            width: 1280,
            height: 1024,
        };
        let plan = plan_launch(
            &catalog,
            &p("custom.duck"),
            Os::Windows,
            &InstallLocation::Executable("C:/Duck/duck.exe".into()),
            &GameFiles::single("C:/roms/Game.chd"),
            &Locations::default(),
            &SessionOptions {
                display: Some(DisplayRequest::Monitor { index: 1, rect }),
                session_dir: "C:/tmp".into(),
            },
        )
        .unwrap();
        assert_eq!(
            plan.spec,
            LaunchSpec::Process {
                program: "C:/Duck/duck.exe".into(),
                args: vec!["-fullscreen".into(), "--".into(), "C:/roms/Game.chd".into()],
                cwd: None,
                env: vec![("DUCK_HOME".into(), "C:/Duck".into())],
                target_monitor: Some(rect),
            }
        );
    }

    #[test]
    fn session_files_are_written() {
        let dir = tempfile::tempdir().unwrap();
        let plan = LaunchPlan {
            player: p("retroarch:snes9x"),
            spec: LaunchSpec::Process {
                program: "x".into(),
                args: vec![],
                cwd: None,
                env: vec![],
                target_monitor: None,
            },
            content: "x".into(),
            session_files: vec![SessionFile {
                path: dir.path().join("a/b/over.cfg"),
                contents: "k = \"v\"\n".into(),
            }],
        };
        plan.write_session_files().unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.path().join("a/b/over.cfg")).unwrap(),
            "k = \"v\"\n"
        );
    }
}
