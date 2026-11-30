# Dual-screen and multi-display: how five frontends do it, and a model for ours

Research for a new Rust emulation frontend (Windows and Android first, then macOS and iOS, Linux plausible) whose main library is a RomM server. New requirement: **dual-screen support on every OS**, covering dual-screen Android handhelds (AYN Thor, AYANEO Pocket DS, Anbernic RG DS), a phone or tablet with an external display, and a PC or Mac with two monitors. **The user decides what each screen shows and which screen is primary.**

- **Date of research:** 2026-11-30.
- **Open source read:** Argosy (`/home/user/rommapp/argosy-launcher`, HEAD `98284e0`, 2026-11-27) and NeoStation (`/home/user/misobadev/neostation-frontend`, HEAD `c5e84a0`, 2026-11-29). Both are GPL-3.0. The mechanisms are described in my own words with file:line citations; no code is copied.
- **Closed source:** Cocoon, iiSU and RetroHrai, from the earlier reports plus public pages only (Cocoon wiki and news, iiSU news, RetroHrai GitHub release notes). Nothing was decompiled.
- **No product code** was written.

Path abbreviations used below:

| Prefix | Path |
|---|---|
| `A/` | `/home/user/rommapp/argosy-launcher/app/src/main/kotlin/com/nendo/argosy/` |
| `A-res/` | `/home/user/rommapp/argosy-launcher/app/src/main/res/values/` |
| `A-man` | `/home/user/rommapp/argosy-launcher/app/src/main/AndroidManifest.xml` |
| `LRD/` | `/home/user/rommapp/argosy-launcher/libretrodroid/src/main/cpp/` |
| `N/` | `/home/user/misobadev/neostation-frontend/` |
| `NA/` | `N/android/app/src/main/kotlin/com/neogamelab/neostation/` |
| `SS/` | `N/packages/sub_screen/android/src/main/kotlin/com/hcoderlee/subscreen/sub_screen/` |

---

## 0. Key takeaways

1. **Roles, not "top" and "bottom".** Argosy's 2026-09 rework threw away its "upper screen / lower screen" code and replaced it with four per-screen roles: `PRIMARY` (the launcher the pad drives), `PRESENTATION` (describes what PRIMARY has focused), `APP_TARGET` (where games and apps open, no launcher UI) and `OFF` (`A/domain/model/ScreenLayout.kt:5-14`). The role decides both what a screen draws and where its key events go. This is the strongest evidence we have, and it maps directly onto N displays on any OS.
2. **Profiles per set of attached screens.** Argosy stores one layout per *combination* of attached screens, keyed by the sorted stable keys of the screens (`ScreenLayout.kt:184-210`). Plug a monitor in and you get that combination's profile; unplug it and the old one comes back untouched. An unknown combination gets a default plus a 5-second "set up displays?" prompt. iiSU also has "display profiles". This is the right answer to hot-plug.
3. **One process, one state, N windows.** Argosy runs both screens in one process with shared singletons and one state manager whose flows both activities read. NeoStation runs two Flutter engines, which forced it to sync a 50-field snapshot over a platform channel and to fight snapshot races. For our Rust app: one core, one state store, one window (surface) per display.
4. **There is exactly one controller-focused screen.** On Android only one display is "focused", and keys go there. Both open-source apps spend most of their dual-screen code getting the pad back to the right screen after a touch, a launch or an app closing (Argosy: `FocusDirectorActivity`, an accessibility tap, key forwarding; NeoStation: `moveTaskToFront` with retries, window-flag juggling, key forwarding). Desktop OSes give us more control because all our windows are in one process, but keyboard focus and the OS foreground still matter when an external emulator runs.
5. **Swap trades two roles and nothing else.** Argosy's rule: only PRIMARY and PRESENTATION swap; an APP_TARGET or OFF screen stays put (`ScreenLayout.withRole`, `:103-110`). Every app has a swap: a button (Argosy hold-Select, Cocoon X, iiSU Y, RetroHrai action-bar capsule), a setting (NeoStation, Cocoon "Reverse Display Roles", Argosy "Control Screen") and, in two apps, an in-game "Swap Screens" that moves the running game.
6. **Launch target is a cascade.** Per game, then per platform, then a global default (Argosy, NeoStation, RetroHrai, Cocoon adds per folder and per app; iiSU and Cocoon also offer "choose screen for this launch"). Emulators that draw both screens themselves (melonDS DS, Azahar, Cemu dual-screen) are a special case: Argosy always opens them on the default display and lets them take the other one (`A/data/emulator/EmulatorRegistry.kt:25-36`).
7. **During play the free screen becomes a companion.** Argosy shows a touch dashboard (session time, quick states, achievements, manual and guide, quit); NeoStation and Cocoon show "Now Playing"; iiSU keeps Home usable; RetroHrai keeps its Widget Board and adds freeze-frame and a mirror/trackpad widget.
8. **Embedded cores can split one frame across two displays.** Argosy's libretro host draws the same frame twice into two EGL surfaces with different crops (`LRD/libretrodroid.cpp:1404-1496`), maps touches on the second display back into the core's frame (`A/libretro/DualScreenOutput.kt:28-57`) and can even match the two DS screens to the same physical size on panels of different density (`A/libretro/DualScreenMatchScale.kt`).
9. **Docking and merging are explicit modes.** Cocoon: External Display Docking = Automatic, Always Dock (one single-screen layout), Never Dock. Argosy: "docked dark" (built-in panels off beside a TV), Samsung DeX, and dual-screen-off (OS mirroring) all collapse to one surface.
10. **Corrections to earlier reports.** NeoStation does not share state "only through SQLite": it pushes JSON snapshots through the `sub_screen` plugin's in-process map and a MethodChannel to both engines (SQLite holds config only). And since its latest work, Android 10+ uses a real `SecondaryDisplayActivity`, not a `Presentation`, with screen swap implemented by trading engines between views (§4).

---

## 1. Platform facts that shape every design

These come from code comments and notes in the two repositories (verified on AYN Thor hardware by their authors) plus AOSP documentation they cite.

| Fact | Evidence | Consequence |
|---|---|---|
| Android has **one focused display**; gamepad keys go to the focused window of that display. Per-display focus (`config_perDisplayFocusEnabled`) is for cars and is off on handhelds. | `N/plans/dual-screen-plan.md:53`, `N/android/CLAUDE.md` ("Focus") | Touching the other screen, launching there, or an app closing there moves the pad. Every app needs a "give the pad back" path. |
| A display that holds a focused **activity** whose window is `FLAG_NOT_FOCUSABLE` leaves keys with no target; Android reports an ANR after 5 s. A `Presentation` (a dialog) never triggers this. | `N/android/CLAUDE.md`, `NA/SecondaryDisplayActivity.kt:230-249` | A second activity must stay focusable and forward keys; a Presentation can be non-focusable. |
| `SECONDARY_HOME` puts a launcher activity on each secondary display; it may not be `singleTask`/`singleInstance`. The OS respawns it if it finishes. | `A-man:236-249`, `N/android/app/src/main/AndroidManifest.xml:145-170`, `.claude/skills/dual-screen/SKILL.md:284-287` | Disable the component (not `finish()`) to stop it. |
| Multi-resume (Android 10+) keeps both activities resumed. Argosy also declares `android.allow_multiple_resumed_activities`. | `A-man:103-105`, `NA/SecondaryDisplayActivity.kt:63-65` | Both screens can animate at once. |
| Display ids are **not stable**: the Thor's bottom screen is display 4; external displays get a new id on every hot-plug. | `N/plans/dual-screen-plan.md:45`, `A/util/ScreenCatalog.kt:105-124` | Store screens by a stable key, never by id. |
| `getRealSize()` reports the *calling* context, not the target panel. Use `Display.Mode` or `WindowMetrics` from a display context. | `.claude/skills/dual-screen/SKILL.md:51-53`, `A/util/ScreenCatalog.kt:78-95` | Size every surface from its own display. |
| Emulators (Azahar) create and remove their own virtual or presentation displays mid-session. | `SKILL.md:275-280` | Filter hot-plug events to real built-in and external panels. |
| Android only credits **user activity** to the display an event landed on, so the other screen times out and dims. | `A/DualScreenManager.kt:651-663` | Hold every window awake while the user is active anywhere. |
| Some firmwares keep a **volume level per display** and bind new playback to the launching context's display. | `A/util/DisplayAffinityHelper.kt:282-293`; RetroHrai 0.5.1 "two-row overlay shows both primary and secondary screen volumes" | Launch media with the right display context; show both volumes. |
| AOSP drives all displays from the primary display's VSYNC; the Thor is 120 Hz top / 60 Hz bottom. Cocoon 3.12 fixed "dual-screen devices that were stuck at half" refresh rate. | `rust-stack.md` §4.6; Cocoon 3.12 news | Pace each surface independently; do not let the slow panel throttle the fast one. |
| Thor firmware has its own per-app "Screen Launch" (Auto/Top/Bottom), an IME pinned to the bottom screen (`ime_show_on_second`), a "turn off handheld screens on video output" setting, and no readable event for the AYN button. | `N/plans/dual-screen-plan.md:62-72`, `A/util/DisplayAffinityHelper.kt:408-427` | Do not assume we start on display 0; handle the IME's display; detect "docked dark". |
| Moving a live task to another display has no public API. Argosy does it on the Thor only, through a root binder (`am display move-stack`). NeoStation found that moving its tasks makes Android start a *second* MainActivity. | `A/hardware/ThorTaskMover.kt:105-157`, `N/android/CLAUDE.md` ("Swap screens") | Swap must move *content between our windows*, not windows between displays. |

---

## 2. Argosy (Kotlin, Compose; open source)

