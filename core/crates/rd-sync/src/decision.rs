//! The decision (design 03 §3.10): a pure function of four hashes, plus the
//! cross-check of RomM 5.4's negotiate verdict.
//!
//! * **L**: the local head after the disk check (`None`: no local save).
//! * **A**: the agreed local hash in the ledger.
//! * **S**: the server's current save (5.4: its hash; 5.5: its snapshot).
//! * **B**: the agreed server marker in the ledger (5.4: the server hash;
//!   5.5: the snapshot this device holds).
//!
//! L and A are in local hash space; S and B in the server's marker space. L is
//! compared with the server's *content hash* only to spot identical bytes, which
//! is why the content hash must be exactly RomM's.

/// A and B from the ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agreed<'a> {
    pub local: &'a str,
    pub server: &'a str,
}

/// S.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerSide<'a> {
    /// The server has no save in this line.
    Empty,
    /// The server's current save. `marker` is compared with B (5.4: the
    /// content hash; 5.5: the snapshot id); `content_hash` with L.
    Present {
        marker: &'a str,
        content_hash: Option<&'a str>,
    },
}

impl<'a> ServerSide<'a> {
    /// 5.4: the marker is the content hash.
    pub fn hash(h: &'a str) -> Self {
        Self::Present {
            marker: h,
            content_hash: Some(h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionInput<'a> {
    pub local: Option<&'a str>,
    pub ledger: Option<Agreed<'a>>,
    pub server: ServerSide<'a>,
    /// This device has played the game (a recorded play session or a version
    /// produced by a session here).
    pub played_here: bool,
    /// The local head is a restore the user chose from the save history that
    /// the server has not confirmed yet (design 03 §3.6). It is a local change
    /// whatever its bytes: L counts as different from A even when a restore
    /// brings back the very version the ledger agreed on, so an explicit
    /// restore is uploaded (or asked about) and never silently replaced by a
    /// download or a deletion. It also counts as play here.
    pub restored: bool,
}

/// What to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Upload,
    /// Download the server's save (the writer backs up first).
    Download,
    /// Both sides hold the same bytes: record agreement, move nothing.
    RecordAgreement,
    /// Ask the user (or store it as a pending conflict).
    Conflict,
    /// The server deleted the line: move the local save into the vault.
    FollowDeletion,
}

/// Which row of the §3.10 table matched (for tests, logs and the UI).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// L = A and S = B.
    InSync,
    /// L ≠ A and S = B.
    LocalChanged,
    /// L = A and S ≠ B.
    ServerChanged,
    /// Same bytes on both sides (L = S) while the ledger says something moved.
    SameBytes,
    /// L ≠ A, S ≠ B, L ≠ S.
    BothChanged,
    /// No ledger, server empty.
    FirstSyncServerEmpty,
    /// No ledger, server has a save, L = S.
    FirstSyncSameBytes,
    /// No ledger, server has a save, this device never played the game.
    FirstSyncNeverPlayed,
    /// No ledger, server has a save, played here, L ≠ S.
    FirstSyncDiffers,
    /// No local save, server has one.
    NoLocal,
    /// No local save and nothing on the server.
    NothingAnywhere,
    /// Server deleted the line, L = A.
    ServerDeletedUnchanged,
    /// Server deleted the line, L ≠ A.
    ServerDeletedChanged,
    /// The 5.4 cross-check turned the table's answer into a conflict.
    ServerVerdictConflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    pub action: Action,
    pub row: Row,
}

const fn v(action: Action, row: Row) -> Verdict {
    Verdict { action, row }
}

/// The §3.10 table.
pub fn decide(input: &DecisionInput<'_>) -> Verdict {
    let Some(l) = input.local else {
        return match input.server {
            ServerSide::Present { .. } => v(Action::Download, Row::NoLocal),
            ServerSide::Empty => v(Action::Nothing, Row::NothingAnywhere),
        };
    };
    match (input.ledger, input.server) {
        (Some(a), ServerSide::Empty) => {
            if l == a.local && !input.restored {
                v(Action::FollowDeletion, Row::ServerDeletedUnchanged)
            } else {
                v(Action::Conflict, Row::ServerDeletedChanged)
            }
        }
        (
            Some(a),
            ServerSide::Present {
                marker,
                content_hash,
            },
        ) => {
            let local_same = l == a.local && !input.restored;
            let server_same = marker == a.server;
            if local_same && server_same {
                return v(Action::Nothing, Row::InSync);
            }
            if content_hash == Some(l) {
                return v(Action::RecordAgreement, Row::SameBytes);
            }
            match (local_same, server_same) {
                (false, true) => v(Action::Upload, Row::LocalChanged),
                (true, false) => v(Action::Download, Row::ServerChanged),
                _ => v(Action::Conflict, Row::BothChanged),
            }
        }
        (None, ServerSide::Empty) => v(Action::Upload, Row::FirstSyncServerEmpty),
        (None, ServerSide::Present { content_hash, .. }) => {
            if content_hash == Some(l) {
                v(Action::RecordAgreement, Row::FirstSyncSameBytes)
            } else if !input.played_here && !input.restored {
                v(Action::Download, Row::FirstSyncNeverPlayed)
            } else {
                v(Action::Conflict, Row::FirstSyncDiffers)
            }
        }
    }
}

/// RomM 5.4's negotiate action for the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerVerdict {
    Upload,
    Download,
    Conflict,
    NoOp,
    Delete,
}

