# RommDeck: notes for contributors and coding agents

RommDeck is an emulation frontend with a Rust core and a Flutter UI. RomM is its library. Read `docs/design/README.md` first; the design is approved and is the spec.

## Layout

| Path | What |
|---|---|
| `core/` | Rust workspace. One crate per concern under `core/crates/` (see `docs/design/01-architecture.md` §1.3) |
| `core/crates/rd_bridge` (dir `rd-bridge`) | The only crate Flutter talks to. `src/api/` is exported to Dart; `src/demo.rs` is the built-in demo backend |
| `app/` | Flutter app (Android, Windows, macOS, Linux). Generated bridge code is in `app/lib/src/rust/` |
| `testbed/` | Docker RomM 5.4.1 (:8541) and 5.5 beta (:8550) with a synthetic library. `./testbed/bootstrap.sh` |
| `data/` | Emulator catalog and device table (YAML) |
| `docs/design/` | The design. `docs/research/` holds the research behind it |

## Toolchain in this environment

```bash
export PATH=/opt/flutter/bin:$HOME/.cargo/bin:$PATH ANDROID_HOME=/opt/android-sdk
```

- Flutter 3.50.1 (Dart 3.14), Rust 1.97.0 (pinned in `rust-toolchain.toml`, with the Android targets), Android SDK 36 + NDK 28, cargo-ndk, `flutter_rust_bridge_codegen` 2.13.0.
- The Docker daemon may need starting: `nohup dockerd >/tmp/dockerd.log 2>&1 &`.
- Android builds fetch rustls-platform-verifier's Kotlin component from a Maven repository hosted on GitHub. Where that is blocked, clone its `maven-archive` branch and set `RUSTLS_PLATFORM_VERIFIER_MAVEN=<clone>/android-release-support/maven` (or pass `-PrustlsPlatformVerifierMaven=…`). CI needs nothing.

## Commands

```bash
cd core && cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
./testbed/bootstrap.sh && (cd core && RD_TESTBED_54=http://localhost:8541 RD_TESTBED_55=http://localhost:8550 cargo test --workspace -- --ignored)
cd app && flutter_rust_bridge_codegen generate     # after changing anything in core/crates/rd-bridge/src/api
cd app && flutter gen-l10n                         # after editing app/lib/l10n/app_en.arb (strings: 05 §5.10)
cd app && flutter analyze && flutter test
cd app && flutter build linux --debug              # run with DISPLAY on Xvfb to screenshot
cd app && flutter build apk --debug --target-platform android-arm64
```

## Conventions

- **Design first.** Behaviour comes from `docs/design/`. If code needs to differ, update the design doc in the same change and say why.
- **Rust owns logic; Dart draws.** No business rules in Dart. Decision logic is pure functions with table-driven tests.
- **Strings:** every user-visible string is an ARB message in `app/lib/l10n/app_en.arb`. Rust sends codes with values, not English; Dart words them (`app/lib/l10n/core_messages.dart`). `app/test/l10n/hardcoded_strings_test.dart` fails on literals in the UI.
- **Integration tests** that need a RomM server are `#[ignore = "needs testbed"]` and read the server URL from `RD_TESTBED_54` / `RD_TESTBED_55`. They log in as `admin` / `rommdeck-test`.
- **Database migrations** are forward-only files in `core/crates/rd-db/migrations/`, registered in `rd_db::MIGRATIONS`. Never edit a shipped migration; add a new one.
- **Dependencies:** shared ones go in `core/Cargo.toml` `[workspace.dependencies]`. Keep Cargo features minimal.
- **No real games, BIOS files or copyrighted art** anywhere in the repository, tests or CI. Test content is synthetic (`testbed/seed/make_library.py`).
- **Third-party code:** GPL-3.0 code from Argosy or NeoStation may be adapted with attribution in a comment and in `NOTICE.md`. Never copy code or assets from closed-source apps (RetroHrai, Cocoon, iiSU).
- **Secrets:** tokens live only in the OS keystore. Never log tokens or full server URLs at info level.
- **Demo mode:** build with `--dart-define=ROMMDECK_DEMO=true` to serve `rd_bridge::demo` sample data instead of a real server (the default is real mode). The UI must work fully in demo mode.
- **Commits:** small and focused, imperative subject lines. Do not commit build outputs (`core/target`, `app/build`).
