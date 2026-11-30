//! Players and choosing one for a launch (design 04 §4.3).
//!
//! A player is an emulator, plus a core for multi-core emulators. Its id is
//! `<emulator>:<core>` (`retroarch:snes9x`) or just `<emulator>` (`melonds`).
//!
//! The first match wins:
//! 1. the per-game choice;
//! 2. the per-platform default;
//! 3. the first installed player in the catalog's order for that platform and OS.
//!
//! A saved choice is skipped when its emulator is no longer installed or no
//! longer valid in the catalog, so a stale preference never blocks a launch.

use std::fmt;
use std::str::FromStr;

use rd_db::rusqlite::{self, Connection, OptionalExtension, params};
use rd_model::{GameId, Os, ServerId};
use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::detect::EmulatorInstall;

/// An emulator, plus a core for multi-core emulators.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerRef {
    pub emulator: String,
    pub core: Option<String>,
}

impl PlayerRef {
    pub fn new(emulator: impl Into<String>, core: Option<&str>) -> Self {
        Self {
            emulator: emulator.into(),
            core: core.map(str::to_owned),
        }
    }

    /// The stored id: `retroarch:snes9x` or `melonds`.
    pub fn id(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for PlayerRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.core {
            Some(core) => write!(f, "{}:{core}", self.emulator),
            None => f.write_str(&self.emulator),
        }
    }
}

impl FromStr for PlayerRef {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (emulator, core) = match s.split_once(':') {
            Some((e, c)) => (e, Some(c)),
            None => (s, None),
        };
        if emulator.is_empty() || core.is_some_and(|c| c.is_empty() || c.contains(':')) {
            return Err(format!("{s:?} is not a player id"));
        }
        Ok(Self::new(emulator, core))
    }
}

/// Why a player was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Game,
    Platform,
    CatalogOrder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedPlayer {
    pub player: PlayerRef,
    pub choice: Choice,
}

/// The saved choices that apply to one game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preferences {
    pub game: Option<PlayerRef>,
    pub platform: Option<PlayerRef>,
}

/// Picks the player for a game on `platform` (a RomM slug or alias), or `None`
/// when no suitable player is installed. `installed` is the `emulator_install` table.
pub fn select_player(
    catalog: &Catalog,
    os: Os,
    platform: &str,
    preferences: &Preferences,
    installed: &[EmulatorInstall],
) -> Option<SelectedPlayer> {
    let is_installed = |emulator: &str| installed.iter().any(|i| i.id == emulator);
    let usable = |p: &PlayerRef| is_installed(&p.emulator) && catalog.check_player(p, os).is_ok();
    for (pref, choice) in [
        (&preferences.game, Choice::Game),
        (&preferences.platform, Choice::Platform),
    ] {
        if let Some(player) = pref {
            if usable(player) {
                return Some(SelectedPlayer {
                    player: player.clone(),
                    choice,
                });
            }
            tracing::debug!(%player, ?choice, "saved player is not usable; ignoring it");
        }
    }
    catalog
        .players_for(platform, os)
        .into_iter()
        .find(|p| usable(p))
        .map(|p| SelectedPlayer {
            player: p.clone(),
            choice: Choice::CatalogOrder,
        })
}

/// What a saved choice applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Game(GameId),
    /// A canonical platform id (resolve aliases with [`Catalog::platform`] first).
    Platform(String),
}

impl Scope {
    fn key(&self) -> (&'static str, String) {
        match self {
            Self::Game(id) => ("game", id.to_string()),
            Self::Platform(slug) => ("platform", slug.clone()),
        }
    }
}

