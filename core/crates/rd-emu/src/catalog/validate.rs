//! Turns parsed catalog files into the validated model, collecting every problem.

use std::collections::{BTreeMap, HashMap, HashSet};

use rd_model::Os;
use serde_json::Value;

use super::raw::{
    RawAndroid, RawCapabilities, RawDefaultDirs, RawDesktop, RawEmulator, RawPlatform,
    RawSessionOverrides,
};
use super::{
    AndroidSpec, Arg, BiosFile, CUSTOM_PREFIX, Capabilities, Catalog, Core, DefaultDirs,
    DesktopSpec, DisplaySelection, Emulator, Extra, ExtraValue, Flag, Origin, OverrideFormat,
    OverrideWhen, Platform, Problem, SaveLabel, SaveProfile, SessionOverrides, SourceFile,
};
use crate::player::PlayerRef;
use crate::template::{Context, Placeholder, Template};

/// Android intent flags the launcher understands.
pub(crate) const ANDROID_FLAGS: &[&str] = &[
    "new-task",
    "clear-task",
    "clear-top",
    "no-history",
    "grant-read-uri",
];

const DESKTOP_OSES: [(Os, &str); 3] = [
    (Os::Windows, "windows"),
    (Os::Macos, "macos"),
    (Os::Linux, "linux"),
];

/// Problems for one file.
struct Report<'a> {
    file: String,
    out: &'a mut Vec<Problem>,
}

impl Report<'_> {
    fn add(&mut self, message: impl Into<String>) {
        self.out.push(Problem {
            file: self.file.clone(),
            message: message.into(),
        });
    }

    fn template(&mut self, field: &str, source: &str, context: Context) -> Option<Template> {
        match Template::parse(source, context) {
            Ok(t) => Some(t),
            Err(e) => {
                self.add(format!("{field}: {e}"));
                None
            }
        }
    }

    fn templates(&mut self, field: &str, sources: &[String], context: Context) -> Vec<Template> {
        sources
            .iter()
            .enumerate()
            .filter_map(|(i, s)| self.template(&format!("{field}[{i}]"), s, context))
            .collect()
    }
}

fn is_slug(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
}

/// Aliases follow folder names, which may also contain `+` and `.` (`msx2+`).
fn is_alias(s: &str) -> bool {
    is_slug(s.trim_end_matches(['+', '.']))
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_+.".contains(c))
}

