//! Settings → About → Export diagnostics (design 01 §1.8): a zip of the log
//! files ([`crate::logging`]) and a summary of this install, for bug reports.
//!
//! `RommDeck-diagnostics-<UTC time>.zip` holds `summary.txt` and
//! `logs/*.log`. Every file passes through [`Redactions`] on the way in:
//!
//! | Found | Written |
//! |---|---|
//! | A token: `rmm_…`, `Bearer …`, `token=…`, `"password": "…"` | `<redacted>` |
//! | A web address, `https://user@romm.home.lan:8443/api/roms` | `https://<server>:8443/api/roms`: scheme, port and path stay |
//! | A paired server's host name anywhere else | `<server>` |
//! | The user's home folder, `C:\Users\someone` (also written `C:/Users/someone` or, in `{:?}` output, `C:\\Users\\someone`) | `~` |
//!
//! The summary never reads the token in the first place. Android paths hold
//! no account name (`/storage/emulated/0`, `/data/user/0/<app>`), so there is
//! no home folder to hide there. Addresses are always hidden: the design's
//! opt-in to keep them is not built.
//!
//! Gathering never stops an export: what cannot be read is noted in the
//! summary instead.

use std::cmp::Reverse;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, SecondsFormat, Timelike, Utc};
use rd_db::rusqlite::Connection;
use rd_emu::catalog::SaveProfile;
use rd_emu::detect::EmulatorInstall;
use rd_emu::save::SaveContext;
use rd_model::Os;
use rd_romm::ServerInfo;
use zip::write::SimpleFileOptions;

use crate::Shared;
use crate::emulators::EmuEnv;
use crate::error::{CoreError, Result};
use crate::views::EmulatorView;

/// What a hidden server host becomes.
pub const SERVER: &str = "<server>";
/// What a hidden secret becomes.
pub const REDACTED: &str = "<redacted>";
/// What the user's home folder becomes.
pub const HOME: &str = "~";
/// The summary's name in the zip.
pub const SUMMARY_FILE: &str = "summary.txt";

// ------------------------------------------------------------------ facts

/// What the summary says about this install.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// "0.1.0 (release build)".
    pub app: String,
    /// [`crate::platform::os_description`].
    pub os: String,
    /// The built-in demo library, no server.
    pub demo_mode: bool,
    pub data_dir: Option<PathBuf>,
    /// The log levels in use ([`crate::logging::levels`]).
    pub log_levels: Option<String>,
    /// Signed in to a RomM server.
    pub paired: bool,
    /// The signed-in server.
    pub server: Option<ServerFacts>,
    pub library_roots: Vec<RootFacts>,
    /// Installed players, detected or set by hand.
    pub emulators: Vec<EmulatorFacts>,
    /// The catalog's players for this OS that are not installed.
    pub not_found: Vec<String>,
    /// (what, how many), e.g. ("Installs", "installed 4, downloading 1").
    pub counts: Vec<(String, String)>,
    /// What could not be gathered, and why.
    pub problems: Vec<String>,
}

impl Facts {
    /// The facts every export has: versions, OS and log levels.
    pub fn basic(demo_mode: bool) -> Self {
        Self {
            app: format!(
                "{} ({} build)",
                env!("CARGO_PKG_VERSION"),
                if cfg!(debug_assertions) {
                    "debug"
                } else {
                    "release"
                }
            ),
            os: crate::platform::os_description(),
            demo_mode,
            log_levels: crate::logging::levels().map(str::to_owned),
            ..Self::default()
        }
    }
}

