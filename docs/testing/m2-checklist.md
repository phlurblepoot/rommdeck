# Milestone 2 device checklist

Run this on real hardware before tagging `v0.2.0`: the AYN Thor (as a single screen for now), the Android phone and the Windows PC. Builds come from the CI artifacts of the `m2-look-and-feel` branch: **rommdeck-android** (APK, installs over the previous one as an update) and **rommdeck-windows** (zip). CI builds are release builds, so frame-time numbers from them are the real ones.

Mark each line ✅ / ❌ and add a note for anything odd. On Android, keep a log running:

```bash
adb logcat -s RommDeckCore RommDeckNative RommDeckLauncher RommDeckSecrets rustls-platform-verifier-android flutter
```

## Before you start

- [ ] The latest build is installed on each device (the APK updates in place; your pairing and library are kept).
- [ ] For the performance checks, turn on **Settings → About → Show frame times**. How to read the numbers: [frame-times.md](frame-times.md).

## A. Looks and feel

1. [ ] Frost is the default look. **Settings → Appearance** lists all 13 looks; picking one applies at once, with its own fonts and icons.
2. [ ] Light, dark and "system" apply everywhere, and the choice survives a restart.
3. [ ] **Gradients (renderer check, Thor first):** the wallpaper glows behind Home are soft, and cover placeholders shade smoothly. In the build container, Flutter's renderer cut long gradients short into hard-edged discs and bands; note whether your devices show that.
4. [ ] Glass panels look frosted with a soft rim and no hard band near the top. RT → Quick Settings → **Performance mode** turns them solid; turning it off brings the glass back.
5. [ ] Focus: the focused tile grows smoothly with a glowing ring, and its neighbours never move.
6. [ ] **Reduce motion** (Quick Settings) leaves only fades: no tilt, disc spin or zoom. The motion speed setting (Settings → Appearance) speeds up or slows down animations.
7. [ ] **Sounds** (Settings → Sound and music, off by default): short and quiet, volume works, nothing plays while a game runs.

## B. Home

1. [ ] A fresh layout has Continue playing, recent games, Favourites and Recently added folders, Recently played and Downloads widgets, and your biggest platforms as folders.
2. [ ] **Edit Home** (X or the Select menu): with the controller, A picks a tile up, the D-pad moves it, A puts it down; resize, add, remove and undo work.
3. [ ] Touch (Android): long-press and drag moves a tile. Mouse (Windows): press and drag.
4. [ ] More or fewer rows, and Page Mode, work. The layout survives a restart.
5. [ ] Note: on the Thor, does a page show a sensible number of columns?

## C. Shell

1. [ ] The status bar is right: sync state, downloads, notifications, network, battery and clock.
2. [ ] **LT** opens Activity, **RT** Quick Settings, **Start** the main menu. B closes each, and focus returns to where it was.
3. [ ] Button glyphs match the connected controller (Xbox, PlayStation or Nintendo), and the Nintendo layout setting swaps A/B and X/Y.
4. [ ] Note: which glyphs does the Thor's built-in controller get? (Neutral position dots are expected until it is mapped.) The log has a `controller identified` line with its vendor, product and name; copy it into the note.
5. [ ] Button hints: always, contextual (the default) and off each behave as named. Pages with a quick menu show a "Quick menu" hint.

## D. Library

1. [ ] Platforms, switched from the Select menu: grid, showcase and XMB list. Your RomM collections and smart folders appear.
2. [ ] Games: grid, carousel (tilt and disc spin), rows, and list with a details pane. Each platform remembers its layout.
3. [ ] The Select menu sorts (with direction) and filters. L3/R3 jump by letter, year or month.
4. [ ] Your full-set library scrolls smoothly in every layout. Note the p99 from the frame-time overlay.

## E. Game page

1. [ ] Header (art, title, year, play time here and on all devices, save status); Play or Download, favourite; the launch animation.
2. [ ] Tabs: Info, Saves, Activity, Media.
3. [ ] **Saves:** restore an older version. It becomes the current save and uploads; the save it replaced is still listed. Pin and export also work.
4. [ ] **Activity:** the session list and the weekly graph.

## F. Search and keyboard

1. [ ] **Y** opens search from anywhere; results appear as you type, and the Select menu filters them.
2. [ ] With the controller, RommDeck's on-screen keyboard appears; with a physical keyboard or touch, the normal input is used.

## G. Onboarding and settings

1. [ ] Sign out (Start menu) to replay the first run: welcome and look, server, pairing (Cancel works), library folder, emulators (on Android, the RetroArch save-folder check), first sync, then Home. You will need to pair again.
2. [ ] Settings can reopen each step. **Rename this device** shows the new name in RomM.

## H. Downloads

1. [ ] The queue shows speed and time left; pause, resume and cancel work; reorder with the controller (A on the handle, Up/Down, A) and by dragging.
2. [ ] Storage shows games by library folder with free space. **Free up space** lists the longest-unplayed games and frees what it says.

## I. Performance (the M2 acceptance numbers)

1. [ ] With frame times on, scroll Home and each library layout on your slowest Android device with glass on. Each page's line says "60 fps target met" (99th percentile at or under 16.7 ms). Note the p99 per page.
2. [ ] Home is usable within 2 seconds of a cold start on the Thor, with the library already synced.
3. [ ] On a device that can't keep up, performance mode turns on by itself.

## J. Accessibility

1. [ ] With the OS text size turned up (1.3× and 2×), screens stay usable: text may truncate but nothing overlaps or breaks.
2. [ ] The **Beacon** look is comfortably readable as the high-contrast option.

## Reporting

For each ❌, note the device, the step and what happened, then export diagnostics right away (Settings → About → **Export diagnostics**). For performance, the frame-time lines are in the log too.