fn is_core_id(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_package(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            let mut c = p.chars();
            c.next().is_some_and(|c| c.is_ascii_alphabetic())
                && c.all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

fn file_stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

fn check_id(report: &mut Report<'_>, id: &str, path: &str, origin: Origin) {
    let bare = match id.strip_prefix(CUSTOM_PREFIX) {
        Some(bare) => {
            if origin == Origin::Bundled {
                report.add(format!(
                    "id {id}: the {CUSTOM_PREFIX} prefix is reserved for user players"
                ));
            }
            bare
        }
        None => id,
    };
    if !is_slug(bare) {
        report.add(format!(
            "id {id:?} must be lower-case letters, digits, '-' and '_'"
        ));
    }
    let stem = file_stem(path);
    if stem != id {
        report.add(format!("id {id} does not match the file name {stem}"));
    }
}

pub(super) fn build(files: Vec<SourceFile>) -> Result<Catalog, Vec<Problem>> {
    let mut problems = Vec::new();
    // id → (entry, file, origin)
    let mut platforms: BTreeMap<String, (RawPlatform, String, Origin)> = BTreeMap::new();
    let mut emulators: BTreeMap<String, (Emulator, String)> = BTreeMap::new();

    for file in files {
        let mut report = Report {
            file: file.path.clone(),
            out: &mut problems,
        };
        let kind = file.path.split('/').next().unwrap_or_default();
        match kind {
            "platforms" => {
                let raw: RawPlatform = match serde_json::from_value(file.doc) {
                    Ok(raw) => raw,
                    Err(e) => {
                        report.add(e.to_string());
                        continue;
                    }
                };
                check_id(&mut report, &raw.id, &file.path, file.origin);
                if let Some((_, other, other_origin)) = platforms.get(&raw.id)
                    && *other_origin == file.origin
                {
                    report.add(format!("platform {} is also defined in {other}", raw.id));
                    continue;
                }
                platforms.insert(raw.id.clone(), (raw, file.path, file.origin));
            }
            "emulators" => {
                let raw: RawEmulator = match serde_json::from_value(file.doc) {
                    Ok(raw) => raw,
                    Err(e) => {
                        report.add(e.to_string());
                        continue;
                    }
                };
                check_id(&mut report, &raw.id, &file.path, file.origin);
                if raw.id.contains(':') {
                    report.add("an emulator id cannot contain ':'");
                }
                let id = raw.id.clone();
                if let Some((other, other_file)) = emulators.get(&id)
                    && other.origin == file.origin
                {
                    report.add(format!("emulator {id} is also defined in {other_file}"));
                    continue;
                }
                if let Some(emulator) = emulator(raw, file.origin, &mut report) {
                    emulators.insert(id, (emulator, file.path));
                }
            }
            _ => report.add("catalog files belong in platforms/ or emulators/"),
        }
    }

    // Platforms, checked against the final set of emulators.
    let mut slugs: HashMap<String, usize> = HashMap::new();
    let mut slug_owner: HashMap<String, String> = HashMap::new();
    let mut out_platforms = Vec::new();
    for (id, (_, path, _)) in &platforms {
        slug_owner.insert(id.clone(), path.clone());
    }
    for (id, (raw, path, _)) in platforms {
        let mut report = Report {
            file: path.clone(),
            out: &mut problems,
        };
        let platform = platform(raw, &emulators, &mut report);
        for alias in &platform.aliases {
            match slug_owner.get(alias) {
                // Its own id or a repeat in the same file: reported by `platform`.
                Some(owner) if *owner == path => {}
                Some(owner) => report.add(format!("alias {alias} is already used by {owner}")),
                None => {
                    slug_owner.insert(alias.clone(), path.clone());
                }
            }
        }
        let index = out_platforms.len();
        slugs.insert(id, index);
        for alias in &platform.aliases {
            slugs.entry(alias.clone()).or_insert(index);
        }
        out_platforms.push(platform);
    }

    if !problems.is_empty() {
        return Err(problems);
    }
    let out_emulators: Vec<Emulator> = emulators.into_values().map(|(e, _)| e).collect();
    let emulator_index = out_emulators
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.clone(), i))
        .collect();
    Ok(Catalog {
        platforms: out_platforms,
        emulators: out_emulators,
        slugs,
        emulator_index,
    })
}

fn platform(
    raw: RawPlatform,
    emulators: &BTreeMap<String, (Emulator, String)>,
    report: &mut Report<'_>,
) -> Platform {
    if raw.name.trim().is_empty() {
        report.add("name is empty");
    }
    let mut seen = HashSet::new();
    for alias in &raw.aliases {
        if !is_alias(alias) {
            report.add(format!(
                "alias {alias:?} must be lower-case letters, digits, '-', '_', '+' and '.'"
            ));
        }
        if alias == &raw.id {
            report.add(format!("alias {alias} is the platform's own id"));
        } else if !seen.insert(alias.as_str()) {
            report.add(format!("alias {alias} is listed twice"));
        }
    }
    if raw.players.is_empty() {
        report.add("players is empty");
    }
    let mut players = Vec::new();
    for (i, entry) in raw.players.iter().enumerate() {
        let player = PlayerRef {
            emulator: entry.player.clone(),
            core: entry.core.clone(),
        };
        match emulators.get(&entry.player) {
            None => report.add(format!("players[{i}]: unknown emulator {}", entry.player)),
            Some((emulator, _)) => match (&entry.core, emulator.has_cores()) {
                (Some(core), true) if emulator.core(core).is_none() => {
                    report.add(format!("players[{i}]: {} has no core {core}", emulator.id))
                }
                (None, true) => report.add(format!("players[{i}]: {} needs a core", emulator.id)),
                (Some(core), false) => report.add(format!(
                    "players[{i}]: {} has no cores, but core {core} is given",
                    emulator.id
                )),
                _ => {}
            },
        }
        if players.contains(&player) {
            report.add(format!("players[{i}]: {player} is listed twice"));
        }
        players.push(player);
    }
    let mut bios = Vec::new();
    let mut bios_names = HashSet::new();
    for (i, b) in raw.bios.into_iter().enumerate() {
        if b.file.is_empty() || b.file.contains(['/', '\\']) {
            report.add(format!("bios[{i}]: file must be a plain file name"));
        }
        if b.md5.len() != 32 || !b.md5.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
            report.add(format!("bios[{i}]: md5 must be 32 lower-case hex digits"));
        }
        if !bios_names.insert(b.file.clone()) {
            report.add(format!("bios[{i}]: {} is listed twice", b.file));
        }
        bios.push(BiosFile {
            file: b.file,
            md5: b.md5,
            required: b.required,
            description: b.description,
        });
    }
    Platform {
        id: raw.id,
        name: raw.name,
        aliases: raw.aliases,
        multi_disc: raw.multi_disc,
        players,
        bios,
    }
}

