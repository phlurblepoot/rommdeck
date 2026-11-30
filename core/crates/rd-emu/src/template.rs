//! Placeholder templates used in the catalog (design 04 §4.2), such as
//! `"{retroarch.cores}/{core}_libretro.dll"`.
//!
//! A template is parsed once, when the catalog is validated, so an unknown
//! placeholder, or one that is not allowed in that field, is a catalog error
//! rather than a launch-time surprise. `{{` and `}}` stand for literal braces.

use std::fmt;

/// A `{name}` in a template.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Placeholder {
    /// `{rom.path}`: the absolute path of the file the emulator opens (the `.m3u`
    /// when the player wants one).
    RomPath,
    /// `{rom.uri}`: the same file as a `rommdeck-file://<absolute path>` URI. The
    /// Android launcher turns it into a content URI from RommDeck's FileProvider.
    RomUri,
    /// `{rom.dir}`: the folder holding that file.
    RomDir,
    /// `{rom.stem}`: its file name without the extension.
    RomStem,
    /// `{rom.m3u}`: the game's `.m3u` playlist (only for multi-disc games).
    RomM3u,
    /// `{package}`: the installed Android package.
    Package,
    /// `{core}`: the libretro core id.
    Core,
    /// `{retroarch.config}`: the player's `retroarch.cfg`.
    RetroarchConfig,
    /// `{retroarch.cores}`: the folder holding RetroArch's cores.
    RetroarchCores,
    /// `{bios.dir}`: the player's BIOS folder (RetroArch's `system_directory`).
    BiosDir,
    /// `{steam}`: a Steam library folder (detection only).
    Steam,
    /// `{session.overrides}`: the per-session override file RommDeck writes.
    SessionOverrides,
    /// `{display.index}`: the target monitor's 1-based number in the OS's order
    /// (RetroArch's `video_monitor_index`).
    DisplayIndex,
    /// `{display.x}`: the target monitor's left edge in virtual-screen coordinates.
    DisplayX,
    /// `{display.y}`: the target monitor's top edge.
    DisplayY,
    /// `{home}`: the user's home folder.
    Home,
    /// `{install.dir}`: the folder holding the detected executable.
    InstallDir,
    /// `{xdg.config}`: `$XDG_CONFIG_HOME` or `~/.config`; for a Flatpak player, its
    /// own `~/.var/app/<id>/config`.
    XdgConfig,
    /// `{xdg.data}`: `$XDG_DATA_HOME` or `~/.local/share`; for a Flatpak player,
    /// `~/.var/app/<id>/data`.
    XdgData,
    /// `{storage.primary}`: Android's primary shared storage (`/storage/emulated/0`).
    StoragePrimary,
    /// `{env.NAME}`: an environment variable (case-insensitive on Windows).
    Env(String),
}

