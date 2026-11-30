use std::path::Path;

use rd_model::Os;

use super::*;

const EMU: &str = r#"
id: emu
name: Emu
save_label: core
save_profile: retroarch
cores:
  one: { name: One }
  two: { name: Two }
windows:
  executables: ["C:/Emu/emu.exe"]
  args: ["-L", "{core}", "{rom.path}"]
capabilities:
  accepts_archives: true
  wants_m3u: false
  display_selection: { windows: none }
"#;

const PLATFORM: &str = r#"
id: snes
name: Super Nintendo
aliases: [sfc2]
players:
  - { player: emu, core: one }
"#;

fn catalog(files: &[(&str, &str)]) -> Result<Catalog, CatalogError> {
    Catalog::from_yaml(files)
}

/// The messages of a catalog that must fail, joined for `contains` checks.
fn problems(files: &[(&str, &str)]) -> String {
    match catalog(files) {
        Ok(_) => panic!("the catalog should be invalid"),
        Err(e) => e
            .problems()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn with_emu(replace: (&str, &str)) -> String {
    assert!(
        EMU.contains(replace.0),
        "test setup: {:?} not in EMU",
        replace.0
    );
    EMU.replacen(replace.0, replace.1, 1)
}

fn with_platform(replace: (&str, &str)) -> String {
    assert!(
        PLATFORM.contains(replace.0),
        "test setup: {:?} not in PLATFORM",
        replace.0
    );
    PLATFORM.replacen(replace.0, replace.1, 1)
}

#[test]
fn the_bundled_catalog_is_valid() {
    let c = Catalog::bundled().unwrap_or_else(|e| panic!("{e}"));
    for id in [
        "nes", "famicom", "fds", "snes", "sfam", "gb", "gbc", "gba", "genesis", "psx", "n64", "nds",
    ] {
        assert!(c.platform(id).is_some(), "missing platform {id}");
    }
    let ra = c.emulator("retroarch").unwrap();
    for core in [
        "fceumm",
        "nestopia",
        "mesen",
        "snes9x",
        "bsnes",
        "gambatte",
        "sameboy",
        "mgba",
        "genesis_plus_gx",
        "picodrive",
        "swanstation",
        "pcsx_rearmed",
        "mednafen_psx_hw",
        "mupen64plus_next",
        "melonds",
        "desmume",
    ] {
        assert!(ra.core(core).is_some(), "missing core {core}");
    }
    for os in [Os::Android, Os::Windows, Os::Macos, Os::Linux] {
        assert!(ra.supports(os));
    }
    assert!(ra.wants_m3u(Some("swanstation")));
    assert!(!ra.wants_m3u(Some("snes9x")));
    assert!(!ra.accepts_archives(Some("pcsx_rearmed")));
    assert!(ra.accepts_archives(Some("mgba")));
    assert_eq!(
        ra.display_selection(Os::Android),
        DisplaySelection::LaunchDisplay
    );
    assert_eq!(
        ra.display_selection(Os::Windows),
        DisplaySelection::ConfigOption
    );
    assert_eq!(ra.display_selection(Os::Ios), DisplaySelection::None);
}

#[test]
fn every_bundled_platform_has_a_player_on_every_os() {
    let c = Catalog::bundled().unwrap();
    for p in c.platforms() {
        for os in [Os::Android, Os::Windows, Os::Macos, Os::Linux] {
            assert!(
                !c.players_for(&p.id, os).is_empty(),
                "{} has no player on {os:?}",
                p.id
            );
        }
    }
}

#[test]
fn platforms_resolve_by_slug_and_alias_ignoring_case() {
    let c = Catalog::bundled().unwrap();
    for (slug, id) in [
        ("snes", "snes"),
        ("SNES", "snes"),
        ("sfc", "sfam"),
        ("megadrive", "genesis"),
        ("ps", "psx"),
        ("ps1", "psx"),
        ("ds", "nds"),
    ] {
        assert_eq!(c.platform(slug).map(|p| p.id.as_str()), Some(id), "{slug}");
    }
    assert!(c.platform("dreamcast").is_none());
}

#[test]
fn a_minimal_catalog_loads() {
    let c = catalog(&[
        ("emulators/emu.yaml", EMU),
        ("platforms/snes.yaml", PLATFORM),
    ])
    .unwrap();
    assert_eq!(c.platform("sfc2").unwrap().id, "snes");
    let emu = c.emulator("emu").unwrap();
    assert_eq!(emu.save_extension, "srm");
    assert_eq!(emu.origin, Origin::Override);
}

#[test]
fn unknown_keys_are_errors() {
    let p = problems(&[
        (
            "emulators/emu.yaml",
            &with_emu(("name: Emu", "name: Emu\ncolour: red")),
        ),
        ("platforms/snes.yaml", PLATFORM),
    ]);
    assert!(p.contains("unknown field `colour`"), "{p}");
    let p = problems(&[
        ("emulators/emu.yaml", EMU),
        (
            "platforms/snes.yaml",
            &with_platform(("core: one }", "core: one, os: linux }")),
        ),
    ]);
    assert!(p.contains("unknown field `os`"), "{p}");
    let p = problems(&[
        (
            "emulators/emu.yaml",
            &with_emu(("args:", "flatpakk: x\n  args:")),
        ),
        ("platforms/snes.yaml", PLATFORM),
    ]);
    assert!(p.contains("unknown field `flatpakk`"), "{p}");
}

#[test]
fn unknown_and_misplaced_placeholders_are_errors() {
    for (replace, needle) in [
        (
            ("{rom.path}", "{rom.paht}"),
            "unknown placeholder {rom.paht}",
        ),
        (
            ("{rom.path}", "{steam}"),
            "{steam} is not allowed in a launch field",
        ),
        (
            ("C:/Emu/emu.exe", "{rom.path}/emu.exe"),
            "{rom.path} is not allowed in an executable location",
        ),
        (("{rom.path}", "{rom.path"), "unclosed placeholder"),
        (
            ("{rom.path}", "{package}"),
            "{package} is only available on Android",
        ),
        (
            ("{rom.path}", "{display.index}"),
            "does not always have a value",
        ),
        (
            ("{rom.path}", "{session.overrides}"),
            "needs a session_overrides block",
        ),
    ] {
        let p = problems(&[
            ("emulators/emu.yaml", &with_emu(replace)),
            ("platforms/snes.yaml", PLATFORM),
        ]);
        assert!(p.contains(needle), "{replace:?}: {p}");
        assert!(p.starts_with("emulators/emu.yaml: "), "{p}");
    }
}

#[test]
fn players_must_name_known_emulators_and_cores() {
    for (replace, needle) in [
        (
            ("player: emu, core: one", "player: emux, core: one"),
            "unknown emulator emux",
        ),
        (("core: one", "core: three"), "emu has no core three"),
        (
            ("{ player: emu, core: one }", "{ player: emu }"),
            "emu needs a core",
        ),
    ] {
        let p = problems(&[
            ("emulators/emu.yaml", EMU),
            ("platforms/snes.yaml", &with_platform(replace)),
        ]);
        assert!(p.contains(needle), "{replace:?}: {p}");
    }
    let solo = with_emu(("save_label: core\nsave_profile: retroarch\ncores:\n  one: { name: One }\n  two: { name: Two }\n", "save_label: emulator\nsave_profile: none\nsave_extension: sav\n"))
        .replace("\"-L\", \"{core}\", ", "");
    let p = problems(&[
        ("emulators/emu.yaml", &solo),
        ("platforms/snes.yaml", PLATFORM),
    ]);
    assert!(p.contains("emu has no cores, but core one is given"), "{p}");
    let p = problems(&[
        ("emulators/emu.yaml", EMU),
        (
            "platforms/snes.yaml",
            &with_platform(("players:\n", "players:\n  - { player: emu, core: one }\n")),
        ),
    ]);
    assert!(p.contains("emu:one is listed twice"), "{p}");
}

#[test]
fn ids_aliases_and_bios_are_checked() {
    let p = problems(&[
        ("emulators/emu.yaml", EMU),
        ("platforms/snes2.yaml", PLATFORM),
    ]);
    assert!(
        p.contains("id snes does not match the file name snes2"),
        "{p}"
    );
    let other =
        "id: gb\nname: Game Boy\naliases: [sfc2]\nplayers:\n  - { player: emu, core: two }\n";
    let p = problems(&[
        ("emulators/emu.yaml", EMU),
        ("platforms/snes.yaml", PLATFORM),
        ("platforms/gb.yaml", other),
    ]);
    assert!(
        p.contains("alias sfc2 is already used by platforms/"),
        "{p}"
    );
    let p = problems(&[
        ("emulators/emu.yaml", EMU),
        (
            "platforms/snes.yaml",
            &with_platform(("aliases: [sfc2]", "aliases: [Bad Alias]")),
        ),
    ]);
    assert!(p.contains("alias \"Bad Alias\""), "{p}");
    let p = problems(&[
        ("emulators/emu.yaml", EMU),
        (
            "platforms/snes.yaml",
            &with_platform(("aliases: [sfc2]", "aliases: [snes, sfc2, sfc2]")),
        ),
    ]);
    assert!(p.contains("alias snes is the platform's own id"), "{p}");
    assert!(p.contains("alias sfc2 is listed twice"), "{p}");
    assert!(!p.contains("already used"), "{p}");
    let bios = "\nbios:\n  - { file: bios.bin, md5: NOTAHASH }\n  - { file: ../x.bin, md5: 0123456789abcdef0123456789abcdef }\n";
    let p = problems(&[
        ("emulators/emu.yaml", EMU),
        ("platforms/snes.yaml", &format!("{PLATFORM}{bios}")),
    ]);
    assert!(
        p.contains("bios[0]: md5 must be 32 lower-case hex digits"),
        "{p}"
    );
    assert!(p.contains("bios[1]: file must be a plain file name"), "{p}");
    let p = problems(&[
        ("emulators/emu.yaml", EMU),
        ("platforms/snes.yaml", PLATFORM),
        ("readme.yaml", "a: 1"),
    ]);
    assert!(
        p.contains("readme.yaml: catalog files belong in platforms/ or emulators/"),
        "{p}"
    );
}

#[test]
fn capabilities_are_checked() {
    for (replace, needle) in [
        (
            ("accepts_archives: true", "accepts_archives: per-core"),
            "cores.one: accepts_archives is required",
        ),
        (
            ("accepts_archives: true", "accepts_archives: maybe"),
            "must be true, false or per-core",
        ),
        (
            (
                "display_selection: { windows: none }",
                "display_selection: {}",
            ),
            "display_selection.windows is missing",
        ),
        (
            (
                "display_selection: { windows: none }",
                "display_selection: { windows: launch-display }",
            ),
            "launch-display is not possible on windows",
        ),
        (
            (
                "display_selection: { windows: none }",
                "display_selection: { windows: none, android: none }",
            ),
            "has no launch block",
        ),
        (
            (
                "display_selection: { windows: none }",
                "display_selection: { windows: config-option }",
            ),
            "no argument or session override uses {display.*}",
        ),
        (
            ("one: { name: One }", "one: { name: One, wants_m3u: true }"),
            "cores.one: wants_m3u is only allowed",
        ),
        (
            ("save_profile: retroarch", "save_profile: magic"),
            "save_profile \"magic\"",
        ),
        (
            (
                "capabilities:",
                "session_overrides: { format: retroarch-cfg, when: always, values: { video_monitor_index: \"{display.index}\" } }\ncapabilities:",
            ),
            "only has a value with `when: display`",
        ),
    ] {
        let p = problems(&[
            ("emulators/emu.yaml", &with_emu(replace)),
            ("platforms/snes.yaml", PLATFORM),
        ]);
        assert!(p.contains(needle), "{replace:?}: {p}");
    }
}

#[test]
fn android_blocks_are_checked() {
    let android = r#"
android:
  packages: [com.example.emu, "not a package"]
  activity: "{core}.Main"
  extras:
    ROM: "{rom.path}"
    BAD: { int: "x" }
    WHEN: { string: "{retroarch.config}", if: nope }
  flags: [new-task, sideways]
"#;
    let emu = with_emu(("capabilities:", &format!("{android}capabilities:"))).replace(
        "display_selection: { windows: none }",
        "display_selection: { windows: none, android: launch-display }",
    );
    let p = problems(&[
        ("emulators/emu.yaml", &emu),
        ("platforms/snes.yaml", PLATFORM),
    ]);
    for needle in [
        "\"not a package\" is not a package name",
        "android.activity: placeholder {core} is not allowed",
        "android.extras.BAD: int has the wrong type",
        "android.extras.WHEN.if: unknown placeholder nope",
        "unknown flag \"sideways\"",
    ] {
        assert!(p.contains(needle), "{needle}: {p}");
    }
}

#[test]
fn every_problem_is_reported_at_once() {
    let p = catalog(&[
        ("emulators/emu.yaml", &with_emu(("{rom.path}", "{nope}"))),
        (
            "platforms/snes.yaml",
            &with_platform(("core: one", "core: three")),
        ),
    ])
    .unwrap_err();
    assert_eq!(p.problems().len(), 2, "{p}");
    assert!(
        p.to_string()
            .starts_with("the emulator catalog is invalid:\n  - ")
    );
}

#[test]
fn custom_ids_are_reserved_for_overrides() {
    let custom = EMU.replace("id: emu", "id: custom.emu");
    let file = SourceFile {
        path: "emulators/custom.emu.yaml".into(),
        doc: serde_yaml_ng::from_str(&custom).unwrap(),
        origin: Origin::Bundled,
    };
    let err = Catalog::build(vec![file.clone()]).unwrap_err();
    assert!(
        err.to_string().contains("reserved for user players"),
        "{err}"
    );
    let ok = Catalog::build(vec![SourceFile {
        origin: Origin::Override,
        ..file
    }]);
    assert!(ok.is_ok(), "{:?}", ok.err());
}

#[test]
fn an_override_directory_replaces_and_adds_entries() {
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    // Replace the bundled SNES platform: bsnes first.
    write(
        "platforms/snes.yaml",
        "id: snes\nname: SNES (mine)\nplayers:\n  - { player: retroarch, core: bsnes }\n  - { player: custom.snes-emu }\n",
    );
    write(
        "emulators/custom.snes-emu.yaml",
        r#"
id: custom.snes-emu
name: My SNES emulator
save_label: emulator
save_profile: none
save_extension: srm
linux:
  executables: ["{home}/bin/snes-emu"]
  args: ["--fullscreen", "{rom.path}"]
capabilities:
  accepts_archives: false
  wants_m3u: false
  display_selection: { linux: none }
"#,
    );
    write("emulators/notes.txt", "ignored");
    let c = Catalog::load(Some(dir.path())).unwrap();
    let snes = c.platform("snes").unwrap();
    assert_eq!(snes.name, "SNES (mine)");
    assert_eq!(
        snes.players
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        ["retroarch:bsnes", "custom.snes-emu"]
    );
    assert_eq!(
        c.emulator("custom.snes-emu").unwrap().origin,
        Origin::Override
    );
    assert_eq!(c.emulator("retroarch").unwrap().origin, Origin::Bundled);
    // The rest of the bundled catalog is still there.
    assert!(c.platform("psx").is_some());
    assert_eq!(c.players_for("snes", Os::Android).len(), 1);

    // A broken override is reported against its file.
    write(
        "platforms/gba.yaml",
        "id: gba\nname: GBA\nplayers: [{ player: nope }]\n",
    );
    let err = Catalog::load(Some(dir.path())).unwrap_err();
    assert!(
        err.to_string()
            .contains("platforms/gba.yaml: players[0]: unknown emulator nope"),
        "{err}"
    );
    write("platforms/gba.yaml", "id: gba\n  bad: [yaml");
    assert!(
        Catalog::load(Some(dir.path()))
            .unwrap_err()
            .to_string()
            .contains("not valid YAML")
    );

    // A missing override directory is just the bundled catalog.
    assert!(Catalog::load(Some(Path::new("/nonexistent/rommdeck-catalog"))).is_ok());
}
