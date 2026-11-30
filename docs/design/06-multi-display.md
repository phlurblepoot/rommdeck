# 6. Multiple displays

RommDeck treats every screen as a **surface with a role**, on every OS. The user decides what each screen shows and which one is primary. v1 covers:
- dual-screen Android handhelds (AYN Thor, AYANEO Pocket DS, Anbernic RG DS and similar);
- Android phones and tablets with a TV or monitor;
- Windows, macOS and Linux with two or more monitors.

The model is distilled from how Argosy, NeoStation, Cocoon, iiSU and RetroHrai handle dual screens. Argosy's September 2026 role redesign is its backbone. None of the five supports multiple monitors on a desktop, so that part rests on platform knowledge rather than prior art. References: `docs/research/dual-screen.md` (feature matrix and evidence) and `docs/research/rust-stack.md` §4.6 and §10.

## 6.1 The model

**Display.** Each display has:
- a **stable key**: Android's unique display id; on Windows the monitor device path (EDID-based) from `QueryDisplayConfig`; on macOS the display UUID; on Linux the output name. Indexes and handles change between connections, so they are never stored.
- a **kind**: built-in, external or virtual. Virtual displays and displays created by emulators are ignored.
- a **number** (1…N) for the "Identify screens" overlay.
- its **measurements**: size, scale, refresh rate, orientation, whether it has touch, physical size when known, and position.

**Roles.** The role decides both what a surface draws and where its input goes:

| Role | Draws | Input |
|---|---|---|
| **Control** | The full interactive app: the shell, pages and menus | Holds controller focus; touch and mouse work too |
| **Companion** | Content about what Control is doing, in a content mode (below) | Touch and mouse only; never takes the controller unless sent there |
| **GameTarget** | Nothing of RommDeck's (a quiet backdrop) until a game opens there | None |
| **Off** | Nothing; the display is left to the OS | None |

- Exactly one display holds **Control**; that is the primary screen.
- v1 allows one **Companion**. The model allows more later, because companion content is just another view of the same state.

**Companion content modes:**
- **Follow** (default) describes what Control has focused: the game's hero art and info, a platform showcase, a collection mosaic, a settings preview or search results.
- **Board** is a widget board: recently played, downloads, sync status, clock, RomM stats, and later achievements and music.
- **Wallpaper** shows art only.
- *Later:* **Wall** (a free layout) and **Mirror** (a zoomed view of another screen).

**Pins.** In v1 the dock and notifications can be pinned to the Companion screen. The navigation menu follows later.

**Display profiles.**
- A profile is the role assignment for one *set* of connected displays, keyed by the sorted display keys. Plug in a TV and you get that combination's profile; unplug it and the previous one comes back.
- Profiles describe hardware, so they stay on the device and are never synced.
- An unknown set gets computed defaults (§6.7) and a non-blocking card: "New screen setup. Set up / Keep".

**Swap.** Swapping trades Control and Companion between their two displays. GameTarget and Off displays do not move. The result is written to the current profile.

**Docking.** Each profile has a merge mode:
- **Separate**: dual screen.
- **Merge**: one single-screen layout on one display, with the others Off.
- **Auto**, which merges when the device's built-in panels are dark beside an external display, or when the OS is in a desktop mode such as Samsung DeX.

**Virtual companion.** With one display, Companion content still appears, as the Home **background** (the default) or as an optional **split** area.

### Stored shape (illustrative)

```json
{
  "profiles": {
    "android:4619827259835644672|android:4619827551948147201": {
      "roles": { "android:4619827551948147201": "control", "android:4619827259835644672": "companion" },
      "companion_mode": "follow",
      "merge": "separate",
      "pins": { "dock": "control", "notifications": "companion" },
      "during_play": { "control": "dashboard", "companion": "now_playing" },
      "dim_after_s": 120
    }
  },
  "launch_defaults": { "games": "companion", "apps": "auto" },
  "launch_rules": [
    { "scope": "platform", "id": "nds", "target": "companion" },
    { "scope": "game", "id": "romm:12345", "target": "control" }
  ]
}
```

Launch rules refer to **roles**, not displays, so they survive swaps and other screen setups. Unlike profiles, launch rules sync with settings.

## 6.2 Launch targets

A game opens on `Auto`, `Control`, `Companion`, `GameTarget`, a specific display, or `Ask`. RommDeck resolves it in this order, and the first answer wins:
1. The choice made for this launch (Options → "Play on…").
2. What the emulator requires. An emulator that draws both screens needs its specific first display (§6.6).
3. The game's rule.
4. The platform's rule.
5. The emulator's rule.
6. The global default.

