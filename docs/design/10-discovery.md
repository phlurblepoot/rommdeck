# 10. Discovery

A RomM server that holds full ROM sets turns the library into an endless wall: tens of thousands of games, with every region, revision, beta and hack listed separately. This document covers how RommDeck helps the user find something to play. It is milestone **M8** ([09](09-roadmap.md#91-milestones)).

Three ideas carry it:
- **Collapse the wall.** Show one tile per game, and keep betas, prototypes, hacks and the like out of the way unless asked for.
- **Sort and filter on what matters.** Ratings, length, player count, genre, era and play history, all fast on a handheld.
- **Suggest.** Rows on Home and in the Library that explain themselves ("Because you played …", "Highly rated on SNES", "Couch co-op"), worked out on the device from the user's own play history.

Everything runs on the local mirror ([02 §2.4](02-romm-library.md#24-the-local-catalog-mirror)), so it works offline and nothing about the user's play history leaves the device. RomM's own discovery endpoints are used where they add data RommDeck does not have.

## 10.1 What the data allows

RomM merges what its metadata providers (IGDB, ScreenScraper, LaunchBox, MobyGames, HowLongToBeat, RetroAchievements and others) know about a game into one `metadatum` record per ROM, sent with every ROM in list responses (research: `docs/research/romm-api.md` §4.2):
- genres, franchises, collections, companies, publishers, developers, game modes, age ratings, player count, first release date, and an **average rating** across providers;
- release tags parsed from file names: revision, version, regions, languages and tags (for example `Beta`, `Proto`, `Hack`, `Unl`);
- provider ids, including HowLongToBeat and RetroAchievements.

The raw provider records (`igdb_metadata`, `ss_metadata`, `launchbox_metadata`, `hltb_metadata`, …) hold more: separate critic and user scores, rating counts (a popularity signal), player perspectives, multiplayer details, IGDB's similar games, and HowLongToBeat times. They are large, so RommDeck keeps only a compact extract of the fields below.

How much of this exists depends on the server: a RomM that never scraped IGDB has little to rank by. Discovery degrades gracefully. It hides sorts and filters with no data behind them, and Settings → Library shows how much of the library has ratings and genres, with a hint to enable metadata providers in RomM.

**Verify first (start of M8).** Confirm against RomM 5.4 and 5.5 which raw fields RomM stores (critic versus user scores, rating counts, perspectives, similar games, HowLongToBeat times), and whether `/roms/{id}/similar`, `/recommendations` and `/roms/random` exist on 5.4. The design uses what is there; nothing below depends on one provider.

## 10.2 One game, one tile

The research's lesson from Argosy: merging regional copies into one local row broke save attribution. **The mirror keeps one row per server ROM. Grouping happens only in queries and views.**

- **Sibling groups.** ROMs of the same game on the same platform form a group, keyed like RomM's own grouping (`group_by_meta_id`): the first provider id present (IGDB, ScreenScraper, MobyGames, RetroAchievements, …) plus the platform. ROMs with no provider id stay on their own.
- **The tile shows one member**, chosen in order: the user's pick for that group on this device; RomM's main sibling; the user's region order (Settings → Library, default from the device's locale, for example USA, World, Europe, Japan); then the newest revision.
- **The game page** lists the other versions. Each version keeps its own saves, play time and install. A version the user has played is preferred for the tile over unplayed ones.
- **Release filters**, on by default in discovery views and as a setting in the library: hide betas, prototypes, demos, samples, hacks, translations, pirate and unlicensed releases, and BIOS entries. Classification uses RomM's parsed tags, plus the No-Intro and Redump naming conventions for anything RomM leaves untagged.
- This resolves the earlier answered question "regional versions grouped into one tile: not in v1; a setting later" ([09 §9.5](09-roadmap.md#95-answered-questions)): grouping arrives in M8 as a setting, on by default.

## 10.3 Sorting and filtering

**Sorts** (each hidden when the library has no data for it):
- name; release date; recently added to RomM;
- rating: RomM's average, critic score, user score;
- popularity (rating count);
- length (HowLongToBeat main story);
- last played; play time; recently installed; size.

**Filters**, combinable, in a filter panel reachable from every library page:
- platform; genre; franchise; developer and publisher; decade or year range;
- players: single player, co-op, versus, maximum player count;
- perspective (side view, top-down, first person, …) where known;
- length bands (under 2 hours, 2–10, 10–30, over 30);
- rating at least N; region and language;
- my status: unplayed, playing, finished, backlog, favourites, installed;
- has RetroAchievements; has a save on RomM.

**Saved views.** A filter and sort combination can be saved. It is stored as a RomM smart collection where the server supports creating one with those criteria, so it reaches every device; otherwise it is saved locally and synced with the app settings ([03 §3.17](03-save-sync.md#317-app-settings-themes-and-layouts)).

**Speed.** Filters and sorts run as SQLite queries over indexed columns of the mirror and the discovery extract. Target: a 60,000-game library filters and sorts in under 100 ms on the owner's slowest handheld, and grouping adds no visible delay.

## 10.4 Suggestions

All suggestion logic is in Rust as pure functions over the mirror and the local play history, with table-driven tests. Nothing is sent anywhere.

**Taste profile.** Built from what the user does:
- play time and number of sessions per game, weighted towards recent play;
- the user's own rating, favourites and status (finished games count as liked unless rated low);
- "Not interested", available on any suggested tile, which also removes that game's group from suggestions.

Each game contributes its genres, franchise, developer, game modes, perspective, platform and era. The profile is a weighted bag of these features.

**Scoring a candidate** combines:
- similarity to the taste profile;
- a quality prior from ratings, damped when few people rated it;
- a link bonus for IGDB similar games, or RomM's `/roms/{id}/similar`, of games the user played a lot;
- then diversity: no row is all one franchise or one platform (maximal marginal relevance).

Candidates exclude games already finished, hidden, or "not interested", and show only one tile per sibling group.

**Every suggestion explains itself.** Rows are built from one reason each, and the reason is the row title.

| Row | What it holds |
|---|---|
| Because you played *X* | games most similar to a game played recently and at length |
| More from *franchise* / *developer* | unplayed games in a franchise or from a developer the user plays |
| Highly rated on *platform* | the best-rated games of platforms the user plays, with a rating-count floor |
| Hidden gems | high ratings with few ratings, on platforms the user plays |
| Couch co-op | co-op games with 2 or more players |
| Short and sweet | under 5 hours to beat, well rated |
| Classics of the *decade* | the best-rated games of an era the user plays |
| Released on this day | games first released on today's date (RomM's `released_days`) |
| Back to it | games with status Playing, or recently played and not finished |
| From your backlog | backlog games, best match first |

- **Cold start.** With no play history, suggestions fall back to ratings and popularity per platform. Onboarding (M2) gets an optional step: "Pick a few games you love".
- **Surprise me** picks one random game from the current view and its filters, shown with its cover zoomed. RomM's `/roms/random` is not needed because the mirror is local.
- **Refresh.** Rows are recomputed in the background after a library sync or a play session ends, and cached. Home never waits for them.

## 10.5 Where it appears

- **Home ([05 §5.2](05-ui.md#52-home)).** Suggestion rows are widgets: "Suggestions" (a rotating set of rows), and any single row, such as "Couch co-op" pinned to a tile. A Spotlight widget shows one suggested game large, with its reason.
- **Library pages ([05 §5.3](05-ui.md#53-library-pages)).**
  - A Discover page opens first in the Library tab: the suggestion rows across all platforms.
  - Each platform page gets a "For you" row above the full list.
  - The sort menu and filter panel are on every list, driven entirely by the controller: shoulder buttons switch quick filters, and the panel is a column of chips.
- **The game page ([05 §5.4](05-ui.md#54-the-game-page)).** "More like this" (similar games) and "Other versions" (the sibling group).

## 10.6 Data model

New in the mirror (forward-only migrations, as always):
- `game_discovery`: per ROM, the compact extract: critic score, user score, rating count, perspectives, multiplayer flags (co-op, versus, maximum players), HowLongToBeat times, similar-game provider ids, the release classification (final, beta, proto, hack, …), and the sibling group key.
- `discovery_feedback`: "not interested" marks and sibling picks per group. Synced with app settings.
- Indexes for each sort and filter.

How the extract is filled:
- When ROM list responses already include the raw provider records (RomM 5.4.1 ignores `with_provider_metadata=false`), the extract is taken during the normal library sync, at no extra network cost.
- Otherwise a low-priority background pass fetches the records in batches, after the library sync and only on unmetered networks. The raw records are discarded once extracted.

## 10.7 Done when (M8)

- On the owner's own library (full sets), with grouping and release filters on, every platform page shows one tile per game. Every sort and filter responds in under 100 ms on the AYN Thor.
- Home and the Discover page show at least six suggestion rows, each explaining itself. Rows change visibly after a few play sessions, and "Not interested" removes a game everywhere.
- A saved view made on one device appears on another.
- Everything works offline, and with a server that has sparse metadata (sorts and filters with no data are hidden, never empty).

## 10.8 Open questions (decide at the start of M8)

1. **Signals.** How much should play time count against explicit ratings? Default: play time first, since few people rate.
2. **Writing back.** Should a rating or "finished" set in RommDeck write to RomM's per-user props? Earlier decision: RommDeck never changes RomM status *automatically*. An explicit user action is different, so the proposal is yes for explicit actions only.
3. **Default region order** for picking a group's tile, and whether grouping should be on by default in the plain library lists as well as in discovery views.
4. **Anything beyond RomM's providers** (for example community top lists): the proposal is no, to keep RomM as the single source and avoid third-party data sets.
