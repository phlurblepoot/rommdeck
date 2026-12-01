//! The save history on the game page (design 03 §3.6, 05 §5.4): what
//! retention keeps and why, and what restore, pin and export do. These are
//! pure decisions with table-driven tests; [`crate::SyncEngine`] applies
//! them under the game's lock.
//!
//! * **Retention** keeps a line's newest versions plus every head, pinned,
//!   unsynced and open-conflict version ([`retention`]). Pinning is exactly
//!   "excluded from retention".
//! * **Restore** writes a version back as a *new* head (source `restore`)
//!   through the one writer, which backs up what is on disk first. Nothing is
//!   deleted: the replaced head stays in the vault, and if it never reached
//!   the server it stays unsynced and so is kept. Until the server confirms
//!   it, the restored head is a local change whatever its bytes
//!   (`DecisionInput::restored`), so it uploads, or is asked about when
//!   another device moved on meanwhile, and is never silently replaced by a
//!   download ([`plan_restore`]).
//! * **Pin** sets the vault flag and, on a RomM 5.5 channel line, pins the
//!   version's snapshot on the server too ([`plan_pin`]).
//! * **Export** copies a version's bytes as stored (a multi-file unit is its
//!   zip) to a file named by [`export_file_name`].

use chrono::{DateTime, Utc};
use rd_model::Lineage;

use crate::ledger::ServerKind;
use crate::vault::{LineKey, SaveVersion};

// ---------------------------------------------------------------- retention

/// Why retention keeps a version: the first reason that applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeepReason {
    /// The version that should be on disk.
    Head,
    /// The user pinned it.
    Pinned,
    /// Not confirmed on the server yet.
    Unsynced,
    /// Part of an open conflict.
    Conflict,
    /// Among the newest `keep` versions of its line.
    Recent,
}

/// What the next prune does with a version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retention {
    Kept(KeepReason),
    /// Older than the newest `keep` and nothing else protects it: the next
    /// prune removes it (unless it is pinned first).
    Prunable,
}

/// What retention looks at for one version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RetentionFacts {
    pub is_head: bool,
    pub pinned: bool,
    pub dirty: bool,
    pub in_conflict: bool,
}

impl RetentionFacts {
    pub fn of(v: &SaveVersion, in_conflict: bool) -> Self {
        Self {
            is_head: v.is_head,
            pinned: v.pinned,
            dirty: v.dirty,
            in_conflict,
        }
    }
}

/// Retention for one line's versions, given newest first (design 03 §3.6:
/// the last `keep` versions, plus every dirty, pinned and open-conflict
/// version, and the head).
pub fn retention(versions: &[RetentionFacts], keep: usize) -> Vec<Retention> {
    versions
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let reason = if v.is_head {
                KeepReason::Head
            } else if v.pinned {
                KeepReason::Pinned
            } else if v.dirty {
                KeepReason::Unsynced
            } else if v.in_conflict {
                KeepReason::Conflict
            } else if i < keep {
                KeepReason::Recent
            } else {
                return Retention::Prunable;
            };
            Retention::Kept(reason)
        })
        .collect()
}

// ------------------------------------------------------------------ restore

/// Where the game's saves are now, as the locator says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveLocation<'a> {
    /// The line the game's player and chosen slot write.
    Line(&'a LineKey),
    /// The player has no save profile.
    Unsupported,
    /// The save folder cannot be read.
    Unreadable(&'a str),
}

/// Why a version cannot be restored now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreBlock {
    /// The game is running, or a crashed session is not recovered yet.
    Running,
    /// The game's player has no save profile, so RommDeck cannot write its
    /// saves.
    Unsupported,
    /// The save folder cannot be read (rule 4: unreadable is not absent).
    Unreadable(String),
    /// Another emulator or file format made it; the game's player would not
    /// read it. Converting between lineages is a later feature (§3.4).
    OtherLineage { version: Lineage, current: Lineage },
    /// A conflict waits on the line restores would write: answer it first.
    ConflictOpen,
}

/// What restoring a version does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreDecision {
    /// The line's head already holds these bytes: nothing to do.
    AlreadyCurrent,
    /// Write it as the new head of `into`. `other_slot` when it comes from
    /// another playthrough of the same game and lineage (it is copied into
    /// the playthrough being played).
    Restore {
        into: LineKey,
        other_slot: bool,
    },
    Blocked(RestoreBlock),
}

impl RestoreDecision {
    pub fn is_possible(&self) -> bool {
        matches!(self, Self::Restore { .. })
    }
}

