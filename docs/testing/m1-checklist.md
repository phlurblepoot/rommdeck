# Milestone 1 device checklist

Run this on real hardware before tagging `v0.1.0`: a Windows PC, the AYN Thor (as a single screen for now), a single-screen Android handheld and an Android phone. Builds come from the CI artifacts of the `m1-core-slice` branch: **rommdeck-android** (APK) and **rommdeck-windows** (zip).

Android APKs are signed with the release key held in the repository's Actions secrets, so each one installs over the last as an update. Builds made before that (until 2026-12-01) were signed with throwaway keys: uninstall such a build once before installing a signed one. Its downloaded games then need downloading again, and RommDeck must be paired again.

Mark each line ✅ / ❌ and add a note for anything odd. On Android, keep a log running:

```bash
adb logcat -s RommDeckCore RommDeckNative RommDeckLauncher RommDeckSecrets rustls-platform-verifier-android flutter
```

## Before you start

- [ ] Your RomM server is on **5.4.x** or **5.5.x**, and reachable from both devices.
- [ ] RetroArch is installed on both devices, with the cores for the systems you test (for example `snes9x`, `mgba`, `swanstation`).
- [ ] **Android:** set RetroArch's *Settings → Directory → Save Files* (and *Save States*) to a shared folder, for example `/storage/emulated/0/RetroArch/saves`. RommDeck cannot read RetroArch's private folder.

## A. Acceptance scenario (design 09 §9.2)

1. [ ] **Windows:** fresh install. Pair by scanning the QR code with your phone. The library appears, and is still browsable with the network off.
2. [ ] Download a SNES game, launch it in RetroArch, save in the game, quit. In RomM's web UI the save is in the `autosave` slot, emulator `snes9x`.
3. [ ] **Android handheld:** pair, download the same game, launch. The PC's save is there before the game starts. Play, save, quit; the save uploads.
4. [ ] **PC:** launch again. The handheld's save is there.
5. [ ] Play offline on both devices, then reconnect. A conflict prompt appears. Try **Keep mine**, **Use theirs** and **Keep both** (one per conflict). Each does what it says, and the game page's Saves tab still lists every version.
6. [ ] **Android:** force-stop RommDeck while a game runs (Settings → Apps → RommDeck → Force stop). On the next start the session is recovered and its save uploads.
7. [ ] A multi-disc PlayStation game downloads with an `.m3u` and launches.
8. [ ] Everything above works with only a controller, and again with only touch (Android) or only the mouse (Windows).

## B. Android platform checks (AYN Thor)

1. [ ] The app starts, and the log has no "Native core failed to start" line.
2. **Built-in controls:**
   - [ ] D-pad, A/B/X/Y, L1/R1, L2/R2, Start/Select and L3/R3 drive RommDeck's menus.
   - [ ] Flutter does not also react: focus never jumps twice.
   - [ ] Holding Select for about half a second triggers the swap action. It does nothing visible in M1, but it should not open the Select menu.
   - [ ] Note: does the vendor A/B swap / Nintendo-layout toggle behave positionally?
   - [ ] Note: does the D-pad arrive as key events or as HAT motion? Both should work.
   - [ ] Note: what do the Thor's back and home keys do?
3. [ ] A Bluetooth keyboard still types into text fields, and the on-screen keyboard works. Touch works on both screens.
4. [ ] Connecting and disconnecting a Bluetooth or USB controller while the app is open works.
5. [ ] HTTPS to your RomM server works with a publicly trusted certificate, or with a private CA installed in Android settings. **Known gap in M1:** a plain self-signed certificate is not supported yet; the "trust this certificate" prompt is not wired into the app. Use plain `http://` on your LAN in that case.
6. [ ] Returning from RetroArch ends the session: the Now Playing overlay disappears, the save syncs, and the controller drives RommDeck's menus again.
7. [ ] **All-files access:** onboarding shows it as off; "Allow" opens the per-app toggle; after enabling it and coming back it shows as on.
8. [ ] The token survives an app restart: no re-pairing. Clearing the app's storage asks you to pair again.
9. [ ] Repeat steps 1, 2 and 6 on the release APK. Release builds strip unused code, so this checks nothing needed was removed.

## C. Windows checks

1. [ ] The app opens and finds RetroArch automatically (Settings → Emulators shows it as installed). If not, **Locate RetroArch…** (same page) works.
2. [ ] A USB or Bluetooth controller drives the menus, including when the RommDeck window is not focused.
3. [ ] With two monitors: the game opens on the monitor RommDeck is on. (Choosing the screen comes in M3.)
4. [ ] Quitting RetroArch ends the session and syncs the save within a few seconds.
5. [ ] While RetroArch runs a game, the controller does nothing in RommDeck behind it: Alt-Tab to RommDeck mid-game and its focus, tab and Now Playing overlay have not changed. (Until the game quits, the controller stays with it even if RommDeck is in front; the mouse and keyboard work.) After you quit, the button you quit with does nothing in RommDeck, and the controller drives the menus again.
6. [ ] The token survives a restart. It is stored in Windows Credential Manager under `dev.rommdeck.app`.

## Reporting

For each ❌, note the device, the step and what happened, then export diagnostics right away (Settings → About → **Export diagnostics**) and attach the zip, `RommDeck-diagnostics-<UTC time>.zip`.

- **Windows:** a folder dialog opens in your Downloads folder; the zip goes where you choose.
- **Android:** there is no dialog. With all-files access the zip goes to `Download` (`/storage/emulated/0/Download`); without it, to RommDeck's own folder, `Android/data/dev.rommdeck.app/files`, which you can reach from a computer over USB or with `adb pull`. The dialog after the export shows the full path.

The zip holds RommDeck's log (the last 10 MB or so: `rommdeck.log` plus up to four older files) and `summary.txt`: app and OS versions, RomM version and capabilities, whether it is paired, library folders, emulators with their paths and config file, and download, sync and conflict counts. Tokens are removed, the server's address is replaced by `<server>` and your home folder by `~`. Game and folder names stay.

On Windows the live log is `%APPDATA%\dev.rommdeck\RommDeck\logs\rommdeck.log`. On Android it is private to the app, but the same lines appear in `adb logcat` under the tag `RommDeckCore`.
