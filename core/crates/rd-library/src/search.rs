//! Instant local search over the mirror (design 05 §5.5, 02 §2.8): what
//! the user typed is parsed into words, quoted phrases and exclusions, the
//! FTS5 index (`game_fts`) finds the candidates, and [`rank`] orders them.
//!
//! **Parsing** ([`SearchText::parse`]). Text is folded (lower case, common
//! Latin diacritics removed) and split on anything that is not a letter or
//! digit, as the index's `unicode61` tokenizer does. A word matches the
//! start of any indexed word (`zel twi` finds "The Legend of Zelda:
//! Twilight Princess"); `"…"` matches whole words next to each other; a word
//! after `-` leaves out the games it matches. At most [`MAX_TERMS`] terms
//! count. FTS syntax characters never reach the index, so no input can
//! break the query.
//!
//! **Ranking** ([`rank`]). The index matches names, alternative names, file
//! names, companies, genres and platform names; the rank says how well the
//! *name* matched, best first:
//!
//! | Tier | The query… | Example for `mario` / `super mar` |
//! |---|---|---|
//! | Exact | is the whole name (a leading "The", "A" or "An" may be left out) | "Mario" |
//! | Prefix | starts the name: whole words, the last one may be cut short | "Super Mario World" for `super mar` |
//! | In order | starts words of the name, in order | "Paper Mario" |
//! | Any order | starts words of the name, in any order | "World of Super Mario" for `mar sup` |
//! | Other name | starts words of one of RomM's alternative names | "Mario Bros." (alt) |
//! | Elsewhere | matched the file name, a company, a genre or the platform only | a game by Nintendo for `nint` |
//!
//! Within a tier, games that are yours (installed, a favourite, or played)
//! come first, then names with fewer words beyond the query, then the
//! natural name order. Platforms and collections are ranked the same way
//! by their names ([`rank_names`]).
//!
//! **Speed.** Ranking reads only ids, names and three flags for every
//! candidate, sorts them, then reads full rows for the requested page.
//! A test searches a 30,000-game mirror (`tests::search_tests`).

use rd_model::ServerId;
use rusqlite::types::Value;
use rusqlite::{Connection, params_from_iter};

use crate::natural_cmp;
use crate::query::{self, GameQuery, GameRow};

/// Terms beyond this many are ignored, so a pasted paragraph stays cheap.
pub const MAX_TERMS: usize = 8;

/// Words that may lead a name without counting against an exact or prefix
/// match ("The Legend of Zelda" for `legend of zelda`).
const ARTICLES: &[&str] = &["the", "a", "an"];

/// One positive term: a word, or a word of a quoted phrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    /// Folded text.
    pub text: String,
    /// Matches the start of a word (plain words) rather than a whole word
    /// (words of a quoted phrase).
    pub prefix: bool,
    /// Which phrase it belongs to, if any (terms of one phrase must be
    /// adjacent).
    pub phrase: Option<usize>,
}

/// What the user typed, parsed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchText {
    /// Positive terms in the order typed.
    pub terms: Vec<Term>,
    /// Folded words after `-`: matches are left out.
    pub excluded: Vec<String>,
}

impl SearchText {
    /// Parse what the user typed (see the module docs).
    pub fn parse(input: &str) -> Self {
        let mut out = SearchText::default();
        let mut phrase: Option<usize> = None;
        let mut phrases = 0usize;
        let mut word = String::new();
        // `-` right before a word (at the start, or after a space) excludes it.
        let mut negate = false;
        let mut at_word_start = true;

        let flush =
            |word: &mut String, negate: &mut bool, phrase: Option<usize>, out: &mut SearchText| {
                if word.is_empty() {
                    *negate = false;
                    return;
                }
                let text = std::mem::take(word);
                if *negate && phrase.is_none() {
                    if out.excluded.len() < MAX_TERMS {
                        out.excluded.push(text);
                    }
                } else if out.terms.len() < MAX_TERMS {
                    out.terms.push(Term {
                        text,
                        prefix: phrase.is_none(),
                        phrase,
                    });
                }
                *negate = false;
            };

        for c in input.chars() {
            if c == '"' {
                flush(&mut word, &mut negate, phrase, &mut out);
                phrase = match phrase {
                    Some(_) => None,
                    None => {
                        phrases += 1;
                        Some(phrases - 1)
                    }
                };
                at_word_start = true;
                continue;
            }
            if c.is_alphanumeric() {
                for f in c.to_lowercase() {
                    word.push(fold(f));
                }
                at_word_start = false;
                continue;
            }
            flush(&mut word, &mut negate, phrase, &mut out);
            if c == '-' && at_word_start && phrase.is_none() {
                negate = true;
            } else {
                negate = false;
                at_word_start = c.is_whitespace();
            }
        }
        flush(&mut word, &mut negate, phrase, &mut out);
        out
    }