/// The signed-in server.
#[derive(Debug, Clone, Default)]
pub struct ServerFacts {
    /// Addresses, preferred first (hidden in the export).
    pub urls: Vec<String>,
    pub version: Option<String>,
    pub online: bool,
    /// The first full library sync has finished.
    pub library_ready: bool,
    /// The heartbeat's capabilities, as last seen.
    pub info: Option<ServerInfo>,
    /// The device id RomM gave this install.
    pub device_id: Option<String>,
    pub paired_at: Option<String>,
    pub last_refresh_at: Option<String>,
    pub last_full_sync_at: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RootFacts {
    pub path: String,
    pub free_bytes: u64,
    pub used_by_games: u64,
}

/// An installed player and where it keeps its config and saves.
#[derive(Debug, Clone, Default)]
pub struct EmulatorFacts {
    pub id: String,
    pub name: String,
    /// Executable path, `flatpak:<id>` or Android package.
    pub location: String,
    /// Set by hand ("Locate…") rather than detected.
    pub user_added: bool,
    /// The config file used: the first catalog candidate that exists, else
    /// the first candidate.
    pub config_file: Option<PathBuf>,
    pub config_exists: bool,
    /// RommDeck read and parsed it.
    pub config_read: bool,
    /// Save settings (players with a RetroArch save profile).
    pub saves: Option<SaveFacts>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SaveFacts {
    /// `savefile_directory`, else the player's default save folder.
    pub folder: Option<PathBuf>,
    /// The folder came from the config.
    pub from_config: bool,
    /// "Write saves to content directory".
    pub beside_content: bool,
    /// "Sort saves into folders by core name".
    pub sort_by_core: bool,
    /// "Sort saves into folders by content directory".
    pub sort_by_content: bool,
}

/// Everything the summary of a running core says.
pub(crate) fn gather(s: &Shared) -> Facts {
    let mut f = Facts::basic(false);
    f.data_dir = Some(s.paths.data_dir.clone());
    if let Some(a) = s.account() {
        let r = a.record();
        f.paired = true;
        f.server = Some(ServerFacts {
            version: crate::queries::status(s).server_version,
            online: s.is_online(),
            library_ready: r.last_full_sync_at.is_some(),
            info: a
                .client
                .cached_server_info()
                .or_else(|| ServerInfo::from_json(r.capabilities.clone()).ok()),
            device_id: r.device_id.clone(),
            urls: r.base_urls,
            paired_at: r.paired_at,
            last_refresh_at: r.last_refresh_at,
            last_full_sync_at: r.last_full_sync_at,
        });
    }
    match crate::browse::roots(s) {
        Ok(roots) => {
            f.library_roots = roots
                .into_iter()
                .map(|r| RootFacts {
                    path: r.path,
                    free_bytes: r.free_bytes,
                    used_by_games: r.used_by_games,
                })
                .collect();
        }
        Err(e) => f.problems.push(format!("library folders: {e}")),
    }
    match s.with_db(|c| s.env.installs(c)) {
        Ok(installs) => {
            for view in s.env.views(&installs) {
                match installs.iter().find(|i| i.id == view.id) {
                    Some(install) => f.emulators.push(emulator_facts(&s.env, view, install)),
                    None => f.not_found.push(view.name),
                }
            }
        }
        Err(e) => f.problems.push(format!("emulators: {e}")),
    }
    match s.with_db(|c| Ok(counts(c))) {
        Ok(counts) => f.counts = counts,
        Err(e) => f.problems.push(format!("counts: {e}")),
    }
    f
}

fn emulator_facts(env: &EmuEnv, view: EmulatorView, install: &EmulatorInstall) -> EmulatorFacts {
    let mut facts = EmulatorFacts {
        id: view.id,
        name: view.name,
        location: install.location.to_db(),
        user_added: install.user_added,
        issues: view.issues,
        ..EmulatorFacts::default()
    };
    let Some(emulator) = env.emulator(&facts.id) else {
        return facts;
    };
    let d = env.discover(emulator, &install.location);
    facts.config_exists = d
        .locations
        .config_file
        .as_deref()
        .is_some_and(|p| env.fs.is_file(p));
    facts.config_file = d.locations.config_file.clone();
    facts.config_read = d.config.is_some();
    if emulator.save_profile == SaveProfile::RetroArch {
        let ctx = SaveContext::from_discovered(&d);
        let configured = ctx.settings.savefile_directory.clone();
        facts.saves = Some(SaveFacts {
            from_config: configured.is_some(),
            folder: configured.or(ctx.default_saves),
            beside_content: ctx.settings.savefiles_in_content_dir,
            sort_by_core: ctx.settings.sort_savefiles_enable,
            sort_by_content: ctx.settings.sort_savefiles_by_content_enable,
        });
    }
    facts
}

/// Row counts that say how far downloads and sync got. A query that fails
/// says why instead of a number.
fn counts(c: &Connection) -> Vec<(String, String)> {
    let one = |sql: &str| -> String {
        c.query_row(sql, [], |r| r.get::<_, i64>(0))
            .map(|n| n.to_string())
            .unwrap_or_else(|e| format!("unknown ({e})"))
    };
    let grouped = |sql: &str| -> String {
        let rows = c.prepare(sql).and_then(|mut stmt| {
            stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
                .collect::<rd_db::rusqlite::Result<Vec<_>>>()
        });
        match rows {
            Ok(rows) if rows.is_empty() => "none".to_owned(),
            Ok(rows) => rows
                .iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect::<Vec<_>>()
                .join(", "),
            Err(e) => format!("unknown ({e})"),
        }
    };
    [
        ("Games in the library", one("SELECT COUNT(*) FROM game")),
        (
            "Installs",
            grouped("SELECT state, COUNT(*) FROM install GROUP BY state ORDER BY state"),
        ),
        (
            "Download files",
            grouped("SELECT state, COUNT(*) FROM download GROUP BY state ORDER BY state"),
        ),
        (
            "Open save conflicts",
            one("SELECT COUNT(*) FROM pending_conflict WHERE resolved_at IS NULL"),
        ),
        (
            "Games with sync work pending",
            grouped("SELECT reason, COUNT(*) FROM sync_pending GROUP BY reason ORDER BY reason"),
        ),
        ("Save versions", one("SELECT COUNT(*) FROM save_version")),
        (
            "Save versions not uploaded",
            one("SELECT COUNT(*) FROM save_version WHERE dirty = 1"),
        ),
        ("Play sessions", one("SELECT COUNT(*) FROM play_session")),
        (
            "Play sessions not uploaded",
            one("SELECT COUNT(*) FROM play_session WHERE uploaded_at IS NULL"),
        ),
        (
            "Ended sessions with save work pending",
            one("SELECT COUNT(*) FROM play_session
                 WHERE ended_at IS NOT NULL AND save_work_done = 0"),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}

/// Every address of every server this install has paired with, signed in or not.
fn server_urls(c: &Connection) -> Result<Vec<String>> {
    let mut stmt = c.prepare("SELECT base_urls FROM server")?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rd_db::rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .iter()
        .flat_map(|raw| serde_json::from_str::<Vec<String>>(raw).unwrap_or_default())
        .collect())
}

// ---------------------------------------------------------------- summary

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// "12.3 GB", "640 MB", "0 B".
fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// What kind of host an address names: it matters for certificates.
fn host_kind(url: &str) -> &'static str {
    match url_host(url).as_deref() {
        None => "unknown host",
        Some("localhost") => "this device",
        Some(h)
            if h.parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback()) =>
        {
            "this device"
        }
        Some(h) if h.parse::<std::net::IpAddr>().is_ok() => "an IP address",
        Some(_) => "a host name",
    }
}

/// The summary's text, before redaction.
pub fn summary(f: &Facts, now: DateTime<Utc>) -> String {
    let mut out = String::new();
    let mut line = |s: String| {
        out.push_str(&s);
        out.push('\n');
    };
    line("RommDeck diagnostics".into());
    line(format!(
        "Created {}. Times are UTC. Server addresses ({SERVER}), tokens ({REDACTED}) and the \
         home folder ({HOME}) are hidden.",
        now.to_rfc3339_opts(SecondsFormat::Secs, true)
    ));

    line(String::new());
    line("App".into());
    line(format!("  Version: {}", f.app));
    line(format!("  OS: {}", f.os));
    line(format!(
        "  Mode: {}",
        if f.demo_mode {
            "demo (built-in sample library, no server)"
        } else {
            "RomM"
        }
    ));
    if let Some(dir) = &f.data_dir {
        line(format!("  Data folder: {}", dir.display()));
    }
    line(format!(
        "  Log levels: {}",
        f.log_levels.as_deref().unwrap_or("logging is off")
    ));

    line(String::new());
    line("RomM server".into());
    line(format!("  Paired: {}", yes(f.paired)));
    if let Some(sv) = &f.server {
        if let Some(url) = sv.urls.first() {
            line(format!("  Address: {url} ({})", host_kind(url)));
        }
        if sv.urls.len() > 1 {
            line(format!("  Other addresses: {}", sv.urls.len() - 1));
        }
        line(format!(
            "  Version: {}",
            sv.version.as_deref().unwrap_or("unknown")
        ));
        line(format!("  Online: {}", yes(sv.online)));
        line(format!("  Library synced: {}", yes(sv.library_ready)));
        for (label, value) in [
            ("Paired at", &sv.paired_at),
            ("Last refresh", &sv.last_refresh_at),
            ("Last full sync", &sv.last_full_sync_at),
            ("Device id", &sv.device_id),
        ] {
            line(format!(
                "  {label}: {}",
                value.as_deref().unwrap_or("never")
            ));
        }
        match &sv.info {
            None => line("  Capabilities: unknown (no heartbeat yet)".into()),
            Some(i) => {
                line(format!(
                    "  Save sync: {}",
                    if i.save_sync_v2 {
                        "channels and snapshots (5.5)"
                    } else {
                        "slots (5.4)"
                    }
                ));
                if let Some(n) = i.snapshot_retention {
                    line(format!("  Snapshots kept per channel: {n}"));
                }
                if let Some(n) = i.snapshot_branch_lifetime_days {
                    line(format!("  Branch snapshot lifetime: {n} days"));
                }
                line(format!(
                    "  Title id extraction: {}; send to device: {}; RetroAchievements: {}",
                    yes(i.title_id_extraction),
                    yes(i.device_install),
                    yes(i.ra_enabled)
                ));
                line(format!(
                    "  OIDC: {}{}; password login hidden: {}",
                    yes(i.oidc_enabled),
                    if i.oidc_autologin {
                        " (auto login)"
                    } else {
                        ""
                    },
                    yes(i.password_login_disabled)
                ));
            }
        }
    }

    // The demo has no real folders or players to report.
    if !f.demo_mode {
        line(String::new());
        line("Library folders".into());
        if f.library_roots.is_empty() {
            line("  none".into());
        }
        for r in &f.library_roots {
            line(format!(
                "  {} ({} free, {} of games)",
                r.path,
                size(r.free_bytes),
                size(r.used_by_games)
            ));
        }

        line(String::new());
        line("Emulators".into());
        if f.emulators.is_empty() {
            line("  none installed".into());
        }
        for e in &f.emulators {
            line(format!(
                "  {} [{}], {}",
                e.name,
                e.id,
                if e.user_added {
                    "set by hand"
                } else {
                    "detected"
                }
            ));
            line(format!("    Location: {}", e.location));
            if let Some(cfg) = &e.config_file {
                let state = match (e.config_exists, e.config_read) {
                    (_, true) => "read",
                    (true, false) => "exists, could not be read",
                    (false, false) => "not found; the player's defaults apply",
                };
                line(format!("    Config: {} ({state})", cfg.display()));
            }
            if let Some(sv) = &e.saves {
                let folder = match &sv.folder {
                    Some(p) => format!(
                        "{} ({})",
                        p.display(),
                        if sv.from_config {
                            "from the config"
                        } else {
                            "default"
                        }
                    ),
                    None => "unknown".to_owned(),
                };
                line(format!("    Saves: {folder}"));
                line(format!(
                    "    Sort saves by core: {}; by content folder: {}; beside the content: {}",
                    yes(sv.sort_by_core),
                    yes(sv.sort_by_content),
                    yes(sv.beside_content)
                ));
            }
            for issue in &e.issues {
                line(format!("    Issue: {issue}"));
            }
        }
        if !f.not_found.is_empty() {
            line(format!("  Not installed: {}", f.not_found.join(", ")));
        }
    }

    if !f.counts.is_empty() {
        line(String::new());
        line("Counts".into());
        for (what, n) in &f.counts {
            line(format!("  {what}: {n}"));
        }
    }

    if !f.problems.is_empty() {
        line(String::new());
        line("Not gathered".into());
        for p in &f.problems {
            line(format!("  {p}"));
        }
    }
    out
}

// -------------------------------------------------------------- redaction

/// What to hide in an export, and how ([module docs](self)).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Redactions {
    /// Server host names, lower-case, longest first.
    hosts: Vec<String>,
    /// The home folder as it appears in text, longest first.
    homes: Vec<String>,
}

impl Redactions {
    /// Hides the hosts of `server_urls` and the `home` folder (and tokens and
    /// web addresses, always).
    pub fn new<S: AsRef<str>>(
        server_urls: impl IntoIterator<Item = S>,
        home: Option<&Path>,
    ) -> Self {
        let mut hosts: Vec<String> = server_urls
            .into_iter()
            .filter_map(|u| url_host(u.as_ref()))
            .collect();
        hosts.sort_by_key(|h| (Reverse(h.len()), h.clone()));
        hosts.dedup();
        Self {
            hosts,
            homes: home.map(home_spellings).unwrap_or_default(),
        }
    }

