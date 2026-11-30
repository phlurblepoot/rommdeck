# Research

Research done on 2026-11-30, before any design or code, to learn from existing emulation frontends and from the RomM server. The design in [`../design/`](../design/README.md) is built on it.

| Report | What it covers | How it was studied |
|---|---|---|
| [romm-api.md](romm-api.md) | The RomM server API from a client's point of view: auth (including device-code/QR pairing), library mirroring, downloads, the save/state data model, 5.5 channels and snapshots, gaps a client must fill, and every route | Read the server source at `master` (5.5.0-beta.1 era) and diffed routes against 5.4.1 |
| [argosy.md](argosy.md) | Argosy, RomM's own Android launcher: library mirror, three save-sync protocols, conflict handling, embedded libretro, sigil, UI and design system | Read the source (GPL-3.0) |
| [neostation.md](neostation.md) | NeoStation, a Flutter frontend: RomM browsing, save sync with a ledger and kept copies, RomM API quirks, theming, carousel motion | Read the source (GPL-3.0) |
| [cocoon.md](cocoon.md) | Cocoon Shell: hero plus tile-grid home, dual screen, measured motion, the theme pack schema, the glass material, platform definitions | Public website, wiki and videos; APK inspected at surface level only (file listing, manifest, bundled data files). No code decompiled. |
| [iisu.md](iisu.md) | iiSU: status frame plus tab bar, three home layouts, onboarding, emulator database schema, starter pack | Public website and media; APK inspected at surface level only. No code decompiled. |
| [retrohrai.md](retrohrai.md) | RetroHrai!: the cover + mask + frame overlay model, presets and per-game overrides, theme.json and the canvas layout, carousel motion | Public material only: README, demo GIFs, the public Themes repository, release notes. Its licence forbids reverse engineering, so the APK was not opened. |
| [dual-screen.md](dual-screen.md) | How all five frontends handle dual screens: a 17-row feature matrix, a model that does not depend on any one OS, per-OS constraints, decisions with recommended defaults | Argosy and NeoStation source; public material for the others |
| [rust-stack.md](rust-stack.md) | Rust UI frameworks compared with hybrids, Android and iOS specifics, gamepads, embedding libretro, supporting crates, multi-display on every OS, and ranked stack options | Web sources (dated and cited) and the code above |

## Notes

- **Images.** Screenshots and video frames of other apps were used for reference during research but are **not** in this repository, because they are other people's artwork. Image links in the reports that point to them will not resolve. The two diagrams in `images/retrohrai/` were drawn from scratch for this research and are included.
- **Paths** such as `/home/user/rommapp/romm/...` refer to the shallow checkouts used during research. File and line citations refer to the commits analysed on 2026-11-30.
- **Licensing.** Argosy and NeoStation are GPL-3.0; RommDeck is GPL-3.0 too, so their code may be reused with attribution. Sigil (`rommapp/argosy-sigil`) is MPL-2.0. RetroHrai, Cocoon and iiSU are closed source: RommDeck takes ideas only, never their art, assets or code.
