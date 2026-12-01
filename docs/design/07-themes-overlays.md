# 7. Themes and overlays

Two owner decisions shape this document:
- **Themes** change the look plus layout *parameters*, and can be mixed and matched. Themes do not define free-form layouts.
- **Cover overlays** use a **layered editor** that goes beyond RetroHrai's frame-plus-mask model.

Both formats are RommDeck's own. Cocoon's theme packs and RetroHrai's overlays informed them (see `docs/research/cocoon.md` §6 and `docs/research/retrohrai.md` §2–3), but neither format is copied. Packs are **data only**: they cannot run code.

## 7.1 Theme packs

A theme is a folder, or a `.rdtheme` zip of that folder:

```
aurora/
  theme.json
  preview.webp
  fonts/                       OFL or similarly licensed font files
  wallpapers/                  control.webp, companion.mp4 (image, animated image or video)
  sounds/                      navigate.ogg, select.ogg, …  (names in §7.2)
  music/                       tracks for a playlist or a time-of-day schedule
  platforms/<romm-slug>/       icon.png, logo.png or .svg, hero.webp
  overlays/                    an overlay pack (§7.4), optional
```

`theme.json` (abridged):

```json
{
  "schema": 1,
  "id": "dev.example.aurora",
  "name": "Aurora",
  "version": "1.2.0",
  "author": "Example Author",
  "license": "CC-BY-4.0",
  "provides": ["look", "wallpapers", "sounds", "music", "platform_art", "overlays", "layout"],
  "look": {
    "modes": {
      "light": {
        "colors": { "background": "#F4F5F9", "surface": "#FFFFFF", "on_surface": "#16171C",
                    "accent": ["#4C7DFF", "#28C8D8"], "on_accent": "#FFFFFF" },
        "glass": { "tint": "#FFFFFFB3", "rim": "#FFFFFF99" }
      },
      "dark": {
        "colors": { "background": "#0E1016", "surface": "#1A1D26", "on_surface": "#ECEEF4",
                    "accent": ["#5B8CFF", "#2ED3E0"], "on_accent": "#0B1020" },
        "glass": { "tint": "#1A1D26B3", "rim": "#FFFFFF24" }
      }
    },
    "surface": { "material": "glass", "blur": 24, "refraction": 0.5, "rim_width": 1, "radius": 20, "pill_radius": 999 },
    "focus": { "style": "ring", "width": 3, "gap": 2, "glow": 16, "scale": 1.08 },
    "typography": {
      "display": { "family": "Display", "weights": [600], "use_weight": 600 },
      "body": { "family": "Body", "weights": [400, 700] },
      "scale": 1.0
    },
    "motion": { "preset": "snappy" }
  },
  "wallpapers": { "control": "wallpapers/control.webp", "companion": "wallpapers/companion.mp4" },
  "sounds": { "navigate": "sounds/navigate.ogg", "launch": "sounds/launch.ogg" },
  "music": { "mode": "playlist", "tracks": ["music/one.ogg", "music/two.ogg"], "shuffle": true },
  "platform_art": { "folder": "platforms/", "folder_colors": { "snes": ["#7A5CFF", "#B49CFF"] } },
  "layout": {
    "home": { "rows": { "handheld": 3, "tablet": 4, "desktop": 4, "tv": 4 }, "tile_shape": "squircle", "hero": "background" },
    "library": { "platforms": "grid", "games": "carousel" },
    "hints": "contextual"
  }
}
```

Every field except `schema`, `id` and `name` is optional. Anything left out keeps the user's current value or RommDeck's default.

## 7.2 Design tokens

Colours are `#RRGGBB` or `#RRGGBBAA`; gradients are lists of colours at 135°; sizes are logical pixels (dp).