    /// `text` with secrets, server addresses and the home folder hidden.
    pub fn apply(&self, text: &str) -> String {
        let mut text = redact_urls(&redact_secrets(text));
        for host in &self.hosts {
            text = replace_whole(&text, host, SERVER);
        }
        for home in &self.homes {
            text = replace_whole(&text, home, HOME);
        }
        text
    }
}

/// The user's home folder, to hide. `None` on Android, whose paths hold no
/// account name.
pub fn home_folder() -> Option<PathBuf> {
    if Os::current() == Os::Android {
        return None;
    }
    std::env::home_dir().filter(|h| h.is_absolute())
}

/// The home folder as it appears in text: as is, with `/` for `\`, and with
/// `\` doubled (a Windows path in `{:?}` output). Empty for a root or a bare
/// drive, which would hide every path.
fn home_spellings(home: &Path) -> Vec<String> {
    let native = home
        .to_string_lossy()
        .trim_end_matches(['/', '\\'])
        .to_owned();
    if native.len() < 3 || !native.contains(['/', '\\']) {
        return Vec::new();
    }
    let mut out = vec![native.clone()];
    if native.contains('\\') {
        out.push(native.replace('\\', "\\\\"));
        out.push(native.replace('\\', "/"));
    }
    out.sort_by_key(|s| Reverse(s.len()));
    out.dedup();
    out
}

/// Characters that continue a host or file name.
fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | '-' | '_')
}

