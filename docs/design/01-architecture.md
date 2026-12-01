# 1. Architecture

## 1.1 Overview

RommDeck is one process per device. A single Rust core holds all state and does all real work. Flutter draws the screens: one Flutter engine per surface (window), all talking to the same core. A thin layer of platform code (Kotlin on Android, Win32 calls on Windows, AppKit on macOS) does the few things only the OS can do: starting other apps, reporting displays, capturing gamepad events, and keeping downloads alive in the background.

```mermaid
flowchart TB
  subgraph P["RommDeck process"]
    subgraph UI["Flutter: one engine per surface"]
      SA["Surface A<br/>role: Control"]
      SB["Surface B<br/>role: Companion"]
    end
    BR["flutter_rust_bridge<br/>commands, queries, event streams"]
    subgraph CORE["Rust core (one instance)"]
      APP["rd-core<br/>app state, commands, event bus"]
      LIB["rd-library"]
      DL["rd-download"]
      SYNC["rd-sync"]
      EMU["rd-emu"]
      DISP["rd-display"]
      INP["rd-input"]
      ROMM["rd-romm"]
      DB[("SQLite")]
    end
    GLUE["Platform glue<br/>Kotlin / Win32 / AppKit"]
  end
  SRV[("RomM server")]
  EMUS["Emulators"]
  SA <--> BR
  SB <--> BR
  BR <--> APP
  APP --> LIB
  APP --> DL
  APP --> SYNC
  APP --> EMU
  APP --> DISP
  APP --> INP
  LIB --> ROMM
  DL --> ROMM
  SYNC --> ROMM
  ROMM --> SRV
  LIB --> DB
  SYNC --> DB
  EMU --> DB
  EMU --> GLUE
  GLUE --> EMUS
  DISP <--> GLUE
  INP <--> GLUE
```

## 1.2 Process and threads

- **One core per process.** Every Flutter engine loads the same native library and calls `init()`. Init is idempotent (a `OnceLock` root), so every surface gets the same core. NeoStation shared state between its two engines through SQLite; that is not needed here.
- **Threads.**
  - Flutter owns its UI and raster threads, one pair per engine. Each display therefore paces at its own refresh rate.
  - A Tokio multi-threaded runtime (2–4 workers) handles network and I/O.
  - A blocking pool handles hashing, image decoding and archive work.
  - SQLite has one writer thread and a small pool of readers (WAL mode).
  - On desktop, SDL3's event loop runs on its own thread for gamepads.