Displays that are Off or no longer connected are skipped. The last fallback is the Control display.

## 6.3 During play

- While a game runs, each other screen shows what its role and profile say:
  - **Control** (when the game is elsewhere): a **Dashboard** with the game, session time, play time today, achievements (later), the manual (later), and *Quit game*. Alternatively, *keep browsing* lets you use the library without leaving the game.
  - **Companion**: **Now Playing** (art, logo, session info), the **Board**, **Dim**, or **Off**.
- A dim timer (2 minutes by default) protects OLED panels.
- **RommDeck's windows never take the controller from the game** (§6.5).
- **Swap during play** is offered only when the game can follow. That means embedded cores later, or when only RommDeck's own windows change. Otherwise it is disabled with a hint.
- When the session ends, every screen returns to its pre-launch view.

## 6.4 Implementation

```mermaid
flowchart LR
  OS["OS display events"] --> REG["rd-display:<br/>registry → profile →<br/>roles → desired surfaces"]
  REG --> SM["Surface manager<br/>(Kotlin / desktop runner)"]
  SM -->|create / close windows| S1["Surface: display 1"]
  SM -->|create / close windows| S2["Surface: display 2"]
  REG -->|surface_assignment stream| S1
  REG -->|surface_assignment stream| S2
```

- **`rd-display` is pure Rust logic.** From the reported displays it computes the profile, the roles, and a **desired surface list**: display key, role, content mode, wallpaper and size class. A small per-OS **surface manager** makes reality match: it creates a window where one is needed and closes the rest.
- **Every surface runs the same Flutter app** with its own surface id. Each one subscribes to its `surface_assignment` stream and renders the shell for its role: the Control shell, the Companion shell, or the GameTarget backdrop.
  - **A swap or role change is therefore a state change.** Both surfaces animate into their new role; no window or engine moves between displays. NeoStation swaps Flutter engines between its two views; RommDeck does not need to.
- **Android:**
  - The main activity starts on the default display.
  - A `SecondaryDisplayActivity` is launched onto any other display that needs a surface, using `setLaunchDisplayId`. It runs its own Flutter engine, created from a `FlutterEngineGroup` in the same process, so it shares resources.
  - Android 10's multi-resume (`android.allow_multiple_resumed_activities`) keeps both activities live.
  - A `DisplayManager` listener reports connect and disconnect to Rust.
  - In home-screen-replacement mode, a `SECONDARY_HOME` alias makes RommDeck the launcher on the second display too.
  - Roles are independent of activities: if the user makes the second display Control, the main activity simply renders the Companion role.
- **Desktop (proposal P12):**
  - One borderless window per assigned monitor, sized to the monitor's rectangle. Each window has its own Flutter engine (the `desktop_multi_window` approach) until Flutter's official multi-window API is stable; it is experimental and main-channel only as of November 2026.
  - **Windows:** per-monitor DPI awareness v2; Companion and GameTarget windows are non-activating (`WS_EX_NOACTIVATE`); monitor hot-plug arrives as `WM_DISPLAYCHANGE`.
  - **macOS:** one borderless window per screen, using "simple fullscreen" presentation rather than native fullscreen Spaces, so it works whatever the "Displays have separate Spaces" setting. Changes arrive as screen-parameter notifications.
  - **Linux:** X11 can place windows. Wayland can only make a window fullscreen on a chosen output.
  - A **Windowed** setting lets the Control surface be an ordinary window on desktop, with Companion optional.