/// `text[..i]` ends where a name may start.
fn boundary_before(text: &str, i: usize) -> bool {
    text[..i]
        .chars()
        .next_back()
        .is_none_or(|c| !is_name_char(c))
}

/// `text[j..]` starts where a name has ended: the end, a character that is
/// not part of a name, or a full stop that ends a sentence.
fn boundary_after(text: &str, j: usize) -> bool {
    let mut rest = text[j..].chars();
    match rest.next() {
        None => true,
        Some('.') => !rest.next().is_some_and(char::is_alphanumeric),
        Some(c) => !is_name_char(c),
    }
}

/// Replaces `needle` (ASCII case-insensitively) wherever it is a whole name,
/// not part of a longer one. A placeholder such as `<server>` is left alone.
fn replace_whole(text: &str, needle: &str, with: &str) -> String {
    if needle.is_empty() {
        return text.to_owned();
    }
    // ASCII lower-casing keeps every byte offset.
    let lower = text.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let (mut last, mut from) = (0, 0);
    while let Some(pos) = lower[from..].find(&needle) {
        let i = from + pos;
        let j = i + needle.len();
        let placeholder = text[..i].ends_with('<') && text[j..].starts_with('>');
        if !placeholder && boundary_before(text, i) && boundary_after(text, j) {
            out.push_str(&text[last..i]);
            out.push_str(with);
            last = j;
            from = j;
        } else {
            from = i + text[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out.push_str(&text[last..]);
    out
}

/// Keys whose values are secrets.
const SECRET_KEYS: &[&str] = &[
    "access_token",
    "refresh_token",
    "client_secret",
    "device_code",
    "api_key",
    "apikey",
    "password",
    "secret",
    "token",
];

/// Characters of a token value.
fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '~' | '+' | '/' | '=')
}

/// Where a secret value written after a key or scheme ends.
fn value_len(s: &str) -> usize {
    s.find(|c: char| {
        c.is_whitespace() || matches!(c, '"' | '\'' | ',' | '&' | ';' | ')' | ']' | '}' | '>')
    })
    .unwrap_or(s.len())
}

/// Hides `rmm_…` tokens, `Bearer …` credentials and the values of
/// [`SECRET_KEYS`] (`token=…`, `"password": "…"`, `x-auth-token: …`).
fn redact_secrets(text: &str) -> String {
    let text = redact_rmm_tokens(text);
    let text = redact_after(&text, &["bearer "], |rest| {
        let start = rest.len() - rest.trim_start_matches(' ').len();
        (start, value_len(&rest[start..]))
    });
    redact_after(&text, SECRET_KEYS, |rest| {
        // The key must end here (`token_ref` is not `token`), then come an
        // optional closing quote, `=` or `:` (not `::`), an optional
        // opening quote or `Some(`, and the value.
        let b = rest.as_bytes();
        if b.first()
            .is_some_and(|&c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return (0, 0);
        }
        let mut i = 0;
        if matches!(b.first(), Some(b'"' | b'\'')) {
            i += 1;
        }
        while b.get(i) == Some(&b' ') {
            i += 1;
        }
        if !matches!(b.get(i), Some(b'=' | b':')) || b.get(i + 1) == Some(&b':') {
            return (0, 0);
        }
        i += 1;
        while b.get(i) == Some(&b' ') {
            i += 1;
        }
        if rest[i..].starts_with("Some(") {
            i += 5;
        }
        if matches!(b.get(i), Some(b'"' | b'\'')) {
            i += 1;
        }
        (i, value_len(&rest[i..]))
    })
}

/// Hides RomM client tokens: `rmm_` and at least 8 token characters.
fn redact_rmm_tokens(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut last, mut from) = (0, 0);
    while let Some(pos) = text[from..].find("rmm_") {
        let i = from + pos;
        let body = &text[i + 4..];
        let n = body.find(|c: char| !is_token_char(c)).unwrap_or(body.len());
        if boundary_before(text, i) && n >= 8 {
            out.push_str(&text[last..i]);
            out.push_str(REDACTED);
            last = i + 4 + n;
            from = last;
        } else {
            from = i + 4;
        }
    }
    out.push_str(&text[last..]);
    out
}