| Group | Tokens |
|---|---|
| Colours (per mode, `modes.<mode>.colors`) | `background`, `surface`, `surface_variant`, `on_surface`, `on_surface_muted`, `accent` (gradient), `on_accent` (text and icons on accent fills), `focus` (gradient), `focus_glow`, `success`, `warning`, `error`, `divider`, `shadow`, `scrim`, `tile_background`, `tile_border` |
| Derived colours (a theme may set them; otherwise RommDeck derives them from the theme's own) | `wallpaper` (the background tinted slightly towards the accent), `wallpaper_glows` (faint accent), `surface_strong` (the glass tint at 92%, for dialogs), `on_surface_faint` (muted text 40% of the way to the background), `favorite` (`error`), `info` (the accent's first colour), `on_art` and `art_scrim` (text and its shade on game art) |
| Glass (per mode, `modes.<mode>.glass`) | `tint` (the glass fill; its alpha is the tint's opacity), `rim` (the rim highlight colour) |
| Surface material | `material` (solid or glass), `blur` (backdrop sigma), `refraction` (0–1), `rim_width`, `radius` (panels and dialogs), `pill_radius` (chips and the tab bar; 999 is fully round), `glass_on_tiles`. RommDeck's own: `tint_mix`, `sheen`, `solid_opacity` (solid panels in performance mode), `elevation` |
| Radii | `xs`, `sm`, `md`, `lg`, `xl`; a theme that leaves them out gets proportions of its panel `radius` |
| Focus | `style` (ring, corners, glow), `width`, `gap` (between the item and the ring), `glow` (blur radius, coloured `focus_glow`), `scale` |
| Typography | `display` and `body` (and optionally `mono`): `{ family, weights, use_weight }`; `scale`. Display and headline styles use the display family, the rest the body family. RommDeck's own: the weight per style group and the type ramp |
| Icons | `set` (tabler, lucide, phosphor, …), `style`, `stroke`, and the npm `package`, `version` and `license` it comes from |
| Motion | `preset` (snappy, gentle, calm) plus optional overrides of the [05](05-ui.md#58-motion) tokens |
| Sounds (event names) | `navigate`, `select`, `back`, `tab`, `folder_open`, `folder_close`, `launch`, `error`, `notification`, `swap`, `download_done`, `sync_done`, `conflict`, `edit_pickup`, `edit_place`, `toggle` |
| Layout parameters | Home rows per size class, `tile_shape` (squircle with continuous corners; rounded, square with circular ones; circle), `tile_corner` (the corner radius as a fraction of one grid cell's side), `tile_corner_fallback_circular` (for renderers without continuous corners), `tile_border_width`, `folder_colors` (smart-folder gradients by key), hero style (background, split, none), the default library layout per page, carousel focus scale, tab bar position (bottom or top), button hints (always, contextual, off) |

- **Built-in themes ship as data from Milestone 2.** The 13 looks the owner chose ([looks/](looks/README.md), Frost the default) are embedded in `rd-theme` as these files, unchanged (`core/crates/rd-theme/themes/builtin/`, checked against `docs/design/looks/` by a test), and laid over RommDeck's defaults (`themes/defaults.json`) like any theme. Adding a look is adding a file.
- **Fonts** are SIL OFL families, bundled unmodified with their licences and loaded only for the active look (`themes/fonts.json` lists them). A family RommDeck does not bundle draws with the platform's font, so a look can arrive before its fonts.
- **Sounds.** RommDeck's defaults name its own sound for every event (`themes/defaults.json`: `<event>.wav`, in `app/assets/sounds/`). They are synthesised by `app/tool/sounds/make_sounds.py` from sine partials, filtered noise and envelopes (glassy taps and chimes, soft swishes, a spring for pick-up and put-down), 48 kHz mono, 35–650 ms, peaking between −22 and −11 dBFS, and are dedicated to the public domain (CC0 1.0, see `NOTICE.md`). A theme may name other files, or none (silence) for an event; a theme pack's files come from its own folder (M5). The UI's sound service (`app/lib/sound/`) is the one place that plays them:
  - *When:* `navigate` when focus moves; `select` on confirm or when a menu or panel opens; `back` when back closes something; `tab` when the tab changes; `folder_open`/`folder_close` when a platform, collection or smart folder opens or closes; `launch` when a game starts; `error` and `notification` for notices by level; `conflict` when a conflict waits; `download_done` when a download finishes; `sync_done` when a sync ends with everything synced; `edit_pickup`/`edit_place` for Home's edit mode and the download queue; `toggle` for switches, chips and segmented choices. `swap` waits for screen swap (M3).
  - *One sound per input:* a widget's own sound (a folder, a toggle) wins over the navigation's generic confirm or back made by the same press; `navigate` plays at most every 90 ms, so a held d-pad (repeating every 60 ms) clicks about every other step; the same sound reported twice within 40 ms plays once.
  - *Off* until the user turns sounds on (05 §5.5), and silent while a game runs.
- **Icons** are one vocabulary of interface icons, drawn from each look's set and style as SVG (only the active look's files load); an icon a set lacks comes from Tabler, the default look's set. A two-tone style (Phosphor duotone) draws its soft layer under the glyph: in the look's accent at half strength when the icon is in a text colour, otherwise (a status colour, text on the accent) in the icon's own colour at the set's soft opacity, so a status keeps its meaning.

## 7.3 Mixing and precedence

- **The parts users can mix:** *look* (colours, surfaces, focus, typography, motion), *wallpapers*, *sounds*, *music*, *platform art*, *overlays* and *layout*.
- **Picking a theme:** the user picks a **base theme**, then may take any part from another installed theme. For example: Aurora's look, Retro's sounds, and a cartridge overlay pack.
- **Precedence**, highest first:
  1. The user's own files (a custom wallpaper or a per-platform icon).
  2. Parts picked from specific themes.
  3. The base theme.
  4. RommDeck's defaults.
- **Live preview:** the Appearance page shows a live preview of Home on every connected screen. Selecting an element in the preview jumps to the setting that controls it (Cocoon has this in its 3.12 release).
- **Validation** happens in `rd-theme` on import:
  - Unknown keys and missing files produce warnings, and the rest of the theme still loads.
  - Oversized media is flagged.
  - A theme must declare a licence, and its credits are shown.

## 7.4 Overlay presets

An overlay preset turns a game's art into a physical-looking object: a cartridge, a disc, a case or a framed card. The preset is a **stack of layers** on a fixed canvas.

```json
{
  "schema": 1,
  "id": "handheld-cart",
  "name": "Handheld cartridge",
  "canvas": { "w": 600, "h": 680 },
  "shape": { "mask": "handheld-cart/shape.png" },
  "layers": [
    { "type": "cover", "art": "cover", "rect": [60, 140, 480, 400], "fit": "cover", "mask": "handheld-cart/label.png" },
    { "type": "image", "src": "handheld-cart/shell.png", "rect": "canvas" },
    { "type": "text", "bind": "title", "rect": [70, 560, 460, 40], "font": "theme:display", "size": 28,
      "color": "#1B1B1F", "align": "center", "max_lines": 1, "overflow": "shrink" },
    { "type": "gloss", "rect": "canvas", "mask": "shape", "angle": 30, "strength": 0.25 },
    { "type": "shadow", "of": "shape", "offset": [0, 10], "blur": 28, "color": "#0000004D" }
  ],
  "motion": { "tilt": "default", "spin": null }
}
```

**Layer types:**

| Type | What it draws |
|---|---|
| `cover` | The game's art. `art` picks which: cover, physical (disc or cart scan), 3D box, screenshot, fanart or logo, with fallbacks. `fit` is cover, contain or letterbox. Optional crop and alignment. |
| `image` | A PNG or SVG from the pack: a frame, sticker, badge or texture |
| `text` | Bound text: `title`, `platform`, `year`, `region`, `publisher`, `developer` or custom text. Font, size, colour, alignment, maximum lines, overflow (shrink or ellipsis), optional rotation. |
| `shape` | A rectangle, rounded rectangle or ellipse with a solid or gradient fill |
| `gloss` | A procedural highlight (linear or radial) with angle and strength |
| `shadow` | A drop shadow of the preset's shape or of a layer |
| `reflection` | A fading mirror image below the object |
| `tint` | A colour applied over the layers below it, with a blend mode |
| `group` | Layers combined with a shared mask, opacity or blend mode |

- **Properties common to every layer:**
  - `rect` (canvas units, or `"canvas"`), `anchor`, `rotation` and `opacity`;
  - `blend`: normal, multiply, screen, overlay, add or soft light;
  - `mask`: an image or `"shape"`;
  - `visible_when`: always, focused, unfocused, installed, not installed or favourite.

  Layers draw in array order.
- **Motion:** `tilt` (none, default or strong), and `spin` (`{ "layer": 0, "rpm": 7, "when": "focused" }`). Spin turns the cover layer under a fixed frame, like a disc in a case window.
- **The card's box comes from the preset, not from the art.** The canvas aspect sizes the grid cell, so cartridges, discs and cases keep their real proportions side by side. `shape` defines the outline, focus ring, shadow and touch area. RetroHrai had both problems: issue #79 (cards sized by cover art) and #83 (outlines tracing the overlay's pixels).
- **Assignment:**
  - A pack's `assignments.json` maps RomM platform slugs to preset ids.
  - The user can override the preset per platform, then per game.
  - Overrides are stored in synced settings ([03](03-save-sync.md#317-app-settings-themes-and-layouts)).
- **Import helper:** a simple frame-plus-mask pair, such as those made for other frontends, can be turned into a three-layer preset (cover, mask, frame). The imported art stays under its author's licence.

## 7.5 Rendering and caching

- `rd-theme` validates presets and resolves their assets. Flutter renders them with `Canvas` layers, using `saveLayer` for masks and blend modes.
- **Grid tiles use cached images.** RommDeck renders each (preset, game art, size, theme) combination once off-screen and caches it in memory and on disk. Only the **focused** card renders live, for tilt, spin and animated gloss. A grid full of layered overlays therefore costs the same as plain covers.
- Editing a preset, or new art arriving, invalidates only the affected cache entries.

## 7.6 The overlay editor

Planned for Milestone 5.
- **Live preview** on real games from the library for the chosen platform, on every connected screen.
- **Layer list:** add, remove, reorder, show or hide, group.
- **Properties panel** for the selected layer.
- **Works with any input:**
  - *Controller:* D-pad to nudge, triggers to scale, shoulders to rotate, a modifier for fine steps.
  - *Touch:* drag, pinch, rotate.
  - *Mouse and keyboard:* drag handles, arrow keys.
- **Helpers:** snapping guides, import of PNG or SVG files, mask painting from an image's alpha, undo and redo.
- **Saving:** save as a preset, duplicate one, export a pack (`.rdoverlay` zip), and apply to a platform or to one game.

## 7.7 Distribution and sharing

- **v1:** import and export `.rdtheme` and `.rdoverlay` files, from a file or a URL. Themes and overlays the user creates sync to their other devices (see [03](03-save-sync.md#317-app-settings-themes-and-layouts)).
- **Later:** community repositories, described by a simple index (`repo-index.json` listing name, version, preview, download URL, size and SHA-256), which the app can browse and install from. A hosted theme store with accounts and moderation is out of scope (proposal P9).