fn emulator(raw: RawEmulator, origin: Origin, report: &mut Report<'_>) -> Option<Emulator> {
    if raw.name.trim().is_empty() {
        report.add("name is empty");
    }
    let save_label = match raw.save_label.as_str() {
        "core" => SaveLabel::Core,
        "emulator" => SaveLabel::Emulator,
        other => {
            report.add(format!(
                "save_label {other:?} must be \"core\" or \"emulator\""
            ));
            SaveLabel::Emulator
        }
    };
    let save_profile = match raw.save_profile.as_str() {
        "retroarch" => SaveProfile::RetroArch,
        "none" => SaveProfile::None,
        other => {
            report.add(format!(
                "save_profile {other:?} must be \"retroarch\" or \"none\""
            ));
            SaveProfile::None
        }
    };
    let save_extension = match (&raw.save_extension, save_profile) {
        (Some(ext), _) => {
            if ext.is_empty()
                || !ext
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            {
                report.add("save_extension must be lower-case letters and digits, without the dot");
            }
            ext.clone()
        }
        (None, SaveProfile::RetroArch) => "srm".to_owned(),
        (None, SaveProfile::None) => {
            report.add("save_extension is required when save_profile is none");
            String::new()
        }
    };
    let has_cores = !raw.cores.is_empty();
    if save_label == SaveLabel::Core && !has_cores {
        report.add("save_label core needs a cores table");
    }
    if save_profile == SaveProfile::RetroArch && !has_cores {
        report.add("save_profile retroarch needs a cores table");
    }

    let capabilities = capabilities(&raw.capabilities, has_cores, report);
    let mut cores = BTreeMap::new();
    for (id, core) in raw.cores {
        if !is_core_id(&id) {
            report.add(format!(
                "cores.{id}: a core id is lower-case letters, digits and '_'"
            ));
        }
        if core.name.trim().is_empty() {
            report.add(format!("cores.{id}: name is empty"));
        }
        for (field, value, flag) in [
            (
                "accepts_archives",
                core.accepts_archives,
                capabilities.accepts_archives,
            ),
            ("wants_m3u", core.wants_m3u, capabilities.wants_m3u),
        ] {
            match (value, flag) {
                (None, Flag::PerCore) => report.add(format!(
                    "cores.{id}: {field} is required because capabilities.{field} is per-core"
                )),
                (Some(_), Flag::Yes | Flag::No) => report.add(format!(
                    "cores.{id}: {field} is only allowed when capabilities.{field} is per-core"
                )),
                _ => {}
            }
        }
        cores.insert(
            id.clone(),
            Core {
                id,
                name: core.name,
                accepts_archives: core.accepts_archives,
                wants_m3u: core.wants_m3u,
            },
        );
    }

    let session_overrides = raw
        .session_overrides
        .as_ref()
        .map(|s| session_overrides(s, report));
    let android = raw.android.as_ref().map(|a| android(a, report));
    let mut desktops = Vec::new();
    for (os, name, spec) in [
        (Os::Windows, "windows", &raw.windows),
        (Os::Macos, "macos", &raw.macos),
        (Os::Linux, "linux", &raw.linux),
    ] {
        desktops.push(spec.as_ref().map(|d| desktop(os, name, d, report)));
    }
    let [windows, macos, linux]: [Option<DesktopSpec>; 3] =
        desktops.try_into().expect("three desktop OSes");

    // Display selection must cover exactly the OS blocks present.
    let present: Vec<(Os, &str)> = std::iter::once((Os::Android, "android"))
        .filter(|_| android.is_some())
        .chain(
            DESKTOP_OSES
                .into_iter()
                .zip([&windows, &macos, &linux])
                .filter(|(_, spec)| spec.is_some())
                .map(|(os, _)| os),
        )
        .collect();
    if present.is_empty() {
        report.add("at least one of android, windows, macos or linux is required");
    }
    for (os, name) in &present {
        if !capabilities.display_selection.iter().any(|(o, _)| o == os) {
            report.add(format!("capabilities.display_selection.{name} is missing"));
        }
    }
    for (os, _) in &capabilities.display_selection {
        if !present.iter().any(|(o, _)| o == os) {
            report.add(format!(
                "capabilities.display_selection names {os:?}, which has no launch block"
            ));
        }
    }

    // Placeholders that need something else in the entry.
    let mut used: Vec<(String, &Template)> = Vec::new();
    if let Some(a) = &android {
        for t in a
            .data
            .iter()
            .chain(a.activity.iter())
            .chain(a.action.iter())
        {
            used.push(("android".into(), t));
        }
        for extra in &a.extras {
            match &extra.value {
                ExtraValue::String(t) => used.push(("android".into(), t)),
                ExtraValue::StringArray(ts) => {
                    used.extend(ts.iter().map(|t| ("android".to_owned(), t)));
                }
                _ => {}
            }
        }
    }
    for ((_, name), spec) in DESKTOP_OSES.iter().zip([&windows, &macos, &linux]) {
        if let Some(d) = spec {
            used.extend(launch_templates(d).map(|t| ((*name).to_owned(), t)));
        }
    }
    for (block, t) in &used {
        for p in t.placeholders() {
            match p {
                Placeholder::Core if !has_cores => {
                    report.add(format!("{block}: {p} needs a cores table"));
                }
                Placeholder::Package if block != "android" => {
                    report.add(format!("{block}: {p} is only available on Android"));
                }
                Placeholder::SessionOverrides if session_overrides.is_none() => {
                    report.add(format!("{block}: {p} needs a session_overrides block"));
                }
                Placeholder::DisplayIndex | Placeholder::DisplayX | Placeholder::DisplayY
                    if block == "android" =>
                {
                    report.add(format!("{block}: {p} is only available on desktop"));
                }
                _ => {}
            }
        }
    }
    // Templates outside an `if` group must always resolve: a display-only override
    // file, or a display position, only exists for some launches.
    for ((os, name), spec) in DESKTOP_OSES.iter().zip([&windows, &macos, &linux]) {
        let Some(d) = spec else { continue };
        let display_only = session_overrides
            .as_ref()
            .is_some_and(|s| s.when == OverrideWhen::Display);
        for arg in &d.args {
            if let Arg::Plain(t) = arg {
                for p in t.placeholders() {
                    let conditional = matches!(
                        p,
                        Placeholder::DisplayIndex | Placeholder::DisplayX | Placeholder::DisplayY
                    ) || (*p == Placeholder::SessionOverrides && display_only)
                        || *p == Placeholder::RomM3u;
                    if conditional {
                        report.add(format!(
                            "{name}.args: {p} does not always have a value; put it in an `if: {}` group",
                            p.name()
                        ));
                    }
                }
            }
        }
        if capabilities
            .display_selection
            .iter()
            .any(|(o, d)| o == os && *d == DisplaySelection::ConfigOption)
            && !uses_display(d, session_overrides.as_ref())
        {
            report.add(format!(
                "{name}: display_selection is config-option but no argument or session override uses {{display.*}}"
            ));
        }
    }
    if let Some(a) = &android {
        if a.packages.is_empty() {
            report.add("android.packages is empty");
        }
        if a.extras
            .iter()
            .filter_map(|e| e.condition.as_ref())
            .any(|p| !Context::Launch.allows(p))
        {
            report.add("android.extras: an `if` names a placeholder that launches never have");
        }
    }

    Some(Emulator {
        id: raw.id,
        name: raw.name,
        homepage: raw.homepage,
        save_label,
        save_profile,
        save_extension,
        cores,
        android,
        windows,
        macos,
        linux,
        session_overrides,
        capabilities,
        origin,
    })
}