    /// Nothing to search for (empty, or only exclusions).
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// The FTS5 query: each plain word as a prefix, each phrase quoted,
    /// joined by AND, then each exclusion with NOT. `None` when there is
    /// nothing to search for.
    pub fn fts_query(&self) -> Option<String> {
        if self.terms.is_empty() {
            return None;
        }
        let mut parts: Vec<String> = Vec::new();
        let mut i = 0;
        while i < self.terms.len() {
            let t = &self.terms[i];
            match t.phrase {
                None => {
                    parts.push(format!("\"{}\"*", t.text));
                    i += 1;
                }
                Some(p) => {
                    let words: Vec<&str> = self.terms[i..]
                        .iter()
                        .take_while(|t| t.phrase == Some(p))
                        .map(|t| t.text.as_str())
                        .collect();
                    i += words.len();
                    parts.push(format!("\"{}\"", words.join(" ")));
                }
            }
        }
        let mut q = parts.join(" ");
        for x in &self.excluded {
            q.push_str(&format!(" NOT \"{x}\"*"));
        }
        Some(q)
    }
}

/// Lower-case `c` is folded to its base letter for the common Latin
/// diacritics, as the index's `remove_diacritics` does.
fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' | 'ħ' => 'h',
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' | 'ŧ' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

/// The folded words of a name, split as the index splits them.
pub fn words(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            for f in c.to_lowercase() {
                word.push(fold(f));
            }
        } else if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// How well a name matched, best first (see the module docs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Exact,
    Prefix,
    InOrder,
    AnyOrder,
    OtherName,
    Elsewhere,
}

fn term_matches(t: &Term, word: &str) -> bool {
    if t.prefix {
        word.starts_with(t.text.as_str())
    } else {
        word == t.text
    }
}

/// Every phrase's words are adjacent at `positions` (one per term).
fn phrases_adjacent(terms: &[Term], positions: &[usize]) -> bool {
    terms
        .windows(2)
        .zip(positions.windows(2))
        .all(|(t, p)| t[0].phrase.is_none() || t[0].phrase != t[1].phrase || p[1] == p[0] + 1)
}

/// The tier of one name for `text`, or `None` when the name alone does not
/// match every term.
fn name_tier(name: &[String], text: &SearchText) -> Option<Tier> {
    let terms = &text.terms;
    if terms.is_empty() {
        return None;
    }
    // Exact and prefix: the terms are the name's first words (after an
    // optional article); all but the last whole, the last a prefix for a
    // plain word.
    let starts = [0usize, 1];
    for &skip in &starts {
        if skip == 1 && !name.first().is_some_and(|w| ARTICLES.contains(&w.as_str())) {
            continue;
        }
        let rest = &name[skip.min(name.len())..];
        if rest.len() < terms.len() {
            continue;
        }
        let last = terms.len() - 1;
        let leading = terms.iter().zip(rest).enumerate().all(|(i, (t, w))| {
            if i == last {
                term_matches(t, w)
            } else {
                *w == t.text
            }
        });
        if leading {
            let whole = rest.len() == terms.len() && rest[last] == terms[last].text;
            return Some(if whole { Tier::Exact } else { Tier::Prefix });
        }
    }
    // In order: each term starts a later word than the one before.
    let mut positions = Vec::with_capacity(terms.len());
    let mut from = 0;
    for t in terms {
        match name[from.min(name.len())..]
            .iter()
            .position(|w| term_matches(t, w))
        {
            Some(p) => {
                positions.push(from + p);
                from += p + 1;
            }
            None => {
                positions.clear();
                break;
            }
        }
    }
    if positions.len() == terms.len() && phrases_adjacent(terms, &positions) {
        return Some(Tier::InOrder);
    }
    // Any order (phrases still need their words in order, found above).
    if terms.iter().any(|t| t.phrase.is_some()) {
        return None;
    }
    terms
        .iter()
        .all(|t| name.iter().any(|w| term_matches(t, w)))
        .then_some(Tier::AnyOrder)
}

