# Rust stack options for a controller-first emulation frontend

Research date: **2026-11-30**. Versions and release dates come from crates.io, pub.dev, project changelogs and docs read on that date (see [Sources](#sources)). Prior art was read from the local checkouts in `/home/user` (Argosy, NeoStation, RomM) and the sibling notes in `/home/user/research/`.

Scope: the UI framework and the platform layer for a Rust frontend that runs on Windows and Android first, then macOS and iOS. It must be controller-first, GPU-animated and themeable, sync a large library from RomM, and launch external emulators or embedded libretro cores.

---

## 0. Summary

1. **No all-Rust UI toolkit covers this use case out of the box.** None gives you all of these together: Android and iOS, controller input on Android, a second display, perspective (3D) transforms, custom shaders, and a mature widget and text-input set. Each Rust option leaves at least two of these for you to build.
2. **You will write Kotlin (or Java) on Android whatever you pick.** The android-activity maintainers state that you cannot subclass an Activity from Rust/JNI alone, and that most moderately complex apps need their own Activity subclass [S15]. NeoStation, a Flutter frontend, carries about 4,800 lines of Kotlin for intents, SAF, a documents provider and the secondary display [S30]. Every serious Android handheld frontend surveyed is Kotlin/Compose (Argosy, iiSU) or Flutter (NeoStation). None is written in Rust [S30, S39, S52].
3. **Android controller input is a gap in every Rust UI stack.** gilrs has no Android backend [S13]. Slint's Android backend maps the D-pad to arrow keys but drops A/B/X/Y/L/R/Start/Select [S7]. winit 0.30 passes gamepad buttons through as "unidentified" keys and does not check where a MotionEvent came from, so analog sticks are not exposed as axes [S14].
4. **Ranked recommendation** (details in §8):
   1. **Rust core + Flutter UI** (flutter_rust_bridge). This is the lowest-risk way to get the visuals, dual-screen support and platform integration, and it is proven in this niche by NeoStation. *Key risk:* the UI is Dart, so you run two languages and toolchains, and Flutter plugins rot (NeoStation keeps 10 packages in-tree, including vendored copies of `gamepads`, `sub_screen` and `fvp`).
   2. **All-Rust with Slint** for the UI, plus a custom wgpu "hero" layer for the 3D and shader effects, plus a thin Kotlin shell. *Key risk:* you will need your own Android platform layer or a fork of Slint's internal Android backend to get gamepad input and a second display, and the wgpu interop you need for 3D and shaders is in an "unstable" feature that changes with every release.
   3. **All-Rust "engine" route**: your own winit + wgpu + taffy + parley stack (preferred over Bevy now that every OS needs multi-display, §10.5), plus a thin Kotlin shell. *Key risk:* you are building a widget toolkit (text input, scrolling, settings screens, theming) yourself.
   - **Multi-display on every OS (§10)** keeps this order. On iOS it requires a Swift shell for the external-display scene accessory (iOS 27) whichever stack you choose. Flutter's native desktop multi-window is still experimental, so a Flutter app shipping today uses one engine per window, sharing state through the Rust core. Bevy's single present loop ties all windows to the slowest display.
   - Not in the top three, but viable if your answers to §9 point that way: **Tauri 2** has the richest effects and theming vocabulary (CSS) but the worst 120 fps and embedded-core story on mid-range handhelds. **Kotlin/Compose + UniFFI** gives the best Android integration, but the UI has to be redone or carried over through Compose Multiplatform for Windows and iOS.

---

## 1. What the requirements imply technically

| Requirement | What it forces on the stack |
|---|---|
| Controller-first 10-foot UI plus handheld, touch and mouse | A spatial (directional) focus engine, gamepad input on every OS, Android back-button semantics, an on-screen keyboard for search and login, and input-modality switching between pointer and focus-ring modes. |
| 60–120 fps animation: carousels, cover-flow, 3D card tilt, blur/glass, masks, crossfading fanart | Perspective transforms, offscreen layers, backdrop blur, image masks, custom fragment shaders, and reactive rendering (no frames when idle) so the launcher does not drain battery or heat the device. |
| Thousands of games, image-heavy | Virtualized grids and lists, image decoding off the UI thread, downscaled thumbnails cached on disk, a GPU texture budget with LRU eviction, and SQLite as the source of truth. |
| Deep user theming and overlays | Themes must be loadable at runtime as data or as an interpreted DSL, not compiled in. NeoStation's themes, for example, are compiled Dart colour sets [S30]. |
| Android handheld as HOME launcher, launching other apps | HOME/SECONDARY_HOME intent filters, explicit intents with extras, FileProvider URI grants, foreground services or jobs for downloads, and SAF or all-files access. All of this is Java-side API [S15, S34, S39]. |
| Dual-screen handhelds (AYN Thor: 6" 1080p 120 Hz plus 3.92" 1240×1080 60 Hz, Android 13 [S48]) | A second rendering surface on a secondary `Display`, through `Presentation`, a second Activity, or `SECONDARY_HOME` [S36]. |
| Embedded libretro (optional) | Core video into your renderer (including GL or Vulkan hardware-render cores), low-latency audio, input mapping, and crash isolation (a separate process). On iOS, cores must be bundled and signed, with no JIT [S45]. |
| iOS later | iOS has no Android-style explicit intents. External launching is limited to URL schemes such as Delta's `delta://` deep links for games already in Delta's library [S47], so embedded cores are the realistic path on iOS. |

---

## 2. All-Rust UI frameworks

### 2.1 Comparison table

| | **Slint** | **Bevy** (bevy_ui or custom) | **Makepad** | **Dioxus**: webview mode | **Dioxus Native** (Blitz) | **Freya** | **iced** | **egui** |
|---|---|---|---|---|---|---|---|---|
| Latest (date) | 1.19.1 (2026-11-24) | 0.20.1 (2026-10-28) | crates.io 1.0.0 (2025-05-13). "Makepad 2.0" on `main`, no dated release | 0.7.10 (2026-07-30). 0.8.0-alpha.4 (2026-11-27) | dioxus-native 0.7.10. blitz 0.2.1 stable, 0.3.0-beta.6 | 0.5.4 (2026-11-22). 0.6.0-alpha.3 | 0.14.0 (2025-12-07) | 0.37.0 (2026-10-15) |
| Android | **Yes.** android-activity, **NativeActivity only**, Skia (prebuilt), minSdk 26 [S6] | **Yes.** Choose `android-game-activity` or `android-native-activity`; neither is a default feature since 0.19 [S10] | Yes, through its own glue and `cargo makepad android` [S16] | Yes. System WebView through wry | Experimental | Yes (`freya-android`, through winit) | **No.** Officially Windows, macOS, Linux and web only [S21] | Yes (eframe `android-*-activity` features) [S22] |
| iOS | **Yes.** winit + Skia/Metal; Xcodegen; UIScene lifecycle; 120 Hz [S6] | Yes (mobile example) [S11] | Yes; demos reported buggy on iOS at 1.0 | Yes (WKWebView) | Experimental | Not documented | No | Not listed in eframe README |
| Renderer | Skia, FemtoVG (GL or wgpu), software. wgpu 30 interop behind `unstable-wgpu-30` [S5] | wgpu 30. WGSL/WESL shaders [S9] | Its own GPU renderer. Every widget is drawn by shader DSL code | Chromium WebView / WKWebView | Vello (wgpu) or Skia | Skia | wgpu / tiny-skia | wgpu / glow |
| Animation & effects | Declarative property animations and states. `transform-rotation`/`transform-scale` (2D only). Drop and inner shadows, gradients, clipping. **`backdrop-blur` (1.19, Skia/FemtoVG only)**. Animated GIF/WebP. **No perspective, no custom shaders in the DSL.** wgpu textures can be shown as `Image` [S3, S5] | Anything. 3D scene, render-to-texture, `UiMaterial` custom shaders on UI nodes, gradients, box shadows. No built-in backdrop blur (write a pass) [S9] | Shader-per-widget design. Very fast, very flexible | Full CSS: 3D transforms, `backdrop-filter`, masks, keyframes | CSS transitions and keyframes, 2D transforms, masks. **No 3D transforms.** `backdrop-filter` Skia-only. No scroll-snap [S19] | Animation hooks. SkSL `ShaderFill` | `Animation` API (0.14). Custom wgpu shader widget | Immediate mode. Effects are hand-painted |
| Gamepad / focus | FocusScope and tab focus. **No gamepad.** Android backend maps D-pad to arrows and **drops ButtonA…ButtonThumbR** [S7] | gilrs on desktop only (no Android or iOS) [S13]. Built-in **automatic directional navigation** in `bevy_input_focus` [S12] | None in 1.0 | Web Gamepad API in the WebView (unreliable, see §3.1) | None | None (winit) | None | None |
| Text | parley + fontique [S5] | parley (moved from cosmic-text in 0.19) [S10] | Its own | Browser | parley | Skia paragraph | cosmic-text | epaint |
| License | GPLv3, **Royalty-free 2.0** (with attribution), or commercial [S1] | MIT / Apache-2.0 | MIT / Apache-2.0 | MIT / Apache-2.0 | MIT / Apache-2.0 | MIT | MIT | MIT / Apache-2.0 |
| Maturity and shipped apps | Company-backed (SixtyFPS GmbH), semver-stable 1.x, 5 minor releases in 2026. LibrePCB 2.0 (desktop). Customer HMIs. Showcase lists Concat and Castle of Focus on Android [S8] | Large community. Breaking release about every 4 months (0.18 Jan, 0.19 Jun, 0.20 Oct 2026). Mostly games | Small team. Robrix Matrix client runs on iOS and Android but is pre-alpha/alpha [S17] | Large community. Mobile is younger than desktop or web | Pre-production [S18] | One main maintainer | Mature on desktop (COSMIC's libcosmic is an iced fork) | Very mature for tools (Rerun viewer) |
| Fit for this project | **Good for the UI chrome.** Needs escape hatches for 3D and shaders, gamepad input and the second screen | **Good for visuals.** Weak for forms, text input and theming | Good technically, but no release cadence or roadmap you can plan against | See Tauri (§3.1) | Not yet | Not for handhelds yet | No mobile | Not a consumer 10-foot UI |

### 2.2 Notes per framework

**Slint (1.19.1).**
- *Cadence.* Releases were 1.14 (Oct 2025), 1.15 (Feb 2026, Android/iOS safe areas and virtual keyboard [S4]), 1.16 (Apr), 1.17 (Jun), 1.18 (Sep) and 1.19 (Nov 2026) [S5].
- *Android.* Android is a first-class target. A small Java helper compiled into the app wires Slint text fields to the IME [S6]. However, the activity must be `android.app.NativeActivity` or a subclass of it [S6]. The backend has exactly one window adapter (`create_window_adapter` always returns the same window) [S7], so a second display needs your own platform code.
- *Gamepad.* Gamepad buttons map to `None` and are returned to Android as unhandled [S7]. The backend crate is internal and must be pinned with `=x.y.z` [S6]. Your options are to fork it, or to implement `slint::platform::Platform` yourself on top of android-activity using Slint's public renderer APIs.
- *Effects.* Version 1.19 added `backdrop-blur` for glass panels and animated GIF/WebP; 1.14 added 2D transforms [S3, S5]. There is no perspective transform and no custom shader in the language. The escape hatch is wgpu: `unstable-wgpu-30` lets you render with your own wgpu code and show the result as an `Image`, or use rendering notifiers [S5]. This is how you would build cover-flow, 3D tilt or CRT-style shaders. The feature is semver-exempt: it moved from wgpu 26 to 30 between mid-2025 and September 2026 [S5].
- *Theming.* This is Slint's strongest point. `.slint` files can be loaded at runtime through the interpreter, so user themes could be real `.slint` files with live preview.
- *License caveat.* The Royalty-free licence forbids distributing "an Application that exposes the APIs, in part or in total, of Slint" [S1]. Confirm with Slint in writing whether user-authored runtime `.slint` themes count. Using the GPLv3 for an open-source app avoids the question.
- *Licensing generally.* Royalty-free 2.0 covers proprietary desktop, mobile and web apps for free if you show the `AboutSlint` widget or publish a "Made with Slint" badge. Embedded systems are excluded and need a commercial licence [S1, S2]. The licence is meant for an app that runs "on a user's own general-purpose computer or phone, installed as one application among many" [S1]. A launcher installed by the user on a Retroid fits. An OEM shipping your frontend as the device shell could be argued to be "embedded", so ask before any OEM deal.

**Bevy (0.20.1).**
- *Strengths.* Bevy gives you everything you need for the "hero" visuals: real 3D cover-flow and tilt, custom shaders on UI nodes (`UiMaterial`), render-to-texture, and post-processing. It also has built-in automatic directional navigation [S12].
- *UI chrome is weak.* Feathers, Bevy's widget set, is described as editor-centric [S9]. Text input and IME are immature, and the `.bsn` scene/theme file format is still only planned [S9].
- *Android.* Since 0.19 you must pick GameActivity or NativeActivity explicitly [S10]. Bevy's docs call `cargo-apk` deprecated and use cargo-ndk plus Gradle [S11]. Gamepads come from gilrs, which has no Android support [S13], so you write a plugin that reads android-activity input events.
- *Battery.* Bevy renders continuously by default. A launcher should switch to reactive, desktop-app-style updates and release the surface while an emulator runs.
- *Churn.* Expect a migration every release (0.18 → 0.19 alone moved text from cosmic-text to parley [S10]).

**Makepad.**
- *Strengths.* Its technical fit is excellent: every widget is a GPU shader, rendering is very fast, and it targets Android, iOS, tvOS, web and Quest [S16].
- *Release story.* crates.io has been frozen at 1.0.0 since May 2025. The project now presents itself as "Makepad 2.0", an "AI-native" UI layer with the Splash DSL, without a dated release [S16]. Makepad 1.0 has no gamepad support (only a web-JS hook in its platform crate).
- *Shipped apps.* The flagship app, Robrix, is still pre-alpha/alpha [S17]. Treat Makepad as a research option, not a foundation.

**Dioxus.**
- *Webview mode* (the default mobile path) is Tauri-like. It uses wry with the system WebView on Android and WKWebView on iOS, and `dx` bundles both [S18]. The trade-offs are the same as Tauri's (§3.1).
- *Dioxus Native (Blitz)* renders HTML and CSS on the GPU through Vello. It was first released with 0.7 (September 2025) and is explicitly "work in progress" [S18]. Blitz lacks 3D transforms and scroll-snap, and has backdrop-filter only on the Skia backend [S19]. It is not ready for a cover-flow UI.

**Freya (0.5).** Skia-based, with SkSL shader fills and an Android crate that runs through winit. iOS is not documented, and there is a single main maintainer. It is interesting but too young for this project.

**iced (0.14).** It has a strong Elm-style architecture and a new `Animation` API, but no official Android or iOS support [S21]. It is out of scope.

**egui (0.37).** It runs on Android through eframe [S22]. Immediate mode is a poor match for a themed, animated 10-foot UI. It is fine for an internal debug overlay.

**Other options in 2026.**
- *GPUI (Zed)* is desktop-only upstream. The third-party `gpui-mobile` 0.1.0 (March 2026) calls itself early development [S23].
- *Xilem/Masonry 0.4* (Linebender) is pre-1.0. Its Android path (`android-view`) is a work in progress, last pushed in July 2025 [S24].
- *Vizia 0.4, Ribir 0.3, Kas 0.17 and WaterUI 0.5* are small and have no handheld track record.
- *A custom stack* (winit/android-activity + wgpu 30 + taffy for layout + parley for text + vello or your own quad batcher) is credible. ES-DE and Pegasus took this route with their own renderers. For a launcher whose screens are mostly bespoke it is reasonable, but you own every widget.

### 2.3 Cross-cutting findings for all-Rust stacks

- **Text.** parley is now the shared text layer (Slint, Bevy, Blitz and Xilem all use it), which reduces risk for CJK, emoji and fallback fonts.
- **Android glue.** android-activity 0.6.1 (March 2026) supports GameActivity 4.4.0 and NativeActivity, and exposes the JavaVM and Activity pointers, `run_on_java_main_thread`, the input event source, and per-axis motion enabling [S15]. It is the right base layer. Plan for a Gradle project with your own `GameActivity` subclass.
- **One window on Android.** Neither Slint nor winit supports more than one window on Android. The second screen of a dual-screen device means building a second wgpu surface from a `Presentation` or second Activity's `Surface` yourself (§4.6).

---

## 3. Hybrid options: Rust core, non-Rust UI

### 3.1 Comparison

| | **Tauri 2** (Rust + WebView) | **Flutter + flutter_rust_bridge** | **Kotlin/Compose + SwiftUI over a Rust core** (UniFFI) | **Compose Multiplatform + Rust core** (UniFFI/Gobley) |
|---|---|---|---|---|
| Current state | 2.13.0 (2026-11-28). 2.0 stable since 2024-10-02. 3.0.0-alpha.6 adds a pluggable runtime (wry or CEF) [S25] | flutter_rust_bridge 2.13.0 (2026-08-23). Flutter docs reflect 3.50. Impeller is the default on iOS, Android API 29+ (GLES fallback), and Windows/macOS/Linux since 3.47 [S27, S29] | UniFFI 0.33.0 (2026-11-25). Kotlin through JNA, Swift natively [S32] | CMP iOS stable since 1.8.0 (May 2025). 1.11.0 (May 2026). Windows 10+ through the JVM [S31]. Gobley is a community fork for KMP [S32] |
| Android / iOS | Yes / Yes (system WebView / WKWebView). Mobile multi-window merged March 2026 [S25] | Yes / Yes. Most mature mobile story of the hybrids | Native | Native on Android, Skia (Skiko) on iOS and desktop |
| Animation & shaders | CSS 3D transforms, `backdrop-filter`, masks, WebGL/WebGPU. Effects are rich but heavy in a WebView | Matrix4 perspective, `BackdropFilter`, `ShaderMask`, GLSL fragment shaders (`FragmentProgram`). Shader-based `ImageFilter` on Impeller only. No vertex shaders [S28] | `graphicsLayer` rotationX/Y, `Modifier.blur` (API 31+), **AGSL `RuntimeShader` needs API 33** [S33]. SwiftUI Metal shaders | Same as Compose. RuntimeShader through Skia on non-Android |
| Gamepad | WebView Gamepad API is listed as supported [S26], but WebView apps report empty `getGamepads()`. `tauri-plugin-gamepad` is gilrs-based and **does not support Android** [S26]. Forward `dispatchKeyEvent`/`onGenericMotionEvent` from Kotlin | No first-party support. Third-party `gamepads` 0.1.15 (2026-11-08). NeoStation vendors it and its platform packages [S30] | Native `KeyEvent`/`MotionEvent`, GameController on iOS | Native on Android. Your own code elsewhere |
| Dual screen | Second WebView in a `Presentation` or second Activity (Kotlin) | **Proven.** NeoStation runs a second Flutter engine in a `Presentation` (vendored `sub_screen`) that shares state only through SQLite [S30] | **Proven and easiest.** Argosy has a `SECONDARY_HOME` activity and multi-resume [S39]. iiSU is Kotlin/Compose with dual-screen layouts [S52] | Same as native on Android |
| User theming | **Best.** HTML/CSS/JS themes, the most familiar format for theme authors | Needs a data format. Options are `rfw` (Remote Flutter Widgets 2.0.0, 2026-10-21) or your own JSON or DSL | Your own data-driven format | Your own data-driven format |
| Embedded libretro video | Hard. You need a native surface layered with the WebView | `Texture` widget with an external texture, or a separate native Activity | Easy. Argosy embeds LibretroDroid (C++ with Vulkan, adrenotools, rcheevos) [S39] | Easy on Android |
| Windows | WebView2 | Impeller on Windows (3.47+) | Needs a separate Windows UI (WinUI or another toolkit) | Compose Desktop (JVM bundle) |
| Main risk here | 120 fps with heavy blur over thousands of images on SD865-class handhelds. Input forwarding. Embedded cores | Two languages and toolchains. Plugin rot. A second engine's memory on dual-screen | Writing the UI twice (Android and iOS) plus a third time for Windows | JVM on Windows. Gobley is community-maintained. UniFFI over JNA adds per-call cost |

### 3.2 Takeaways

- **Flutter is the strongest hybrid for this brief.** It covers the whole visual vocabulary (perspective, blur, masks, GLSL shaders) on one renderer, Impeller, across all four target OSes [S27, S28]. It also has direct prior art for dual-screen handhelds [S30]. Rust keeps everything except widgets: RomM sync, SQLite, downloads, hashing, launch planning and libretro.
  - *Cost of the bridge:* Dart for the UI, and Kotlin/Swift plugins for the platform. NeoStation still needs about 4,800 lines of Kotlin, including a 2,800-line `MainActivity.kt` [S30].
  - *Theming:* a runtime theme format is needed. `rfw` is a candidate. NeoStation's themes are compiled-in colour sets [S30].
- **Compose is the best Android citizen.** Argosy shows the full feature set in Kotlin: HOME alias, SECONDARY_HOME activity, dataSync and specialUse foreground services, Shizuku, FileProvider grants, UsageStats session tracking, and LibretroDroid embedding [S39]. The cost is a weak Windows story (Compose Desktop on the JVM) and Rust reduced to a library behind UniFFI.
- **Tauri wins on theming and effects vocabulary.** Every theme author knows CSS, and RomM's own v2 Vue frontend already has `useGamepad`, spatial navigation and cover-animation composables. Note that RomM is AGPL-3.0, so reusing its code makes your app AGPL [S51].
  - *Where it is weakest:* sustained 120 fps with heavy `backdrop-filter`, controller input (you must forward it from Kotlin), and showing embedded core video.
  - *When to choose it:* if user-authored themes are the product's main feature and 60 fps is acceptable on mid-range devices.

---

## 4. Android specifics when the app is driven from Rust

### 4.1 NativeActivity or GameActivity (android-activity 0.6.1)

| | NativeActivity | GameActivity (androidx.games 4.4.0) |
|---|---|---|
| Java code needed | None. It ships with Android | AAR from Google Maven. **Do not** enable the upstream prefab C++ glue [S15] |
| Text input (IME) | Basic key events only [S15] | `GameTextInput`, so proper IME [S15] |
| Base class | `Activity` | `AppCompatActivity` (Jetpack features) |
| Minimum API | Low | Bevy documents API 31+ for its GameActivity path [S11] |
| Who requires it | **Slint requires NativeActivity** (or a subclass) [S6] | Bevy, egui and winit apps can use either |
| Joystick axes | `AMotionEvent_getAxisValue` | Axes beyond X/Y must be enabled with `enable_motion_axis` [S15] |

Recommendation: use a **Gradle project with your own subclass** (`class LauncherActivity : GameActivity()`, or `: NativeActivity()` for Slint). The subclass is where `onActivityResult`/ActivityResult, `dispatchKeyEvent`, `onNewIntent`, the HOME role request and other Java-only callbacks live. android-activity says complex apps end up here anyway [S15].

### 4.2 Launching emulators through intents, and detecting the return

- **Mechanics.** Get the JavaVM and Activity from `AndroidApp::vm_as_ptr()`/`activity_as_ptr()` (or `ndk-context`). Then use the `jni` crate (0.22.4, which added `bind_java_type!` and compile-time `jni_sig!`/`jni_str!` [S49]) to build an `Intent` and call `startActivity`. Many teams write a small Kotlin `Launcher.launch(spec)` function and call that one method from Rust, which is easier to test and debug.
- **RetroArch recipe** (from Argosy): explicit component `com.retroarch[.aarch64]/com.retroarch.browser.retroactivity.RetroActivityFuture`, with string extras `ROM`, `LIBRETRO` (`…/cores/<core>_libretro_android.so`), `CONFIGFILE`, `IME`, `DATADIR`, `SDCARD` and `EXTERNAL` [S39].
- **Standalone emulators.** They usually take `ACTION_VIEW` with a `content://` URI from your FileProvider plus `FLAG_GRANT_READ_URI_PERMISSION` (and ClipData). Argosy falls back to a plain path if FileProvider fails [S39]. Keep a per-emulator table of package, activity, action, extras and URI style; this is data, not code.
- **Package visibility.** List target packages under `<queries>`, or declare `QUERY_ALL_PACKAGES`, which Google Play restricts. Argosy declares both [S39].
- **Detecting the return.** As the launcher you get `MainEvent::Resume`/`GainedFocus` from android-activity when the user comes back. Most emulators return no useful `onActivityResult`. For play-time tracking and save-sync triggers, Argosy combines resume, a foreground session service, and `UsageStatsManager` (which needs the user-granted `PACKAGE_USAGE_STATS`) [S39].
- **Release the GPU while a game runs.** Drop the surface on `TerminateWindow` and stop the render loop. Expect the OS to kill the launcher process during long sessions, so restore state from SQLite quickly.

### 4.3 Storage: SAF, scoped storage and MANAGE_EXTERNAL_STORAGE (Android 11–15)

- **SAF tree access.** `ACTION_OPEN_DOCUMENT_TREE` plus `takePersistableUriPermission` gives durable access to a user-chosen folder such as `/sdcard/ROMs`. On Android 11 and later the user **cannot** pick the root of internal storage, the root of an SD card, or `Download`, and cannot pick inside `Android/data` or `Android/obb` [S34]. Google warns that iterating many files through a tree URI is slow [S34], so scan once and cache in SQLite.
- **Reading from Rust.** `ContentResolver.openFileDescriptor(uri)` → `detachFd()` → Rust `File::from_raw_fd`. Listing directories means `DocumentsContract` queries through JNI or Kotlin; `std::fs` cannot read a `content://` URI.
- **All-files access (`MANAGE_EXTERNAL_STORAGE`).**
  - *What it gives:* read/write on all of shared storage by plain path, which is what RetroArch-style path extras want [S34].
  - *What it does not give:* access to `Android/data`, where several standalone emulators keep their saves [S34]. Reaching those needs Shizuku or root (Argosy bundles a Shizuku provider [S39]), or emulators that let users relocate data.
  - *Google Play:* the permission is limited to file managers, backup, antivirus, document management and similar uses, and needs a declaration [S34]. An emulation frontend is not on the permitted list, so expect rejection or argue for an exception.
  - *Outside Play:* fine to use. Argosy and NeoStation both declare it [S30, S39].
- **Recommended approach:** SAF tree grants for ROM, save and BIOS roots by default, and an optional all-files mode for builds distributed outside Play. Keep paths abstract in Rust, for example `enum Loc { Path(PathBuf), Saf { tree, doc_id } }`.
- **Background downloads.**
  - On Android 15 and later, `dataSync` foreground services are limited to 6 hours per 24 hours [S38]. Prefer user-initiated data-transfer jobs or WorkManager for large ROM downloads.
  - Downloading executable `.so` files (libretro cores) from outside Google Play violates Play policy [S35], so on Play, cores must ship inside the APK or as Play feature modules.
- **Sideloading after September 2026.** Android developer verification is enforced in Brazil, Indonesia, Singapore and Thailand from 2026-09-30, with a global rollout reported for January 2027 [S37]. Register as a verified developer even for builds that are only on GitHub or Obtainium.

### 4.4 Becoming the HOME launcher

- Add a `MAIN` + `HOME` + `DEFAULT` intent filter. Argosy puts it on a disabled-by-default `activity-alias`, so "replace home" is an opt-in toggle [S39].
- From API 29, request `RoleManager.ROLE_HOME`. Use `launchMode="singleTask"`, `stateNotNeeded`, `clearTaskOnLaunch`, `resumeWhilePausing`, and broad `configChanges` [S39].
- All of this is manifest and Kotlin work, independent of the UI toolkit. With cargo-apk-style tools it lives in `Cargo.toml` metadata; with Gradle it lives in `AndroidManifest.xml`.

### 4.5 Gamepad input on Android

- **Source of events.** Controllers deliver `KeyEvent`s (`KEYCODE_BUTTON_A`…, D-pad) and `MotionEvent`s with source `SOURCE_JOYSTICK`/`SOURCE_GAMEPAD` (axes X, Y, Z, RZ, HAT_X/Y, LTRIGGER/RTRIGGER). android-activity exposes `source()`, key codes and `axis_value()` [S15].
- **What each framework does with them:**
  - *Slint:* D-pad becomes arrow keys, `DpadCenter` becomes Return, and face/shoulder/Start/Select buttons are **dropped** (returned as unhandled, so the system's default Back behaviour may apply) [S7].
  - *winit 0.30.13:* buttons become `Key::Unidentified(NativeKey::Android(code))`. Every MotionEvent goes through the touch path with no source check, so sticks arrive as spurious "touches" and not as axes [S14].
  - *Bevy:* uses gilrs, so no gamepad at all on Android [S13].
- **What to do.** Own an input layer. Read android-activity events before the UI toolkit sees them (with Slint this means your own `Platform`; with winit you need to wrap or patch it). Normalise them to a `Pad { button, axis }` stream, apply SDL's GameControllerDB mappings where needed, and run spatial navigation in your own Rust code. Handheld built-in controls (Retroid, AYN, Anbernic) report as standard gamepads. Watch for vendor "Xbox/Nintendo layout" toggles that swap A/B.
- **iOS.** gilrs does not support iOS. Use `objc2-game-controller` (GCController) or SDL3.

### 4.6 Dual-screen and secondary displays

- **Platform building blocks.**
  - `SECONDARY_HOME` (Android 10+) puts a launcher instance on each display that supports system decorations; it may not use `singleTask`/`singleInstance` [S36].
  - `ActivityOptions.setLaunchDisplayId()` targets a display when launching [S36]. Argosy uses it to launch on the other screen and adds `android.allow_multiple_resumed_activities` [S39].
  - `Presentation` (a dialog bound to a `Display`) is how NeoStation hosts its second Flutter engine [S30].
  - AOSP notes that all displays are driven by the primary display's VSYNC [S36]. The Thor's 120 Hz top and 60 Hz bottom screens therefore still need separate frame pacing.
- **From Rust.** Hand the `Surface` of a `SurfaceView` inside a `Presentation` (or a second Activity) to native code (`ANativeWindow_fromSurface`) and create a **second wgpu surface** that your renderer drives. None of the Rust UI frameworks does this for you: Slint and winit have one window on Android (§2.3).
- **Process model.** Choose between one process with two surfaces (shared state, simpler) and two activities, each with its own Rust instance. NeoStation's two engines share state only through SQLite, which is workable but clunky [S30].

### 4.7 Packaging

| Tool | Status (2026-11-30) | Use when |
|---|---|---|
| **cargo-ndk 4.1.2 + Gradle** | Maintained. Recommended by the android-activity README and Bevy [S11, S15] | **Default choice.** Needed for GameActivity, Kotlin glue, AARs (rustls-platform-verifier, games-activity), foreground services and Play bundles |
| cargo-apk 0.10.0 | Last release 2023-11. Bevy calls it deprecated [S11] | NativeActivity prototypes only |
| cargo-apk2 1.5.0 | Community fork (2026-10). Slint documents it [S6] | NativeActivity prototypes |
| xbuild | crates.io 0.2.0 (2022). Slint says to install from git [S6] | Not recommended |
| cargo-mobile2 0.23.0 | Maintained by the Tauri team (2026-11). Generates Android Studio and Xcode projects | Bootstrapping Gradle/Xcode projects for winit or wgpu apps |
| cargo-makepad / `dx` / `tauri android` | Framework-specific | When using that framework |

---

## 5. Gamepad input on desktop (and iOS)

| Library | Version | Platforms | Notes |
|---|---|---|---|
| **gilrs** | 0.11.2 (2026-05-30) | Linux (evdev), Windows, macOS, wasm. **Android ✕, iOS ✕** [S13] | Pure Rust. SDL-style mappings (`SDL_GAMECONTROLLERCONFIG`). Rumble except on macOS. Used by Bevy |
| **SDL3** (`sdl3` 0.23.0 / `sdl3-sys` 0.7.3, which bundles SDL 3.4.20) | 2026-11 | Windows, macOS, Linux, iOS, Android | The most complete controller support: XInput, Windows.Gaming.Input, HIDAPI drivers for DualShock/DualSense/Switch Pro (gyro, touchpad, LEDs, rumble), and GameControllerDB. On Android SDL expects its own `SDLActivity`, which conflicts with android-activity, so **use SDL3 for gamepads on desktop only** |
| `objc2-game-controller` | 0.3.2 | iOS, macOS | Direct GCController bindings |
| Android native | n/a | Android | §4.5 |

**Recommendation.** Define a `GamepadBackend` trait: SDL3 on Windows and macOS (gilrs as the pure-Rust fallback), android-activity events on Android, and GCController (or SDL3) on iOS. Feed one normalised event stream into a spatial-navigation module that you own. When the app is launched from Steam, Steam Input exposes a virtual XInput pad, which SDL handles.

---

## 6. Embedding libretro from Rust

### 6.1 Existing crates and projects

| Crate / project | Version (date) | What it is |
|---|---|---|
| `retro-rs` | 0.6.3 (2026-11-10) | "A little libretro frontend library for automated control". Loads cores with `libloading`, has an optional GL hardware-render path through surfman, and warns against loading several cores in one process [S43]. Built for research (GISST), but useful as reference code |
| `gisst-rust-libretro-sys` | 0.4.2 (2026-11-07) | Maintained bindgen bindings to `libretro.h` |
| `rust-libretro` / `-sys` | 0.3.2 (2023-02) | Mainly for *writing cores*. Stale |
| `libretro-sys` / `libretro-backend` | 2018 / 2017 | Stale |
| **romi** | 0.6.4 (2026-11-05) | A Rust libretro frontend (in a terminal) that runs GPU cores including Mupen64Plus-Next and Dolphin, with RetroAchievements [S43]. Shows that a full Rust frontend with hardware-rendered cores is feasible |
| **librashader** | 0.12.1 (2026-10-11) | A pure-Rust runtime for RetroArch "slang" shader presets on wgpu, Vulkan, GL, D3D11/12 and Metal [S44]. Gives you CRT, bezel and Mega-Bezel shaders on embedded output |
| `rcheevos-sys` | 0.1.0 (2024) | Raw bindings for RetroAchievements. The C library is simple to vendor |
| LibretroDroid (C++, used by Lemuroid and Argosy) | Vendored in Argosy | A mature Android libretro player with GLES/Vulkan, Oboe audio, adrenotools custom drivers and rcheevos [S39]. It is the alternative to writing the Android player in Rust |

### 6.2 What you must build: audio, video and input

- **Video, software cores.** Copy the `retro_video_refresh` frame (XRGB8888 or RGB565) into a texture each frame. Easy in any wgpu-based stack.
- **Video, hardware-render cores** (N64, PSP, Dreamcast, GameCube and others) use `RETRO_ENVIRONMENT_SET_HW_RENDER`:
  - *GL/GLES cores* need a GL context and FBO that you own. In a wgpu (Vulkan) app that means sharing images between GL and Vulkan (external memory or `AHardwareBuffer` on Android), or giving the player its own EGL surface.
  - *Vulkan cores* need `retro_hw_render_interface_vulkan`, built from raw `VkInstance`/`VkDevice`/queue handles. wgpu-hal can expose these, but this is a specialist job.
  - Simplest route: the **player is a separate Activity (Android) or window that owns its own GL or Vulkan surface** and does not share the UI renderer.
- **Audio.** `cpal` 0.18 (AAudio on Android, WASAPI, CoreAudio) or `oboe`. Add dynamic rate control (resample by ±0.5% to follow the core's timing) to avoid crackle.
- **Input.** Your normalised pad stream feeds `retro_input_state`. Add per-core remapping and hotkeys (menu, save state).
- **Saves.** SRAM through `retro_get_memory_data(RETRO_MEMORY_SAVE_RAM)` and states through `retro_serialize`. Both fit naturally into RomM save and state sync (RomM has `/saves`, `/states` and device-sync endpoints [S51]).
- **Isolation.** Cores keep global state and are not re-entrant [S43]. Run one core per process. On Android use a player Activity in `android:process=":player"`, which also keeps a core crash from taking down the launcher.

### 6.3 Feasibility on Android and iOS

- **Android: feasible.** `dlopen` of `.so` files from the APK's native lib directory works (LibretroDroid does it [S39]). Downloading cores at runtime works outside Play but **violates Play policy** [S35].
- **iOS: feasible with constraints.**
  - No JIT. libretro's docs say App Store RetroArch has no JIT and some cores do not work without it [S45]. In practice, dynarec-dependent systems (GameCube/Wii, many N64/PSP setups) will be slow or unusable.
  - Cores must be **code-signed and bundled inside the app**. Nothing can be downloaded at runtime [S45].
  - Since April 2024 the App Store allows retro console emulators, and since August 2024 PC emulators, to "offer to download games" [S46].
- **Static linking on iOS.** You do not have to link everything statically: signed `.framework`/dylib bundles inside the app are fine, and that is how RetroArch ships. If you *do* link many cores into one binary, every core exports the same `retro_*` symbols, so you must rename symbols per core. This is a real build-system cost.
- **Licences.** Many cores are GPL. Several are **non-commercial** (snes9x, Genesis Plus GX and others). Bundling them in a paid or proprietary app, or in an App Store build, needs a core-by-core licence review.

---

## 7. Supporting crates for the core (non-UI)

| Area | Recommendation (version, date) | Notes for Android and iOS |
|---|---|---|
| Async runtime | `tokio` 1.54.1 (2026-10) | Run a multi-threaded runtime on a background thread and keep the UI thread free. On Android, attach worker threads to the JVM only where they make JNI calls |
| HTTP | `reqwest` 0.13.5 (2026-09) | **0.13's default TLS is rustls with aws-lc-rs and `rustls-platform-verifier`** [S41]. aws-lc-rs needs CMake and the NDK to cross-compile. Use `rustls-no-provider` plus ring if that hurts |
| TLS trust on Android | `rustls-platform-verifier` 0.7.1 | **Requires a Kotlin component from their Maven repo and JNI initialisation** [S40], one more reason to use Gradle. Self-hosted RomM often uses private CAs: offer "trust this certificate" pinning and test whether user-installed CAs are honoured under your `network_security_config` |
| RomM API client | `progenitor` 0.17.0 or `typify` 0.10.2 from RomM's OpenAPI. Socket.IO: `tf-rust-socketio` 0.9.3 (the original `rust_socketio` stalled in 2024) | RomM has a device-code pairing flow (`/api/auth/device/*`) and scoped client tokens [S51]. Use them for controller-only login (show a code or QR, approve on a phone) |
| SQLite | `rusqlite` 0.43.0 (2026-11) with `bundled` and `rusqlite_migration` 2.9.0 | The bundled SQLite compiles cleanly with the NDK and Xcode. `sqlx` 0.9.1 is fine if you want async, but adds weight. `turso` 0.8 (a Rust rewrite of SQLite) is not yet proven for this |
| Image decode | `image` 0.25.10 with `zune-jpeg` 0.5.15 and `image-webp` 0.2.4. `fast_image_resize` 6.2.0 for SIMD thumbnails | Decode and downscale on a worker pool, store thumbnails sized for your grid in a disk cache, and upload to the GPU on the render thread within a per-frame budget |
| Caches | `moka` 0.12.16 (in-memory LRU with TTL). `cacache` 13.1.0 (on-disk, content-addressed) | Key by RomM asset ID plus `updated_at`. Use thumbhash or blurhash placeholders for instant scrolling |
| Hashing | `crc32fast` 1.5.6, `md-5` 0.11, `sha1` 0.11, `blake3` 1.8.8 | RomM matches on CRC/MD5/SHA-1. Hash in a streaming way, in the background, and cache by (path, size, mtime). Use blake3 for your own content addressing |
| Archives | `zip` 9.9.0, `sevenz-rust2` 0.27.0 (the original `sevenz-rust` stalled in 2024), `chd` 0.4.0 | `unrar` 0.5.8 wraps the non-free UnRAR licence: extraction is allowed, but check whether your distribution channel accepts it |
| Credentials | `keyring` 4.2.0 / `keyring-core` 1.1.0 with `windows-native-keyring-store` 1.1.0, `apple-native-keyring-store` 1.0.3 and **`android-native-keyring-store` 1.0.0** (Keystore-encrypted SharedPreferences, needs `ndk-context` initialisation) [S42] | Covers Windows Credential Manager, Apple Keychain and Android Keystore |
| Audio (UI sounds, music) | `kira` 0.12.6 or `rodio` 0.23 on top of `cpal` 0.18.2 | Both use AAudio on Android |
| Filesystem watching | `notify` 9.0.0 | For desktop ROM folders. It cannot watch Android SAF trees |
| Logging | `tracing` with `tracing-android` / `oslog` layers | Ship logs to a file for bug reports |

---

## 8. Recommendation: ranked stack options

### Option 1: Rust core + Flutter UI (flutter_rust_bridge 2.13)

- **Shape.**
  - Rust crates: `core` (domain logic, SQLite, RomM sync, downloads, hashing, launch planning, save sync) and `player` (optional libretro, in its own process).
  - flutter_rust_bridge for typed async calls and streams.
  - Flutter for every screen, with your own focus and spatial-navigation layer and a vendored gamepad plugin.
  - A Kotlin module for intents, SAF, FileProvider, the HOME role, services, `Presentation`/`SECONDARY_HOME` and UsageStats; Swift later for iOS.
- **Why first.** Every visual requirement is native to Flutter on Impeller across Windows, Android, iOS and macOS [S27, S28]. Dual-screen and emulator launching are proven in this exact product category [S30]. Rust still owns everything that has to be correct and fast.
- **Key risk.** The UI is not Rust: Dart, two toolchains and an FFI boundary.
  - Plugin quality is uneven: NeoStation vendors `gamepads`, `sub_screen`, `fvp` and others, and pins packages around engine-lifecycle bugs [S30].
  - Deep user theming needs `rfw` or your own theme DSL.
  - Embedded core video has to go through a Flutter `Texture` or a separate native Activity.
  - Multi-display (§10): Flutter's native desktop multi-window is experimental and main-channel only, so a shipping app uses one engine per window (`desktop_multi_window`). The iOS external display needs a plugin that adopts the iOS 27 scene accessory.

### Option 2: All-Rust with Slint, plus a wgpu effects layer, plus a thin Kotlin shell

- **Shape.**
  - Slint (`.slint` DSL) for layout, menus, settings, text input and lists.
  - `unstable-wgpu-30` to show wgpu-rendered layers (cover-flow, tilt, shader backgrounds, CRT previews) as `Image`s [S5].
  - Slint's built-in animations, transforms, `backdrop-blur` and shadows for everything else [S3].
  - A custom `slint::platform::Platform` on android-activity (or a fork of the internal backend) that owns gamepad events and a second surface.
  - A Gradle project whose `NativeActivity` subclass holds the Kotlin glue.
  - User themes as runtime-loaded `.slint` files through the interpreter.
- **Why second.** It is the best all-Rust developer experience for app-style UI: a stable 1.x API, a commercial backer, tooling and live preview, parley text, mobile IME work, and reactive rendering that saves battery. It also has the most powerful runtime theming story of any Rust toolkit.
- **Key risk.**
  - Android gaps you must close yourself: NativeActivity only, gamepad buttons dropped, one window [S6, S7].
  - The 3D and shader layer depends on an "unstable" wgpu API that changes with every Slint release [S5].
  - Licensing has to be confirmed for runtime-loaded user `.slint` themes and for any OEM preinstall [S1].
  - Few consumer mobile apps have shipped with Slint [S8].
  - Multi-display (§10): fine on desktop (monitor placement through the winit accessor). The second surface on Android and iOS is your own platform code, and all windows render on one thread, so test pacing on mixed refresh rates.

### Option 3: All-Rust "engine" route: a custom winit + wgpu + taffy + parley stack (Bevy is a weaker fit, see §10.5), plus a thin Kotlin shell

- **Shape.**
  - The browsing screens are a real-time scene: 3D carousels, cover-flow, tilt, shader-driven glass and blur, fanart crossfades, built-in directional navigation [S12].
  - A small in-house widget set for settings and forms, with a theme format you design (RON/JSON scene descriptions; Bevy's `.bsn` is not shipped yet [S9]).
  - Your own Android gamepad plugin and second-surface code.
  - The embedded libretro output is just another texture.
- **Why third.** It has the highest visual ceiling and the most natural fit with embedded cores and librashader [S44], under a permissive MIT/Apache licence.
- **Key risk.** You build and maintain the UI toolkit yourself: text input and IME, scrolling physics, accessibility, theming. Bevy breaks its API about every four months [S9, S10]. There is no gamepad support on Android out of the box [S13]. Battery and lifecycle tuning for an always-resident launcher is on you. A custom engine instead of Bevy removes the churn but adds months of work. With multi-display now required on every OS, the custom engine is the better base: Bevy presents all windows from one loop, so the slowest display gates the app [S64]. A custom engine can run one render thread per surface and accept surfaces from any OS source (§10.5).

### Not ranked, and when they would move up

- **Tauri 2.** Moves up if HTML/CSS user themes are the main feature, 60 fps on SD865-class devices is acceptable, and embedded cores are out of scope or run in a separate native Activity.
- **Kotlin/Compose + UniFFI (with Compose Multiplatform for Windows/iOS).** Moves up if Android handhelds are 90% of users and you accept Rust as a library rather than the app language. Argosy and iiSU show how far that gets [S39, S52].

### Architecture advice for any option

- **Keep the Rust core UI-agnostic.** The RomM client, SQLite schema, download queue, hashing, launch planner and save-sync engine sit behind a narrow API. Add a `Platform` trait for launching, storage locations, secrets, gamepad and displays. This lets you build a cheap prototype of option 1 or 2 in parallel and switch later without throwing work away.
- **Prototype the riskiest pieces first** on a real Retroid or AYN device: 120 fps cover-flow with about 2,000 covers and backdrop blur, gamepad and spatial focus, the second screen, and the RetroArch intent round-trip. Run the same prototype on a low-end Mali or Unisoc device, whose Vulkan drivers are the most likely to break wgpu.

---

## 9. Questions the user must answer to pick a stack

1. **Must the *UI* be Rust, or only the core** (sync, DB, downloads, launching, libretro)? This decides option 1 against options 2 and 3.
2. **Licence and business model.** Open source (GPL or AGPL acceptable) or proprietary or paid? This affects Slint's licence choice, bundling of non-commercial libretro cores, and reuse of RomM's AGPL frontend code.
3. **Distribution.** Google Play and the App Store, or sideload, F-Droid and Obtainium? This decides MANAGE_EXTERNAL_STORAGE, `QUERY_ALL_PACKAGES`, downloadable cores and developer verification.
4. **Embedded libretro in v1?** If yes, which systems (software-rendered only, or GL/Vulkan hardware cores), and is iOS a hard target for it?
5. **How deep is "theming"?** Colours and assets only, parameterised layouts, or fully user-authored layouts with logic (ES-DE or Pegasus level)? Who writes themes: designers who know CSS, or power users happy with a DSL or JSON?
6. **Which multi-display setups ship in v1?** Dual-screen required on every OS per the 2026-11-30 update. Which come first: Android handhelds (AYN Thor, Ayaneo Pocket DS, Anbernic RG DS), PC with two monitors, Mac, phone or tablet with an external display? Must the second screen be interactive (touch or mouse), or is controller-only acceptable (iPhone external displays are non-interactive)? What are the lowest Android version and GPU (Unisoc/Mali devices on Android 11–12)?
7. **Must it be the HOME launcher in v1**, with secondary-display home and boot behaviour?
8. **Performance bar.** 120 fps on Snapdragon 8 Gen 2 only, or 60 fps on the weakest supported device?
9. **Team skills.** Rust only, or Kotlin, Dart or web developers available? Two-language stacks are cheap with one person per side and expensive for a solo developer.

---

## 10. Multi-display across platforms

New requirement (added 2026-11-30): dual-screen support on every target. That covers dual-screen Android handhelds, a phone or tablet with an external display, a PC with two monitors, and a Mac with two displays. The user decides what each screen shows and which screen is primary. This section covers the platform and framework side. How existing frontends use two screens is covered separately in `/home/user/research/dual-screen.md`.

### 10.1 A model that works on every OS

- **One process, one Rust core, N surfaces.** Keep all state in the Rust core and treat every display as a *surface with a role* (for example `Main`, `Companion`, `GameBottomScreen`). Every UI surface reads the same core state. This avoids NeoStation's pattern of two engines that share state only through SQLite [S30].
- **Interactive and non-interactive surfaces.** On iPhone, on iPads without M1 or Stage Manager, and with Android `Presentation` displays, the second screen gets no touch input of its own (iOS calls it a non-interactive scene [S55]). Controllers still reach the app. A pad-driven 10-foot UI therefore works on a non-interactive screen; only touch and mouse interaction must stay on the interactive display.
- **Stable display identity.** Indexes and handles change when displays reconnect, so persist the user's role assignment against a stable ID per OS:
  - *Windows:* the monitor device path from `QueryDisplayConfig`/`DisplayConfigGetDeviceInfo` (EDID-based), not the `HMONITOR` or index [S59].
  - *macOS:* `CGDisplayCreateUUIDFromDisplayID` for the screen's `NSScreenNumber`.
  - *Linux:* the `wl_output` name/description (Wayland) or the XRandR output name (X11).
  - *iOS:* there is only "the external scene", so nothing to persist.
  - *Android:* built-in handheld displays keep fixed IDs; match external ones by `Display` name and size.

  winit's `MonitorHandle::name()` is only a human-readable name, so every Rust stack needs this per-OS code.
- **Independent pacing per display.** Each display must present at its own rate: a 120 Hz handheld top screen with a 60 Hz bottom screen (AYN Thor [S48]), or a 144 Hz and a 60 Hz PC monitor. In Rust that means one render thread, or one non-blocking present loop, per surface. A single thread presenting to two FIFO (vsync) swapchains in turn is throttled by the slower display.
- **Hot-plug.** Displays come and go. Re-evaluate role assignments on every change, fall back to the remaining display, and restore the assignment when the display returns.

### 10.2 What each OS requires

**Windows.**
- *Enumerate monitors:* `EnumDisplayMonitors` + `GetMonitorInfo` (bounds, work area, primary flag), `EnumDisplaySettings` for refresh rates, and `QueryDisplayConfig` for stable identities [S59].
- *Hot-plug and DPI:* top-level windows receive `WM_DISPLAYCHANGE` when the display configuration changes. Declare per-monitor-v2 DPI awareness and handle `WM_DPICHANGED` when a window lands on a monitor with a different scale [S59]. winit has no monitor hot-plug event in 0.30 or 0.31-beta, so poll `available_monitors()` or catch `WM_DISPLAYCHANGE` through winit's Windows message hook [S63].
- *Fullscreen per monitor:* use a borderless popup window sized exactly to the monitor rectangle, with a DXGI flip-model swapchain. When such a window covers its monitor, Windows uses DirectFlip/Independent Flip, which bypasses desktop composition "with the same efficiency as fullscreen exclusive". Microsoft suggests apps reconsider whether they need exclusive fullscreen at all [S57].
- *Avoid exclusive fullscreen in a two-screen app.* It is tied to focus and drops out when the user interacts with the other monitor.
- *Mixed refresh rates:*
  - DWM used to compose all monitors at the slowest monitor's rate. Windows 10 2004 (WDDM 2.7) fixed most cases and Windows 11 24H2 improved things further, but results still vary by GPU and refresh ratio [S58]. Windows in Independent Flip bypass DWM composition.
  - Give each swapchain its own present thread, or use a waitable swapchain, so a 60 Hz present cannot stall the 144 Hz window.
  - wgpu has an open report that frame pacing does not adapt when a window moves to a monitor with a different refresh rate [S65].
- *Two swapchains on two monitors* from one D3D12 or Vulkan device are normal. On hybrid-GPU laptops, a monitor wired to the other GPU costs a cross-adapter copy [S57].

**macOS.**
- *Enumerate screens:* `NSScreen.screens` gives frame, visible frame, backing scale, `maximumFramesPerSecond` and localized name. Listen for `NSApplicationDidChangeScreenParametersNotification` to catch hot-plug.
- *Native fullscreen per display:* `toggleFullScreen` puts the window in a new Space on its current display. This works independently per display only while the Mission Control setting **"Displays have separate Spaces"** is on (the default). When it is off, a fullscreen window blanks the other displays [S60]. The app cannot change this setting for the user, and changing it requires logging out.
- *Robust alternative: "simple fullscreen".* A borderless window covers the `NSScreen` frame, with presentation options that hide the Dock and menu bar. It creates no Space and behaves the same with either setting. winit (`WindowExtMacOS::set_simple_fullscreen`) and Tauri (`setSimpleFullscreen`) both expose it [S63, S66]. Presentation options apply to the whole app, not to one screen, so test which display keeps its menu bar.
- *Frame pacing:* give each window its own `CAMetalLayer`, driven by a per-screen display link (`NSView.displayLink` or `CAMetalDisplayLink`, macOS 14+) that follows the screen the view is on. Apple developer forum threads report stutter, and even a frozen second display, when the two displays run at different refresh rates [S61]. Test a 120 Hz ProMotion panel plus a 60 Hz external monitor early.

**Linux.**
- *X11:* XRandR enumerates outputs, and clients can position their windows freely. Fullscreen applies to the monitor the window is on (EWMH `_NET_WM_STATE_FULLSCREEN`, or `_NET_WM_FULLSCREEN_MONITORS` to span several).
- *Wayland:* clients **cannot** position their own windows.
  - winit's `set_outer_position` is a documented no-op there, and `Fullscreen::Exclusive` is ignored [S63].
  - The only way to target a display is `xdg_toplevel.set_fullscreen(wl_output)`, which winit uses for `Fullscreen::Borderless(Some(monitor))` [S63].
  - Compositors have ignored the output argument in the past (GNOME, fixed in 2017), and KDE still has reports of fullscreen apps opening on the wrong screen. Output selection for games remains an open wayland-protocols issue [S62].
  - `xdg-session-management` (in staging since wayland-protocols 1.50, 2026-10-29) lets the compositor restore a window's placement, but still does not let the client choose it [S62].
  - In practice, every secondary surface on Wayland must be fullscreen-on-output. Windowed placement is up to the user and the compositor.
- *Frame pacing:* Wayland frame callbacks are per surface, so each output's refresh rate works naturally.

**iOS and iPadOS.**
- *Default behaviour:* an external display mirrors the device.
- *Non-interactive external scene* (role `windowExternalDisplayNonInteractive`): the window fills the external screen, and the app may change the screen's mode [S55].
  - **From iOS 27, the app only receives this scene after it registers a `UISceneAccessory.externalNonInteractive` on a view controller.** Before iOS 27 the scene connected automatically [S55].
  - Apps that use the old method (checking the role in `configurationForConnecting`) stop getting the external scene on iOS 27. Developer forum reports match this [S55].
- *Interactive windows on the external display:* only on iPads with an M1 chip or later, using Stage Manager with an external keyboard and pointing device, through ordinary `windowApplication` scenes [S55]. iPadOS controls their placement; an app cannot force a window to open full screen or at a chosen spot on the external display [S56].
- *What this means for the frontend:* on iPhone, and on most iPads, the second screen is a non-interactive full-screen surface. That fits a TV showing the browsing UI or the game while the phone shows controls or companion info, and controllers keep working throughout.
- *For Rust:*
  - winit 0.30 and 0.31-beta have no scene or scene-accessory support; their iOS fullscreen code just moves the window to another `UIScreen` [S63].
  - iOS 27 also requires the UIScene lifecycle for the main window. Slint ships its own scene delegate for that [S6].
  - A Swift shell must register the accessory, create the `UIWindow` in the external scene, and hand its view or `CAMetalLayer` to Rust (raw-window-handle UiKit) to build a second wgpu surface.

**Android.** See §4.6 for `Presentation`, `SECONDARY_HOME`, `setLaunchDisplayId` and the one-window limit of every Rust UI framework. Two additions:
- *Phones and tablets with an external monitor:* Android 16 QPR3 made "connected displays" generally available on Pixel and Samsung phones. Connecting a display starts a desktop session in which apps run in resizable windows, and an app's `Display` can change when its window moves [S67].
- *Without desktop mode:* the external monitor appears as a secondary display that the app drives through `Presentation`. That is the same code path as a dual-screen handheld, so one implementation covers both.

### 10.3 Framework support (as of 2026-11-30)

| | Desktop multi-window | Fullscreen on a chosen monitor | Android second display | iOS external display | Per-display refresh rate |
|---|---|---|---|---|---|
| **Flutter** | Native multi-window (Canonical-led: `RegularWindowController`, `DialogWindowController`, `PopupWindowController`, `TooltipWindowController`, `SatelliteWindowController`) is **experimental, `@internal`, and main-channel only**, behind `flutter config --enable-windowing`, on Windows, macOS and Linux. On stable it throws `UnsupportedError`, and it can break in patch releases [S53]. Stable alternative: `desktop_multi_window` 0.3.1 (2026-08-26), with one engine and isolate per window [S53, S54] | Native API: `setFullscreen(bool, {Display? display})` [S53]. With plugins: `window_manager` 0.7.1 + `screen_retriever` 0.4.1 (both 2026-11-22) place windows and make them fullscreen [S54] | **Proven:** a second engine in a `Presentation` (NeoStation's vendored `sub_screen`) [S30]. Also `flutter_multi_display` 0.0.3 [S54] | `external_display` 0.5.4 (2026-11-23; Android, iOS, macOS) [S54]. Check that it uses the iOS 27 scene accessory. `presentation_displays` is stale (2023) | With one engine per window, each window has its own raster thread. The native multi-view API shares one engine; its pacing was not tested here |
| **Slint** | Yes: several `Window` components, `set_position`, `set_fullscreen(bool)`, `full-screen` property [S5] | No monitor API of its own. Through `unstable-winit-030`'s `WinitWindowAccessor`, call winit's `set_fullscreen(Borderless(Some(monitor)))` [S5] | One window only. Needs your own `Platform` with a second `WindowAdapter` on the `Presentation` surface [S7] | Main-app scene only (`SlintWindowSceneDelegate`). The external scene needs custom Swift plus a second window adapter [S6] | One UI thread renders every window, so a FIFO swap on the 60 Hz window can delay the 120 Hz one. Must be tested |
| **winit 0.30/0.31 + wgpu 30** (custom engine) | Yes | `Fullscreen::Borderless(Some(monitor))` works on Windows, macOS and X11, and on Wayland as fullscreen-on-output. `set_outer_position` is a no-op and `Fullscreen::Exclusive` is ignored on Wayland. `set_simple_fullscreen` on macOS [S63] | One window; 0.31 drops Android `MonitorHandle`. Build a second wgpu `Surface` from the `Presentation`'s `ANativeWindow` yourself [S63] | No scene support. Needs a Swift shell plus a raw-window-handle surface | **You control it:** one render thread per surface, or non-blocking present (Mailbox, or a low `desired_maximum_frame_latency`) with per-display timing. Watch wgpu #7663 [S65] |
| **Bevy 0.20** | Yes: several `Window` entities, plus `Monitor` entities | `WindowMode::BorderlessFullscreen(MonitorSelection::Index(n))` or `MonitorSelection::Entity(e)` [S64] | Same as winit | Same as winit | **Weak.** The renderer acquires and presents every window in the same frame on one thread (the `present_frames` loop) [S64]. With FIFO on both windows, the slower display gates the whole app. Mitigate with a different present mode per window (Mailbox or no vsync on the secondary) or by rendering the secondary less often |
| **Tauri 2** | Yes, mature | `availableMonitors`, `monitorFromPoint`, `currentMonitor`, `primaryMonitor`, `setPosition`, `setFullscreen`, and `setSimpleFullscreen` (macOS fullscreen without a new Space) [S66]. Wayland placement limits still apply | A second WebView in a `Presentation`, through a Kotlin plugin | A custom Swift plugin with a WKWebView in the accessory scene | Each WebView engine (WebView2, WKWebView, WebKitGTK) paces its own frames. Must be tested on mixed-refresh setups |
| **Compose** | Compose Desktop: several `Window`s with `WindowState(position, placement = Fullscreen)` | Set the window position before going fullscreen | Native (Argosy) [S39] | Compose Multiplatform plus custom UIScene code | Each window gets the native compositor |

### 10.4 Putting an external emulator on a chosen monitor

**On Windows.**
1. Prefer the emulator's own setting (see the table below).
2. Otherwise, move the window yourself:
   - Call `AllowSetForegroundWindow(pid)` so the emulator is allowed to take focus.
   - Poll `EnumWindows` + `GetWindowThreadProcessId` for the emulator's top-level render window, which often appears after its main window.
   - Before the emulator goes fullscreen, `SetWindowPos` the window into the target monitor's rectangle (from `EnumDisplayMonitors` or `MonitorFromPoint`). Most emulators then go fullscreen on whichever monitor `MonitorFromWindow` returns.
   - `STARTUPINFO` with `STARTF_USEPOSITION` is a cheap first attempt, but it only affects programs whose first window uses `CW_USEDEFAULT`.
   - Caveats: exclusive-fullscreen modes, emulators that restore their own saved geometry, and DPI-unaware processes.

**On macOS.** Move the window with the Accessibility API (`AXUIElementSetAttributeValue` on the position and size attributes), then trigger the emulator's fullscreen. This needs the user to grant Accessibility permission. The alternative is the emulator's own settings.

**On Linux.**
- X11: send EWMH requests (`_NET_MOVERESIZE_WINDOW`) from your code, or use `wmctrl`/`xdotool`.
- Wayland: no client can move another client's window. Use emulator settings that request fullscreen on an output, or compositor rules the user installs (Sway `for_window … move output`, Hyprland monitor rules, KWin window rules).

**Per emulator.**

| Emulator | Monitor or placement control | Source |
|---|---|---|
| RetroArch | `video_monitor_index` (0 = no preference, 1…n = that monitor), `video_fullscreen`, `video_windowed_fullscreen`. Pass them in a small override file with `--appendconfig=<file>` | [S68] |
| Dolphin | No monitor index. Set the render window's position and fullscreen on the command line: `-C Dolphin.Display.RenderWindowXPos=<x> -C Dolphin.Display.RenderWindowYPos=<y> -C Dolphin.Display.Fullscreen=True -b -e <game>`. `-C` takes `<System>.<Section>.<Key>=<Value>`. Keep `RenderToMain=False` so the render window is separate from the main window | [S69] |
| PCSX2 (Qt) | CLI `-fullscreen`, `-nofullscreen`, `-batch`, `-nogui`, `-bigpicture`; no monitor flag. The display window's geometry is saved as base64 Qt geometry in `[UI] DisplayWindowGeometry`, so either pre-seed it, or move the window and then toggle fullscreen | [S70] |
| DuckStation | CLI `-fullscreen`, `-nofullscreen`, `-batch`, `-nogui`, `-bigpicture`. Render-window geometry is saved under a `DisplayWindow` key; use the same approach as PCSX2 | [S70] |
| PPSSPP | In `ppsspp.ini`: `[General] WindowX`, `WindowY`, `WindowWidth`, `WindowHeight` (−1 = centred) and `[Graphics] FullScreen`, `FullScreenMulti` (span all monitors). The Windows build treats a maximised launch (`SW_MAXIMIZE`) as fullscreen | [S71] |
| melonDS 1.0 (desktop) | Supports several windows, each with its own screen layout, and remembers how they were arranged. The top and bottom DS screens can therefore sit on different monitors (1.0 RC November 2024, final July 2025) | [S72] |
| Azahar (3DS) | Desktop: the "Separate Windows" layout puts each 3DS screen in its own window. Android: Settings → Layout → "Secondary Display Screen Layout" (for example "Bottom Screen") for dual-screen handhelds and external displays | [S73] |
| Cemu (Wii U) | Desktop: "Separate GamePad view" opens the GamePad screen in its own window, whose position is saved (`pad_position`). The Android fork has an "External PAD screen" option | [S73, S74] |
| melonDS Android fork (listed as "WatermelonDS" in Joey's guide) | "Dual screen presets" (Internal: Top, External: Bottom) | [S73] |
| RetroArch on Android | No dual-display output, according to the same guide | [S73] |

**Which emulators can split DS/3DS screens across two physical displays:**
- *Desktop (Windows, macOS, Linux):* melonDS 1.0 through its multiple windows and Azahar through "Separate Windows". Cemu does the same for the Wii U GamePad screen.
- *Android dual-screen handhelds and external displays:* Azahar, a melonDS Android fork, and a Cemu Android fork.
- *Not supported:* RetroArch on Android. I found no evidence either way for DraStic.
- *Launch on the right display.* On Android, the frontend should also start the emulator on the correct display with `setLaunchDisplayId` (§4.6). Comments on the guide report that Azahar on the Thor misbehaved unless it was started from the top screen [S73].

### 10.5 Effect on the ranking

- **The order of the three options stays the same.**
- **Option 3 changes from "Bevy or custom" to "a custom winit + wgpu engine; avoid Bevy for multi-display".** Bevy presents every window from one frame loop, so mixed refresh rates hold the whole app to the slowest display [S64]. A custom engine can give each surface its own render thread. The same code can accept surfaces from any source: a Windows HWND, a macOS NSView, a Wayland surface, the `ANativeWindow` of an Android `Presentation`, or the `CAMetalLayer` of an iOS external scene.
- **Option 1 (Flutter) still leads on mobile but gains a desktop risk.**
  - Android (an engine in a `Presentation`) and iOS/macOS external displays have working plugins [S30, S54].
  - On desktop, Flutter's native multi-window API is still experimental and only on the main channel [S53], so an app shipping today would use one engine per window (`desktop_multi_window`).
  - A Rust core suits this well: every engine in the process talks to the same Rust state, which removes NeoStation's workaround of sharing state through SQLite.
- **Option 2 (Slint) gains on desktop and loses on mobile.**
  - Desktop multi-window works today, with monitor placement through the winit accessor.
  - On Android and iOS the second display was already your own platform code, and iOS now also needs a Swift shell for the external scene.
  - Everything renders on one thread, so test per-window frame pacing early.
- **Tauri** has the most complete desktop monitor API, including macOS simple fullscreen [S66]. Its mobile second displays are still custom plugin work, and its frame-pacing and 120 fps risks are unchanged, so it stays unranked.
- **Needed whichever option you choose:** a small Swift shell on iOS for the scene accessory, Kotlin `Presentation` code on Android, stable per-OS display identities, and per-surface frame pacing.

---

## Sources

Dates are publication or release dates where known, otherwise "accessed 2026-11-30". Crate versions and dates come from the crates.io API (accessed 2026-11-30).

- **[S1]** Slint `LICENSE.md` and `FAQ.md` (licensing section), master branch, accessed 2026-11-30. https://raw.githubusercontent.com/slint-ui/slint/master/LICENSE.md and https://raw.githubusercontent.com/slint-ui/slint/master/FAQ.md
- **[S2]** Slint pricing page, accessed 2026-11-30. https://slint.dev/pricing
- **[S3]** "Slint 1.19 Released", 2026-11-16. https://slint.dev/blog/slint-1.19-released
- **[S4]** "Slint 1.15 Released", 2026-02-04. https://slint.dev/blog/slint-1.15-released
- **[S5]** Slint CHANGELOG at v1.19.1 (2026-11-24). https://cdn.jsdelivr.net/gh/slint-ui/slint@v1.19.1/CHANGELOG.md
- **[S6]** Slint mobile docs at v1.19.1: `guide/platforms/mobile/{general,android,ios}.mdx` and `internal/backends/android-activity/README.md`. https://cdn.jsdelivr.net/gh/slint-ui/slint@v1.19.1/docs/astro/src/content/docs/guide/platforms/mobile/android.mdx
- **[S7]** Slint Android backend source at v1.19.1: `internal/backends/android-activity/androidwindowadapter.rs` (key mapping, `ButtonA => None`) and `lib.rs` (single window adapter). https://cdn.jsdelivr.net/gh/slint-ui/slint@v1.19.1/internal/backends/android-activity/androidwindowadapter.rs
- **[S8]** Slint showcase, accessed 2026-11-30, https://www.slint.dev/showcase. LibrePCB, "Preview of LibrePCB 2.0's Next-Gen UI", 2025-09-12, https://librepcb.org/blog/2025-09-12_preview_of_next_gen_ui/
- **[S9]** Bevy 0.20 release notes, 2026-10-08, https://bevy.org/news/bevy-0-20/. Bevy 0.18, 2026-01-13, https://bevy.org/news/bevy-0-18/
- **[S10]** Bevy migration guide 0.18 → 0.19 ("Remove android game activity from default", "bevy_text migration from Cosmic Text to Parley"). https://bevy.org/learn/migration-guides/0-18-to-0-19/
- **[S11]** Bevy `examples/README.md` (Android/iOS sections) at v0.20.1. https://cdn.jsdelivr.net/gh/bevyengine/bevy@v0.20.1/examples/README.md
- **[S12]** Bevy example "Automatic Directional Navigation". https://bevy.org/examples/ui-user-interface/auto-directional-navigation
- **[S13]** gilrs README (platform table: Android ✕), v0.11.2 (2026-05-30). https://gitlab.com/gilrs-project/gilrs/-/raw/master/README.md
- **[S14]** winit 0.30.13 (2026-03-02) source, `src/platform_impl/android/{mod.rs,keycodes.rs}`, from the crates.io tarball. https://crates.io/crates/winit/0.30.13
- **[S15]** android-activity 0.6.1 README (2026-03-24): NativeActivity vs GameActivity, GameActivity 4.4.0, "not possible to subclass an Activity from Rust / JNI code alone". https://crates.io/crates/android-activity and https://github.com/rust-mobile/android-activity
- **[S16]** Makepad README (main branch), accessed 2026-11-30, https://raw.githubusercontent.com/makepad/makepad/main/README.md. Makepad site ("Makepad 2.0"), https://makepad.nl
- **[S17]** Matrix Conference 2026 talk on Robrix (platform status). https://cfp.2026.matrix.org/matrix-conference-2026/talk/PUQNED/
- **[S18]** "Dioxus 0.7" release post, 2025-09-08. https://dioxuslabs.com/blog/release-070/
- **[S19]** Blitz CSS support status, accessed 2026-11-30. https://blitz.is/status/css
- **[S20]** Freya README, accessed 2026-11-30, https://raw.githubusercontent.com/marc2332/freya/main/README.md. `freya-android` 0.5.4 crate source
- **[S21]** iced README and CHANGELOG (0.14.0, 2025-12-07). https://raw.githubusercontent.com/iced-rs/iced/master/README.md
- **[S22]** eframe 0.37.0 README (native: Linux, Mac, Windows, Android). https://crates.io/crates/eframe/0.37.0
- **[S23]** gpui-mobile 0.1.0 docs ("early development"), 2026-03-03. https://docs.rs/crate/gpui-mobile/0.1.0
- **[S24]** rust-mobile/android-view (Masonry demo, WIP). https://awesome.ecosyste.ms/projects/github.com%2Frust-mobile%2Fandroid-view
- **[S25]** Tauri blog index (2.12 on 2026-09-26; 2.0 stable on 2024-10-02), https://v2.tauri.app/blog/. Tauri v3.0.0-alpha.0 notes, https://newreleases.io/project/github/tauri-apps/tauri/release/tauri-v3.0.0-alpha.0. Crate versions from crates.io (2.13.0, 2026-11-28)
- **[S26]** MDN browser-compat-data `api/Navigator.json` (getGamepads, `webview_android: mirror`), https://github.com/mdn/browser-compat-data. AnkiDroid forum report of empty `getGamepads()` in an Android WebView, https://forums.ankiweb.net/t/does-anyone-know-how-to-use-a-gamepad-javascript-with-android/38398. tauri-plugin-gamepad (Android unsupported), https://lib.rs/crates/tauri-plugin-gamepad. tauri-plugin-app-events, https://lib.rs/crates/tauri-plugin-app-events
- **[S27]** Flutter "Impeller rendering engine" (reflects Flutter 3.50; updated 2026-08-21). https://docs.flutter.dev/perf/impeller
- **[S28]** Flutter "Writing and using fragment shaders". https://docs.flutter.dev/ui/design/graphics/fragment-shaders
- **[S29]** flutter_rust_bridge 2.13.0 on pub.dev (2026-08-23). https://pub.dev/packages/flutter_rust_bridge
- **[S30]** NeoStation frontend (local checkout `/home/user/misobadev/neostation-frontend`): README, `pubspec.yaml` (vendored `gamepads*`, `sub_screen`, `fvp`, pinned `shared_preferences_android`), `packages/sub_screen` (Presentation plus FlutterEngineGroup), `THEMES.md`, and Android Kotlin sources (~4,769 lines). See also `/home/user/research/neostation.md`
- **[S31]** JetBrains, "Compose Multiplatform 1.8.0 Released: Compose Multiplatform for iOS Is Stable", May 2025, https://blog.jetbrains.com/kotlin/2025/05/compose-multiplatform-1-8-0-released-compose-multiplatform-for-ios-is-stable-and-production-ready/. "Compose Multiplatform 1.11.0", May 2026, https://blog.jetbrains.com/kotlin/2026/05/compose-multiplatform-1-11-0
- **[S32]** UniFFI 0.33.0 (crates.io, 2026-11-25), https://github.com/mozilla/uniffi-rs. Gobley (UniFFI for Kotlin Multiplatform), https://lib.rs/crates/gobley-uniffi-bindgen
- **[S33]** Android AGSL guide and `RuntimeShader` (added in API 33). https://developer.android.com/guide/topics/graphics/agsl and https://developer.android.com/reference/kotlin/android/graphics/RuntimeShader
- **[S34]** Android "Access documents and other files from shared storage" (SAF restrictions on Android 11+), https://developer.android.com/training/data-storage/shared/documents-files. "Manage all files on a storage device", https://developer.android.com/training/data-storage/manage-all-files. Google Play policy on All files access, https://support.google.com/googleplay/android-developer/answer/10467955
- **[S35]** Google Play "Device and Network Abuse" policy (no downloading of dex/JAR/.so from outside Play). https://support.google.com/googleplay/android-developer/answer/9888379
- **[S36]** AOSP multi-display: "System decorations support" (SECONDARY_HOME), https://source.android.com/docs/core/display/multi_display/system-decorations. "Activity launch policy" (`setLaunchDisplayId`), https://source.android.com/devices/tech/display/multi_display/activity-launch. Multi-display overview / displays (shared VSYNC), https://source.android.com/docs/core/display/multi_display/displays
- **[S37]** Android Developers Blog, "Android developer verification rolling out to all developers", 2026-03, https://android-developers.googleblog.com/2026/03/android-developer-verification-rolling-out-to-all-developers.html. Android Authority on the global rollout, 2026-11-19, https://androidauthority.com/android-sideloading-rules-developer-verification-global-3737188
- **[S38]** Android "Foreground service timeouts" (dataSync 6 h / 24 h on Android 15). https://developer.android.com/develop/background-work/services/fgs/timeout
- **[S39]** Argosy launcher (local checkout `/home/user/rommapp/argosy-launcher`): `app/src/main/AndroidManifest.xml` (HOME alias, SECONDARY_HOME, FGS types, MANAGE_EXTERNAL_STORAGE, QUERY_ALL_PACKAGES, Shizuku), `data/emulator/GameLauncher.kt` (RetroArch extras, FileProvider grants), `libretrodroid/` (C++ libretro player with Vulkan, Oboe, adrenotools, rcheevos). See also `/home/user/research/argosy.md`
- **[S40]** rustls-platform-verifier README, Android section (Kotlin component through Maven, JNI init). https://github.com/rustls/rustls-platform-verifier
- **[S41]** reqwest 0.13.5 feature table (crates.io API): `default-tls = ["rustls"]` → aws-lc-rs plus rustls-platform-verifier. https://crates.io/crates/reqwest/0.13.5
- **[S42]** keyring 4.2.0 README and android-native-keyring-store 1.0.0 README. https://crates.io/crates/keyring and https://crates.io/crates/android-native-keyring-store
- **[S43]** retro-rs 0.6.3 `README.org` (crates.io, 2026-11-10), https://crates.io/crates/retro-rs. romi README, https://github.com/TitaniteScale/romi
- **[S44]** librashader README (supported render APIs), https://github.com/SnowflakePowered/librashader. 0.12.1 on crates.io, 2026-10-11
- **[S45]** libretro docs, "Install RetroArch on iOS" (no JIT on the App Store build), https://docs.libretro.com/guides/install-ios/. iOS compilation guide (cores must be code-signed and bundled), https://docs.libretro.com/development/retroarch/compilation/ios
- **[S46]** Macworld, "Apple now allows retro game emulators in the App Store", April 2024, https://www.macworld.com/article/2290431/apple-now-allows-retro-game-emulators-in-the-app-store.html. MacRumors, "Apple Updates App Store Guidelines for PC Emulator Apps", 2024-08-01, https://www.macrumors.com/2024/08/01/app-store-review-guidelines-pc-emulator-apps/
- **[S47]** Delta – Game Emulator, App Store listing (`delta://` deep links), https://apps.apple.com/us/app/delta-game-emulator/id1048524688. iMore deep-link guide, https://imore.com/iphone/add-retro-games-to-your-iphones-home-screen-with-this-delta-game-emulator-trick
- **[S48]** HotHardware on AYN Thor specs, https://hothardware.com/news/ayn-thor-dual-screen-handheld-oled-and-snapdragon. Notebookcheck on AYN Thor SoC options, https://www.notebookcheck.com/AYN-Thor-Gaming-Handheld-mit-zwei-OLED-Displays-und-Snapdragon-8-Gen-2-wird-relativ-guenstig.1093122.0.html. Notebookcheck on Retroid Pocket 6 (Snapdragon 8 Gen 2, Android 13), https://www.notebookcheck.net/Retroid-Pocket-6-arrives-with-a-new-design-upgraded-chip-and-bigger-battery-for-229.1147687.0.html
- **[S49]** jni 0.22.4 `docs/0.22-MIGRATION.md` (crates.io tarball, 2026-03-16). https://crates.io/crates/jni
- **[S50]** crates.io API version and date queries for every crate named in this report, accessed 2026-11-30. https://crates.io/api/v1/crates/<name>
- **[S51]** RomM (local checkout `/home/user/rommapp/romm`): AGPL-3.0 `LICENSE`; `backend/endpoints/{saves.py,states.py,client_tokens.py,device/auth.py,sockets/,sync/}`; frontend composables (`useGamepad`, spatial nav, `useCoverAnimation`). See also `/home/user/research/romm-api.md`
- **[S52]** iiSU research notes, `/home/user/research/iisu.md` §9 (Kotlin + Jetpack Compose, from APK inspection)
- **[S53]** Flutter native multi-window status: "Flutter Multi-Window on Desktop: Status, How to Enable (2026)", 2026-11-23 (checked against framework revision c0205700e0 of 2026-11-22), https://www.nowdigiverse.com/flutter-multi-window-desktop-2026. "How to enable multi-window support in a Flutter desktop app", 2026-08-04 (Flutter 3.44.8; `RegularWindowController`, `setFullscreen(…, {Display? display})`), https://startdebugging.net/2026/08/how-to-enable-multi-window-support-in-a-flutter-desktop-app/. Tracking issues flutter/flutter#30701 and #177586
- **[S54]** pub.dev API, accessed 2026-11-30: `desktop_multi_window` 0.3.1 (2026-08-26; macOS, Windows, Linux), `window_manager` 0.7.1 and `screen_retriever` 0.4.1 (2026-11-22), `external_display` 0.5.4 (2026-11-23; Android, iOS, macOS), `presentation_displays` 1.0.0 (2023-12-15), `flutter_multi_display` 0.0.3 (2025-10-07). https://pub.dev/packages/external_display
- **[S55]** Apple, "Presenting content on a connected display" (iOS 27 `UISceneAccessory.externalNonInteractive`; M1 iPads with Stage Manager for interactive external windows), accessed 2026-11-30. https://developer.apple.com/documentation/uikit/presenting-content-on-a-connected-display. Developer forum reports of iOS 27 external-display breakage: https://developer.apple.com/forums/thread/836437 and https://developer.apple.com/forums/thread/850825
- **[S56]** Apple Developer Forums, "How to make iPad app move to display show full-screen and center align" (iPadOS controls placement). https://developer.apple.com/forums/thread/763643
- **[S57]** Microsoft, "For best performance, use DXGI flip model" (DirectFlip and Independent Flip, exclusive fullscreen; updated 2026-04-15). https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/for-best-performance--use-dxgi-flip-model
- **[S58]** Notebookcheck, "Windows 10 2004 (20H1) finally gets multi-monitor refresh rates right", https://www.notebookcheck.net/Windows-10-2004-20H1-finally-gets-multi-monitor-refresh-rates-right.454143.0.html. Blur Busters, "New Windows Update Improves Mixed-Hz Multimonitor", https://blurbusters.com/new-windows-update-fixes-mixed-hz-multimonitor/. PCWorld on Windows 11 multi-monitor refresh rates, https://www.pcworld.com/article/2013528/windows-11-will-soon-work-better-with-multiple-gaming-monitors.html
- **[S59]** Microsoft Win32 docs: `WM_DISPLAYCHANGE`, https://learn.microsoft.com/en-us/windows/win32/gdi/wm-displaychange. High-DPI and per-monitor awareness, https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows. `EnumDisplayMonitors`, https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-enumdisplaymonitors. `QueryDisplayConfig`, https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-querydisplayconfig
- **[S60]** MacMost, "Macs With Two+ Displays: Choose Windows Across Displays or Separate Spaces", https://macmost.com/macs-with-two-displays-choose-windows-across-displays-or-separate-spaces.html. Macworld, "How to avoid a blank second display when using full screen mode", https://www.macworld.com/article/3056641/how-to-avoid-a-blank-second-display-when-using-full-screen-mode-in-an-os-x-app.html
- **[S61]** Apple Developer Forums: "Multiple displays result in frame stutters on macOS", https://developer.apple.com/forums/thread/112468. "SpriteKit animations freeze in second window on second display", https://developer.apple.com/forums/thread/745214. Apple `CAMetalDisplayLink` docs, https://developer.apple.com/documentation/quartzcore/cametaldisplaylink
- **[S62]** GNOME bug 783709 (set_fullscreen output ignored), https://bugzilla.gnome.org/show_bug.cgi?id=783709. KDE bug 489135 (fullscreen apps start on the wrong screen), https://bugs.kde.org/show_bug.cgi?id=489135. wayland-protocols issue 179 "Output selection for games", https://gitlab.freedesktop.org/wayland/wayland-protocols/-/issues/179. wayland-protocols staging directory (`xdg-session-management`) and tag 1.50 (2026-10-29), https://gitlab.freedesktop.org/wayland/wayland-protocols
- **[S63]** winit 0.30.13 source (`platform_impl/linux/wayland/window/mod.rs`: `set_outer_position` "Not possible on Wayland", Exclusive ignored; `platform_impl/ios/window.rs`: fullscreen moves the window to a `UIScreen`) and winit 0.31.0-beta.4 changelog (Android `MonitorHandle` removed; no monitor hot-plug event), crates.io tarballs. https://crates.io/crates/winit
- **[S64]** Bevy 0.20.1 source: `bevy_window/src/window.rs` (`MonitorSelection`, `WindowMode::BorderlessFullscreen`) and `bevy_render/src/renderer/mod.rs` (`present_frames` presents all windows in one loop). https://crates.io/crates/bevy_render/0.20.1
- **[S65]** wgpu issue #7663: VSync does not adapt when a window moves between monitors with different refresh rates (Windows). https://github.com/gfx-rs/wgpu/issues/7663
- **[S66]** Tauri 2 JavaScript window API reference (`availableMonitors`, `monitorFromPoint`, `setPosition`, `setFullscreen`, `setSimpleFullscreen`). https://v2.tauri.app/reference/javascript/api/namespacewindow/
- **[S67]** Android Developers Blog, "Android devices extend seamlessly to connected displays", 2026-03 (Android 16 QPR3 general availability on Pixel and Samsung). https://android-developers.googleblog.com/2026/03/android-devices-extend-seamlessly-to.html
- **[S68]** RetroArch `retroarch.cfg` (`video_monitor_index`, `video_fullscreen`, `video_windowed_fullscreen`) and `retroarch.c` (`--appendconfig`), master branch, accessed 2026-11-30. https://raw.githubusercontent.com/libretro/RetroArch/master/retroarch.cfg
- **[S69]** Dolphin `Source/Core/Core/Config/MainSettings.cpp` (`Display.RenderWindowXPos/YPos`, `Fullscreen`, `RenderToMain`) and `Source/Core/UICommon/CommandLineParse.cpp` (`-C <System>.<Section>.<Key>=<Value>`), master branch. https://github.com/dolphin-emu/dolphin
- **[S70]** PCSX2 `pcsx2-qt/QtHost.cpp` (CLI flags) and `pcsx2-qt/MainWindow.cpp` (`[UI] DisplayWindowGeometry`), https://github.com/PCSX2/pcsx2. DuckStation `src/duckstation-qt/qthost.cpp` and `mainwindow.cpp`, https://github.com/stenzek/duckstation. Both master branch, accessed 2026-11-30
- **[S71]** PPSSPP `Core/Config.cpp` (`WindowX/WindowY`, `FullScreen`, `FullScreenMulti`) and `Windows/main.cpp`, master branch. https://github.com/hrydgard/ppsspp
- **[S72]** GBAtemp, "melonDS emulator version 1.0 RC released, adds multi-window support", November 2024, https://gbatemp.net/threads/melonds-emulator-version-1-0-rc-released-adds-multi-window-support-and-more.663502/. Android Authority on melonDS 1.0, https://www.androidauthority.com/melonds-1-0-multi-window-3501895/
- **[S73]** Joey's Retro Handhelds, "Dual Screen Android Setup Guide" (Azahar, the melonDS fork, the Cemu fork; RetroArch unsupported; comments dated up to 2026-11-22), https://www.joeysretrohandhelds.com/guides/dual-screen-android-setup-guide/. Joey's "Azahar PC Setup Guide" ("Separate Windows"), https://www.joeysretrohandhelds.com/?p=6353. Android Authority on Azahar dual-screen support, https://www.androidauthority.com/azahar-3ds-dual-screen-update-3605263/
- **[S74]** Cemu `src/gui/wxgui/MainWindow.cpp` ("&Separate GamePad view", `pad_position`), main branch. https://github.com/cemu-project/Cemu