/// What [`plan_restore`] looks at.
#[derive(Debug, Clone, Copy)]
pub struct RestoreFacts<'a> {
    pub version: &'a SaveVersion,
    pub location: SaveLocation<'a>,
    /// The game is being launched or played.
    pub running: bool,
    /// A conflict is open on the line restores would write.
    pub conflict_open: bool,
    /// The content hash of that line's head (after the disk check, when
    /// restoring for real).
    pub head_hash: Option<&'a str>,
}

/// Whether and where a version can be restored. Checks run in this order:
/// running, save location, lineage, open conflict, then whether the head
/// already holds the bytes.
pub fn plan_restore(f: &RestoreFacts<'_>) -> RestoreDecision {
    use RestoreDecision::Blocked;
    if f.running {
        return Blocked(RestoreBlock::Running);
    }
    let line = match f.location {
        SaveLocation::Line(l) => l,
        SaveLocation::Unsupported => return Blocked(RestoreBlock::Unsupported),
        SaveLocation::Unreadable(r) => return Blocked(RestoreBlock::Unreadable(r.to_owned())),
    };
    let v = &f.version.line;
    if v.server_id != line.server_id || v.game_id != line.game_id || v.lineage != line.lineage {
        return Blocked(RestoreBlock::OtherLineage {
            version: v.lineage.clone(),
            current: line.lineage.clone(),
        });
    }
    if f.conflict_open {
        return Blocked(RestoreBlock::ConflictOpen);
    }
    if f.head_hash == Some(f.version.content_hash.as_str()) {
        return RestoreDecision::AlreadyCurrent;
    }
    RestoreDecision::Restore {
        into: line.clone(),
        other_slot: v.slot != line.slot,
    }
}

// ---------------------------------------------------------------------- pin

/// What pinning (or unpinning) a version does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinPlan {
    /// The vault's flag changes.
    pub local: bool,
    /// Also set the pin of this snapshot on the RomM 5.5 server (03 §3.13),
    /// so the server's retention (10 per channel) keeps it too. Sent even
    /// when the local flag is already set, so a pin the server missed (it
    /// was offline) is sent again.
    pub server_snapshot: Option<i64>,
}

/// Pin `version` (`pinned`) or unpin it. `line_kind` is how its line syncs
/// (the ledger's `server_kind`), when it has synced at all. Only a version
/// the server confirmed has a snapshot to pin; a 5.4 save has no pin.
pub fn plan_pin(version: &SaveVersion, pinned: bool, line_kind: Option<ServerKind>) -> PinPlan {
    let server_snapshot = match line_kind {
        Some(ServerKind::Channel) if !version.dirty => version
            .server_ref
            .as_deref()
            .and_then(|r| r.parse::<i64>().ok()),
        _ => None,
    };
    PinPlan {
        local: version.pinned != pinned,
        server_snapshot,
    }
}

// ------------------------------------------------------------------- export

/// The file name a version exports as:
/// `<game> - <slot> - <YYYY-MM-DD HH.MM.SS>.<ext>`, the time in UTC (the
/// name says so), the extension the lineage's, or `zip` for a multi-file or
/// folder unit (`archive`). Characters that Windows, macOS, Linux or
/// Android's shared storage reject are replaced, and the name is kept under
/// 200 bytes.
pub fn export_file_name(
    game_name: &str,
    slot: &str,
    created_at: DateTime<Utc>,
    ext: &str,
    archive: bool,
) -> String {
    let clean = |s: &str| -> String {
        let mut out: String = s
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
                c if c.is_control() => ' ',
                c => c,
            })
            .collect();
        // Windows drops trailing dots and spaces; leading dots hide files.
        out = out.trim().trim_matches('.').trim().to_owned();
        out
    };
    let mut game = clean(game_name);
    if game.is_empty() {
        game = "Save".into();
    }
    // Leave room for the rest of the name in a 255-byte file-name limit.
    while game.len() > 120 {
        game.pop();
    }
    let slot = clean(slot);
    let ext = if archive {
        "zip".to_owned()
    } else {
        let e = clean(ext);
        if e.is_empty() { "sav".to_owned() } else { e }
    };
    let when = created_at.format("%Y-%m-%d %H.%M.%S UTC");
    if slot.is_empty() {
        format!("{game} - {when}.{ext}")
    } else {
        format!("{game} - {slot} - {when}.{ext}")
    }
}

