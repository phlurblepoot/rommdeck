# Platform method channel (`dev.rommdeck/platform`)

A Flutter `MethodChannel` for the few platform services the Dart UI asks for directly. Everything else goes through the Rust core: Kotlin and Rust talk over JNI (design [01 §1.6](../design/01-architecture.md#16-platform-glue)), and Dart only talks to Rust.

- **Name:** `dev.rommdeck/platform`, standard method codec.
- **Implemented on:** Android only, in `app/android/app/src/main/kotlin/dev/rommdeck/app/PlatformChannel.kt`, registered by `MainActivity.configureFlutterEngine`.
- **Desktop (Windows, macOS, Linux):** not implemented. Every call throws `MissingPluginException`, so callers catch it and use the desktop answer given for each method below.

## Methods

| Method | Arguments | Result | Errors (`PlatformException.code`) |
|---|---|---|---|
| `hasAllFilesAccess` | none | `bool` | none |
| `requestAllFilesAccess` | none | `null` | `unavailable` |
| `deviceName` | none | `String` | none |
| `openUrl` | `String` URL (or `{"url": String}`) | `null` | `invalid_url`, `no_activity` |

### `hasAllFilesAccess() -> bool`

Whether RommDeck can read and write shared storage by plain path, which library folders and emulator save folders need (design [08](../design/08-platforms.md#android), "Storage modes").

- Android 11 and later: `Environment.isExternalStorageManager()`, the "All files access" special permission.
- Android 10: whether the legacy `WRITE_EXTERNAL_STORAGE` runtime permission is granted (the app opts into legacy storage).
- Desktop: `MissingPluginException`. Treat it as `true`.

### `requestAllFilesAccess()`

Sends the user to grant all-files access. It returns as soon as the screen is shown and does **not** wait for the user's choice. Call `hasAllFilesAccess()` again when the app resumes (`AppLifecycleState.resumed`).

- Android 11 and later: opens the system "All files access" page for RommDeck (`Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` with `package:dev.rommdeck.app`). If the device has no such page it opens the general all-files list, then RommDeck's app-info page. If none of these opens, it fails with `unavailable`.
- Android 10: shows the storage runtime-permission dialog.
- If access is already granted it returns at once without opening anything.
- Desktop: `MissingPluginException`. Nothing to request.

### `deviceName() -> String`

A human-readable name for this device, used as the default device name when pairing with RomM. It is the manufacturer followed by the model, for example `AYN Thor` or `Samsung SM-S918B`. The manufacturer is left out when the model name already starts with it, and its first letter is capitalised.

- Desktop: `MissingPluginException`. Use the name the Rust core reports for the host, or let the user type one.

### `openUrl(url)`

Opens an `http` or `https` URL in the user's browser. Pass the URL as the bare argument: `invokeMethod('openUrl', url)`. A map `{'url': url}` is also accepted.

- Fails with `invalid_url` for any other scheme or a missing URL, and with `no_activity` when no app can open it.
- Desktop: `MissingPluginException`. Show the URL so the user can copy it.

## Calling it from Dart

```dart
import 'package:flutter/services.dart';

const _platform = MethodChannel('dev.rommdeck/platform');

Future<bool> hasAllFilesAccess() async {
  try {
    return await _platform.invokeMethod<bool>('hasAllFilesAccess') ?? false;
  } on MissingPluginException {
    return true; // Desktop: no such restriction.
  }
}

Future<void> openUrl(String url) async {
  try {
    await _platform.invokeMethod<void>('openUrl', url);
  } on MissingPluginException {
    // Desktop: show the URL instead.
  } on PlatformException catch (e) {
    // e.code is 'invalid_url' or 'no_activity'.
  }
}
```

## Not on this channel

These Android services do not go through the channel. They are listed here so that UI code does not look for them.

| Service | Path |
|---|---|
| Gamepad input | Kotlin `GamepadCapture` sends every controller event to the Rust input hub (`rd_input::push`) and consumes it, so Flutter never receives it. The UI gets the hub's `NavAction`s from Rust (design [05 §5.6](../design/05-ui.md#56-input-and-focus)). Keyboard, mouse and touch still reach Flutter as usual. |
| Launching emulators | Rust `rd_platform::android::AndroidLauncher` → Kotlin `Launcher.launch(json)` over JNI |
| Installed packages | Rust `AndroidPackageQuery` → Kotlin `Packages.installed(names)` |
| Secrets (RomM tokens) | Rust `AndroidCredentialStore` → Kotlin `SecretStore` (AES-GCM, key in the Android Keystore) |
| "Game may have ended" | Kotlin `onResume` / `onWindowFocusChanged(true)` → Rust `rd_platform::signals::publish(LauncherResumed { display_id })` |

The JNI functions are listed in `core/crates/rd-bridge/src/android.rs` (Kotlin to Rust) and `core/crates/rd-platform/src/android.rs` (Rust to Kotlin).

Game files handed to standalone emulators are written in a `LaunchSpec` as `rommdeck-file://<absolute path>` (`rd_platform::android::file_uri`). The Kotlin launcher turns each one into a `content://dev.rommdeck.app.files/...` URI from RommDeck's FileProvider and grants the emulator read access.