- **Android process death.** Android may kill RommDeck while a game runs. Everything that matters (download queue, session in progress, pending uploads, conflicts) is written to SQLite before it is acted on. On the next start the core recovers an interrupted session and finishes its save work (Argosy's "orphan recovery").

## 1.3 Rust workspace

```
core/
  Cargo.toml            (workspace)
  crates/
    rd-model/           plain shared types: ids, enums, value objects (no I/O)
    rd-core/            app container, command handlers, event bus, settings
    rd-bridge/          flutter_rust_bridge API surface (thin wrappers and DTOs only);
                        package name `rd_bridge`, because cargokit uses it as the library name
    rd-db/              SQLite schema, migrations, typed queries, FTS5 search
    rd-romm/            RomM HTTP client, auth, capability detection, per-version DTOs
    rd-library/         catalog mirror, installs, media references
    rd-download/        download queue, resume, verification, extraction
    rd-sync/            save vault, ledger, decision function, 5.4 and 5.5 strategies,
                        play sessions, user-data intents, settings sync
    rd-emu/             emulator catalog, detection, player selection, launch planning,
                        session tracking, save profiles
    rd-sigil-sys/       FFI to argosy-sigil (MPL-2.0), added in Milestone 4
    rd-display/         display registry, profiles, roles, launch targets (pure logic)
    rd-input/           gamepad backends, normalised events, routing to the Control surface
    rd-theme/           theme and overlay pack loading, validation, token resolution
    rd-media/           image fetch, decode, resize, thumbnail cache, placeholder colours
    rd-platform/        OS service traits plus one implementation per OS
```

Rules:
- Domain crates never depend on `rd-bridge` or on anything Flutter-specific. The bridge is a thin adapter.
- Every OS service is a trait in `rd-platform`: storage, process/app launcher, credentials, display enumeration, power, notifications. Tests use fakes.
- The decision logic in `rd-sync`, `rd-display` and `rd-emu` is pure functions over plain data, so it can be tested exhaustively without I/O.

## 1.4 The bridge (Rust ↔ Flutter)

flutter_rust_bridge 2.x generates Dart bindings from Rust signatures. Async Rust functions become Dart `Future`s, and Rust `StreamSink`s become Dart `Stream`s. Three kinds of call cross the bridge:

| Kind | Examples | Notes |
|---|---|---|
| **Commands** | `pair_start()`, `download(game)`, `launch(game, opts)`, `swap_screens()`, `resolve_conflict(id, choice)` | Return a result or a typed error carrying a message key |
| **Queries** | `library_page(query, offset, limit)`, `game_detail(id)`, `home_layout(surface)`, `downloads()` | Return **read models** shaped for a screen, not raw tables |
| **Streams** | `invalidations()`, `download_progress()`, `sync_status()`, `surface_assignment(surface_id)`, `nav_input(surface_id)`, `notices()` | Push changes; the UI re-queries what it shows |

- **Paged everything.** Dart never holds the whole library. Grids and lists are virtualised, ask for the visible range plus a margin, and re-query when an `Invalidated { scope }` event touches their scope. A 20,000-game library costs only what is on screen.
- **Dart state.** Riverpod providers wrap bridge calls and streams. Widgets contain layout, animation and focus handling, nothing else.
- **Errors.** One error enum per crate, mapped at the bridge into `{ code, message_key, detail }`. The UI shows localised text for `message_key`.

## 1.5 Storage

Per-OS application data directory:

```
<app data>/
  rommdeck.db       SQLite, WAL mode
  media/            artwork and thumbnail cache (content-addressed)
  vault/            save and state versions (content-addressed by hash)
  themes/           installed theme packs
  overlays/         installed overlay packs
  logs/             rotating log files
  tmp/              partial downloads and staging
<library roots>/    installed games, in user-chosen folders (see 02 §2.5)
```

- **Credentials** (the RomM client token) live in the OS keystore through the `keyring` crate family: Windows Credential Manager, an Android Keystore-backed store, Apple Keychain, and Secret Service on Linux. They are never written to SQLite or logs.
- **Schema groups:** server and account; catalog mirror; installs and downloads; emulators and players; sync (vault, ledger, pending operations, conflicts, play sessions); UI (home layouts, display profiles, settings). Each document describes its own tables.
- **Migrations** are forward-only and numbered. RommDeck never wipes the database on a downgrade (NeoStation does). If it finds a schema newer than it understands, it refuses to start and says why, without touching the data.

## 1.6 Platform glue

| OS | Shape |
|---|---|
| **Android** | A Kotlin module inside the Flutter Android project. At start-up it hands Rust the JavaVM and application `Context` over JNI. Rust needs these for `ndk-context`, the TLS platform verifier and the keystore. The module also provides: intent launching, package queries, all-files and SAF storage access, the display listener and the second-screen activity, gamepad capture, the download foreground service, and app lifecycle events. Rust calls a small set of static Kotlin methods over JNI, and Kotlin calls Rust natives. Flutter plugin channels are used only for things that concern Flutter engines themselves. |
| **Windows** | Rust calls Win32 directly through the `windows` crate: stable monitor identity, process launch and exit tracking, and moving emulator windows. The Flutter runner (C++) only creates windows and engines. |
| **macOS** | Rust uses `objc2` bindings for `NSScreen` identity and the optional Accessibility API. The Swift runner creates windows and engines. |
| **Linux** | X11 and Wayland differ for window placement (see [06](06-multi-display.md)). Otherwise the same as Windows. |
| **iOS** | Later. A Swift scene delegate for the external display. Only embedded emulation is possible. |

## 1.7 Networking

- `reqwest` with rustls and the platform certificate verifier, so system and user-installed CAs work.
- **Self-hosted servers** often use self-signed certificates. RommDeck shows the certificate's fingerprint and lets the user trust *that* certificate for *that* server (pinning). TLS verification is never switched off globally. (NeoStation accepts any certificate; RommDeck must not.)
- **Plain HTTP** is allowed only after an explicit warning, for LAN setups.
- **Several addresses per server**, for example a LAN address and a public one. The first reachable address is used and re-probed when the network changes (Argosy does this).
- **Concurrency limits:** 4 API requests, 6 media requests and 2 downloads at a time. All are configurable. RomM has no server-side rate limit, so the client must be polite.
- **Retries:** idempotent requests retry with exponential backoff and jitter. Save uploads are idempotent by content hash, because RomM deduplicates a repeated upload.

## 1.8 Logging and diagnostics

- `tracing` everywhere, with a rotating file log and per-module levels (`rd_core::logging`): `logs/rommdeck.log`, rotated by size (2 MB, four older files kept); `info` for RommDeck's crates and `warn` for dependencies, which `ROMMDECK_LOG` overrides; on Android also logcat, tag `RommDeckCore`.
- Settings → About → **Export diagnostics** writes a zip of logs plus a redacted config summary (no tokens, no server URLs) for bug reports (`rd_core::diagnostics`). Desktop asks for a folder. Android has no folder picker, so the zip goes to `Download` with all-files access, else to the app's own folder in shared storage.
- The home folder becomes `~` and server hosts become `<server>` (scheme, port and path stay) in the summary and in the logs. There is no opt-in to keep server addresses yet: testers post these zips in public issues, and the address is rarely what a bug needs; the summary still says whether the host is a name, an IP address or this device.

## 1.9 Testability

- Every OS service is behind a trait, with in-memory fakes for unit tests.
- `rd-romm` is tested against recorded RomM responses (wiremock) and, in CI, against real RomM 5.4 and 5.5 servers in Docker (see [09](09-roadmap.md#93-testing)).
- Pure decision functions (sync, display roles, player selection) get table-driven tests that cover every row of their decision tables.