- **iOS (later):** a Swift scene delegate registers the external-display scene accessory (iOS 27+) and hosts a second engine. It is non-interactive and fits Companion or GameTarget for embedded cores.
- **Frame pacing:** each engine has its own raster thread, so each display runs at its own refresh rate (for example the Thor's 120 Hz top panel and 60 Hz bottom panel).
- **Memory:** each extra engine costs memory. `FlutterEngineGroup` shares what it can on Android; desktop is measured in Milestone 3.

## 6.5 Input routing

- **Gamepad.** Gamepad input goes through the Rust hub (see [05](05-ui.md#56-input-and-focus)), which delivers navigation events **only to the Control surface**, whichever window the OS gave the event to.
- **Touch and mouse** work on any surface. After a touch on a Companion screen, the controller returns to Control:
  - *Desktop:* Companion windows never activate.
  - *Android:* RommDeck re-focuses the Control activity after touch-up. It does not use an accessibility service (NeoStation removed its own after Play Protect warnings).
- **"Send controller here"** on a Companion screen temporarily makes it interactive, for example to edit its board. In effect it is a temporary swap.
- **During play** the controller belongs to the game:
  - On every OS, the Rust hub is suspended from the session's start to its end ([05 §5.6](05-ui.md#56-input-and-focus)). Desktop pads are read in the background, so without this the game's input would also drive RommDeck's menus behind the game. No button or combination is kept for RommDeck during play. Touch, mouse and keyboard on RommDeck's own windows still work, for example for *Quit game* or *keep browsing* on the Dashboard.
  - Android: secondary activities are made non-focusable while a game runs.
  - Windows: non-activating windows.
  - macOS: non-activating panels.

  If the OS moves focus anyway, RommDeck shows "Tap the game's screen to continue" (NeoStation's approach).
- **Text entry:** the keyboard appears on the display that holds the text field.
- **Awake:** all displays stay awake while the user is active on any of them.

## 6.6 Games that use two screens

- **Emulators that draw both screens themselves** are marked in the catalog (`draws_both_screens`). This covers DS, 3DS and Wii U emulators in their multi-window or secondary-display modes:
  - *Desktop:* melonDS 1.0, Azahar, Cemu.
  - *Android:* Azahar, plus forks of melonDS and Cemu.

  For these, RommDeck:
  1. starts the emulator on its required first display (a device table records quirks; for example, Azahar on the Thor has been reported to need starting from the top screen);
  2. sets the other display to GameTarget for the session, so RommDeck's surface there steps aside;
  3. on desktop, writes the emulator's separate-window layout where its config allows.
- **Embedded cores (later)** will use Argosy's approach:
  - one console frame rendered into two outputs with different crop rectangles;
  - touches on the second display mapped back into game coordinates;
  - optional matching of the two screens' physical sizes.

## 6.7 Defaults

| Setup | Control | Companion | Games open on | Notes |
|---|---|---|---|---|
| Dual-screen handheld (two built-in panels) | The smaller (touch) panel | The larger panel | Companion | Follow mode. During play: Dashboard on Control, dimmed after 2 minutes. On the **AYN Thor** (the primary test device): Control is the bottom 3.92" 1240×1080 touch panel, and Companion is the top 6" 1080p 120 Hz panel, where games open. |
| Phone or handheld + TV | Asked once | Asked once | Asked once | Two choices: "TV for games, device as controller UI" (Control = device, TV = Companion and game screen), or "Couch mode" (merge onto the TV) |
| PC or Mac with 2+ monitors | The OS primary monitor | The next monitor | Control | Further monitors are Off |
| Single display | (only display) | Virtual: the Home background | Control | Split view optional |

- **Swapping:** hold Select for 600 ms, the swap icon on each screen, or Quick Settings. Allowed everywhere except during text entry.
- **Swap animation:** one spring slide, with an Off option. Reduced motion uses a crossfade.
- **Hot-plug:**
  - A known set is applied silently.
  - A new set gets defaults and the non-blocking card.
  - If the Control display disappears, the best remaining display is promoted, so RommDeck always has a controllable screen.
  - If a running game's display disappears, the external emulator decides what happens to the game. RommDeck syncs as usual when the session ends.

## 6.8 Per-OS limits

| Topic | Android | Windows | macOS | Linux | iOS (later) |
|---|---|---|---|---|---|
| Our second surface | A second activity on the display | A borderless window per monitor | A borderless window per screen | X11: placed window. Wayland: fullscreen on an output | The external scene, non-interactive |
| Put an emulator on a display | `setLaunchDisplayId` | Emulator option, or move its window | Emulator option, or move its window with Accessibility permission (opt-in) | X11: move it. Wayland: emulator option only | Embedded only |
| Move a running external game | No | Yes (windowed or borderless) | With Accessibility permission | X11 only | n/a |
| Session end on another display | Our activity there regains focus | Process exit | Process exit | Process exit | In-process |

## 6.9 Test matrix

- A dual-screen Android handheld: the AYN Thor.
- A single-screen Android handheld with a USB-C TV connection.
- An Android phone with an external display, including Android 16's desktop mode.
- Windows with two monitors at different refresh rates and DPI scales.
- A Mac with an external display, with "Displays have separate Spaces" both on and off.
- Linux X11 and one Wayland compositor (best effort).