fn excluded(name: &[String], text: &SearchText) -> bool {
    text.excluded
        .iter()
        .any(|x| name.iter().any(|w| w.starts_with(x.as_str())))
}

/// The best tier among a thing's names (a platform's name, display name and
/// slug; a collection's name), or `None` when none matches.
pub fn rank_names<'a>(names: impl IntoIterator<Item = &'a str>, text: &SearchText) -> Option<Tier> {
    let mut best: Option<Tier> = None;
    for n in names {
        let w = words(n);
        if excluded(&w, text) {
            return None;
        }
        if let Some(t) = name_tier(&w, text) {
            best = Some(best.map_or(t, |b| b.min(t)));
        }
    }
    best
}

/// What ranking needs to know about a candidate game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: i64,
    pub name: String,
    /// RomM's alternative names, as the mirror stores them (a JSON array);
    /// read only when the name itself does not match.
    pub alternative_names: String,
    /// Installed, a favourite, or played: the player's own games.
    pub yours: bool,
}

/// A candidate's place in the results: compare to sort, best first.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rank {
    pub tier: Tier,
    /// Not the player's own game (`false` sorts first).
    pub not_yours: bool,
    /// Name words beyond the query's terms.
    pub extra_words: usize,
    /// The name's natural sort key ([`natural_key`]).
    pub key: String,
    pub id: i64,
}

/// Rank a candidate the index matched (so every term matched somewhere).
pub fn rank(c: &Candidate, text: &SearchText) -> Rank {
    let name = words(&c.name);
    let tier = name_tier(&name, text)
        .or_else(|| {
            if c.alternative_names.len() <= 2 {
                return None; // `[]`
            }
            let alts: Vec<String> = serde_json::from_str(&c.alternative_names).unwrap_or_default();
            alts.iter()
                .any(|alt| name_tier(&words(alt), text).is_some())
                .then_some(Tier::OtherName)
        })
        .unwrap_or(Tier::Elsewhere);
    Rank {
        tier,
        not_yours: !c.yours,
        extra_words: name.len().saturating_sub(text.terms.len()),
        key: natural_key(&c.name),
        id: c.id,
    }
}

/// A key whose plain order is the natural order of names ([`natural_cmp`]):
/// folded lower case, with every run of digits zero-padded to 20 places so
/// "Party 2" sorts before "Party 10". Built once per candidate, so sorting
/// tens of thousands of names stays cheap.
pub fn natural_key(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 8);
    let mut digits = String::new();
    let flush = |digits: &mut String, out: &mut String| {
        if digits.is_empty() {
            return;
        }
        let trimmed = digits.trim_start_matches('0');
        for _ in trimmed.len()..20 {
            out.push('0');
        }
        out.push_str(trimmed);
        digits.clear();
    };
    for c in name.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        flush(&mut digits, &mut out);
        for l in c.to_lowercase() {
            out.push(fold(l));
        }
    }
    flush(&mut digits, &mut out);
    out
}

/// Sort ranked candidates best first: tier, the player's own games, fewer
/// extra words, then the natural name order and id (a total order). Only
/// the first `keep` need to be in order: the rest are left unsorted after
/// them, which keeps a one-letter search of a huge library fast.
pub fn sort_ranked(ranked: &mut [Rank], keep: usize) {
    if keep == 0 {
        return;
    }
    if keep < ranked.len() {
        ranked.select_nth_unstable(keep - 1);
        ranked[..keep].sort_unstable();
    } else {
        ranked.sort_unstable();
    }
}

/// Filters the search page offers (05 §5.5): one platform, installed only,
/// favourites only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SearchFilters {
    pub platform_id: Option<i64>,
    pub installed_only: bool,
    pub favorites_only: bool,
}