/// The saved choices for a game on a platform (canonical platform id).
pub fn load_preferences(
    conn: &Connection,
    server: ServerId,
    platform: &str,
    game: GameId,
) -> rusqlite::Result<Preferences> {
    let get = |scope: Scope| -> rusqlite::Result<Option<PlayerRef>> {
        let (kind, id) = scope.key();
        let stored: Option<String> = conn
            .query_row(
                "SELECT player_id FROM player_preference WHERE server_id = ?1 AND scope = ?2 AND scope_id = ?3",
                params![server.0, kind, id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(stored.and_then(|s| {
            s.parse()
                .inspect_err(|e| tracing::warn!(error = %e, "ignoring a stored player choice"))
                .ok()
        }))
    };
    Ok(Preferences {
        game: get(Scope::Game(game))?,
        platform: get(Scope::Platform(platform.to_owned()))?,
    })
}

/// Saves a choice, or clears it with `None`.
pub fn set_preference(
    conn: &Connection,
    server: ServerId,
    scope: &Scope,
    player: Option<&PlayerRef>,
) -> rusqlite::Result<()> {
    let (kind, id) = scope.key();
    match player {
        Some(p) => conn.execute(
            "INSERT INTO player_preference (server_id, scope, scope_id, player_id) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (server_id, scope, scope_id) DO UPDATE SET player_id = excluded.player_id",
            params![server.0, kind, id, p.id()],
        )?,
        None => conn.execute(
            "DELETE FROM player_preference WHERE server_id = ?1 AND scope = ?2 AND scope_id = ?3",
            params![server.0, kind, id],
        )?,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::InstallLocation;

    fn installed(ids: &[&str]) -> Vec<EmulatorInstall> {
        ids.iter()
            .map(|id| EmulatorInstall {
                id: (*id).to_owned(),
                location: InstallLocation::Executable(format!("/bin/{id}").into()),
                version: None,
                detected_at: "2026-01-01T00:00:00Z".into(),
                user_added: false,
            })
            .collect()
    }

    fn p(s: &str) -> PlayerRef {
        s.parse().unwrap()
    }

    #[test]
    fn player_ids_round_trip() {
        for s in ["retroarch:snes9x", "melonds", "custom.my-emu"] {
            assert_eq!(p(s).to_string(), s);
        }
        assert_eq!(p("retroarch:snes9x").core.as_deref(), Some("snes9x"));
        for bad in ["", ":x", "retroarch:", "a:b:c"] {
            assert!(bad.parse::<PlayerRef>().is_err(), "{bad}");
        }
    }

    /// Selection table: (game pref, platform pref, installed, os, expected player, expected choice).
    #[test]
    fn selection_table() {
        let catalog = Catalog::bundled().unwrap();
        type Row<'a> = (
            Option<&'a str>,
            Option<&'a str>,
            &'a [&'a str],
            Os,
            Option<(&'a str, Choice)>,
        );
        let rows: &[Row<'_>] = &[
            // Catalog order when nothing is saved.
            (
                None,
                None,
                &["retroarch"],
                Os::Linux,
                Some(("retroarch:snes9x", Choice::CatalogOrder)),
            ),
            // The game's choice wins over the platform's.
            (
                Some("retroarch:bsnes"),
                Some("retroarch:snes9x"),
                &["retroarch"],
                Os::Windows,
                Some(("retroarch:bsnes", Choice::Game)),
            ),
            // Platform choice when there is no game choice.
            (
                None,
                Some("retroarch:bsnes"),
                &["retroarch"],
                Os::Macos,
                Some(("retroarch:bsnes", Choice::Platform)),
            ),
            // A choice whose emulator is not installed is skipped.
            (
                Some("melonds"),
                None,
                &["retroarch"],
                Os::Android,
                Some(("retroarch:snes9x", Choice::CatalogOrder)),
            ),
            // A choice naming an unknown core is skipped.
            (
                Some("retroarch:nope"),
                None,
                &["retroarch"],
                Os::Android,
                Some(("retroarch:snes9x", Choice::CatalogOrder)),
            ),
            // Nothing installed.
            (None, None, &[], Os::Windows, None),
            (Some("retroarch:bsnes"), None, &[], Os::Windows, None),
        ];
        for (i, (game, platform, inst, os, want)) in rows.iter().enumerate() {
            let prefs = Preferences {
                game: game.map(p),
                platform: platform.map(p),
            };
            let got = select_player(catalog, *os, "snes", &prefs, &installed(inst));
            let want = want.map(|(player, choice)| SelectedPlayer {
                player: p(player),
                choice,
            });
            assert_eq!(got, want, "row {i}");
        }
    }

    #[test]
    fn catalog_order_follows_the_os() {
        let catalog = Catalog::bundled().unwrap();
        let none = Preferences::default();
        let both = installed(&["retroarch", "melonds"]);
        // melonDS standalone comes first for DS, but it only exists on Android.
        let android = select_player(catalog, Os::Android, "nds", &none, &both).unwrap();
        assert_eq!(android.player, p("melonds"));
        let windows = select_player(catalog, Os::Windows, "nds", &none, &both).unwrap();
        assert_eq!(windows.player, p("retroarch:melonds"));
        // Aliases resolve: `ps` is RomM's folder alias for psx.
        let psx = select_player(catalog, Os::Linux, "ps", &none, &both).unwrap();
        assert_eq!(psx.player, p("retroarch:swanstation"));
        assert_eq!(
            select_player(catalog, Os::Linux, "no-such-platform", &none, &both),
            None
        );
    }

    #[test]
    fn preferences_round_trip_through_the_database() {
        let conn = rd_db::open_in_memory().unwrap();
        let server = ServerId(1);
        assert_eq!(
            load_preferences(&conn, server, "snes", GameId(7)).unwrap(),
            Preferences::default()
        );
        set_preference(
            &conn,
            server,
            &Scope::Platform("snes".into()),
            Some(&p("retroarch:bsnes")),
        )
        .unwrap();
        set_preference(
            &conn,
            server,
            &Scope::Game(GameId(7)),
            Some(&p("retroarch:snes9x")),
        )
        .unwrap();
        set_preference(
            &conn,
            server,
            &Scope::Game(GameId(7)),
            Some(&p("retroarch:bsnes")),
        )
        .unwrap();
        let prefs = load_preferences(&conn, server, "snes", GameId(7)).unwrap();
        assert_eq!(prefs.game, Some(p("retroarch:bsnes")));
        assert_eq!(prefs.platform, Some(p("retroarch:bsnes")));
        // Another game and another server see only what applies to them.
        let other = load_preferences(&conn, server, "snes", GameId(8)).unwrap();
        assert_eq!(other.game, None);
        assert_eq!(
            load_preferences(&conn, ServerId(2), "snes", GameId(7)).unwrap(),
            Preferences::default()
        );
        set_preference(&conn, server, &Scope::Game(GameId(7)), None).unwrap();
        assert_eq!(
            load_preferences(&conn, server, "snes", GameId(7))
                .unwrap()
                .game,
            None
        );
    }
}