The dual-screen code is about 2,900 lines in `A/DualScreenManager.kt` (DSM) plus `A/util/DisplayAffinityHelper.kt` (547), `A/util/ScreenCatalog.kt`, `A/domain/model/ScreenLayout.kt`, `A/hardware/SecondaryHomeActivity.kt` (970), the `A/ui/dualscreen/` package (about 5,500 lines) and the libretro pieces. The maintainers keep a design reference in `.claude/skills/dual-screen/SKILL.md` (rewritten 2026-09-17 after "the screen-role rework") and a review policy in `.takt/facets/policies/argosy-dual-screen.md`. Both are worth reading in full; they record bugs that cost the team days.

### 2.1 Process and surfaces

- **One process, two activities.** `ArgosyActivity` (the normal launcher, `singleTask`, `A-man:107-130`) and `SecondaryHomeActivity` (`SECONDARY_HOME`, intent priority 1000, `singleTop`, own task affinity, excluded from recents, `A-man:236-249`). Neither declares `android:process`, so they share Hilt singletons (`A/ui/dualscreen/README.md:26-31`).
- **Either activity can host the real launcher.** Which one does is the flow `companionHoldsPrimary` (`A/DualScreenManager.kt:1163-1170`): true when the device is dual-screen, the companion is active and roles are not swapped. Each activity's render choice reads it at composition time: `ArgosyActivity` draws `PresentationSlotContent` or `ArgosyApp` (`A/ArgosyActivity.kt:395-450`, `rendersPresentation` at `:769`); the companion does the mirror image with a fade between them (`A/hardware/SecondaryHomeActivity.kt:192-229`).
- **A third surface** `AppScreenActivity` holds the APP_TARGET display. Its job is to occupy the display so the OS does not mirror onto it, and to give launches there somewhere to land (`A/hardware/AppScreenActivity.kt` header; `A-man:251-258`; launched by `ensureAppScreenLaunched`, `A/DualScreenManager.kt:2629-2639`).
- **A foreground service** `CompanionGuardService` (FGS subtype `companion_display_guard`, `A-man:226-233`) keeps the process alive while the companion is up.
- **Stale manager guard.** The companion `recreate()`s itself if a different DSM instance appears, because its composition holds the DSM as a plain field (`SKILL.md:294-297`).
- **Lesson recorded:** "an activity's render choice reads DSM flows at composition time, never a flag the activity holds itself". A second copy of "who is hosting" once let both screens compose the launcher, and every press moved menus twice (`SKILL.md:80-83`).

### 2.2 Screen identity, enumeration and per-set profiles

- `ScreenCatalog.attachedScreens()` is the only enumerator. It keeps only built-in and external displays (`isScreen`, `A/util/ScreenCatalog.kt:136-140`), numbers them 1..N in display-id order, and measures true panel pixels through a display-specific `WindowMetrics` (`:78-95`).
- **Stable key** (`:100-124`): `Display.getUniqueId()` when the OS gives one; otherwise `display:<id>:<short>x<long>` for a built-in panel (its id never changes) or `external:<name>:<short>x<long>` for an external one (its id changes on every plug).
- **Profile key** = sorted stable keys joined by `|` (`ScreenLayouts.setKeyOf`, `A/domain/model/ScreenLayout.kt:209`). `ScreenLayouts` is a map from that key to a `ScreenLayout` (`:184-210`), stored as JSON in preferences.
- **A `ScreenLayout`** (`:90-118`) holds a role per screen key, plus two placement pins: `NavigationMenuPin` (Control, Presentation, or a specific panel by key) and `DockPin` (Control or Presentation) (`:35-88`).
- **Default layout** (`ScreenLayout.defaultFor`, `:162-178`): the *smallest* built-in panel becomes PRIMARY (on the Thor that is the 3.92" bottom screen), the remaining built-ins and then externals take PRESENTATION, then APP_TARGET, then OFF. A per-model list can invert the internal order (`DisplayAffinityHelper.hasInvertedInternalOrder`, `:357`). So a phone plus a TV defaults to phone = PRIMARY, TV = PRESENTATION.
- **Resolution entry point** `applyStoredScreenLayout(promptWhenUnknown)` (`A/DualScreenManager.kt:377-403`): resolve the profile (`resolveScreenLayout`, `:356-375`; a stored profile is used only if its PRIMARY screen is attached), mark OFF displays, push the role-to-display mapping into `DisplayAffinityHelper`, and launch the app-screen host. The policy forbids resolving a layout anywhere else (`.takt/.../argosy-dual-screen.md:32`).

### 2.3 Detection, hot-plug, fallback, docking

- **Gate.** `hasSecondaryDisplay = dualScreenEnabled && secondaryDisplayUsable && hasPhysicalSecondaryDisplay`, with special cases for DeX and docked-dark (`A/util/DisplayAffinityHelper.kt:93-98`). With it false, there are no roles: one screen, single-screen UI, though APP_TARGET and OFF still apply (`SKILL.md:303-311`).
- **Listener.** `DisplayManager.DisplayListener` in DSM acts only on "screen events": a display that is a screen now or was one at the previous event (removed displays can no longer be classified, so membership is remembered) (`A/DualScreenManager.kt:1900-1930`).
  - **Added** (`:1932-1941`): re-probe, mark dual-screen, start the guard service, launch the companion, apply the stored layout with `promptWhenUnknown = true`, schedule a docked-state resync.
  - **Removed** (`:1943-1959`): cancel companion launch, mark the companion inactive, re-probe, clean up the swapped state (`cleanupSwappedState`, `:2002-2024`: if the running game was on the removed display, its session ends in the background), relaunch the companion if a second screen remains, re-apply the layout.
  - **Changed** (`:1961-1972`): re-check docked state; a secondary display that powers on without a companion is treated as added.
- **New-monitor prompt.** An unknown profile with more than one screen is stored with its default and flagged; `ArgosyApp` shows a 5-second countdown offering display setup on X, registered as an *intercept* input handler so every other button still reaches the screen behind it. Known profiles never prompt. Nothing prompts during setup (`SKILL.md:261-273`). The authors mark this path "UNPROVEN" on real hardware.
- **Companion launch** `ensureCompanionLaunched` / `launchCompanionOnSecondaryDisplay` (`A/DualScreenManager.kt:2591-2627`, `:2662-2688`): start `SecondaryHomeActivity` with `setLaunchDisplayId`, refocus the main screen 300 ms later, and after 8 s check it came up. After 3 failed attempts `fallbackToSingleScreen` (`:558-569`) sets a **latch** `secondaryDisplayUsable = false`, for OS builds that refuse a home activity on the second display. Toggling dual screen off and on, or a display change, clears the latch (`reprobeSecondaryDisplay`, `:537-547`). The settings subtitle tells the user exactly this (`A-res/strings_settings.xml`: "This system does not allow a companion app on the secondary display; toggle off and on to retry").
- **Foreign app on the second screen.** When the companion stops because another app took its display (not sleep, not a game, not a display going away), DSM records it and stops relaunching the companion until it resumes (`onCompanionStopped`, `:2256-2278`; `A/hardware/ForeignAppPolicy.kt`).
- **Docking and merging.** Three situations collapse to one surface:
  - *Dual screen off with a lit external display*: the OS mirrors; Argosy just draws to the panel edge so the mirror looks right (`panelMirroredToExternal`, `A/DualScreenManager.kt:203-218`).
  - *Docked dark*: the handheld's own panels are off beside an external display, either reported off or blanked by firmware (the Thor's `close_screen_when_output_video` setting plus `/sys/class/backlight/*/bl_power`). The launcher, games and apps all run on the TV, roles are forced unswapped, landscape is forced (`DisplayAffinityHelper.kt:77-86`, `:360-427`; `syncDockedState`, `A/DualScreenManager.kt:1976-2000`).
  - *Samsung DeX*: every dual-screen surface is torn down; leaving DeX re-probes and restores (`onDesktopModeChanged`, `:575-590`).

### 2.4 What the presentation screen shows

- **`PresentationSlot`** is a sealed type with one case per kind of content, each authored next to the screen that publishes it (`A/ui/dualscreen/PresentationSlot.kt:22-115`): `Fallback` (wallpaper), `HomeLayoutPreview`, `Setup` (per wizard page), `PlayTime`/`PlayTimeline`/`PlayShare`/`Breakdown` (stats), `Detail` (focused game), `PlatformShowcase`, `MediaPlayback`, `LibraryWall` (during the first library build), `Search`, `QuickMenu`, `NavigationMenu`, `NowPlayingStage`, `MusicShowcase`, `InGame`, `SaveGame`.
- **Three publishing paths**, deliberately (`SKILL.md:129-148`):
  - a composable publishes while on screen and releases on dispose (`PresentOnCompanion`);
  - a ViewModel describes its focused item (`setCompanionDetail`, `A/DualScreenManager.kt:1149-1153`);
  - a ViewModel publishes a dedicated slot by owner id (`presentSlot`/`releaseSlot`, `:1201-1216`).
- **Priority** (`presentationSlot`, `:1641-1676`): a live game session (`InGame`) beats everything, then the most recently published slot, then the newest described detail, then `Fallback`. Media playback overrides all but `InGame` and `NavigationMenu`. The screen therefore *follows navigation* without either side tracking the other.
- **Pins.** The navigation drawer can be drawn on the presentation screen while the pad keeps driving it, with taps coming back as drawer indices (`navigationMenuOnPresentation`, `:1682-1697`). The app dock *moves* (never doubles) to the presentation screen, where it is touch-only (`dockOnPresentation`, `:1699-1711`; `SKILL.md:161-171`).
- **Style.** The focused-game presentation has layouts Cinematic, Journal and Logo, a scrim (gradient, solid, blur, none) with strength, art type (cover, 3D box, title) and a toggle per stat (developer, year, players, genre, ratings, difficulty, play time, time to beat, achievements, friends) (`A/domain/model/PresentationStyle.kt`).
- **Hints.** The control screen publishes its button hints so the presentation screen can draw them (`controlHints`, `:220-232`).
- **Identify.** Settings can draw a big number on every display, above any app (`showScreenNumbers`, `:283-302`; `A/hardware/DisplayBadgeOverlay.kt`), like Windows' "Identify".