/// For each case-insensitive match of a prefix in `prefixes` that does not
/// continue a word (`x-auth-token` and `client_secret` match, `ApiToken`
/// does not), `locate` gives (offset, length) of the secret in the text
/// after it; that span becomes [`REDACTED`]. A zero length, or a value
/// already hidden, leaves the match alone.
fn redact_after(text: &str, prefixes: &[&str], locate: impl Fn(&str) -> (usize, usize)) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let (mut last, mut from) = (0, 0);
    // Each prefix's next match, searched again only once passed: one scan
    // per prefix over a whole log, however many matches it has.
    let mut ahead: Vec<Option<usize>> = prefixes.iter().map(|p| lower.find(p)).collect();
    while from < text.len() {
        for (p, at) in prefixes.iter().zip(ahead.iter_mut()) {
            if at.is_some_and(|i| i < from) {
                *at = lower[from..].find(p).map(|pos| from + pos);
            }
        }
        let next = prefixes
            .iter()
            .zip(&ahead)
            .filter_map(|(p, at)| at.map(|i| (i, p.len())))
            .min_by_key(|&(i, len)| (i, Reverse(len)));
        let Some((i, len)) = next else { break };
        let after = i + len;
        let starts_word = text[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let (offset, n) = if starts_word {
            locate(&text[after..])
        } else {
            (0, 0)
        };
        let start = after + offset;
        if n > 0 && !text[start..].starts_with('<') {
            out.push_str(&text[last..start]);
            out.push_str(REDACTED);
            last = start + n;
            from = last;
        } else {
            from = i + text[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out.push_str(&text[last..]);
    out
}

/// Where the authority (`user@host:port`) at the start of `s` ends.
fn authority_len(s: &str) -> usize {
    let mut in_brackets = false;
    for (i, c) in s.char_indices() {
        match c {
            '[' if i == 0 => in_brackets = true,
            ']' if in_brackets => in_brackets = false,
            c if c.is_whitespace() => return i,
            '/' | '?' | '#' | '"' | '\'' | '<' | '>' | '`' | '(' | ')' | '[' | ']' | '{' | '}'
            | ',' | ';' | '\\' | '|'
                if !in_brackets =>
            {
                return i;
            }
            _ => {}
        }
    }
    s.len()
}

/// (host, port) of `[user@]host[:port]`. An IPv6 host keeps its brackets.
fn split_authority(authority: &str) -> (&str, Option<&str>) {
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let is_port = |p: &&str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if host_port.starts_with('[') {
        return match host_port.find(']') {
            Some(end) => (
                &host_port[..=end],
                host_port[end + 1..].strip_prefix(':').filter(is_port),
            ),
            None => (host_port, None),
        };
    }
    match host_port.rsplit_once(':') {
        Some((host, port)) if is_port(&port) => (host, Some(port)),
        _ => (host_port, None),
    }
}

/// The host of a server address, lower-case, without brackets.
pub fn url_host(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let (host, _) = split_authority(&rest[..authority_len(rest)]);
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.');
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// `http(s)://[user@]host[:port]` → `http(s)://<server>[:port]`, whatever the host.
fn redact_urls(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let (mut last, mut from) = (0, 0);
    while let Some(pos) = lower[from..].find("://") {
        let sep = from + pos;
        let auth = sep + 3;
        from = auth;
        let scheme = ["https", "http"]
            .into_iter()
            .find(|s| lower[..sep].ends_with(s));
        let Some(scheme) = scheme else { continue };
        if !boundary_before(text, sep - scheme.len()) {
            continue;
        }
        let len = authority_len(&text[auth..]);
        if len == 0 {
            continue;
        }
        let (_, port) = split_authority(&text[auth..auth + len]);
        out.push_str(&text[last..auth]);
        out.push_str(SERVER);
        if let Some(port) = port {
            out.push(':');
            out.push_str(port);
        }
        last = auth + len;
        from = last;
    }
    out.push_str(&text[last..]);
    out
}

// ----------------------------------------------------------------- export

/// The log files of `logs_dir`: the current one first, then the rotated
/// ones newest first.
fn log_files(logs_dir: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(logs_dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "log"))
        .collect();
    let order = |p: &PathBuf| {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
        let name = name.unwrap_or_default();
        let n = if name == crate::logging::LOG_FILE {
            0
        } else {
            name.strip_prefix("rommdeck.")
                .and_then(|r| r.strip_suffix(".log"))
                .and_then(|n| n.parse::<u32>().ok())
                .unwrap_or(u32::MAX)
        };
        (n, name)
    };
    files.sort_by_key(order);
    Ok(files)
}

fn zip_error(e: zip::result::ZipError) -> CoreError {
    CoreError::Io(io::Error::other(e))
}

/// A new file `<stem>.zip` (or `<stem>-2.zip`, … when taken) in `dir`.
fn create_new(dir: &Path, stem: &str) -> Result<(PathBuf, File)> {
    for n in 1..100 {
        let name = match n {
            1 => format!("{stem}.zip"),
            n => format!("{stem}-{n}.zip"),
        };
        let path = dir.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(CoreError::Invalid(format!(
        "too many diagnostics files named {stem} in {}",
        dir.display()
    )))
}

fn write_zip(
    file: File,
    summary: &str,
    redactions: &Redactions,
    logs: &[PathBuf],
    now: DateTime<Utc>,
) -> Result<()> {
    let mut options =
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    if let Ok(t) = zip::DateTime::from_date_and_time(
        now.year().clamp(1980, 2107) as u16,
        now.month() as u8,
        now.day() as u8,
        now.hour() as u8,
        now.minute() as u8,
        now.second() as u8,
    ) {
        options = options.last_modified_time(t);
    }
    let mut zip = zip::ZipWriter::new(io::BufWriter::new(file));
    zip.start_file(SUMMARY_FILE, options).map_err(zip_error)?;
    zip.write_all(redactions.apply(summary).as_bytes())?;
    for log in logs {
        let name = log.file_name().unwrap_or_default().to_string_lossy();
        let bytes = fs::read(log)?;
        zip.start_file(format!("logs/{name}"), options)
            .map_err(zip_error)?;
        zip.write_all(
            redactions
                .apply(&String::from_utf8_lossy(&bytes))
                .as_bytes(),
        )?;
    }
    let file = zip
        .finish()
        .map_err(zip_error)?
        .into_inner()
        .map_err(io::IntoInnerError::into_error)?;
    file.sync_all()?;
    Ok(())
}

/// Writes `RommDeck-diagnostics-<UTC time>.zip` into `dest_dir` (created
/// when missing): [`SUMMARY_FILE`], then every `.log` file of `logs_dir`
/// under `logs/`, each through `redactions`. Returns the zip's path. Nothing
/// is left behind when it fails.
pub fn export(
    summary: &str,
    redactions: &Redactions,
    logs_dir: &Path,
    dest_dir: &Path,
    now: DateTime<Utc>,
) -> Result<PathBuf> {
    let logs = log_files(logs_dir)?;
    let mut summary = summary.to_owned();
    if logs.is_empty() {
        summary.push_str(&format!(
            "\nNo log files were found in {}.\n",
            logs_dir.display()
        ));
    }
    fs::create_dir_all(dest_dir)?;
    let stem = format!("RommDeck-diagnostics-{}", now.format("%Y%m%dT%H%M%SZ"));
    let (path, file) = create_new(dest_dir, &stem)?;
    if let Err(e) = write_zip(file, &summary, redactions, &logs, now) {
        let _ = fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

/// [`export`] of `facts`, hiding `server_urls` and the home folder.
pub fn export_facts(
    facts: &Facts,
    server_urls: &[String],
    logs_dir: &Path,
    dest_dir: &Path,
) -> Result<PathBuf> {
    let now = Utc::now();
    let mut urls = server_urls.to_vec();
    if let Some(sv) = &facts.server {
        urls.extend(sv.urls.iter().cloned());
    }
    let redactions = Redactions::new(&urls, home_folder().as_deref());
    let path = export(&summary(facts, now), &redactions, logs_dir, dest_dir, now)?;
    tracing::info!(file = %path.display(), "diagnostics exported");
    Ok(path)
}

/// The running core's export ([`crate::Core::export_diagnostics`]).
pub(crate) fn export_core(s: &Shared, dest_dir: &Path) -> Result<PathBuf> {
    let mut facts = gather(s);
    let urls = s.with_db(server_urls).unwrap_or_else(|e| {
        facts.problems.push(format!("server addresses: {e}"));
        Vec::new()
    });
    export_facts(&facts, &urls, &s.paths.logs_dir(), dest_dir)
}

/// Where Export diagnostics writes on Android, which has no folder picker:
/// the public `Download` folder when RommDeck has all-files access, else
/// the app's own folder in shared storage, `app_files_dir`
/// (`…/Android/data/<app>/files`, reachable over USB). `None` when neither
/// is known.
pub fn android_export_folder(
    all_files_access: bool,
    app_files_dir: Option<&Path>,
) -> Option<PathBuf> {
    if all_files_access {
        let storage = app_files_dir
            .and_then(shared_storage)
            .unwrap_or_else(|| PathBuf::from("/storage/emulated/0"));
        return Some(storage.join("Download"));
    }
    app_files_dir.map(Path::to_owned)
}

/// `/storage/emulated/0` from `/storage/emulated/0/Android/data/<app>/files`.
fn shared_storage(app_files_dir: &Path) -> Option<PathBuf> {
    let s = app_files_dir.to_str()?;
    let i = s.find("/Android/data/")?;
    (i > 0).then(|| PathBuf::from(&s[..i]))
}

#[cfg(test)]
mod tests;