fn launch_templates(d: &DesktopSpec) -> impl Iterator<Item = &Template> {
    d.args
        .iter()
        .flat_map(|a| match a {
            Arg::Plain(t) => std::slice::from_ref(t).iter(),
            Arg::Group { args, .. } => args.iter(),
        })
        .chain(d.cwd.iter())
        .chain(d.env.iter().map(|(_, t)| t))
}

fn is_display(p: &Placeholder) -> bool {
    matches!(
        p,
        Placeholder::DisplayIndex | Placeholder::DisplayX | Placeholder::DisplayY
    )
}

fn uses_display(d: &DesktopSpec, overrides: Option<&SessionOverrides>) -> bool {
    let mut direct = launch_templates(d).flat_map(|t| t.placeholders());
    let in_args = direct.any(is_display);
    let via_overrides = launch_templates(d)
        .flat_map(|t| t.placeholders())
        .any(|p| *p == Placeholder::SessionOverrides)
        && overrides.is_some_and(|s| {
            s.values
                .iter()
                .flat_map(|(_, t)| t.placeholders())
                .any(is_display)
        });
    in_args || via_overrides
}

fn flag(field: &str, value: &Value, has_cores: bool, report: &mut Report<'_>) -> Flag {
    match value {
        Value::Bool(true) => Flag::Yes,
        Value::Bool(false) => Flag::No,
        Value::String(s) if s == "per-core" => {
            if !has_cores {
                report.add(format!(
                    "capabilities.{field}: per-core needs a cores table"
                ));
            }
            Flag::PerCore
        }
        other => {
            report.add(format!(
                "capabilities.{field} must be true, false or per-core, not {other}"
            ));
            Flag::No
        }
    }
}

