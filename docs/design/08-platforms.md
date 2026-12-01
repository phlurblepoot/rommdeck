# 8. Platform notes

What each operating system needs beyond the shared design. Reference: `docs/research/rust-stack.md` §4, §5, §7 and §10.

## Android

- **Versions** (proposal P2):
  - Minimum Android 10 (API 29), the floor for the second-screen activity model. Flutter's Impeller renderer also defaults to Vulkan from API 29.
  - Target the newest API level.
  - 64-bit ARM (`arm64-v8a`) first, plus `x86_64` for emulator testing. 32-bit ARM only if a supported handheld needs it.
- **Project shape:** the Flutter Android project plus a Kotlin module (see [01](01-architecture.md#16-platform-glue)). A Gradle task builds the Rust core with `cargo-ndk` into `jniLibs`.
- **Permissions (sideload build):**

| Permission | Why |
|---|---|
| `INTERNET`, `ACCESS_NETWORK_STATE` | RomM |
| `MANAGE_EXTERNAL_STORAGE` | Library folders anywhere in shared storage, and emulator save folders, by plain path (emulators such as RetroArch take paths) |
| `QUERY_ALL_PACKAGES` | Detecting user-added emulators. Catalog packages are also listed under `<queries>`. |
| `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_DATA_SYNC`, `POST_NOTIFICATIONS`, `RUN_USER_INITIATED_JOBS` | Downloads that keep going in the background, with a progress notification |
| `REORDER_TASKS` | Bringing the Control screen back to the front after a touch on the companion screen |
| `PACKAGE_USAGE_STATS` (optional, granted by the user in system settings) | More precise detection of when a game ends |

- **Home-screen replacement** (owner extra, opt-in):
  - An `activity-alias` with `MAIN` + `HOME` + `DEFAULT` filters, disabled until the user turns the setting on, followed by a `RoleManager.ROLE_HOME` request.
  - The `SECONDARY_HOME` filter goes on the second-screen activity. It must not use `singleTask` or `singleInstance`.
  - An apps drawer and app shortcuts on Home come with it.
- **Second screen:** `SecondaryDisplayActivity` with its own Flutter engine from a `FlutterEngineGroup`, plus multi-resume (see [06](06-multi-display.md#64-implementation)).
- **Gamepads:** captured in each activity's `dispatchKeyEvent` and `dispatchGenericMotionEvent` (sources gamepad, joystick and D-pad), forwarded to the Rust input hub, and consumed. Built-in handheld controls show up as standard gamepads. Watch for vendor settings that swap A/B. When a pad connects, its `InputDevice` vendor and product ids and name go to the hub too, for the button glyphs (05 §5.1).
- **Battery and network** for the status bar: pushed to Rust on every change, from the sticky `ACTION_BATTERY_CHANGED` broadcast and `ConnectivityManager`'s default-network callback (`DeviceStatusMonitor`).
- **Storage modes:**
  - *Full access* (the sideload build): library roots and emulator folders by path.
  - *SAF* (a future Play build): user-picked folders through tree URIs. Android does not allow picking the storage root, `Download`, or `Android/data`.
  - Neither mode can read other apps' `Android/data` folders (see [04](04-emulators-launching.md#44-android-launching)).
- **FileProvider** for handing games to emulators as `content://` URIs.
- **Device table** (`data/devices/`): per-model facts such as which panel is the touch screen, the display ids, a recommended default Control panel, where the on-screen keyboard appears, and emulator quirks. The first entry is the AYN Thor, the primary test device.
- **Sideloading rules:** Google has started requiring developer verification for apps installed outside the Play Store. It is enforced in a few countries since 2026-09-30, with a global rollout reported for 2027. The owner should register as a verified developer, and every release must be signed with the same key.
- **Signing:** the release keystore is held by the owner and stored as a GitHub Actions secret. F-Droid builds apps from source itself, which with Rust plus Flutter needs a reproducible-build recipe; that is planned for after v1.

## Windows

- **Versions:** Windows 10 (1809+) and Windows 11, x64. ARM64 later.
- **Runtime:** the Flutter Windows runner. The Rust core is a DLL loaded over FFI.
- **Gamepads:** SDL3 (XInput, Windows.Gaming.Input and HIDAPI drivers for PlayStation and Switch controllers), with background events allowed so pads work whichever RommDeck window has focus. While a game runs the input hub ignores them (see [06](06-multi-display.md#65-input-routing)). Steam Input's virtual pad works through SDL. SDL's gamepad type, vendor and product ids pick the button glyphs (05 §5.1).
- **Battery and network** for the status bar: `GetSystemPowerStatus`, and `GetAdaptersAddresses` (an adapter that is up and has a gateway), read every 20 seconds.
- **Displays:** per-monitor DPI awareness v2 in the app manifest; stable monitor identity from `QueryDisplayConfig`; hot-plug from `WM_DISPLAYCHANGE`.
- **Emulators:** Job Objects for process-tree tracking, plus window placement with `EnumWindows` / `SetWindowPos` (see [04](04-emulators-launching.md#45-desktop-launching)).
- **Data:** `%LOCALAPPDATA%\RommDeck`. Credentials in Windows Credential Manager.
- **Packaging:** a portable zip first, then an installer, then winget. Code signing (which avoids SmartScreen warnings) later.

## macOS

- **Versions:** macOS 12 or newer, to be confirmed against Flutter's minimum. A universal binary (Apple silicon and Intel).
- **Distribution:** outside the Mac App Store. RommDeck must launch other apps and read their folders, which the App Sandbox forbids. Notarisation needs an Apple Developer account, so it is an owner decision. Unsigned builds run after a Gatekeeper override.
- **Credentials:** Keychain.
- **Displays:** display UUIDs and screen-parameter change notifications; "simple fullscreen" borderless windows (see [06](06-multi-display.md#64-implementation)).
- **Accessibility permission:** opt-in, used only to move emulator windows onto the chosen screen.
- **Gamepads:** SDL3, or Apple's GameController framework.

## Linux

Best effort in v1.
- **Builds:** x86_64; AppImage first, Flatpak later.
- **Credentials:** Secret Service.
- **Displays:** X11 allows window placement. Wayland only allows fullscreen on a chosen output, and RommDeck cannot move other apps' windows there.
- **Steam Deck:** desktop mode behaves like any Linux desktop. Game Mode drives one display at a time.

## iOS and iPadOS (after v1)

- Only embedded emulation is possible: iOS does not allow launching other emulator apps or loading code at runtime, and has no JIT.
- The App Store has allowed retro console emulators since 2024. Cores must be signed and bundled, and each core's licence must allow App Store distribution.
- External display: the Swift scene accessory gives a non-interactive Companion or game screen.

## Build and CI

GitHub Actions:

| Job | Runner | Does |
|---|---|---|
| core | Linux | `cargo fmt --check`, `clippy -D warnings`, `cargo test` |
| integration | Linux | Rust integration tests against RomM 5.4.1 and 5.5 in Docker (see [09](09-roadmap.md#93-testing)) |
| flutter | Linux | `flutter analyze`, `flutter test`, and a check that the generated bridge code is up to date |
| android | Linux | Rust via `cargo-ndk`, then `flutter build apk`; uploads the APK as an artifact |
| windows | Windows | `flutter build windows`; uploads a zip |
| macos | macOS | `flutter build macos`; uploads the app (from Milestone 3) |

Pushing a `v*` tag runs the release workflow, which publishes a GitHub Release with the APK, the Windows zip and, later, the macOS build. Obtainium can follow those releases.