/// Cross-check the table against the server's negotiate verdict (§3.10, last
/// paragraph). The table, built from content hashes and the ledger, decides;
/// the server can only make it more careful: when the table would upload (the
/// local save is dirty) but the server says the server side moved
/// (`download`), saw a conflict, or says the version was deleted, it is a
/// conflict (Argosy's rule). The server never makes RommDeck move bytes the
/// hashes say are already in agreement.
pub fn cross_check(table: Verdict, server: ServerVerdict) -> Verdict {
    match (table.action, server) {
        (
            Action::Upload,
            ServerVerdict::Download | ServerVerdict::Conflict | ServerVerdict::Delete,
        ) => v(Action::Conflict, Row::ServerVerdictConflict),
        _ => table,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: &str = "local-hash";
    const A: &str = "agreed-local";
    const S: &str = "server-hash";
    const B: &str = "agreed-server";

    fn agreed(local: &'static str, server: &'static str) -> Option<Agreed<'static>> {
        Some(Agreed { local, server })
    }

    struct Case {
        name: &'static str,
        input: DecisionInput<'static>,
        expect: (Action, Row),
    }

    fn cases() -> Vec<Case> {
        use Action::*;
        let played = true;
        vec![
            Case {
                name: "L = A and S = B: nothing",
                input: DecisionInput {
                    local: Some(A),
                    ledger: agreed(A, B),
                    server: ServerSide::hash(B),
                    played_here: played,
                    restored: false,
                },
                expect: (Nothing, Row::InSync),
            },
            Case {
                name: "L != A and S = B: upload",
                input: DecisionInput {
                    local: Some(L),
                    ledger: agreed(A, B),
                    server: ServerSide::hash(B),
                    played_here: played,
                    restored: false,
                },
                expect: (Upload, Row::LocalChanged),
            },
            Case {
                name: "L = A and S != B: download",
                input: DecisionInput {
                    local: Some(A),
                    ledger: agreed(A, B),
                    server: ServerSide::hash(S),
                    played_here: played,
                    restored: false,
                },
                expect: (Download, Row::ServerChanged),
            },
            Case {
                name: "L != A, S != B, L = S: record agreement",
                input: DecisionInput {
                    local: Some(S),
                    ledger: agreed(A, B),
                    server: ServerSide::hash(S),
                    played_here: played,
                    restored: false,
                },
                expect: (RecordAgreement, Row::SameBytes),
            },
            Case {
                name: "L != A, S != B, L != S: conflict",
                input: DecisionInput {
                    local: Some(L),
                    ledger: agreed(A, B),
                    server: ServerSide::hash(S),
                    played_here: played,
                    restored: false,
                },
                expect: (Conflict, Row::BothChanged),
            },
            Case {
                name: "no ledger, server empty: upload",
                input: DecisionInput {
                    local: Some(L),
                    ledger: None,
                    server: ServerSide::Empty,
                    played_here: played,
                    restored: false,
                },
                expect: (Upload, Row::FirstSyncServerEmpty),
            },
            Case {
                name: "no ledger, server has a save, L = S: record agreement",
                input: DecisionInput {
                    local: Some(S),
                    ledger: None,
                    server: ServerSide::hash(S),
                    played_here: played,
                    restored: false,
                },
                expect: (RecordAgreement, Row::FirstSyncSameBytes),
            },
            Case {
                name: "no ledger, server has a save, never played here: download",
                input: DecisionInput {
                    local: Some(L),
                    ledger: None,
                    server: ServerSide::hash(S),
                    played_here: false,
                    restored: false,
                },
                expect: (Download, Row::FirstSyncNeverPlayed),
            },
            Case {
                name: "no ledger, server has a save, played here, L != S: conflict",
                input: DecisionInput {
                    local: Some(L),
                    ledger: None,
                    server: ServerSide::hash(S),
                    played_here: true,
                    restored: false,
                },
                expect: (Conflict, Row::FirstSyncDiffers),
            },
            Case {
                name: "no local save, server has one: download",
                input: DecisionInput {
                    local: None,
                    ledger: None,
                    server: ServerSide::hash(S),
                    played_here: played,
                    restored: false,
                },
                expect: (Download, Row::NoLocal),
            },
            Case {
                name: "no local save, server has one, with a ledger: download",
                input: DecisionInput {
                    local: None,
                    ledger: agreed(A, B),
                    server: ServerSide::hash(B),
                    played_here: played,
                    restored: false,
                },
                expect: (Download, Row::NoLocal),
            },
            Case {
                name: "no local save, nothing on the server: nothing",
                input: DecisionInput {
                    local: None,
                    ledger: agreed(A, B),
                    server: ServerSide::Empty,
                    played_here: played,
                    restored: false,
                },
                expect: (Nothing, Row::NothingAnywhere),
            },
            Case {
                name: "server deleted the line, L = A: follow the deletion",
                input: DecisionInput {
                    local: Some(A),
                    ledger: agreed(A, B),
                    server: ServerSide::Empty,
                    played_here: played,
                    restored: false,
                },
                expect: (FollowDeletion, Row::ServerDeletedUnchanged),
            },
            Case {
                name: "server deleted the line, L != A: conflict",
                input: DecisionInput {
                    local: Some(L),
                    ledger: agreed(A, B),
                    server: ServerSide::Empty,
                    played_here: played,
                    restored: false,
                },
                expect: (Conflict, Row::ServerDeletedChanged),
            },
            // 5.5: S and B are snapshot ids; L is compared with the snapshot's save hash.
            Case {
                name: "5.5: held snapshot is current, local changed: upload",
                input: DecisionInput {
                    local: Some(L),
                    ledger: agreed(A, "41"),
                    server: ServerSide::Present {
                        marker: "41",
                        content_hash: Some(A),
                    },
                    played_here: played,
                    restored: false,
                },
                expect: (Upload, Row::LocalChanged),
            },
            Case {
                name: "5.5: channel moved, local clean: download",
                input: DecisionInput {
                    local: Some(A),
                    ledger: agreed(A, "41"),
                    server: ServerSide::Present {
                        marker: "42",
                        content_hash: Some(S),
                    },
                    played_here: played,
                    restored: false,
                },
                expect: (Download, Row::ServerChanged),
            },
            Case {
                name: "5.5: channel moved to our bytes: record agreement",
                input: DecisionInput {
                    local: Some(L),
                    ledger: agreed(A, "41"),
                    server: ServerSide::Present {
                        marker: "42",
                        content_hash: Some(L),
                    },
                    played_here: played,
                    restored: false,
                },
                expect: (RecordAgreement, Row::SameBytes),
            },
            // A restore from the save history is a local change whatever its
            // bytes (design 03 §3.6): even the version the ledger agreed on.
            Case {
                name: "restore of the agreed version, server unchanged: agreement",
                input: DecisionInput {
                    local: Some(A),
                    ledger: agreed(A, A),
                    server: ServerSide::hash(A),
                    played_here: played,
                    restored: true,
                },
                expect: (RecordAgreement, Row::SameBytes),
            },
            Case {
                name: "restore of the agreed version, server moved on: conflict, not a download",
                input: DecisionInput {
                    local: Some(A),
                    ledger: agreed(A, B),
                    server: ServerSide::hash(S),
                    played_here: played,
                    restored: true,
                },
                expect: (Conflict, Row::BothChanged),
            },
            Case {
                name: "restore of an older version, server unchanged: upload",
                input: DecisionInput {
                    local: Some(L),
                    ledger: agreed(A, B),
                    server: ServerSide::hash(B),
                    played_here: played,
                    restored: true,
                },
                expect: (Upload, Row::LocalChanged),
            },
            Case {
                name: "restore, server deleted the line: conflict, not a deletion",
                input: DecisionInput {
                    local: Some(A),
                    ledger: agreed(A, B),
                    server: ServerSide::Empty,
                    played_here: played,
                    restored: true,
                },
                expect: (Conflict, Row::ServerDeletedChanged),
            },
            Case {
                name: "restore, no ledger, never played here: conflict, not a download",
                input: DecisionInput {
                    local: Some(L),
                    ledger: None,
                    server: ServerSide::hash(S),
                    played_here: false,
                    restored: true,
                },
                expect: (Conflict, Row::FirstSyncDiffers),
            },
            Case {
                name: "restore, no ledger, server empty: upload",
                input: DecisionInput {
                    local: Some(L),
                    ledger: None,
                    server: ServerSide::Empty,
                    played_here: false,
                    restored: true,
                },
                expect: (Upload, Row::FirstSyncServerEmpty),
            },
        ]
    }

    #[test]
    fn every_row_of_the_table() {
        let mut rows_seen = std::collections::HashSet::new();
        for c in cases() {
            let got = decide(&c.input);
            assert_eq!((got.action, got.row), c.expect, "{}", c.name);
            rows_seen.insert(format!("{:?}", got.row));
        }
        // Every table row (all but the cross-check's own) is exercised.
        assert_eq!(rows_seen.len(), 13, "{rows_seen:?}");
    }

    #[test]
    fn cross_check_table() {
        use Action::*;
        use ServerVerdict as SV;
        let table = |a: Action, r: Row| Verdict { action: a, row: r };
        let cases = [
            // Argosy's rule: the server says download but the local copy is dirty.
            (table(Upload, Row::LocalChanged), SV::Download, Conflict),
            (table(Upload, Row::LocalChanged), SV::Conflict, Conflict),
            (
                table(Upload, Row::FirstSyncServerEmpty),
                SV::Delete,
                Conflict,
            ),
            (table(Upload, Row::LocalChanged), SV::Upload, Upload),
            (table(Upload, Row::LocalChanged), SV::NoOp, Upload),
            // A clean local copy follows the hashes.
            (table(Download, Row::ServerChanged), SV::Download, Download),
            (table(Download, Row::ServerChanged), SV::Upload, Download),
            (table(Download, Row::ServerChanged), SV::Conflict, Download),
            (
                table(Download, Row::FirstSyncNeverPlayed),
                SV::Download,
                Download,
            ),
            // Agreement by hashes is never undone by the server.
            (
                table(RecordAgreement, Row::SameBytes),
                SV::Conflict,
                RecordAgreement,
            ),
            (table(Nothing, Row::InSync), SV::Conflict, Nothing),
            (table(Nothing, Row::InSync), SV::Download, Nothing),
            // Conflicts stay conflicts.
            (table(Conflict, Row::BothChanged), SV::NoOp, Conflict),
            (
                table(Conflict, Row::FirstSyncDiffers),
                SV::Download,
                Conflict,
            ),
            // Deletions follow the ledger.
            (
                table(FollowDeletion, Row::ServerDeletedUnchanged),
                SV::Delete,
                FollowDeletion,
            ),
            (
                table(FollowDeletion, Row::ServerDeletedUnchanged),
                SV::Upload,
                FollowDeletion,
            ),
        ];
        for (t, sv, expect) in cases {
            assert_eq!(cross_check(t, sv).action, expect, "{t:?} + {sv:?}");
        }
        assert_eq!(
            cross_check(table(Upload, Row::LocalChanged), SV::Download).row,
            Row::ServerVerdictConflict
        );
    }
}