fn capabilities(raw: &RawCapabilities, has_cores: bool, report: &mut Report<'_>) -> Capabilities {
    let accepts_archives = flag("accepts_archives", &raw.accepts_archives, has_cores, report);
    let wants_m3u = flag("wants_m3u", &raw.wants_m3u, has_cores, report);
    let mut display_selection = Vec::new();
    for (os_name, value) in &raw.display_selection {
        let os = match os_name.as_str() {
            "android" => Os::Android,
            "windows" => Os::Windows,
            "macos" => Os::Macos,
            "linux" => Os::Linux,
            other => {
                report.add(format!(
                    "capabilities.display_selection: unknown OS {other:?}"
                ));
                continue;
            }
        };
        let selection = match value.as_str() {
            "config-option" => DisplaySelection::ConfigOption,
            "window-move" => DisplaySelection::WindowMove,
            "launch-display" => DisplaySelection::LaunchDisplay,
            "none" => DisplaySelection::None,
            other => {
                report.add(format!(
                    "capabilities.display_selection.{os_name}: {other:?} must be config-option, window-move, launch-display or none"
                ));
                continue;
            }
        };
        let fits = match selection {
            DisplaySelection::LaunchDisplay => os == Os::Android,
            DisplaySelection::ConfigOption | DisplaySelection::WindowMove => os != Os::Android,
            DisplaySelection::None => true,
        };
        if !fits {
            report.add(format!(
                "capabilities.display_selection.{os_name}: {} is not possible on {os_name}",
                selection.as_str()
            ));
        }
        display_selection.push((os, selection));
    }
    Capabilities {
        accepts_archives,
        wants_m3u,
        display_selection,
        draws_both_screens: raw.draws_both_screens,
        movable_while_running: raw.movable_while_running,
        resumes: raw.resumes,
    }
}

fn default_dirs(
    prefix: &str,
    raw: Option<&RawDefaultDirs>,
    report: &mut Report<'_>,
) -> DefaultDirs {
    let Some(raw) = raw else {
        return DefaultDirs::default();
    };
    DefaultDirs {
        saves: raw.saves.as_deref().and_then(|s| {
            report.template(
                &format!("{prefix}.default_dirs.saves"),
                s,
                Context::Location,
            )
        }),
        states: raw.states.as_deref().and_then(|s| {
            report.template(
                &format!("{prefix}.default_dirs.states"),
                s,
                Context::Location,
            )
        }),
    }
}

