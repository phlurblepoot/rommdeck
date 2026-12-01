# Notices

RommDeck is licensed under the GNU General Public License v3.0 (see `LICENSE`).

## Adapted code

| RommDeck file | Adapted from | Licence |
|---|---|---|
| `app/android/app/src/main/kotlin/dev/rommdeck/app/Launcher.kt` (display-launch fallback, explicit URI grants) | NeoStation, `android/app/src/main/kotlin/.../EmulatorLauncher.kt`, https://github.com/misobadev/neostation-frontend | GPL-3.0 |

## Fonts

The built-in looks' fonts are bundled unmodified from [Google Fonts](https://github.com/google/fonts) (`ofl/<family>/`) under the SIL Open Font License 1.1. Each family's licence is next to its files in `app/assets/fonts/<family>/OFL.txt`. The app loads only the active look's families.

| Family | Files | Copyright | Looks |
|---|---|---|---|
| Sora | `Sora[wght].ttf` | The Sora Project Authors | Frost |
| Atkinson Hyperlegible | `AtkinsonHyperlegible-Regular.ttf`, `-Bold.ttf` | Braille Institute of America, Inc. | Frost |
| Fredoka | `Fredoka[wdth,wght].ttf` | The Fredoka Project Authors | Daybreak |
| Figtree | `Figtree[wght].ttf` | The Figtree Project Authors | Daybreak |
| Unbounded | `Unbounded[wght].ttf` | The Unbounded Project Authors | Sherbet |
| Plus Jakarta Sans | `PlusJakartaSans[wght].ttf` | The Plus Jakarta Sans Project Authors | Sherbet |
| Lexend | `Lexend[wght].ttf` | The Lexend Project Authors (Reserved Font Name "RevReading Lexend") | Beacon |
| Inclusive Sans | `InclusiveSans[wght].ttf` | The Inclusive Sans Project Authors | Beacon |
| Fraunces | `Fraunces[SOFT,WONK,opsz,wght].ttf` | The Fraunces Project Authors | Folio |
| Instrument Sans | `InstrumentSans[wdth,wght].ttf` | The Instrument Sans Project Authors | Folio |
| Bungee | `Bungee-Regular.ttf` | The Bungee Project Authors | Marquee |
| Chivo | `Chivo[wght].ttf` | The Chivo Project Authors | Marquee |
| VT323 | `VT323-Regular.ttf` | The VT323 Project Authors | Amber |
| IBM Plex Sans | `IBMPlexSans[wdth,wght].ttf` | IBM Corp. (Reserved Font Name "Plex") | Amber |
| Young Serif | `YoungSerif-Regular.ttf` | The Young Serif Project Authors | Moss |
| Karla | `Karla[wght].ttf` | The Karla Project Authors | Moss |
| Orbitron | `Orbitron[wght].ttf` | The Orbitron Project Authors (Reserved Font Name "Orbitron") | Afterglow |
| Exo 2 | `Exo2[wght].ttf` | The Exo 2 Project Authors | Afterglow |
| Baloo 2 | `Baloo2[wght].ttf` | The Baloo 2 Project Authors | Lagoon |
| Mulish | `Mulish[wght].ttf` | The Mulish Project Authors | Lagoon |
| Coiny | `Coiny-Regular.ttf` | Marcelo Magalhaes | Mochi |
| Quicksand | `Quicksand[wght].ttf` | The Quicksand Project Authors (Reserved Font Name "Quicksand") | Mochi |
| Space Grotesk | `SpaceGrotesk[wght].ttf` | The Space Grotesk Project Authors | Graphite |
| Geist | `Geist[wght].ttf` | The Geist Project Authors | Graphite |
| Lilita One | `LilitaOne-Regular.ttf` | Juan Montoreano (Reserved Font Name "Lilita") | Gumball |
| Rubik | `Rubik[wght].ttf` | The Rubik Project Authors | Gumball |

## Icons

Interface icons are SVG files taken from icon sets' npm packages by `app/tool/icons/extract_icons.py`: only the glyphs RommDeck's icon vocabulary uses, one folder per set and style (`app/assets/icons/<set>[-<style>]/`), each with the set's licence in `LICENSE`. The script tidies the files (it drops editor classes and invisible frames, sets the stroke width a look asks for, draws every colour as `currentColor`, fills two of Lucide's outlines the way Lucide documents, and splits Phosphor's duotone glyphs into their two layers); the drawings are the sets' own. An icon a set lacks is drawn from Tabler.

| Set | Package | Copyright | Licence | Looks |
|---|---|---|---|---|
| Tabler Icons | `@tabler/icons` 3.52.0 | Paweł Kuna | MIT | Frost, and every icon another set does not have |
| Lucide | `lucide-static` 1.73.0 | Lucide Icons and Contributors (parts: Cole Bemis, Feather, MIT) | ISC | Daybreak |
| Phosphor Icons | `@phosphor-icons/core` 2.1.1 | Phosphor Icons | MIT | Sherbet (duotone), Beacon (bold) |
| Iconoir | `iconoir` 7.12.2 | Luca Burgio | MIT | Folio |
| Remix Icon | `remixicon` 4.8.0 | Remix Design | Apache-2.0 | Marquee (line), Gumball (fill) |
| Pixelarticons | `pixelarticons` 2.4.2 | Gerrit Halfmann | MIT | Amber |
| Ionicons | `ionicons` 8.1.0 | Ionic | MIT | Moss |
| Bootstrap Icons | `bootstrap-icons` 1.13.2 | The Bootstrap Authors | MIT | Afterglow |
| MingCute Icon | `mingcute_icon` 2.9.72 | MingCute Design | Apache-2.0 | Lagoon (line), Mochi (fill) |
| Carbon Icons | `@carbon/icons` 11.92.0 | IBM Corp. | Apache-2.0 | Graphite |

Remix Icon is used at 4.8.0, its last Apache-2.0 release. From 4.9.0 the package ships under the "Remix Icon License v1.0", which forbids some uses and states it may be incompatible with copyleft licences such as RommDeck's GPL-3.0, although its `package.json` still says Apache-2.0.

## Sounds

RommDeck's interface sounds (`app/assets/sounds/*.wav`, one per sound event of design 07 §7.2) are RommDeck's own work: they are synthesised by `app/tool/sounds/make_sounds.py` from sine partials, filtered noise and envelopes, with no samples or recordings from anywhere else. The sound files are dedicated to the public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), so theme makers may reuse them freely; the script that makes them is part of RommDeck (GPL-3.0).

They play through [flutter_soloud](https://pub.dev/packages/flutter_soloud) 5.3.0 (MIT), which builds the SoLoud audio engine (Jari Komppa, zlib/libpng licence) and miniaudio (David Reid, public domain or MIT-0) into the app, with the Signalsmith stretch filters (MIT) it includes. RommDeck builds it without the optional Xiph codecs.

## Libraries

Third-party Rust crates, Dart packages and Android libraries are used under their own licences, listed in `core/Cargo.lock`, `app/pubspec.lock` and the Gradle build. A generated licence report will ship with the app before the first public release.