/// `name`, or `name (2)`, `name (3)`… before the extension: the first that
/// `taken` says is free.
pub fn unique_file_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|candidate| !taken(candidate))
        .expect("an unbounded range finds a free name")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use rd_model::{GameId, SaveSource, SaveVersionId, ServerId};

    fn facts(is_head: bool, pinned: bool, dirty: bool, in_conflict: bool) -> RetentionFacts {
        RetentionFacts {
            is_head,
            pinned,
            dirty,
            in_conflict,
        }
    }

    #[test]
    fn retention_table() {
        use KeepReason::*;
        use Retention::*;
        let plain = facts(false, false, false, false);
        let cases: Vec<(&str, Vec<RetentionFacts>, usize, Vec<Retention>)> = vec![
            (
                "the newest `keep` are kept, the rest pruned",
                vec![plain; 4],
                2,
                vec![Kept(Recent), Kept(Recent), Prunable, Prunable],
            ),
            (
                "the head is kept wherever it is",
                vec![plain, plain, facts(true, false, false, false)],
                1,
                vec![Kept(Recent), Prunable, Kept(Head)],
            ),
            (
                "pinned, unsynced and conflict versions survive",
                vec![
                    plain,
                    facts(false, true, false, false),
                    facts(false, false, true, false),
                    facts(false, false, false, true),
                    plain,
                ],
                1,
                vec![
                    Kept(Recent),
                    Kept(Pinned),
                    Kept(Unsynced),
                    Kept(Conflict),
                    Prunable,
                ],
            ),
            (
                "the first reason wins: a pinned recent version says pinned",
                vec![
                    facts(false, true, true, true),
                    facts(true, true, false, false),
                ],
                5,
                vec![Kept(Pinned), Kept(Head)],
            ),
            (
                "keep 0 keeps only protected ones",
                vec![plain],
                0,
                vec![Prunable],
            ),
            ("nothing in, nothing out", vec![], 3, vec![]),
        ];
        for (name, input, keep, expect) in cases {
            assert_eq!(retention(&input, keep), expect, "{name}");
        }
    }

    fn lineage(emulator: &str, ext: &str) -> Lineage {
        Lineage {
            emulator: emulator.into(),
            ext: ext.into(),
        }
    }

    fn line(slot: &str, lin: Lineage) -> LineKey {
        LineKey::new(ServerId(1), GameId(7), slot, lin)
    }

    fn version(slot: &str, lin: Lineage, hash: &str) -> SaveVersion {
        SaveVersion {
            id: SaveVersionId(3),
            line: line(slot, lin),
            content_hash: hash.into(),
            identity_hash: hash.into(),
            size: 4,
            blob_path: format!("blobs/xx/{hash}"),
            created_at: Utc.with_ymd_and_hms(2026, 11, 29, 21, 3, 0).unwrap(),
            source: SaveSource::Session,
            origin_device: Some("dev".into()),
            session_id: None,
            dirty: false,
            pinned: false,
            is_head: false,
            server_ref: Some("42".into()),
            note: None,
            parent_id: None,
        }
    }

    #[test]
    fn restore_table() {
        use RestoreDecision::*;
        let snes = lineage("snes9x", "srm");
        let auto = line("autosave", snes.clone());
        let v = version("autosave", snes.clone(), "old");
        let other_slot = version("From Desktop, 2026-11-20 10:00", snes.clone(), "old");
        let other_core = version("autosave", lineage("bsnes", "srm"), "old");
        let base = RestoreFacts {
            version: &v,
            location: SaveLocation::Line(&auto),
            running: false,
            conflict_open: false,
            head_hash: Some("new"),
        };
        let cases: Vec<(&str, RestoreFacts<'_>, RestoreDecision)> = vec![
            (
                "an older version of the line: restore into it",
                base,
                Restore {
                    into: auto.clone(),
                    other_slot: false,
                },
            ),
            (
                "no head yet (the save was deleted): restore",
                RestoreFacts {
                    head_hash: None,
                    ..base
                },
                Restore {
                    into: auto.clone(),
                    other_slot: false,
                },
            ),
            (
                "the head already holds the bytes: nothing to do",
                RestoreFacts {
                    head_hash: Some("old"),
                    ..base
                },
                AlreadyCurrent,
            ),
            (
                "another playthrough of the same lineage: copied into the current one",
                RestoreFacts {
                    version: &other_slot,
                    ..base
                },
                Restore {
                    into: auto.clone(),
                    other_slot: true,
                },
            ),
            (
                "the game is running",
                RestoreFacts {
                    running: true,
                    ..base
                },
                Blocked(RestoreBlock::Running),
            ),
            (
                "running wins over everything else",
                RestoreFacts {
                    running: true,
                    location: SaveLocation::Unsupported,
                    conflict_open: true,
                    ..base
                },
                Blocked(RestoreBlock::Running),
            ),
            (
                "no save profile",
                RestoreFacts {
                    location: SaveLocation::Unsupported,
                    ..base
                },
                Blocked(RestoreBlock::Unsupported),
            ),
            (
                "unreadable save folder",
                RestoreFacts {
                    location: SaveLocation::Unreadable("permission denied"),
                    ..base
                },
                Blocked(RestoreBlock::Unreadable("permission denied".into())),
            ),
            (
                "another emulator's save",
                RestoreFacts {
                    version: &other_core,
                    ..base
                },
                Blocked(RestoreBlock::OtherLineage {
                    version: lineage("bsnes", "srm"),
                    current: snes.clone(),
                }),
            ),
            (
                "an open conflict holds the line",
                RestoreFacts {
                    conflict_open: true,
                    ..base
                },
                Blocked(RestoreBlock::ConflictOpen),
            ),
            (
                "an open conflict is reported even when the bytes are current",
                RestoreFacts {
                    conflict_open: true,
                    head_hash: Some("old"),
                    ..base
                },
                Blocked(RestoreBlock::ConflictOpen),
            ),
        ];
        for (name, f, expect) in cases {
            assert_eq!(plan_restore(&f), expect, "{name}");
        }
        assert!(plan_restore(&base).is_possible());
        assert!(
            !plan_restore(&RestoreFacts {
                running: true,
                ..base
            })
            .is_possible()
        );
    }

    #[test]
    fn pin_table() {
        let snes = lineage("snes9x", "srm");
        let clean = version("autosave", snes.clone(), "h");
        let dirty = SaveVersion {
            dirty: true,
            server_ref: None,
            ..clean.clone()
        };
        let pinned = SaveVersion {
            pinned: true,
            ..clean.clone()
        };
        let no_ref = SaveVersion {
            server_ref: None,
            ..clean.clone()
        };
        let cases = [
            (
                "5.4 line: local only",
                &clean,
                true,
                Some(ServerKind::Slot),
                PinPlan {
                    local: true,
                    server_snapshot: None,
                },
            ),
            (
                "5.5 line: the snapshot too",
                &clean,
                true,
                Some(ServerKind::Channel),
                PinPlan {
                    local: true,
                    server_snapshot: Some(42),
                },
            ),
            (
                "5.5, not on the server yet: local only",
                &dirty,
                true,
                Some(ServerKind::Channel),
                PinPlan {
                    local: true,
                    server_snapshot: None,
                },
            ),
            (
                "5.5, no snapshot id: local only",
                &no_ref,
                true,
                Some(ServerKind::Channel),
                PinPlan {
                    local: true,
                    server_snapshot: None,
                },
            ),
            (
                "never synced: local only",
                &clean,
                true,
                None,
                PinPlan {
                    local: true,
                    server_snapshot: None,
                },
            ),
            (
                "already pinned: the server is asked again",
                &pinned,
                true,
                Some(ServerKind::Channel),
                PinPlan {
                    local: false,
                    server_snapshot: Some(42),
                },
            ),
            (
                "unpin",
                &pinned,
                false,
                Some(ServerKind::Channel),
                PinPlan {
                    local: true,
                    server_snapshot: Some(42),
                },
            ),
        ];
        for (name, v, want, kind, expect) in cases {
            assert_eq!(plan_pin(v, want, kind), expect, "{name}");
        }
    }

    #[test]
    fn export_names() {
        let at = Utc.with_ymd_and_hms(2026, 11, 29, 21, 3, 7).unwrap();
        let cases = [
            (
                ("Sky Garden", "autosave", "srm", false),
                "Sky Garden - autosave - 2026-11-29 21.03.07 UTC.srm",
            ),
            (
                ("Sky Garden", "autosave", "srm", true),
                "Sky Garden - autosave - 2026-11-29 21.03.07 UTC.zip",
            ),
            (
                (
                    "What? Now: <Yes>/No|\"Maybe\"*",
                    "From Thor, 2026-11-20 10:00",
                    "srm",
                    false,
                ),
                "What- Now- -Yes--No--Maybe-- - From Thor, 2026-11-20 10-00 - 2026-11-29 21.03.07 UTC.srm",
            ),
            (
                ("..hidden. ", "", "", false),
                "hidden - 2026-11-29 21.03.07 UTC.sav",
            ),
            (
                ("", "autosave", "mcr", false),
                "Save - autosave - 2026-11-29 21.03.07 UTC.mcr",
            ),
        ];
        for ((game, slot, ext, archive), expect) in cases {
            assert_eq!(export_file_name(game, slot, at, ext, archive), expect);
        }
        let long = "x".repeat(400);
        assert!(export_file_name(&long, "autosave", at, "srm", false).len() < 200);
    }

    #[test]
    fn unique_names() {
        let taken = ["a.srm", "a (2).srm", "noext"];
        let is_taken = |n: &str| taken.contains(&n);
        assert_eq!(unique_file_name("b.srm", is_taken), "b.srm");
        assert_eq!(unique_file_name("a.srm", is_taken), "a (3).srm");
        assert_eq!(unique_file_name("noext", is_taken), "noext (2)");
    }
}