fn android(raw: &RawAndroid, report: &mut Report<'_>) -> AndroidSpec {
    let mut seen = HashSet::new();
    for p in &raw.packages {
        if !is_package(p) {
            report.add(format!("android.packages: {p:?} is not a package name"));
        }
        if !seen.insert(p) {
            report.add(format!("android.packages: {p} is listed twice"));
        }
    }
    for f in &raw.flags {
        if !ANDROID_FLAGS.contains(&f.as_str()) {
            report.add(format!(
                "android.flags: unknown flag {f:?} (known: {})",
                ANDROID_FLAGS.join(", ")
            ));
        }
    }
    if let Some(m) = &raw.mime_type
        && (m.split('/').count() != 2 || m.contains(char::is_whitespace))
    {
        report.add(format!("android.mime_type {m:?} is not a MIME type"));
    }
    if raw.activity.is_none() && raw.action.is_none() {
        report.add("android needs an activity or an action");
    }
    let mut extras = Vec::new();
    for (key, value) in &raw.extras {
        if key.is_empty() {
            report.add("android.extras: empty key");
        }
        if let Some(extra) = extra(key, value, report) {
            extras.push(extra);
        }
    }
    AndroidSpec {
        packages: raw.packages.clone(),
        activity: raw
            .activity
            .as_deref()
            .and_then(|s| report.template("android.activity", s, Context::Component)),
        action: raw
            .action
            .as_deref()
            .and_then(|s| report.template("android.action", s, Context::Component)),
        data: raw
            .data
            .as_deref()
            .and_then(|s| report.template("android.data", s, Context::Launch)),
        mime_type: raw.mime_type.clone(),
        extras,
        flags: raw.flags.clone(),
        config_files: report.templates(
            "android.config_files",
            &raw.config_files,
            Context::Location,
        ),
        default_dirs: default_dirs("android", raw.default_dirs.as_ref(), report),
    }
}

fn condition(field: &str, value: Option<&Value>, report: &mut Report<'_>) -> Option<Placeholder> {
    let value = value?;
    let Some(name) = value.as_str() else {
        report.add(format!("{field}.if must be a placeholder name"));
        return None;
    };
    let name = name.trim_start_matches('{').trim_end_matches('}');
    match Placeholder::parse(name) {
        Some(p) if Context::Launch.allows(&p) => Some(p),
        _ => {
            report.add(format!("{field}.if: unknown placeholder {name}"));
            None
        }
    }
}

fn extra(key: &str, value: &Value, report: &mut Report<'_>) -> Option<Extra> {
    let field = format!("android.extras.{key}");
    let shape =
        "a string, or a map with one of string, bool, int, long, string_array and an optional if";
    match value {
        Value::String(s) => Some(Extra {
            key: key.to_owned(),
            value: ExtraValue::String(report.template(&field, s, Context::Launch)?),
            condition: None,
        }),
        Value::Object(map) => {
            let unknown: Vec<&String> = map
                .keys()
                .filter(|k| {
                    !["string", "bool", "int", "long", "string_array", "if"].contains(&k.as_str())
                })
                .collect();
            let typed: Vec<(&String, &Value)> = map.iter().filter(|(k, _)| *k != "if").collect();
            if !unknown.is_empty() || typed.len() != 1 {
                report.add(format!("{field} must be {shape}"));
                return None;
            }
            let (kind, v) = typed[0];
            let value = match (kind.as_str(), v) {
                ("string", Value::String(s)) => {
                    ExtraValue::String(report.template(&field, s, Context::Launch)?)
                }
                ("bool", Value::Bool(b)) => ExtraValue::Bool(*b),
                ("int", Value::Number(n))
                    if n.as_i64().and_then(|n| i32::try_from(n).ok()).is_some() =>
                {
                    ExtraValue::Int(n.as_i64().and_then(|n| i32::try_from(n).ok())?)
                }
                ("long", Value::Number(n)) if n.as_i64().is_some() => ExtraValue::Long(n.as_i64()?),
                ("string_array", Value::Array(items)) if items.iter().all(Value::is_string) => {
                    let sources: Vec<String> = items
                        .iter()
                        .filter_map(|i| i.as_str().map(str::to_owned))
                        .collect();
                    ExtraValue::StringArray(report.templates(&field, &sources, Context::Launch))
                }
                _ => {
                    report.add(format!("{field}: {kind} has the wrong type of value"));
                    return None;
                }
            };
            Some(Extra {
                key: key.to_owned(),
                value,
                condition: condition(&field, map.get("if"), report),
            })
        }
        _ => {
            report.add(format!("{field} must be {shape}"));
            None
        }
    }
}