### 2.5 Input routing and focus

- **One input path.** `GamepadInputHandler` is a singleton whose event flow both activities feed. Every dispatch path first calls `dsm.claimInput(event)`; the first claimant of a physical press wins and parallel deliveries are dropped (`A/DualScreenManager.kt:612-628`). Composed launchers collect the flow only while their activity is started, so a stopped composition dispatches nothing (`SKILL.md:89-91`, `:193-198`).
- **Law: a surface that is not hosting must decline.** A companion that claimed keys and did nothing with them starved the real host ("input isn't captured to the primary display") (`SKILL.md:202-205`).
- **Routing in `ArgosyActivity.dispatchKeyEvent`** (`A/ArgosyActivity.kt:540-596`): claim; if a built-in game runs on another display, forward the key straight into the game's dispatcher (`emulatorKeyDispatcher`, set by `A/libretro/LibretroActivity.kt:555`); if the companion hosts the launcher, forward the key to it (`onForwardKey`); if the companion link looks stale, relaunch or refocus it; else handle locally.
- **Routing in `SecondaryHomeActivity.dispatchKeyEvent`** (`A/hardware/SecondaryHomeActivity.kt:423-442`): if it is not hosting, hand focus back to the primary screen (throttled, `:480-487`) and swallow the key; otherwise claim and handle. Sticks and triggers follow the same rule (`:450-472`).
- **Moving the focused display.** `FocusDirectorActivity` is an invisible activity launched on the target display that finishes 50 ms after resuming, which leaves that display focused (`A/hardware/FocusDirectorActivity.kt:13-38`). When the OS refuses it, an accessibility service dispatches a 1-pixel tap on that display (`A/hardware/FocusAccessibilityService.kt:302-318`). `restoreEmulatorFocus` uses these to give the pad back to a running game (`A/DualScreenManager.kt:2538-2559`).
- **Focus picker.** The dock has a "Send input to a screen" button that lists every usable screen by number (`focusableDisplays`/`focusDisplay`, `:1082-1092`; string `dual_companion_app_bar_focus_description`).
- **Touch on the presentation screen.** The dock, slot items and the in-game dashboard are touch-only (`Modifier.touchOnly`). A tap on a slot item is stored as a `PresentationTap` for the slot's owner, which runs it on the control screen, and the control screen is refocused (`tapPresentation`, `:1236-1239`). After any touch-up on the companion, focus is handed back to the control screen or to the running game (`refocusAfterTouch`, `A/hardware/SecondaryHomeActivity.kt:395-401`). A pointer guard drops touches while a controller is in use.
- **Keep awake.** Both windows add `FLAG_KEEP_SCREEN_ON` while `userActive` is raised by input on either screen (`A/hardware/SecondaryHomeActivity.kt:606-625`; `A/DualScreenManager.kt:651-704`).
- **Keyboard.** The launcher is refocused before the IME is raised so the keyboard attaches to the screen with the text field (`toggleUpperKeyboard`, `:2318-2321`).

### 2.6 Swap and choosing the primary screen

