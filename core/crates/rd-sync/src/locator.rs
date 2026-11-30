//! Where a game's save lives (design 03 §3.5). The emulator crate implements
//! [`SaveLocator`] from its save profiles and `retroarch.cfg`; this crate has no
//! emulator-specific path rules. Tests use [`StaticLocator`].

use std::collections::HashMap;
use std::sync::Mutex;

use rd_model::{GameId, Lineage, Slot};

use crate::unit::UnitLayout;

/// The save unit of one game for one player (emulator or core).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveTarget {
    /// The save line (`autosave`, `hardcore`, or a named playthrough).
    pub slot: Slot,
    /// Emulator label (§3.4) and extension (`zip` for multi-file units).
    pub lineage: Lineage,
    /// Where the unit lives. It need not exist yet.
    pub layout: UnitLayout,
    /// `<rom stem>.<ext>`: the name the upload carries. Never a local path.
    pub upload_name: String,
    /// RomM 5.5: the `rom_file_id` channels are keyed on (the first disc's
    /// file for multi-disc games). `None` disables the 5.5 path for the game.
    pub rom_file_id: Option<i64>,
}

/// The locator's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Located {
    Found(SaveTarget),
    /// The location exists but cannot be read (e.g. Android storage access was
    /// revoked). Unreadable is not absent: no server action for the game.
    Unreadable {
        reason: String,
    },
    /// This player's saves cannot be synced (no save profile).
    Unsupported,
}

/// One locator for the whole app (§3.2 rule 2).
pub trait SaveLocator: Send + Sync {
    /// The save unit of `game` when played with `player` (e.g.
    /// `retroarch:snes9x`). `None` means the player the game would launch with.
    fn locate(&self, game: GameId, player: Option<&str>) -> Located;
}

/// A locator with fixed answers per game, for tests and the demo backend.
#[derive(Debug, Default)]
pub struct StaticLocator {
    targets: Mutex<HashMap<GameId, Located>>,
}

impl StaticLocator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, game: GameId, located: Located) {
        self.targets
            .lock()
            .expect("locator lock")
            .insert(game, located);
    }
}

impl SaveLocator for StaticLocator {
    fn locate(&self, game: GameId, _player: Option<&str>) -> Located {
        self.targets
            .lock()
            .expect("locator lock")
            .get(&game)
            .cloned()
            .unwrap_or(Located::Unsupported)
    }
}

/// Canonical emulator labels (§3.4): maps aliases (older or platform-specific
/// spellings) to the label every device uses, so a line's label never changes
/// between uploads.
#[derive(Debug, Clone, Default)]
pub struct LabelRules {
    aliases: HashMap<String, String>,
}

impl LabelRules {
    pub fn new() -> Self {
        Self::default()
    }

    /// Map `alias` to `canonical`.
    pub fn alias(mut self, alias: impl Into<String>, canonical: impl Into<String>) -> Self {
        self.aliases.insert(alias.into(), canonical.into());
        self
    }

    pub fn canonical<'a>(&'a self, label: &'a str) -> &'a str {
        self.aliases.get(label).map(String::as_str).unwrap_or(label)
    }

    pub fn canonical_lineage(&self, lineage: &Lineage) -> Lineage {
        Lineage {
            emulator: self.canonical(&lineage.emulator).to_owned(),
            ext: lineage.ext.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_rules_map_aliases_only() {
        let rules = LabelRules::new().alias("snes9x_libretro", "snes9x");
        assert_eq!(rules.canonical("snes9x_libretro"), "snes9x");
        assert_eq!(rules.canonical("mgba"), "mgba");
    }

    #[test]
    fn static_locator_defaults_to_unsupported() {
        let loc = StaticLocator::new();
        assert_eq!(loc.locate(GameId(1), None), Located::Unsupported);
        loc.set(
            GameId(1),
            Located::Unreadable {
                reason: "denied".into(),
            },
        );
        assert!(matches!(
            loc.locate(GameId(1), None),
            Located::Unreadable { .. }
        ));
    }
}