fn desktop(os: Os, name: &str, raw: &RawDesktop, report: &mut Report<'_>) -> DesktopSpec {
    if raw.executables.is_empty() && raw.path_names.is_empty() && raw.flatpak.is_none() {
        report.add(format!(
            "{name} needs executables, path_names or flatpak to find the emulator"
        ));
    }
    for n in &raw.path_names {
        if n.is_empty() || n.contains(['/', '\\']) {
            report.add(format!("{name}.path_names: {n:?} must be a bare file name"));
        }
    }
    if let Some(app) = &raw.flatpak {
        if os != Os::Linux {
            report.add(format!("{name}.flatpak is only for linux"));
        }
        if app.split('.').count() < 3 || !is_package(app.replace('-', "_").as_str()) {
            report.add(format!(
                "{name}.flatpak: {app:?} is not a Flatpak application id"
            ));
        }
    }
    let mut args = Vec::new();
    for (i, value) in raw.args.iter().enumerate() {
        let field = format!("{name}.args[{i}]");
        match value {
            Value::String(s) => {
                if let Some(t) = report.template(&field, s, Context::Launch) {
                    args.push(Arg::Plain(t));
                }
            }
            Value::Object(map) => {
                let keys_ok = map.len() == 2 && map.contains_key("if") && map.contains_key("then");
                let then = map.get("then").and_then(Value::as_array);
                match (keys_ok, then) {
                    (true, Some(items)) if !items.is_empty() && items.iter().all(Value::is_string) => {
                        let Some(condition) = condition(&field, map.get("if"), report) else {
                            continue;
                        };
                        let sources: Vec<String> = items
                            .iter()
                            .filter_map(|i| i.as_str().map(str::to_owned))
                            .collect();
                        args.push(Arg::Group {
                            condition,
                            args: report.templates(&format!("{field}.then"), &sources, Context::Launch),
                        });
                    }
                    _ => report.add(format!(
                        "{field} must be a string, or a map with `if` (a placeholder) and `then` (a non-empty list of strings)"
                    )),
                }
            }
            _ => report.add(format!("{field} must be a string or an `if`/`then` map")),
        }
    }
    let mut env = Vec::new();
    for (key, value) in &raw.env {
        if key.is_empty() || key.contains('=') {
            report.add(format!("{name}.env: {key:?} is not a variable name"));
        }
        if let Some(t) = report.template(&format!("{name}.env.{key}"), value, Context::Launch) {
            env.push((key.clone(), t));
        }
    }
    DesktopSpec {
        executables: report.templates(
            &format!("{name}.executables"),
            &raw.executables,
            Context::Detect,
        ),
        path_names: raw.path_names.clone(),
        flatpak: raw.flatpak.clone(),
        args,
        cwd: raw
            .cwd
            .as_deref()
            .and_then(|s| report.template(&format!("{name}.cwd"), s, Context::Launch)),
        env,
        config_files: report.templates(
            &format!("{name}.config_files"),
            &raw.config_files,
            Context::Location,
        ),
        cores_dirs: report.templates(
            &format!("{name}.cores_dirs"),
            &raw.cores_dirs,
            Context::Location,
        ),
        default_dirs: default_dirs(name, raw.default_dirs.as_ref(), report),
    }
}

fn session_overrides(raw: &RawSessionOverrides, report: &mut Report<'_>) -> SessionOverrides {
    let format = match raw.format.as_str() {
        "retroarch-cfg" => OverrideFormat::RetroArchCfg,
        other => {
            report.add(format!(
                "session_overrides.format {other:?} must be retroarch-cfg"
            ));
            OverrideFormat::RetroArchCfg
        }
    };
    let when = match raw.when.as_str() {
        "display" => OverrideWhen::Display,
        "always" => OverrideWhen::Always,
        other => {
            report.add(format!(
                "session_overrides.when {other:?} must be display or always"
            ));
            OverrideWhen::Always
        }
    };
    if raw.values.is_empty() {
        report.add("session_overrides.values is empty");
    }
    let mut values = Vec::new();
    for (key, value) in &raw.values {
        if !is_core_id(key) {
            report.add(format!(
                "session_overrides.values: {key:?} is not a config key"
            ));
        }
        if let Some(t) = report.template(
            &format!("session_overrides.values.{key}"),
            value,
            Context::SessionValue,
        ) {
            if when == OverrideWhen::Always && t.placeholders().any(is_display) {
                report.add(format!(
                    "session_overrides.values.{key}: {{display.*}} only has a value with `when: display`"
                ));
            }
            values.push((key.clone(), t));
        }
    }
    SessionOverrides {
        format,
        when,
        values,
    }
}