impl Placeholder {
    /// Every placeholder without a parameter, for documentation and tests.
    pub const SIMPLE: &'static [Placeholder] = &[
        Self::RomPath,
        Self::RomUri,
        Self::RomDir,
        Self::RomStem,
        Self::RomM3u,
        Self::Package,
        Self::Core,
        Self::RetroarchConfig,
        Self::RetroarchCores,
        Self::BiosDir,
        Self::Steam,
        Self::SessionOverrides,
        Self::DisplayIndex,
        Self::DisplayX,
        Self::DisplayY,
        Self::Home,
        Self::InstallDir,
        Self::XdgConfig,
        Self::XdgData,
        Self::StoragePrimary,
    ];

    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "rom.path" => Self::RomPath,
            "rom.uri" => Self::RomUri,
            "rom.dir" => Self::RomDir,
            "rom.stem" => Self::RomStem,
            "rom.m3u" => Self::RomM3u,
            "package" => Self::Package,
            "core" => Self::Core,
            "retroarch.config" => Self::RetroarchConfig,
            "retroarch.cores" => Self::RetroarchCores,
            "bios.dir" => Self::BiosDir,
            "steam" => Self::Steam,
            "session.overrides" => Self::SessionOverrides,
            "display.index" => Self::DisplayIndex,
            "display.x" => Self::DisplayX,
            "display.y" => Self::DisplayY,
            "home" => Self::Home,
            "install.dir" => Self::InstallDir,
            "xdg.config" => Self::XdgConfig,
            "xdg.data" => Self::XdgData,
            "storage.primary" => Self::StoragePrimary,
            _ => {
                let var = name.strip_prefix("env.")?;
                let valid = var
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                    && var
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '(' | ')'));
                return valid.then(|| Self::Env(var.to_owned()));
            }
        })
    }

    pub fn name(&self) -> String {
        match self {
            Self::RomPath => "rom.path".into(),
            Self::RomUri => "rom.uri".into(),
            Self::RomDir => "rom.dir".into(),
            Self::RomStem => "rom.stem".into(),
            Self::RomM3u => "rom.m3u".into(),
            Self::Package => "package".into(),
            Self::Core => "core".into(),
            Self::RetroarchConfig => "retroarch.config".into(),
            Self::RetroarchCores => "retroarch.cores".into(),
            Self::BiosDir => "bios.dir".into(),
            Self::Steam => "steam".into(),
            Self::SessionOverrides => "session.overrides".into(),
            Self::DisplayIndex => "display.index".into(),
            Self::DisplayX => "display.x".into(),
            Self::DisplayY => "display.y".into(),
            Self::Home => "home".into(),
            Self::InstallDir => "install.dir".into(),
            Self::XdgConfig => "xdg.config".into(),
            Self::XdgData => "xdg.data".into(),
            Self::StoragePrimary => "storage.primary".into(),
            Self::Env(var) => format!("env.{var}"),
        }
    }
}

impl fmt::Display for Placeholder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{{}}}", self.name())
    }
}

/// Which catalog fields a template appears in decides which placeholders it may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    /// Desktop `args`, `cwd`, `env`; Android `data` and `extras`.
    Launch,
    /// Values written to the per-session override file.
    SessionValue,
    /// Desktop `executables`: where to look for an install.
    Detect,
    /// `config_files`, `cores_dirs` and `default_dirs`: files and folders of an install.
    Location,
    /// Android `activity` and `action`.
    Component,
}

impl Context {
    pub fn allows(self, p: &Placeholder) -> bool {
        use Placeholder::*;
        match self {
            Self::Launch => matches!(
                p,
                RomPath
                    | RomUri
                    | RomDir
                    | RomStem
                    | RomM3u
                    | Package
                    | Core
                    | RetroarchConfig
                    | RetroarchCores
                    | BiosDir
                    | SessionOverrides
                    | DisplayIndex
                    | DisplayX
                    | DisplayY
                    | InstallDir
            ),
            Self::SessionValue => *p != SessionOverrides && Self::Launch.allows(p),
            Self::Detect => matches!(p, Home | Steam | XdgConfig | XdgData | Env(_)),
            Self::Location => matches!(
                p,
                Home | InstallDir | XdgConfig | XdgData | StoragePrimary | Package | Env(_)
            ),
            Self::Component => matches!(p, Package),
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Self::Launch => "a launch field",
            Self::SessionValue => "a session override value",
            Self::Detect => "an executable location",
            Self::Location => "a config, cores or default folder location",
            Self::Component => "an Android activity or action",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    Var(Placeholder),
}

/// A parsed template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    source: String,
    parts: Vec<Part>,
}

impl Template {
    /// Parses `source`, checking every placeholder is known and allowed in `context`.
    pub fn parse(source: &str, context: Context) -> Result<Self, String> {
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut chars = source.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' if chars.peek() == Some(&'{') => {
                    chars.next();
                    text.push('{');
                }
                '}' if chars.peek() == Some(&'}') => {
                    chars.next();
                    text.push('}');
                }
                '{' => {
                    let mut name = String::new();
                    loop {
                        match chars.next() {
                            Some('}') => break,
                            Some('{') | None => {
                                return Err(format!("unclosed placeholder in {source:?}"));
                            }
                            Some(c) => name.push(c),
                        }
                    }
                    let placeholder = Placeholder::parse(&name)
                        .ok_or_else(|| format!("unknown placeholder {{{name}}} in {source:?}"))?;
                    if !context.allows(&placeholder) {
                        return Err(format!(
                            "placeholder {placeholder} is not allowed in {} ({source:?})",
                            context.describe()
                        ));
                    }
                    if !text.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut text)));
                    }
                    parts.push(Part::Var(placeholder));
                }
                '}' => return Err(format!("unmatched '}}' in {source:?}")),
                c => text.push(c),
            }
        }
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        Ok(Self {
            source: source.to_owned(),
            parts,
        })
    }

    /// The template as written in the catalog.
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn placeholders(&self) -> impl Iterator<Item = &Placeholder> {
        self.parts.iter().filter_map(|p| match p {
            Part::Var(v) => Some(v),
            Part::Text(_) => None,
        })
    }

    /// Fills in the placeholders. Fails with the first one `resolve` has no value for.
    pub fn render(
        &self,
        mut resolve: impl FnMut(&Placeholder) -> Option<String>,
    ) -> Result<String, Placeholder> {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                Part::Text(t) => out.push_str(t),
                Part::Var(v) => out.push_str(&resolve(v).ok_or_else(|| v.clone())?),
            }
        }
        Ok(out)
    }
}