- **Gestures.** Select swaps PRIMARY and PRESENTATION. Setting `select_swap_mode` chooses HOLD (default: long-press Select swaps, a press keeps the screen's own Select action) or TAP (`A/ui/dualscreen/RoleSwapInput.kt:14-56`; `SKILL.md:211-219`). Also: a "Swap screens" toggle in the quick settings panel's Display group, a swap button in the companion dock, and "Swap Screens" in the built-in emulator's in-game menu (`A/libretro/LibretroActivity.kt:2967-2970`).
- **Setting.** Displays → "Control Screen": Auto, Companion screen, Main screen ("The screen menus open on; the other one shows what you are looking at"). `DisplayRoleOverride` AUTO resolves to "built-in secondary drives input; with an external secondary the built-in default display drives input" (`A/util/DisplayRoleResolver.kt`). Displays → "Screen Layout" ("Give each attached screen a job") opens a picture of the attached screens; picking one offers Primary, Presentation, App Screen, Off with one-line explanations (`A-res/strings_settings.xml`, `settings_screens_*`).
- **Rule.** `ScreenLayout.withRole` gives the target screen the role and hands its old role to whichever screen held the new one; assigning OFF takes nothing from anyone. Consequence: only PRIMARY and PRESENTATION ever trade; a media (APP_TARGET) screen survives a swap (`:98-110`; unit tests in `ScreenLayoutTest.kt`).
- **Commit path** (`swapRoles` `:2458-2473`, `applyUserRoleChange` `:2498-2508`, `persistPrimaryRole` `:2510-2521`, `commitRoleSwap` `:2523-2532`): 500 ms debounce; refuse if the new primary is an OFF screen; flip the flag; notify both hosts; persist the new PRIMARY into the current profile. **The stored profile is the only source of the swapped flag**; session end, docking and hot-plug all re-derive from it (`SKILL.md:241-250`).
- **Swap during play.** Allowed only when the game can follow its role to the other display. That is a "live move", available on the AYN Thor only: a root binder (`PServerBinder`) runs `am display move-stack <task> <display>` (`A/hardware/ThorTaskMover.kt`), and only for the built-in software-rendered core, never an external emulator ("their task id is not visible to the app"). Sequence: hide the game's second-screen window, set the target, move the task, wait up to 2 s for `onConfigurationChanged` on the new display, commit roles, send focus to the game; on timeout, restore and commit nothing (`moveGameWithRoles`/`relocateGame`, `A/DualScreenManager.kt:1843-1878`; `A/libretro/LibretroActivity.kt:1166-1188`; `SKILL.md:252-259`).

### 2.7 Launching a game or app on a chosen screen

- **Targets.** `EmulatorDisplayTarget` = DEFAULT, PRESENTATION, PRIMARY, APP_SCREEN (`A/data/preferences/UserPreferencesRepository.kt:1411-1431`). Targets name roles, not display ids, so they stay correct after a swap or a re-plug.
- **Cascade for games** (`A/ui/screens/common/EmulatorLaunchTargetResolver.kt:34-60`):
  1. an explicit display for this launch;
  2. if the emulator draws both screens (`drawsBothScreens`: Cemu dual-screen, Azahar, MelonDualDS, PokeDaisy and the Azahar family, `A/data/emulator/EmulatorRegistry.kt:25-36` and entries near `:548-1931`), the **default display**, which "hosts DS mode", and the emulator takes the other one;
  3. the game's own target, else its platform's (one SQL `COALESCE`, `A/data/local/dao/EmulatorConfigDao.kt:98-109`);
  4. the global Games target (default PRESENTATION, i.e. games open on the showcase screen, which on the Thor is the big top screen).
- **Cascade for apps** (`appLaunchDisplayId`, `A/util/DisplayAffinityHelper.kt:200-222`): the app's own pinned screen key, the global Apps target, the APP_TARGET screen, PRESENTATION, PRIMARY, skipping a screen a game occupies.
- **Mechanism.** `ActivityOptions.makeBasic().setLaunchDisplayId(id)`; OFF screens are never targeted (`usableDisplayId`, `:56`). For apps on firmware with per-display volume, the launch uses a context bound to the target display (`displayContext`, `:290-293`).
- **UI.** Settings → Displays → "Display Targets": Games, Apps, "By Platform and App". Per game in the game's settings.
- **Session end on another display.** The launcher's window gaining focus on the display the game used means the game closed; on another display it is ignored, with a 2 s settle and retries (`onLauncherWindowFocused`, `A/DualScreenManager.kt:2133-2157`).

### 2.8 What each screen shows while a game runs

- **Game on PRIMARY's display**: the presentation screen switches to the `InGame` slot, the dashboard (`A/ui/dualscreen/dashboard/InGameDashboard.kt`, `DashboardSections.kt`): session header (cover, play time this session and total, hardcore and save status), quick states ("Tap twice to load"), save state and screenshot buttons, latest achievement and progress, manual and walkthrough reader with resume page, cheats, settings, disc swap, and Quit, which offers "Return to Argosy" (game keeps running) or "Close game" (`A-res/strings*.xml`, `dual_dashboard_*`). What the game supports is published by the game as `SessionControls` (`dashboard/SessionControls.kt`); hardcore hides states.
- **Game on the presentation display**: the primary screen shows the dashboard *in place of Home* (`primaryShowsDashboard`, `A/DualScreenManager.kt:1630-1639`), with a black hold and fade handoff.
- **Game on an APP_TARGET screen**: Home stays on PRIMARY and the presentation screen stays free.
- **Return to Argosy** brings a launcher activity in front of the game on the game's display (`returnToArgosy`/`coverGameDisplay`, `:936-977`).
- **Video playback** moves to the display the game is not on, and the other screen dims to 40% after 30 s and to black after 60 s, waking on any input (`getMediaPlayerDisplayId`, `DisplayAffinityHelper.kt:276-280`; constants `A/DualScreenManager.kt:2729-2735`).

### 2.9 Embedded libretro: one console, two physical screens

- **Per-core split table** `DualScreenOutput` (`A/libretro/DualScreenOutput.kt`): for each two-screen core, the core options that force a known stacked layout, the crop of the full frame for each screen, and each screen's aspect.
  - Azahar: options `citra_layout_option=default`, `citra_swap_screen=Top`; 400×480 frame; bottom screen is the lower half inset 40 px each side; aspects 400:240 and 320:240 (`:66-79`).
  - melonDS and melonDS DS: Top/Bottom layout, gap 0, **touch mode set to Touch** because Mouse mode ignores absolute taps; 256×384 frame split in halves (`:81-109`).
  - Half-row trim `0.5 + 0.5/rows` avoids a bleed line at the seam (`:63`).
- **Setup** (`setUpSecondScreen`, `A/libretro/LibretroActivity.kt:3934-3958`): skipped when docked dark, in DeX, or with no second lit screen. Applying the forced options checks RetroAchievements hardcore rules and abandons hardcore with a notice if one is blocked. A split left over from a previous game is cleared because the emulator object outlives games (`clearScreenSplit`, `:3989-4000`). Duplicate-frame skipping is disabled for split cores (`:1216-1218`).
- **Second window** `SecondScreenPresentation` (`A/libretro/SecondScreenPresentation.kt`): an Android `Presentation` on the other display, not cancelable, **never focusable**, keep-screen-on, holding a `SurfaceView` whose surface is handed to the native side; it can arrive black and fade in with the launch reveal. Which display: the lit screen other than the game's, preferring built-in, then smallest (`ScreenCatalog.chooseSecondScreen`, `A/util/ScreenCatalog.kt:48-63`).
- **Native rendering** (`LRD/libretrodroid.cpp:1404-1496`, `LRD/secondaryoutput.h`): the primary window draws with the primary crop; after it, the same frame texture is drawn a second time into an EGL surface built from the second window, with the secondary crop and aspect, then the primary layout is restored. One GL context, two window surfaces. Crops are flipped for hardware-rendered (bottom-left origin) frames. The secondary EGL surface is rebuilt whenever its window changes and dropped on any EGL error, because a stale surface keeps "swapping" silently and the screen freezes.
- **Touch** on the second display is mapped back into frame coordinates through the letterbox and crop and sent as the core's pointer (`frameTouchAt`, `DualScreenOutput.kt:28-57`; `sendSecondaryTouch`, `LibretroActivity.kt:4024-4034`).
- **Match Game Screen Sizes** (setting: "DS screens show at the same size and meet at the hinge"): with a table of known panels (Thor: 6.0" 1920×1080 and 3.92" 1240×1080), the bottom screen fills its panel and the top screen is scaled to the same physical height in inches and padded to sit on the hinge edge (`A/libretro/DualScreenMatchScale.kt:16-80`; `applyMatchedScreens`, `LibretroActivity.kt:3960-3981`).
- **Swap in game** is the same role swap (live move on the Thor); the second screen is torn down before the move and rebuilt on arrival (`:1166-1188`).

### 2.10 Pitfalls the maintainers wrote down

- State on an activity instead of the shared manager caused double input and wrong rendering after sleep or swap (`SKILL.md:80-83`).
- Casting `context as? ArgosyActivity` silently disabled about twenty features when the companion hosted the launcher (`SKILL.md:95-102`).
- Three stub methods "reported success" while doing nothing for a week (`SKILL.md:330-332`).
- A focused composable on the companion "silently owned the d-pad" until the window took keys before the view hierarchy (`SecondaryHomeActivity.kt:412-422`).
- "Verify in BOTH role arrangements", "Gamepad AND touch", "Shared components, never a DS-only copy" are on the feature checklist (`SKILL.md:322-336`).

---

## 3. NeoStation (Flutter; open source)

### 3.1 The vendored `sub_screen` plugin

- **Engine group.** `FlutterEngineHelper.init` creates one `FlutterEngineGroup` and caches it under a fixed id (`SS/FlutterEngineHelper.kt`). Engines from one group share the GPU context, fonts and snapshot, but not Dart state, plugins or image caches (`N/plans/dual-screen-plan.md:59`).
- **Activity base.** `MultiDisplayFlutterActivity` (`SS/MultiDisplayFlutterActivity.kt:11-89`) uses the group for its own engine, registers a display handler, and on a second display calls an overridable `launchSubScreen(display)`, whose default shows a `FlutterPresentation`.
- **Detection.** `MultiDisplayHandler` (`SS/MultiDisplayHandler.kt`) picks "the first display that is not the default"; on add (if none tracked yet) it launches the sub screen; on remove it closes it; both events are forwarded to Dart.
- **`FlutterPresentation`** (`SS/FlutterPresentation.kt:19-90`): a `Presentation` that creates a second engine from the group with a named Dart entry point and attaches a `FlutterView` to it; `dismiss()` destroys the engine.
- **Shared state** (`SS/SharedStateManager.kt`, `SS/SubScreenPlugin.kt:42-87`, `N/packages/sub_screen/lib/shared_state_manager.dart`): an in-process Kotlin map from type name to a JSON-like map. A Dart `SharedState<T>` subclass pushes its **whole state** on every `setState`; the native side stores it and invokes `onStateChanged` on the channel of every attached engine; each engine decodes it.

### 3.2 Android 10+: a real second activity, and the old Presentation path

- `MainActivity.launchSubScreen` overrides the plugin: on Android 10+ it starts `SecondaryDisplayActivity` with `setLaunchDisplayId` (`NA/MainActivity.kt:132-158`); on Android 9 and older it keeps the plugin's Presentation (`SecondaryAppsPresentation`, hardened with `setCancelable(false)`, `FLAG_NOT_FOCUSABLE | FLAG_ALT_FOCUSABLE_IM` and BACK swallowing, `NA/SecondaryAppsPresentation.kt:61-100`).
- **Why an activity** (`NA/SecondaryDisplayActivity.kt:24-50`): a real activity in its own task gets `onPause`/`onStop` when an app or game launched on its display covers it, and `onResume` plus `onTopResumedActivityChanged(true)` when that app closes (BACK or force-stop). This replaced an accessibility service that Play Protect flagged (`N/android/CLAUDE.md`).
- **The secondary engine outlives the activity** (`BottomScreenEngine`, `NA/SecondaryDisplayActivity.kt:251-359`): created once from the group with entry point `subDisplay`, with its own channel for the app list, icons, launching dock apps and display power state.
- **`SECONDARY_HOME`** is an `activity-alias` of `SecondaryDisplayActivity` (`N/android/app/src/main/AndroidManifest.xml:145-170`), so with NeoStation as default launcher the bottom screen returns at boot and on HOME. It is disabled while the user hides the bottom screen, or Android would keep bringing it back (`setSecondaryHomeEnabled`, `NA/MainActivity.kt:167-179`).

### 3.3 How the two engines communicate

- **Live UI state** travels as `SecondaryDisplayState`, a `SharedState` of about 50 fields (`N/lib/models/secondary_display_state.dart:13-256`): system name, logo, background, game fanart, screenshot, wheel, video and preview countdown, image bytes, mute, theme and shader colours, OLED flag, launching flag, scraping progress, RetroAchievements panel and items, "Now Playing" fields (title, box art, playtime, last played, dim delay and level), dock apps and slots, setup-wizard flag, SFX settings, 12-hour clock.
- **Race found in practice.** Because every `setState` ships a full snapshot and sibling instances sync asynchronously, two producers in one engine overwrote each other's fields ("intermittent no Now Playing screen on PSX/GameCube"). The fix is a single instance per isolate (`:673-689`).
- **Config** comes from SQLite: the secondary entry point reads language, theme, clock and SFX from `user_config` at start (`N/lib/main.dart:1102-1160`), and native code reads `swap_screens` and `hide_bottom_screen` directly from the database before `super.onCreate` (`NA/MainActivity.kt:202-235`, `:249`).
- **Commands** go over separate MethodChannels (`.../secondary_display`, `.../secondary_apps`).

### 3.4 What the secondary screen shows

Touch only (`N/lib/screens/secondary_screen/`, about 3,700 lines): the browsed system's logo and background, the focused game's fanart, screenshot, wheel and video preview, scraping progress, a RetroAchievements panel with comments, a **Now Playing** panel during play (title, box art, playtime, dim after a delay), an **app dock** with a configurable number of slots, and a "tap the game's screen" hint (`secondary_screen.dart:98-150`). Settings → Secondary Screen offers Swap screens (Android 10+ with a second display), fanart dim, hide system logo, Now Playing dim delay and darkness, dock on/off and slots (`N/lib/screens/settings_screen/new_settings_options/secondary_settings_content.dart:20-25`, `:57-80`). A separate toggle hides the bottom screen entirely (`N/lib/providers/sqlite_config_provider/secondary_display.dart:42-79`).

### 3.5 Focus and input

- **The rule** (`focusFlagsFor`, `NA/SecondaryDisplayActivity.kt:230-249`): the window showing the main UI is always focusable. The window showing the secondary UI is also focusable, so a key that lands on its display always has a target, and it **forwards every key and motion to the main UI** (`dispatchKeyFromSecondaryUi`, `NA/MainActivity.kt:1191-1219`). Only while a game or app covers the main UI's screen does it become `FLAG_NOT_FOCUSABLE | FLAG_ALT_FOCUSABLE_IM`, so a tap on it cannot steal the pad from the game. Exception: if Android already focused that display (a dock app closed while a game covers the main UI), it stays focusable, drops keys, and shows "tap the game's screen", because NeoStation cannot hand focus to another app's task.
- **Handing focus back** (`focusMainUi`, `NA/MainActivity.kt:1248-1276`): `ActivityManager.moveTaskToFront` on the task showing the main UI (needs `REORDER_TASKS`; it delivers no intent, so the activity is not paused), re-checked after 200, 600 and 1,500 ms (`:59`) because the Thor often leaves the focused display on the bottom screen. The check is "is that activity top resumed", not `hasWindowFocus()`, which is per display.
- **Volume keys** stay with the window that received them.

### 3.6 Swap

`applyScreenSwap` (`NA/MainActivity.kt:1310-1330`) detaches both `FlutterView`s and re-attaches the main engine to the bottom view and the secondary engine to the top view (or back). Both engines keep running and keep their state; only where they draw changes. Focus follows the main UI, the focus flags flip, dock apps then open on the screen that shows the dock (`:1717-1718`), and the bottom activity routes keys through the same handler as the top one. The plan explains why tasks were not moved: Android starts a second `MainActivity` with a second engine instead (`N/plans/dual-screen-plan.md:187-192`). Swap is a setting only (no button) and Android 10+ only.

### 3.7 Launching on a chosen screen

- **Cascade** (`N/lib/services/launch_display_service.dart:33-104`): the game's own value, else the system's, else nothing (Android launches where the caller is). Values: `primary` (default display) and `secondary` (first other display). Stored in a table `user_launch_display(scope, target, display)`. UI: a "Screen" section in the game's Emulator tab (Default of the system, Main, Secondary) and a per-system toggle "Open games on the secondary screen", shown only with a second display and only for real systems (`N/plans/dual-screen-plan.md:156-166`).
- **Native** (`resolveGameLaunchDisplay`, `NA/MainActivity.kt:1029-1041`): with no preference and swapped screens, games follow the main UI to the bottom display. `EmulatorLauncher.startOnDisplay` checks `isActivityStartAllowedOnDisplay` and falls back to a plain launch rather than failing (`NA/EmulatorLauncher.kt:284-307`).
- **Session end** (`startGameOnOtherDisplay`/`finishGameOnOtherDisplay`, `NA/MainActivity.kt:1055-1087`): a game on the other screen never pauses `MainActivity`, so the session ends exactly when the bottom activity it covered comes back; otherwise when the main UI regains focus, ignoring the first 5 s of handoff.

### 3.8 Desktop

NeoStation's Windows, macOS and Linux builds use a single `window_manager` window with a fullscreen toggle (`N/lib/main.dart:72-73`, `N/pubspec.yaml:66`); there is no multi-monitor feature. No embedded emulation either (`neostation.md` §3.4).

---

## 4. Cocoon Shell (closed; Kotlin/Compose)

From `cocoon.md` plus the public wiki pages `/wiki/dual-screen`, `/wiki/single-screen`, `/wiki/game-sessions-and-now-playing`, `/wiki/getting-started` and the 3.1 and 3.12 news.

- **Surfaces.** Two activities: `MainActivity` (HOME) and `ExternalDisplayActivity` (`SECONDARY_HOME`) (`cocoon.md` §8.4). androidx.window is bundled.
- **Roles.** Top/external = full-bleed **hero** for the focused item (art, positioned logo, badges; style Vignette, Fullscreen or None); bottom/main = the **grid** (Home with tiles, folders, Pods, widgets, dock). Pods (Silk store, Settings, Log, Picnic) use the other screen for **live previews**. Each display has its own wallpaper (`wallpaper_main` and `wallpaper_external` in themes).
- **Who chooses.** First-time setup "asks which screen should be the main display" (getting-started). Settings → System & Advance → **Reverse Display Roles**. **X** on Home swaps. Single Screen Mode (also in the Thor status panel) picks one screen and turns the other off.
- **Launch screen.** Y → Launch picks a screen for one launch; Y → Edit saves it per game; folders and Android apps have their own display choice (`/wiki/dual-screen`). In Single Screen Mode "Launch no longer asks which screen to use" and games "open on the active display" (3.1 news, `/wiki/single-screen`).
- **During play.** Now Playing "can show information and controls on the other display while a game runs" (art, session info, dock access per `cocoon.md` §3.1), styled under Personalization → Now Playing Style. 3.1 adds **Swap Screens in a running game's menu to move it to the other screen** (on devices with "Enhanced Device Access").
- **External displays.** Settings → System & Advance → **External Display Docking**: Automatic (Cocoon picks), **Always Dock** ("the displays act as one single-screen layout"), **Never Dock** ("the second display stays separate"). A docked big screen can use up to five grid rows. On disconnect "use Cocoon's restore control"; being the default Home "may make display recovery more reliable".
- **Mismatched panels.** The swap reflows content to the new aspect (7 grid columns on the wide screen instead of 5; hero re-crops). 3.12: "Home runs at the full refresh rate on dual-screen devices that were stuck at half."
- **Motion.** Swap is a spring (damping ratio about 0.75, about 10 rad/s, settling around 800 ms) with a `screen_swap` sound; the launch animation grows the art across both screens (`cocoon.md` §4.1, §4.4).
- **Not documented:** touch rules on the second screen, controller focus handling, behaviour of the unused screen in single-screen mode.

## 5. iiSU (closed; Unity/Kotlin)

From `iisu.md` plus the 0.0.7 and 0.0.7.4 release posts.

- **Surfaces.** `SecondaryHomeActivity` (`SECONDARY_HOME`), plus helper activities `DisplayImeFocusActivity` and `RootlessExternalBackstopActivity`, and `LauncherKeepAliveService`, a special-use FGS "keeps iiSU dual-display restore state alive while an externally launched app is active" (`iisu.md` §9.2). The names suggest an activity that moves IME focus to the right display and one that holds an external display; that part is inference.
- **Roles.** A **media/showcase** screen (platform title card; game hero plus logo; media and achievements cards; achievement detail; 0.0.7 "dual-display detail projection with Score, overview, and media") and an **interactive** screen (nav bar plus grid; touch). Planned uses for the free screen: achievement tracking, media controls, DMs, wikis.
- **Who chooses.** Onboarding step 2 "Dual Screens", shown only when a second display is detected: Enable dual display or Keep single, "choose which screen shows what". A detection prompt appears when a display connects. **Y** swaps at any time. Per-screen icon sizing and per-element toggles. 0.0.7: "unique top/bottom screen layouts" for Home (WiiSU tiles and widgets on either screen).
- **Launch screen.** Context-menu actions `launch_top`, `launch_bottom`, `launch_internal`, `launch_external`, "always launch with", "choose screen"; default emulator options carry `launchPreference` Ask or Internal.
- **During play.** iiSU stays alive and usable on the other screen (a screenshot shows a game on top and Home below).
- **Hot-plug.** 0.0.7 "Improved external display restore, dual display focus recovery, bottom screen launch retention, and display swap behavior"; 0.0.7.4 fixed "second-screen media appearing on the wrong display and **display profiles** losing temporarily powered-off screens", plus "return behavior after media-only and second-screen game launches".
- **Motion.** A "domino" stagger when swapping screens.

## 6. RetroHrai! (closed; Android)

From `retrohrai.md` plus the GitHub release notes (pages 1–3, tags v0.4.0 and v0.4.1).

- **Roles.** Primary screen = browser. Secondary screen:
  - **Wall view** (0.4.2 onward): a variation of the Platform Browser slides view, rich metadata (developer, genre, date, publisher, description), launching last-played games, achievements (0.5.0), its own free-placement layouts for platform and game level (0.6.0; `retroflix/canvas/wall*.json` in `retrohrai.md` §3.4), animates in the browsing direction.
  - **Widget Board** (0.4.1): "a new secondary display page (for both single/dual-screen devices) with up to 4 configurable widget slots" that auto-arrange (1 fills, 2 stack, 3 = wide panel plus grid, 4 = 2×2): Now Playing (system media session), System Stats, Recently Played, achievements, **any Android app widget**; drag-and-drop rearranging (0.6.0).
  - **Screen Mirror widget** (0.4.0): "mirror and zoom a portion of the main screen, or use trackpad mode to control any app" (Wii pointer, browsers).
  - **Freeze Frame** (0.4.0): "preserve an image on the secondary screen while you play" (a minimap or menu).
- **Backgrounds.** Independent wallpapers per display or "mirror the primary screen's background"; a "Display Target" for game media backgrounds: Both, Primary Only, Secondary Only (0.4.1); separate background media cards per screen (0.6.0). Theme keys `secondaryBackgroundStyle`, `secondaryBackgroundUsesPrimary`, `secondaryUse*AsBackground` (`retrohrai.md` §3.3).
- **Who chooses.** A dual-screen mode toggle that is always visible; on single-screen devices it decides "whether the device will enter dual-screen mode when external monitor connected" (0.4.2). Display preference per platform from the platform options popup (0.4.1).
- **Launch screen.** "The launcher remembers which screen you prefer for game launches per platform, with an option for per-game override" (0.4.0).
- **Swap.** Action-bar swap capsule; since 0.4.2 swap is only allowed when viewing games, to prevent accidental swaps in settings; 0.5.1 animations Slide, Fold, Dissolve or Off.
- **Virtual second screen** for single-screen devices (0.3.0, "will eventually serve as a kind of virtual desktop"); 0.6.0 adds an action-bar button that opens it even with dual-screen mode off.
- **Other.** Secondary action bar auto-hides and reappears on touch (0.4.1); a two-row overlay shows both screens' volumes (0.5.1); fixed "the gamepad required a screen tap before it responded after a fresh launch" (0.5.1) and swap-guard and state-clearing bugs (0.4.2).

---

## 7. Feature matrix

`—` means no such feature; `?` means not public.

| Capability | Argosy | NeoStation | Cocoon | iiSU | RetroHrai |
|---|---|---|---|---|---|
| **Screens supported** | N attached screens; roles per screen | 2 (first non-default display) | 2 (main + external) | 2 | 2 |
| **Roles / content** | PRIMARY (launcher), PRESENTATION (slot follows focus: game hero, platform showcase, library wall, stats, setup preview, nav menu, music, in-game dashboard; wallpaper fallback), APP_TARGET (blank host for games/apps), OFF | Main UI / secondary UI (art, video, logo, scraping, RA panel, Now Playing, app dock) | Hero (focused art, logo, badges) / grid (Home); Pods show live previews on the other screen | Media showcase (platform card, hero + logo, media, achievements, detail projection) / interactive (nav + grid) | Browser / secondary: Wall view, Widget Board, mirror, freeze frame, wallpaper |
| **Who chooses, how** | Settings → Displays: Screen Layout (pick a numbered screen, give it a role), Control Screen (Auto/Companion/Main), Navigation Menu and App Dock pins; per-set profiles; new-monitor prompt; setup wizard | Settings → Secondary Screen (swap, dims, dock); hide-bottom-screen toggle | Setup asks main display; Reverse Display Roles; Single Screen Mode | Onboarding step "Dual Screens"; connect prompt; per-screen Home layouts; display profiles | Dual-mode toggle; Wall view and Widget Board settings; per-platform popup |
| **Swap / primary** | Hold (or tap) Select; Quick Settings toggle; dock button; in-game menu; only PRIMARY↔PRESENTATION trade; persisted to the profile | Setting only; trades the two engines between views (Android 10+) | X on Home; Reverse Display Roles; in-game "Swap Screens" moves the game | Y at any time | Action-bar button; only on game views |
| **Per-platform / per-game preference** | Game → platform → global Games target (Default, Presentation, Primary, App Screen); apps: per-app screen pin → global Apps target | Game → system → OS default (Primary/Secondary) | Per game, per folder, per app; per launch (Y → Launch) | Per game top/bottom/internal/external, "always launch with", "choose screen" | Per platform (remembered), per-game override |
| **Launch on chosen screen** | `setLaunchDisplayId`; emulators that draw both screens forced to the default display | `setLaunchDisplayId` guarded by `isActivityStartAllowedOnDisplay`, fallback to plain launch | Yes (mechanism ?) | Yes (mechanism ?) | Yes (mechanism ?) |
| **Other screen during play** | Touch dashboard: session, quick states, screenshot, achievements, manual/guide, cheats, settings, disc, quit/return; replaces Home if the game took the presentation screen | Now Playing (title, art, playtime, dim), RA panel, dock | Now Playing (art, session info, dock) | Launcher stays usable | Widget Board / Wall; freeze frame; mirror |
| **Widgets** | — (app dock and slots only) | App dock | Home widgets incl. native Android widgets (not screen-specific) | WiiSU widgets on either screen's layout | Widget Board, 1–4 slots incl. any Android widget |
| **Touch on secondary** | Touch-only dock, slot taps relayed to the control screen, touch dashboard; focus handed back after touch-up | Secondary UI is touch-only; while a game covers the main UI the window is unfocusable so a tap cannot steal the pad | ? | Bottom screen is the touch screen | Auto-hiding bar on touch; mirror trackpad mode |
| **Input routing / focus** | One hosting surface; input dedup across windows; non-hosting surface hands back; focus director activity or accessibility tap; "send input to a screen" picker; keys forwarded in-process to a built-in game | Secondary window forwards keys to main UI; `moveTaskToFront` with retries; "tap the game's screen" hint | ? | "Dual display focus recovery"; IME focus helper | Fixed "pad needs a tap after launch" |
| **Hot-plug / disconnect** | Listener filtered to real screens; profile per screen set; unknown set → default + 5 s prompt; game on removed screen ends its session; companion relaunch ×3 then single-screen latch | First non-default display gets the sub screen; removal closes it; hide preference respected | "Restore control"; default Home helps | Connect prompt; external display restore; keep-alive service; profiles keep powered-off screens | Toggle decides whether a monitor triggers dual mode |
| **Docking / merge** | Dual off → OS mirror (insets adjusted); docked dark (panels off on video out) → single surface on TV; DeX → single; OFF role | Hide bottom screen | External Display Docking: Automatic / Always Dock / Never Dock; Single Screen Mode turns a screen off | "Keep single" | Dual mode off |
| **Mismatched size / aspect / refresh** | True panel size per display; physical DS size match on known panels; root refresh-rate pin (default display) | 640×480 design size per engine; plan flags the 3.92" panel | Content reflows on swap; fixed half-refresh bug | Per-screen icon size; cropping fixes | 1240×1080 secondary wallpapers; adaptive styling |
| **Virtual second screen** | — | — | Hero split or hero wallpaper on one screen; single-screen game info | Single-screen layouts | Yes: button opens it even with dual mode off |
| **Animations** | Fade handoff launcher ↔ dashboard; second-screen game fade-in; reduced motion respected | — (instant engine trade) | Spring swap (~800 ms), reflow, art grows across both screens, sound | Domino stagger | Slide / Fold / Dissolve / Off; Wall slides with browsing |
| **Embedded DS/3DS split across screens** | Yes (Azahar, melonDS, melonDS DS); touch mapping; physical size match | — (no embedded emulation) | — (external emulators) | ? | — |
| **Process model** | One process, two activities + app-screen activity, shared singletons | One process, two Flutter engines, snapshot channel + SQLite | Two activities (`SECONDARY_HOME`) | `SecondaryHomeActivity` + keep-alive FGS | ? |
| **Desktop multi-monitor** | — (Android only) | — (single window) | — (desktop planned) | — | — |

---

## 8. A generalized, OS-neutral model

The model below is distilled from the evidence above. Argosy's role model is the backbone; the others add content types (RetroHrai, iiSU), docking modes (Cocoon) and per-scope launch rules (all).

### 8.1 Concepts

**Display.** Everything the OS reports that we may draw on.
- `key`: a stable identity. Use the OS unique id when there is one (Android `Display.getUniqueId`; Windows monitor device path or EDID manufacturer + product + serial from `QueryDisplayConfig`/`DisplayConfigGetDeviceInfo`; macOS `CGDisplayCreateUUIDFromDisplayID`; Wayland output name + description). Fallback: built-in panels by id and size, externals by name and size, as Argosy does.
- `kind`: built-in, external, virtual (virtual displays are ignored unless the user adds them).
- `number`: 1..N for the UI, shown with an "Identify" overlay on every display.
- Measured per display: pixel size, scale (DPI), refresh rate, orientation, whether it is touch-capable, physical size when known (from EDID or a device table), position relative to the others (above, below, left, right), power state (on, off, blanked).

**Display profile.** The assignment for one *set* of attached displays, keyed by the sorted display keys. Stored locally per device (it describes hardware, so it should not sync through RomM). An unknown set gets a computed default and a non-blocking prompt. A known set is applied silently.

**Surface role.** What our app does on a display. Keep the set small, because the role decides both rendering and input (Argosy's law):

| Role | Draws | Input | Evidence |
|---|---|---|---|
| `Control` | The full interactive frontend (browser, menus, settings) | Holds controller focus; touch too | Argosy PRIMARY, NeoStation main UI, Cocoon grid, iiSU interactive |
| `Companion` | Content about what `Control` is doing, plus its own touch widgets; see content modes below | Touch only; never takes the controller unless the user sends it there | Argosy PRESENTATION, NeoStation secondary, Cocoon hero, iiSU media screen, RetroHrai secondary |
| `GameTarget` | Nothing of ours (or a quiet backdrop) until a game or app is sent there | None | Argosy APP_TARGET |
| `Off` | Nothing; leave the display to the OS (mirror, desktop or blank) | None | Argosy OFF, Cocoon Single Screen Mode |

Exactly one display holds `Control` in a profile (the **primary**). At most one holds `Companion` in v1; more than one later is possible because companion content is just views of shared state.

**Companion content mode.** What a `Companion` display shows when nothing more specific applies:
- `Follow` (default): describe `Control`'s focus: game hero and info, platform showcase, collection mosaic, settings preview, search results (Argosy slots, Cocoon hero and Pod previews, iiSU projection).
- `Board`: a widget board (RetroHrai): recently played, now-playing media, RomM stats, achievements, clock, download queue, a native widget where the OS allows.
- `Wall`: a free-layout page (RetroHrai Wall view).
- `Mirror`: a zoomed region of another display (RetroHrai Screen Mirror), optionally as a trackpad.
- `Wallpaper`: art only.
In `Follow` mode, screens publish content into prioritized slots (Argosy's model: a live session beats the most recent published slot, which beats the focused-item description, which beats the fallback). The user's chosen mode is the fallback.

**Element pins.** Some chrome can live on either screen: navigation menu, app/shortcut dock, notifications, button hints, keyboard. Each pin is stored per profile, resolves to `Control`, `Companion` or a specific display, and *moves* the element rather than duplicating it (Argosy `NavigationMenuPin`, `DockPin`). An element pinned to `Companion` becomes touch-only.

**Swap.** Trades the `Control` and `Companion` roles between their two displays; `GameTarget` and `Off` displays never move (Argosy `withRole`). The result is written to the current profile, which stays the single source of truth.

**Launch target.** A game or app opens on a *role* or a *display key*, never a raw id:
`Auto | Control | Companion | GameTarget | Display(key) | Ask`.
Resolution order for a game: explicit choice for this launch → emulator capability override (see below) → game → collection or folder (optional) → platform → emulator → global Games default. Apps have their own chain (app → global Apps default). Skip `Off` displays and displays that are no longer attached, falling back down the chain, and finally to `Control`'s display.

**Emulator display capabilities** (per emulator definition, since behaviour differs):
- `draws_both_screens` (melonDS/DraStic/Azahar/Cemu dual-screen on Android; Citra-family "separate windows" and melonDS multi-window on desktop, to be verified per version): needs two displays and usually a specific one as its "first".
- `display_selection`: how we can put it on a display: OS launch-on-display (Android), a config or command-line option (RetroArch `video_monitor_index`), moving its window after start (desktop), or none.
- `movable_while_running`: whether a running game can follow a swap (embedded core yes; external emulators generally no).

**Session behaviour.** When a game starts on display G:
- The display holding `Control`, if it is not G, can show: `Dashboard` (Argosy: session time, quick states, achievements, manual/guide, quit), `KeepBrowsing` (iiSU), or `NowPlaying` (Cocoon, NeoStation).
- The `Companion` display, if it is not G, can show: `Dashboard`, `NowPlaying`, `Board`, `FreezeFrame` (RetroHrai), `Mirror`, `Dim` or `Off`. A dim timer saves OLED panels (NeoStation and Argosy both dim).
- Controller focus belongs to the game; our windows must not take it on touch (NeoStation unfocusable-while-covered; Argosy hand-back after touch-up).
- Swap during play is offered only when the game can follow (embedded core) or when the swap only changes our own windows.

**Docking (merge) mode.** Per profile: `Separate` (dual), `Merge` (one single-screen layout on one display; the others `Off` or mirrored), `Auto`. Cocoon's Automatic / Always Dock / Never Dock is the user-facing shape. `Auto` rules seen in the evidence: built-in panels dark beside an external display → merge onto the external display (Argosy docked dark); OS desktop mode (Samsung DeX, an iPad in Stage Manager) → merge; a big external display on a single-screen device → ask once (RetroHrai's toggle, iiSU's prompt).

**Virtual companion.** With only one usable display, `Companion` content is still reachable: as a split of the single screen (Cocoon hero split), as a background (Cocoon hero wallpaper), or as a page or overlay opened by a button (RetroHrai virtual second screen).

### 8.2 Stored shape (illustrative, not product code)

```json
{
  "profiles": {
    "builtin:thor-bottom|builtin:thor-top": {
      "roles": { "builtin:thor-bottom": "control", "builtin:thor-top": "companion" },
      "companion_mode": "follow",
      "merge": "separate",
      "pins": { "nav_menu": "control", "dock": "companion", "notifications": "companion" },
      "during_play": { "control": "dashboard", "companion": "now_playing" },
      "wallpaper": { "builtin:thor-top": "theme:hero", "builtin:thor-bottom": "theme:grid" }
    },
    "edid:DEL-41A3-XXXX|win:laptop-panel": {
      "roles": { "edid:DEL-41A3-XXXX": "control", "win:laptop-panel": "companion" },
      "companion_mode": "board",
      "merge": "separate"
    }
  },
  "launch_defaults": { "games": "companion", "apps": "auto" },
  "launch_rules": [
    { "scope": "platform", "id": "nds", "target": "display_pair" },
    { "scope": "game", "id": "romm:12345", "target": "control" }
  ]
}
```

`launch_rules` reference roles, so they survive swaps and different display sets. Per-game and per-platform rules are user intent and could sync through RomM user data if wanted; profiles describe hardware and stay local.

### 8.3 Flows

**Start-up and hot-plug.**
1. Enumerate displays; drop virtual ones and displays created by emulators (Argosy filter).
2. Compute the set key. Known profile → apply. Unknown → compute the default: on a device with two built-in panels, the smaller panel is `Control` (Argosy default; the Thor's touch screen is the small one) unless the device table says otherwise; with one built-in panel plus an external display, the built-in panel is `Control` and the external is `Companion` (Argosy AUTO), or apply the device's merge rule; on a desktop, the OS primary monitor is `Control` and the next is `Companion`. Store it and show a dismissable "set up displays" prompt that does not block input (Argosy's 5-second intercept).
3. Create or destroy one surface per display that needs one (`Control`, `Companion`, and on Android a holder surface for `GameTarget` so the OS does not mirror onto it).
4. On removal: if `Control`'s display left, promote the best remaining display to `Control` (never leave the app with no controllable surface); if a running game was on it, end or pause the session with save sync (Argosy ends it). Re-apply the profile of the new set.

**Swap.** Debounce (Argosy 500 ms) → refuse if the target `Control` display is `Off` → if a game runs and cannot follow, refuse with a message → move content between our windows (NeoStation's lesson: move views, not tasks) → move controller focus to the new `Control` → persist to the profile → play the swap animation.

**Launch.** Resolve the target (8.1) → map to a display → start or position the game there (platform-specific, §9) → record the game's display in the session → switch the other displays to their during-play content → when the game ends (detected per platform), restore the pre-launch views and re-derive roles from the profile.

### 8.4 Input model

- One input pipeline in the core. Physical gamepad events are de-duplicated (Argosy `claimInput`) and routed to the surface holding `Control`, whatever window the OS delivered them to.
- `Companion` surfaces handle touch and mouse only. After a touch, the controller goes back to `Control` (or to the running game). A visible "send controller to this screen" action covers the rare case where the user wants the pad elsewhere (Argosy focus picker).
- During a game, our windows on other displays must not activate on touch (Android `FLAG_NOT_FOCUSABLE` on a Presentation or while covered; Windows `WS_EX_NOACTIVATE`; macOS a non-activating panel). If the OS moves focus anyway, show "tap the game's screen" (NeoStation).
- Keep every display awake while the user is active on any of them (Argosy).
- Text input: raise the keyboard on the display that has the text field (Argosy refocus before IME; Thor IME pinning).

### 8.5 Rendering model

- One process, one state store, N surfaces. Each surface lays out for **its own** size, aspect, scale and, if known, physical size. The Thor's bottom screen is 3.92" at about 1.15:1, so a layout built for 16:9 must reflow (Cocoon shows 7 columns on the wide screen and 5 on the narrow one).
- Each surface paces on its own display's refresh. A 60 Hz panel must not throttle a 120 Hz one: present each surface independently (per-surface frame scheduling, or a non-blocking present mode on the slower one).
- Swap and role changes move *view trees* between surfaces; the core state does not move.
- Theme assets per role or per display (Cocoon `wallpaper_main`/`wallpaper_external`, RetroHrai secondary background settings, iiSU Home/second-screen media editor).

### 8.6 Embedded cores across two displays

For cores that emulate two-screen consoles, use Argosy's shape:
- A per-core **split spec**: core options that force a known stacked layout, crop rectangles for each screen within the frame, each screen's aspect, which screen takes touch, and the seam trim.
- **Output modes** chosen by the user: `Single` (the core's own layout on one display), `Split` (top screen on one display, bottom on another), `SplitSwapped`.
- Render one frame into N swapchains with different UV crops; rebuild a swapchain whenever its window changes.
- Map touches on the second display back into core coordinates through letterbox and crop.
- Optional "physical size match" when both panels' physical sizes are known.
- Check RetroAchievements hardcore rules before forcing core options (Argosy abandons hardcore with a notice when a forced option is not allowed).
- A swap during play only re-targets the two swapchains; no relaunch is needed, which is easier than Argosy's Android task move because our windows are our own.

---

## 9. What each OS adds or forbids

The separate framework study covers multi-window support in Rust UI stacks; this table lists only what the model depends on.

| Topic | Android | Windows | macOS | Linux | iOS / iPadOS |
|---|---|---|---|---|---|
| **Second surface** | A second Activity launched with `setLaunchDisplayId` (own task, lifecycle tells us when an app covers it; both apps converged on this for Android 10+), or a `Presentation` (simplest; dies with its owner; covers apps on its display; no lifecycle). The Rust renderer takes the `Surface` of a `SurfaceView` in either as an `ANativeWindow` (see `rust-stack.md` §4.6) | One borderless top-level window per monitor, sized to the monitor rect; per-monitor DPI awareness v2 | One borderless `NSWindow` per `NSScreen`, sized to its frame; hide menu bar and Dock with presentation options instead of native fullscreen Spaces | X11: one window per output (EWMH `_NET_WM_FULLSCREEN_MONITORS`). Wayland: `xdg_toplevel.set_fullscreen(output)`; the compositor decides; no positioning | External display gets a separate `UIWindowScene` with the non-interactive external-display role (iOS 16+); default is mirroring if we do not declare it. iPadOS with Stage Manager can show normal app windows on an external display, placed by the user |
| **Being the "home" on each screen** | `HOME` + `SECONDARY_HOME` (not `singleTask`/`singleInstance`; disable the component to remove) | n/a (a shell-replacement mode is out of scope) | n/a | n/a (could be a session for a dedicated device) | n/a |
| **Display identity and hot-plug** | `DisplayManager` listener; filter to built-in/external; `getUniqueId` (hidden API, used by reflection in Argosy) | `WM_DISPLAYCHANGE`; `QueryDisplayConfig` target names (device path, EDID ids); `\\.\DISPLAYn` names are not stable | `NSApplicationDidChangeScreenParametersNotification`; `CGDisplayCreateUUIDFromDisplayID` (stable) rather than `CGDirectDisplayID` | XRandR events / `wl_output` add-remove; EDID or connector name | `UIScene` connect/disconnect |
| **Controller focus** | One focused display; touches, launches and closing apps move it; we need hand-back logic (Argosy, NeoStation). Gamepad keys arrive at whichever of our windows is focused, so route in-app | Our windows are one process, so routing between them is ours. XInput/GameInput are focus-independent; SDL drops pad events while the app is unfocused unless `SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS` is set | GameController delivers to the frontmost app unless `shouldMonitorBackgroundEvents` (macOS 11.3+) is set | evdev-level crates are focus-independent; SDL behaves as on Windows | GameController is app-level; the external scene is not touchable |
| **Touch on the companion** | Yes on handheld bottom screens; a tap moves the focused display (see above) | Touch monitors deliver `WM_POINTER`; `WS_EX_NOACTIVATE` keeps the window from stealing activation | Trackpad/mouse only, non-activating panel | Depends on compositor | No touch on the external scene |
| **Launching a game on a display** | `ActivityOptions.setLaunchDisplayId`, check `isActivityStartAllowedOnDisplay`, fall back to a plain launch (NeoStation) | Start the process, then move its top-level window (`EnumWindows` by PID, `SetWindowPos` to the target monitor rect) before it goes fullscreen; or set emulator options (RetroArch `video_monitor_index` via `--appendconfig`); `AllowSetForegroundWindow` lets the child take the foreground | Moving another app's window needs the Accessibility permission (`AXUIElement`); otherwise rely on the emulator remembering its screen | X11: EWMH move; Wayland: no cross-client placement, so emulator options or compositor IPC only | No external emulators: embedded cores only |
| **Moving a running game (swap during play)** | No public API; Argosy's Thor-only root path; embedded cores can re-target their output instead | External: move its window (works for windowed/borderless, not exclusive fullscreen). Embedded: re-target swapchains | Same as Windows with Accessibility permission | X11 yes; Wayland no | Embedded only |
| **Session end detection for a game on another display** | Our activity on that display resumes (NeoStation) or our window regains focus there (Argosy) | Child process exit (plus window-gone for launchers that fork) | Process exit | Process exit | In-process |
| **Refresh and pacing** | All displays on the primary VSYNC (AOSP); different panel rates; Cocoon hit a half-rate bug | Each swapchain presents on its own monitor | Per-screen display link (ProMotion on built-in panels) | Per-output frame callbacks on Wayland | External display often 60 Hz while the device is 120 Hz |
| **Merge / docking signals** | Panels off beside an external display (Thor firmware setting), Samsung DeX | Windows "Duplicate"/"Second screen only" project modes change what we see | Mirroring in Displays settings | Mirroring at the compositor | Mirroring is the default |
| **Device quirks to table** | Thor: bottom = display 4, IME pinned to bottom, per-display volume and brightness; RP6 dual-screen add-on is hot-pluggable USB-C | Laptops with lid closed; touch on only one monitor | "Displays have separate Spaces" changes fullscreen behaviour | Steam Deck Game Mode drives one output at a time | iPhone USB-C external display support varies by model |

Permissions to avoid if possible: Argosy relies on an accessibility service for focus and a root binder for moving tasks; NeoStation removed its accessibility service because Play Protect warned about or blocked sideloaded installs (`N/android/CLAUDE.md`, first paragraph). `REORDER_TASKS` (for `moveTaskToFront`) is a normal permission.

---

## 10. Decisions for the user

Recommended defaults are in brackets; they follow the strongest evidence above.

1. **Scope for v1.** Which configurations ship first: dual-screen Android handhelds, Android phone or tablet plus external display, Windows multi-monitor, then macOS, iOS external display, Linux? [Android handheld + Windows multi-monitor, since Windows and Android are first.]
2. **Role set.** Control, Companion, GameTarget, Off, and is "Board/Wall/Mirror" a companion *content mode* or a role of its own? [Four roles; content modes inside Companion.]
3. **More than two displays.** Support one Companion only, or several? [One in v1; the model allows more.]
4. **Default primary per device class.** Smaller built-in panel on dual-screen handhelds (Argosy) or the top screen (NeoStation default)? On phone + TV, is the phone the controller with the TV as showcase (Argosy AUTO), or is it "couch mode" with the TV as the whole UI (Cocoon Always Dock)? On a PC, the OS primary monitor? [Smaller built-in = Control; phone + TV = ask once; PC = OS primary.]
5. **Profiles per display set** (Argosy, iiSU) or one global arrangement? [Per set.]
6. **Hot-plug behaviour.** Silent apply for known sets plus a non-blocking prompt for new ones, or always ask? What happens to a running game when its display disappears? [Prompt only for new sets; pause or end the session with save sync.]
7. **Swap controls.** Which button (hold Select like Argosy, Y like iiSU, X like Cocoon), plus a touch icon and a quick setting? Allowed anywhere or only on game views (RetroHrai)? Allowed during play when an embedded core can follow? [Hold Select + touch icon + quick setting; anywhere except text entry; yes for embedded cores.]
8. **Game launch defaults.** Which screen do games open on by default (Argosy: the showcase screen; NeoStation: same screen as the frontend)? Which scopes get overrides: game, platform, collection, emulator? Offer "Ask each time"? [Companion by default on handhelds, Control on PCs; game and platform overrides; "Ask" as a per-launch action.]
9. **Two-screen consoles.** For DS/3DS/Wii U, use the emulator's own dual-screen mode on Android, and for embedded cores offer Split across displays? Physical size matching? [Yes to both; size match only where panel sizes are known.]
10. **What the free screen shows during play.** Dashboard (Argosy), Now Playing (Cocoon, NeoStation), keep browsing (iiSU), widgets or freeze frame (RetroHrai), or dim/off? Which dashboard actions in v1 (save states, achievements via RomM/RA, manual, quit)? [Dashboard with Now Playing info and a dim timer; library browsing optional.]
11. **Companion content in v1.** Follow-focus only, or also Widget Board, Wall, Mirror? Which widgets (recently played, RomM stats, download queue, achievements, media controls, clock)? Native Android widgets? [Follow-focus + a small widget board; no native widgets in v1.]
12. **Element pins.** Can the user move the navigation menu, dock, notifications and hints to the companion screen (Argosy)? [Dock and notifications yes; menu later.]
13. **Docking modes.** Expose Automatic / Merge / Separate (Cocoon) per profile? [Yes.]
14. **Virtual companion on single-screen devices.** Split (Cocoon hero split), background (hero wallpaper), or a page/overlay (RetroHrai)? [Split + background in v1.]
15. **Desktop emulator placement.** Will we move external emulators' windows and write monitor options into emulator configs (RetroArch `video_monitor_index`), or only launch them and let them choose? [Move windows and set the options we know; document the rest.]
16. **Privileged helpers.** Accept an Android accessibility service (focus taps, Argosy), root paths (Thor live move, per-panel brightness), or macOS Accessibility permission? [No accessibility service or root on Android; macOS Accessibility only as an opt-in for window placement.]
17. **Android version floor for dual screen.** Android 10+ only (multi-resume, second Activity), or also the Presentation path for 9 and older (NeoStation keeps it)? [10+ only.]
18. **Onboarding.** A display step only when a second display is present (iiSU, Cocoon), with "Identify screens" numbering? [Yes.]
19. **Swap animation and motion.** One spring slide (Cocoon), styles (RetroHrai Slide/Fold/Dissolve/Off), reduced-motion respect. [One default + Off; respect reduced motion.]
20. **Per-display theming.** Separate wallpapers and theme assets per role (Cocoon, RetroHrai, iiSU)? [Yes, per role.]

---

## Appendix A: file index

Argosy (all under `A/` unless noted):

| File | What it holds |
|---|---|
| `.claude/skills/dual-screen/SKILL.md` (repo root) | Maintainers' design reference and laws |
| `.takt/facets/policies/argosy-dual-screen.md` (repo root) | Review policy |
| `DualScreenManager.kt` | State, roles, swap, hot-plug, companion lifecycle, focus, live move, session end |
| `domain/model/ScreenLayout.kt` | Roles, pins, per-set profiles, default layout, swap rule |
| `util/ScreenCatalog.kt` | Screen enumeration, stable keys, true panel size, second-screen choice |
| `util/DisplayAffinityHelper.kt` | Role → display mapping, launch targets, docked dark, DeX, app placement |
| `util/DisplayRoleResolver.kt`, `data/preferences/UserPreferencesRepository.kt:1379-1431` | Control Screen override, `EmulatorDisplayTarget` |
| `hardware/SecondaryHomeActivity.kt` | Companion activity: render gate, key and touch routing, keep-awake |
| `ArgosyActivity.kt:240-300, 395-450, 536-800` | Main activity: non-default display start, render gate, key forwarding |
| `hardware/FocusDirectorActivity.kt`, `hardware/FocusAccessibilityService.kt:302-318` | Moving the focused display |
| `hardware/ThorTaskMover.kt`, `hardware/GameWindowMover.kt` | Thor-only live task move |
| `hardware/AppScreenActivity.kt`, `hardware/CompanionGuardService.kt`, `hardware/ForeignAppPolicy.kt`, `hardware/DisplayBadgeOverlay.kt` | App-screen holder, FGS guard, foreign-app rule, screen numbering |
| `ui/dualscreen/PresentationSlot.kt`, `PresentationSlotContent.kt`, `RoleSwapInput.kt`, `dashboard/*` | Presentation content, swap gesture, in-game dashboard |
| `ui/screens/common/EmulatorLaunchTargetResolver.kt`, `data/local/dao/EmulatorConfigDao.kt:98-109` | Launch target cascade |
| `libretro/DualScreenOutput.kt`, `libretro/SecondScreenPresentation.kt`, `libretro/DualScreenMatchScale.kt`, `libretro/LibretroActivity.kt:1160-1190, 3925-4060` | Embedded DS/3DS split |
| `LRD/libretrodroid.cpp:1370-1496`, `LRD/secondaryoutput.h` | Native second-surface rendering |

NeoStation:

| File | What it holds |
|---|---|
| `N/plans/dual-screen-plan.md` (Spanish) | Feasibility study, competitor survey, phases, Thor facts |
| `N/android/CLAUDE.md` | Focus, swap, `SECONDARY_HOME`, session-end rules as implemented |
| `SS/*.kt`, `N/packages/sub_screen/lib/shared_state_manager.dart` | Plugin: engine group, Presentation, display handler, shared state |
| `NA/SecondaryDisplayActivity.kt` | Bottom-screen activity, `focusFlagsFor`, `BottomScreenEngine` |
| `NA/MainActivity.kt:125-260, 790-860, 1029-1330, 1700-1760` | Sub-screen start, hot-plug, launch display, session end, focus hand-back, swap, dock launch |
| `NA/EmulatorLauncher.kt:284-307` | Guarded launch on a display |
| `N/lib/models/secondary_display_state.dart` | The ~50-field shared state |
| `N/lib/services/launch_display_service.dart` | Per-system and per-game launch screen |
| `N/lib/screens/secondary_screen/` | Secondary UI |

Public pages used: https://cocoon-shell.com/wiki/dual-screen, https://cocoon-shell.com/wiki/single-screen, https://cocoon-shell.com/wiki/game-sessions-and-now-playing, https://cocoon-shell.com/wiki/getting-started, https://cocoon-shell.com/news/cocoon-3-1, https://cocoon-shell.com/news/cocoon-3-12, https://iisu.network/news/iisu-alpha-0-0-7-a-fresh-new-look, https://iisu.network/news/iisu-alpha-0-0-7-4-mizu-and-media, https://github.com/retrohrai/Releases/releases (pages 1–3), https://github.com/retrohrai/Releases/releases/tag/v0.4.0, https://github.com/retrohrai/Releases/releases/tag/v0.4.1.
