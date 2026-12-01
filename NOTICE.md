# Notices

RommDeck is licensed under the GNU General Public License v3.0 (see `LICENSE`).

## Adapted code

| RommDeck file | Adapted from | Licence |
|---|---|---|
| `app/android/app/src/main/kotlin/dev/rommdeck/app/Launcher.kt` (display-launch fallback, explicit URI grants) | NeoStation, `android/app/src/main/kotlin/.../EmulatorLauncher.kt`, https://github.com/misobadev/neostation-frontend | GPL-3.0 |

## Fonts

The built-in looks' fonts are bundled unmodified from [Google Fonts](https://github.com/google/fonts) under the SIL Open Font License 1.1. Each family's licence is next to its files in `app/assets/fonts/<family>/OFL.txt`.

| Family | Files | Copyright | Looks |
|---|---|---|---|
| Sora | `Sora[wght].ttf` | The Sora Project Authors | Frost |
| Atkinson Hyperlegible | `AtkinsonHyperlegible-Regular.ttf`, `-Bold.ttf` | Braille Institute of America, Inc. | Frost |
| Fredoka | `Fredoka[wdth,wght].ttf` | The Fredoka Project Authors | Daybreak |
| Figtree | `Figtree[wght].ttf` | The Figtree Project Authors | Daybreak |
| Unbounded | `Unbounded[wght].ttf` | The Unbounded Project Authors | Sherbet |
| Plus Jakarta Sans | `PlusJakartaSans[wght].ttf` | The Plus Jakarta Sans Project Authors | Sherbet |

The other ten looks' families (Lexend, Inclusive Sans, Fraunces, Instrument Sans, Bungee, Chivo, VT323, IBM Plex Sans, Young Serif, Karla, Orbitron, Exo 2, Baloo 2, Mulish, Mochiy Pop One, Zen Maru Gothic, Space Grotesk, Geist, Lilita One, Rubik) are not bundled yet; those looks draw with the platform's font.

## Icons

Interface icons are SVG files taken from icon sets' npm packages by `app/tool/icons/extract_icons.py`, with the stroke width each look asks for. Each set's licence is in `app/assets/icons/<set>/LICENSE`.

| Set | Package | Licence | Looks |
|---|---|---|---|
| Tabler Icons | `@tabler/icons` 3.52.0, © Paweł Kuna | MIT | Frost, and every icon another set does not have |

## Libraries

Third-party Rust crates, Dart packages and Android libraries are used under their own licences, listed in `core/Cargo.lock`, `app/pubspec.lock` and the Gradle build. A generated licence report will ship with the app before the first public release.