impl fmt::Display for Template {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_simple_placeholder_round_trips() {
        for p in Placeholder::SIMPLE {
            assert_eq!(Placeholder::parse(&p.name()).as_ref(), Some(p));
        }
        assert_eq!(
            Placeholder::parse("env.ProgramFiles(x86)"),
            Some(Placeholder::Env("ProgramFiles(x86)".into()))
        );
        assert_eq!(Placeholder::parse("env."), None);
        assert_eq!(Placeholder::parse("env.A-B"), None);
        assert_eq!(Placeholder::parse("rom"), None);
    }

    #[test]
    fn renders_text_and_placeholders() {
        let t = Template::parse("{retroarch.cores}/{core}_libretro.dll", Context::Launch).unwrap();
        let out = t
            .render(|p| match p {
                Placeholder::RetroarchCores => Some("C:/RA/cores".into()),
                Placeholder::Core => Some("snes9x".into()),
                _ => None,
            })
            .unwrap();
        assert_eq!(out, "C:/RA/cores/snes9x_libretro.dll");
    }

    #[test]
    fn reports_the_missing_placeholder() {
        let t = Template::parse("-L {core}", Context::Launch).unwrap();
        assert_eq!(t.render(|_| None), Err(Placeholder::Core));
    }

    #[test]
    fn doubled_braces_are_literal() {
        let t = Template::parse("{{x}} {core}", Context::Launch).unwrap();
        assert_eq!(t.render(|_| Some("c".into())).unwrap(), "{x} c");
        assert_eq!(t.placeholders().count(), 1);
    }

    #[test]
    fn rejects_bad_templates() {
        for (src, ctx, needle) in [
            (
                "{rom.paht}",
                Context::Launch,
                "unknown placeholder {rom.paht}",
            ),
            ("{rom.path", Context::Launch, "unclosed"),
            ("rom}", Context::Launch, "unmatched"),
            (
                "{steam}/x",
                Context::Launch,
                "not allowed in a launch field",
            ),
            ("{rom.path}", Context::Detect, "not allowed"),
            ("{session.overrides}", Context::SessionValue, "not allowed"),
            ("{core}", Context::Component, "not allowed"),
        ] {
            let err = Template::parse(src, ctx).unwrap_err();
            assert!(err.contains(needle), "{src}: {err}");
        }
    }
}
