//! Search (design 05 §5.5): parsing, ranking, filters, and speed on a
//! 30,000-game mirror.

use std::time::{Duration, Instant};

use rd_romm::Platform;
use rusqlite::{Connection, params};
use serde_json::json;

use super::{SERVER, db, rom};
use crate::mirror;
use crate::search::{
    Candidate, SearchFilters, SearchText, Term, Tier, natural_key, rank, rank_names, search_games,
    sort_ranked, words,
};

fn plain(words: &[&str]) -> Vec<Term> {
    words
        .iter()
        .map(|w| Term {
            text: (*w).to_owned(),
            prefix: true,
            phrase: None,
        })
        .collect()
}

#[test]
fn parses_words_phrases_and_exclusions() {
    let phrase = |w: &str, p: usize| Term {
        text: w.to_owned(),
        prefix: false,
        phrase: Some(p),
    };
    let cases: Vec<(&str, Vec<Term>, Vec<&str>)> = vec![
        ("", vec![], vec![]),
        ("   ", vec![], vec![]),
        ("Zelda", plain(&["zelda"]), vec![]),
        ("zel twi", plain(&["zel", "twi"]), vec![]),
        // Punctuation splits words, as the index's tokenizer does.
        (
            "Link's Awakening",
            plain(&["link", "s", "awakening"]),
            vec![],
        ),
        ("F-Zero", plain(&["f", "zero"]), vec![]),
        // Diacritics fold.
        ("Pokémon CAFÉ", plain(&["pokemon", "cafe"]), vec![]),
        // A quoted phrase: whole words, kept together.
        (
            "\"super mario\" world",
            vec![
                phrase("super", 0),
                phrase("mario", 0),
                Term {
                    text: "world".into(),
                    prefix: true,
                    phrase: None,
                },
            ],
            vec![],
        ),
        // An unclosed quote runs to the end.
        (
            "\"metal gear",
            vec![phrase("metal", 0), phrase("gear", 0)],
            vec![],
        ),
        // `-word` excludes; a hyphen inside a word does not.
        ("mario -kart", plain(&["mario"]), vec!["kart"]),
        ("-kart", vec![], vec!["kart"]),
        ("x-men -97", plain(&["x", "men"]), vec!["97"]),
        // FTS syntax never survives.
        ("a* OR b) NEAR(", plain(&["a", "or", "b", "near"]), vec![]),
        // At most eight terms.
        (
            "a b c d e f g h i j",
            plain(&["a", "b", "c", "d", "e", "f", "g", "h"]),
            vec![],
        ),
    ];
    for (input, terms, excluded) in cases {
        let t = SearchText::parse(input);
        assert_eq!(t.terms, terms, "{input:?}");
        assert_eq!(t.excluded, excluded, "{input:?}");
    }
}