/// One page of ranked games and how many matched.
#[derive(Debug, Clone, PartialEq)]
pub struct GameHits {
    pub total: u32,
    pub rows: Vec<GameRow>,
    /// Each row's tier, in the same order.
    pub tiers: Vec<Tier>,
}

/// Search the games the lists show, ranked; `offset`/`limit` page the
/// ranked list.
pub fn search_games(
    conn: &Connection,
    server: ServerId,
    text: &SearchText,
    filters: SearchFilters,
    offset: u32,
    limit: u32,
) -> anyhow::Result<GameHits> {
    let Some(fts) = text.fts_query() else {
        return Ok(GameHits {
            total: 0,
            rows: Vec::new(),
            tiers: Vec::new(),
        });
    };
    let q = GameQuery {
        platform_id: filters.platform_id,
        installed_only: filters.installed_only,
        favorites_only: filters.favorites_only,
        ..GameQuery::default()
    };
    let (where_clause, mut args) = query::filter(server, &q);
    args.push(Value::Text(fts));
    let n = args.len();
    let sql = query::sql(&format!(
        "SELECT g.id, g.name, g.alternative_names,
                i.state IN ('installed', 'orphaned') OR ({lp}) IS NOT NULL OR {fav}
         {from}
         WHERE {where_clause}
           AND g.id IN (SELECT game_id FROM game_fts WHERE game_fts MATCH ?{n} AND server_id = ?1)",
        lp = query::LAST_PLAYED,
        fav = query::FAVORITE,
        from = query::GAME_FROM,
    ));
    let mut stmt = conn.prepare_cached(&sql)?;
    let mut ranked: Vec<Rank> = stmt
        .query_map(params_from_iter(args.iter()), |r| {
            Ok(Candidate {
                id: r.get(0)?,
                name: r.get(1)?,
                alternative_names: r.get(2)?,
                yours: r.get::<_, Option<bool>>(3)?.unwrap_or(false),
            })
        })?
        .map(|c| c.map(|c| rank(&c, text)))
        .collect::<rusqlite::Result<_>>()?;
    let total = ranked.len() as u32;
    let end = (offset as usize).saturating_add(limit as usize);
    let keep = end.min(ranked.len());
    sort_ranked(&mut ranked, keep);
    let page: Vec<Rank> = ranked.into_iter().take(end).skip(offset as usize).collect();
    if page.is_empty() {
        return Ok(GameHits {
            total,
            rows: Vec::new(),
            tiers: Vec::new(),
        });
    }
    let ids: Vec<String> = page.iter().map(|r| r.id.to_string()).collect();
    let mut stmt = conn.prepare(&query::sql(&format!(
        "SELECT {cols} {from} WHERE g.server_id = ?1 AND g.id IN ({ids})",
        cols = query::GAME_COLUMNS,
        from = query::GAME_FROM,
        ids = ids.join(","),
    )))?;
    let mut by_id: std::collections::HashMap<i64, GameRow> = stmt
        .query_map([server.0], query::game_row)?
        .map(|r| r.map(|row| (row.id, row)))
        .collect::<rusqlite::Result<_>>()?;
    let mut rows = Vec::with_capacity(page.len());
    let mut tiers = Vec::with_capacity(page.len());
    for rank in page {
        if let Some(row) = by_id.remove(&rank.id) {
            rows.push(row);
            tiers.push(rank.tier);
        }
    }
    Ok(GameHits { total, rows, tiers })
}

/// Order things with names (platforms, collections) by how well they
/// match: tier, then the natural name order. Those that do not match are
/// left out.
pub fn rank_named<T>(
    items: Vec<T>,
    text: &SearchText,
    names: impl Fn(&T) -> Vec<String>,
    display: impl Fn(&T) -> &str,
) -> Vec<T> {
    let mut ranked: Vec<(Tier, T)> = items
        .into_iter()
        .filter_map(|item| {
            let n = names(&item);
            rank_names(n.iter().map(String::as_str), text).map(|t| (t, item))
        })
        .collect();
    ranked.sort_by(|(ta, a), (tb, b)| ta.cmp(tb).then_with(|| natural_cmp(display(a), display(b))));
    ranked.into_iter().map(|(_, t)| t).collect()
}