#[test]
fn builds_well_formed_fts_queries() {
    let cases = [
        ("", None),
        ("-kart", None),
        ("zel twi", Some(r#""zel"* "twi"*"#)),
        (
            "\"super mario\" wor -kart",
            Some(r#""super mario" "wor"* NOT "kart"*"#),
        ),
        ("\"a\" \"b c\"", Some(r#""a" "b c""#)),
    ];
    for (input, want) in cases {
        assert_eq!(
            SearchText::parse(input).fts_query().as_deref(),
            want,
            "{input:?}"
        );
    }
}

fn tier_of(name: &str, alts: &[&str], query: &str) -> Tier {
    let c = Candidate {
        id: 1,
        name: name.into(),
        alternative_names: serde_json::to_string(alts).unwrap(),
        yours: false,
    };
    rank(&c, &SearchText::parse(query)).tier
}

#[test]
fn ranks_how_well_the_name_matched() {
    use Tier::*;
    let cases = [
        // (name, alternative names, query, tier)
        ("Mario", &[][..], "mario", Exact),
        ("MARIO", &[], "Mário", Exact),
        ("The Legend of Zelda", &[], "legend of zelda", Exact),
        ("The Legend of Zelda", &[], "the legend of zelda", Exact),
        ("Super Mario World", &[], "super mar", Prefix),
        ("Super Mario World", &[], "super", Prefix),
        ("The Legend of Zelda", &[], "legend", Prefix),
        ("Super Mario World", &[], "sup mar", InOrder),
        ("Paper Mario", &[], "mario", InOrder),
        ("Super Mario World", &[], "mario world", InOrder),
        ("Super Mario World", &[], "world mario", AnyOrder),
        ("Super Mario World", &[], "wor sup", AnyOrder),
        // A phrase needs its words together and in order.
        ("Super Mario World", &[], "\"mario world\"", InOrder),
        ("Super Mario World", &[], "\"world mario\"", Elsewhere),
        ("Super Mario World", &[], "\"mar world\"", Elsewhere),
        ("Mario Kart", &["Super Mario Kart"], "super", OtherName),
        ("Rockman", &["Mega Man"], "mega man", OtherName),
        // Matched the file name, a company or the platform only.
        ("Pocket Monsters", &[], "nintendo", Elsewhere),
    ];
    for (name, alts, query, want) in cases {
        assert_eq!(tier_of(name, alts, query), want, "{name:?} for {query:?}");
    }
}

#[test]
fn orders_by_tier_then_yours_then_shorter_then_name() {
    let text = SearchText::parse("mario");
    let mk = |id: i64, name: &str, yours: bool| Candidate {
        id,
        name: name.into(),
        alternative_names: "[]".into(),
        yours,
    };
    let all: Vec<_> = [
        mk(1, "Paper Mario", false),
        mk(2, "Mario Kart 64", false),
        mk(3, "Mario", false),
        mk(4, "Mario Party 10", true),
        mk(5, "Mario Party 2", false),
        mk(6, "Mario Kart", false),
        mk(7, "Dr. Mario", true),
        mk(8, "Paper Mario", false),
    ]
    .into_iter()
    .map(|c| rank(&c, &text))
    .collect();
    // Exact; prefix (yours first, then fewer words, then natural order:
    // "Party 2" before "Party 10"); in order (yours first, then name and id).
    let want = [3, 4, 6, 2, 5, 7, 1, 8];
    for keep in 0..=all.len() + 1 {
        let mut ranked = all.clone();
        sort_ranked(&mut ranked, keep.min(all.len()));
        let order: Vec<i64> = ranked.iter().take(keep).map(|r| r.id).collect();
        assert_eq!(order, want[..keep.min(want.len())], "first {keep}");
    }
    assert!(natural_key("Mario Party 2") < natural_key("Mario Party 10"));
    assert_eq!(natural_key("Pokémon 007"), "pokemon 00000000000000000007");
}

#[test]
fn ranks_platform_and_collection_names() {
    let text = SearchText::parse("snes");
    assert_eq!(
        rank_names(["Super Nintendo", "snes"], &text),
        Some(Tier::Exact)
    );
    let text = SearchText::parse("nin");
    assert_eq!(
        rank_names(["Super Nintendo", "snes"], &text),
        Some(Tier::InOrder)
    );
    assert_eq!(rank_names(["Game Boy", "gb"], &text), None);
    // An excluded word rules a name out.
    let text = SearchText::parse("super -nintendo");
    assert_eq!(rank_names(["Super Nintendo"], &text), None);
    assert_eq!(words("Pokémon: Red/Blue"), vec!["pokemon", "red", "blue"]);
}

fn setup(conn: &Connection) {
    for (id, slug, name) in [(1, "gb", "Game Boy"), (2, "snes", "Super Nintendo")] {
        let p: Platform = serde_json::from_value(json!({
            "id": id, "slug": slug, "fs_slug": slug, "name": name, "rom_count": 3
        }))
        .unwrap();
        mirror::upsert_platform(conn, SERVER, &p).unwrap();
    }
    let games: &[(i64, i64, &str, &[&str])] = &[
        (1, 2, "Super Mario World", &[]),
        (2, 2, "Mario Paint", &[]),
        (3, 1, "Dr. Mario", &[]),
        (4, 1, "Super Mario Land", &["Mario Land"]),
        (5, 2, "Mario", &[]),
        (6, 2, "Kirby Super Star", &["Kirby's Fun Pak"]),
        (7, 1, "Tetris", &[]),
    ];
    for (id, platform, name, alts) in games {
        let slug = if *platform == 1 { "gb" } else { "snes" };
        let r = rom(json!({
            "id": id, "platform_id": platform, "platform_slug": slug, "platform_fs_slug": slug,
            "name": name, "fs_name": format!("{name} (USA).{slug}"),
            "fs_name_no_ext": format!("{name} (USA)"),
            "alternative_names": alts,
            "metadatum": {"genres": ["Platform"], "developers": ["Nintendo"]},
            "files": [{"id": id * 10, "rom_id": id, "file_name": format!("{name}.{slug}"),
                       "file_size_bytes": 1000, "category": "game"}],
            "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z",
        }));
        mirror::upsert_game(conn, SERVER, &r, true).unwrap();
    }
}

fn hits(conn: &Connection, q: &str, f: SearchFilters) -> Vec<i64> {
    search_games(conn, SERVER, &SearchText::parse(q), f, 0, 50)
        .unwrap()
        .rows
        .iter()
        .map(|g| g.id)
        .collect()
}

#[test]
fn searches_the_mirror_ranked_with_filters() {
    let db = db();
    let conn = db.lock().unwrap();
    setup(&conn);
    conn.execute_batch(
        "INSERT INTO install (server_id, game_id, state) VALUES (1, 3, 'installed');",
    )
    .unwrap();
    let all = SearchFilters::default();
    // Exact, prefix, then in order: Dr. Mario is installed, so it leads
    // its tier, then the natural name order.
    assert_eq!(hits(&conn, "mario", all), vec![5, 2, 3, 4, 1]);
    // Mario and Mario Paint match too, through their platform's name
    // ("Super Nintendo"), so they come last.
    assert_eq!(hits(&conn, "super mar", all), vec![4, 1, 5, 2]);
    // An alternative name, the developer, the platform.
    assert_eq!(hits(&conn, "fun pak", all), vec![6]);
    assert_eq!(hits(&conn, "nintendo", all).len(), 7);
    // All three through the platform: yours first, then fewer extra words.
    assert_eq!(hits(&conn, "game boy", all), vec![3, 7, 4]);
    // Exclusions and phrases.
    assert_eq!(hits(&conn, "mario -paint", all), vec![5, 3, 4, 1]);
    // An exclusion applies to every indexed field: both SNES games are on
    // "Super Nintendo".
    assert_eq!(hits(&conn, "mario -super", all), vec![3]);
    assert_eq!(hits(&conn, "\"mario world\"", all), vec![1]);
    // Filters.
    let gb = SearchFilters {
        platform_id: Some(1),
        ..all
    };
    assert_eq!(hits(&conn, "mario", gb), vec![3, 4]);
    let installed = SearchFilters {
        installed_only: true,
        ..all
    };
    assert_eq!(hits(&conn, "mario", installed), vec![3]);
    let favourites = SearchFilters {
        favorites_only: true,
        ..all
    };
    assert!(hits(&conn, "mario", favourites).is_empty());
    // Nothing to search for.
    assert!(hits(&conn, "", all).is_empty());
    assert!(hits(&conn, "-mario", all).is_empty());
    // Paging the ranked list.
    let page = search_games(&conn, SERVER, &SearchText::parse("mario"), all, 2, 2).unwrap();
    assert_eq!(page.total, 5);
    assert_eq!(
        page.rows.iter().map(|g| g.id).collect::<Vec<_>>(),
        vec![3, 4]
    );
    assert_eq!(page.tiers, vec![Tier::InOrder, Tier::InOrder]);
}

/// Fills the mirror with `n` synthetic games over 40 platforms, straight
/// into the tables (the sync path is tested elsewhere).
fn synthetic(conn: &mut Connection, n: i64) {
    const A: &[&str] = &[
        "Super", "Mega", "Tiny", "Crystal", "Shadow", "Neon", "Iron", "Golden", "Silent", "Hyper",
        "Lunar", "Solar", "Pixel", "Turbo", "Royal", "Wild", "Frozen", "Burning", "Hidden",
        "Electric",
    ];
    const B: &[&str] = &[
        "Mario",
        "Knight",
        "Dragon",
        "Racer",
        "Quest",
        "Garden",
        "Saga",
        "Tactics",
        "Island",
        "Circuit",
        "Legend",
        "Kingdom",
        "Pilot",
        "Harbor",
        "Dungeon",
        "Ninja",
        "Comet",
        "Mansion",
        "Valley",
        "Odyssey",
        "Arena",
        "Frontier",
        "Labyrinth",
        "Rally",
        "Station",
    ];
    const C: &[&str] = &[
        "",
        " II",
        " III",
        " 64",
        " Advance",
        " DX",
        " Deluxe",
        " Returns",
        " Origins",
        " Zero",
        " Adventure",
        " World",
        " Party",
        " Remix",
        " Legends",
    ];
    let tx = conn.transaction().unwrap();
    for p in 1..=40 {
        tx.execute(
            "INSERT INTO platform (server_id, id, slug, fs_slug, name) VALUES (1, ?1, ?2, ?2, ?3)",
            params![p, format!("p{p}"), format!("Platform {p}")],
        )
        .unwrap();
    }
    {
        let mut game = tx
            .prepare(
                "INSERT INTO game (server_id, id, platform_id, name, sort_name, fs_name, fs_name_no_ext)
                 VALUES (1, ?1, ?2, ?3, ?3, ?4, ?3)",
            )
            .unwrap();
        let mut fts = tx
            .prepare(
                "INSERT INTO game_fts (rowid, name, alternative_names, fs_name, companies, genres, platform,
                                       server_id, game_id)
                 VALUES (?1, ?2, '', ?3, ?4, 'Action', ?5, 1, ?6)",
            )
            .unwrap();
        for id in 1..=n {
            let i = id as usize;
            let name = format!(
                "{} {}{}",
                A[i % A.len()],
                B[(i / A.len()) % B.len()],
                C[(i / (A.len() * B.len())) % C.len()]
            );
            let name = if i > A.len() * B.len() * C.len() {
                format!("{name} {}", i / (A.len() * B.len() * C.len()) + 1)
            } else {
                name
            };
            let platform = 1 + id % 40;
            let file = format!("{name} (USA).bin");
            game.execute(params![id, platform, name, file]).unwrap();
            fts.execute(params![
                mirror::fts_rowid(SERVER, id),
                name,
                file,
                format!("Studio {}", id % 300),
                format!("Platform {platform} p{platform}"),
                id
            ])
            .unwrap();
        }
    }
    tx.execute_batch(
        "INSERT INTO install (server_id, game_id, state)
           SELECT 1, id, 'installed' FROM game WHERE id % 50 = 0;",
    )
    .unwrap();
    tx.commit().unwrap();
}

/// Design 05 §5.9: search stays instant on a 30,000-game mirror. The
/// budget is generous because tests run RommDeck's code unoptimised (SQLite
/// itself is optimised in debug builds too: `core/Cargo.toml`); the timings
/// print with `--nocapture`.
#[test]
fn search_is_instant_on_thirty_thousand_games() {
    let db = db();
    let mut conn = db.lock().unwrap();
    synthetic(&mut conn, 30_000);
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM game", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 30_000);
    let budget = Duration::from_millis(600);
    let queries = [
        "s",     // one letter: the widest prefix
        "super", // a word in 1,500 names
        "mar",   // a prefix
        "super mario",
        "neon racer adv",
        "\"golden dragon\"",
        "mario -super",
        "platform 7",
        "zzzz", // nothing
    ];
    for f in [
        SearchFilters::default(),
        SearchFilters {
            installed_only: true,
            ..SearchFilters::default()
        },
    ] {
        for q in queries {
            let text = SearchText::parse(q);
            // Warm the statement cache once, then time the typical keystroke.
            search_games(&conn, SERVER, &text, f, 0, 60).unwrap();
            let start = Instant::now();
            let hits = search_games(&conn, SERVER, &text, f, 0, 60).unwrap();
            let took = start.elapsed();
            println!(
                "search {q:?} (installed only: {}): {} matches, first {:?}, {took:?}",
                f.installed_only,
                hits.total,
                hits.rows.first().map(|r| &r.name),
            );
            assert!(took < budget, "{q:?} took {took:?}");
        }
    }
    // The ranking puts the best names first even in a big list.
    let hits = search_games(
        &conn,
        SERVER,
        &SearchText::parse("super mario"),
        SearchFilters::default(),
        0,
        5,
    )
    .unwrap();
    assert!(hits.total > 50);
    assert_eq!(hits.tiers[0], Tier::Exact);
    assert_eq!(hits.rows[0].name, "Super Mario");
}
