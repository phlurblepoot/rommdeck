#!/usr/bin/env python3
"""Extracts RommDeck's interface icons from the icon sets' npm packages.

RommDeck uses a small, fixed vocabulary of interface icons (VOCABULARY). Each
look names an icon set (its `look.icons` token); for each set this script
takes the package from npm, copies the SVG of every vocabulary icon the set
maps (SETS) into app/assets/icons/<set>/<icon>.svg with the set's licence,
and writes app/lib/theme/rd_icons.dart: the vocabulary enum and which icons
each set has. An icon a set does not map falls back to Tabler, the default
look's set; app/test/icons_test.dart lists those fallbacks.

Usage (from the repository root, with network access to registry.npmjs.org):

    python3 -I app/tool/icons/extract_icons.py

Adding a set: add its package and a glyph for each vocabulary icon to SETS,
run this script, and update the fallback list in the test.
"""

import io
import json
import re
import sys
import tarfile
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
ASSETS = ROOT / "app" / "assets" / "icons"
DART = ROOT / "app" / "lib" / "theme" / "rd_icons.dart"

# The vocabulary: (name, what it means). Widgets use these names; a set maps
# each to one of its glyphs.
VOCABULARY = [
    ("home", "The Home tab"),
    ("library", "The Library tab, game collections"),
    ("downloads", "The Downloads tab"),
    ("settings", "The Settings tab"),
    ("search", "Search"),
    ("searchOff", "No search results"),
    ("sync", "Syncing, sync now"),
    ("synced", "Saves are in sync"),
    ("syncProblem", "A sync problem or conflict"),
    ("syncOff", "Sync is off"),
    ("cloud", "On the server, not downloaded"),
    ("cloudOff", "Offline"),
    ("cloudDownload", "Download from the server"),
    ("download", "Download"),
    ("upload", "Upload"),
    ("installed", "Installed on this device"),
    ("check", "Done, chosen"),
    ("checkCircle", "Success"),
    ("heart", "A favourite (filled)"),
    ("heartOutline", "Not a favourite"),
    ("heartBroken", "Remove from favourites"),
    ("gamepad", "A game, a controller"),
    ("noEmulator", "No emulator for a game"),
    ("folder", "A folder"),
    ("folderOpen", "Choose a folder"),
    ("folderAdd", "Add a folder"),
    ("clock", "The time, recently"),
    ("timer", "Play time"),
    ("timerOff", "No play time"),
    ("hourglass", "Waiting"),
    ("history", "History, recently played"),
    ("calendar", "A date"),
    ("bell", "Notifications"),
    ("battery", "Battery"),
    ("batteryLow", "Battery low"),
    ("batteryCharging", "Battery charging"),
    ("wifi", "Online"),
    ("wifiOff", "No network"),
    ("play", "Play (filled)"),
    ("playCircle", "Continue playing"),
    ("pause", "Pause"),
    ("options", "More options"),
    ("back", "Back"),
    ("forward", "Next, continue"),
    ("close", "Close, off"),
    ("info", "Information"),
    ("infoFilled", "An information notice"),
    ("error", "An error"),
    ("errorFilled", "An error notice"),
    ("warning", "A warning"),
    ("warningFilled", "A warning notice"),
    ("save", "A save file"),
    ("light", "Light mode"),
    ("dark", "Dark mode"),
    ("autoMode", "Follow the system"),
    ("grid", "Grid layout"),
    ("list", "List layout"),
    ("apps", "Apps, platforms"),
    ("tune", "Adjust, quick settings"),
    ("logout", "Sign out"),
    ("key", "A token, a key"),
    ("server", "The server"),
    ("delete", "Delete"),
    ("bug", "Diagnostics"),
    ("tag", "A version"),
    ("sort", "Sort"),
    ("sdCard", "Storage"),
    ("science", "Demo mode"),
    ("remove", "Remove"),
    ("radioOn", "The current one"),
    ("pin", "Pin"),
    ("user", "The user"),
    ("cpu", "An emulator core"),
    ("link", "A link"),
    ("help", "Help, a question"),
    ("licence", "A licence"),
    ("filter", "Filter"),
    ("devices", "Devices, follow the device"),
    ("split", "Keep both"),
    ("tool", "Build, tools"),
    ("ban", "Not allowed"),
    ("sparkles", "Automatic, new"),
    ("palette", "A theme"),
    ("speed", "Speed, performance"),
    ("accessibility", "Accessibility"),
    ("bolt", "Performance mode on"),
    ("keyboard", "Keyboard"),
    ("layers", "Glass, layers"),
    ("drop", "A colour"),
    ("refresh", "Reload"),
]

# Per set: the npm package (the version the looks name), the licence file,
# the stroke width to draw stroked glyphs with, and a glyph for each
# vocabulary icon ("outline/home": the file under the package's icon folder).
SETS = {
    "tabler": {
        "package": "@tabler/icons",
        "version": "3.52.0",
        "licence": "MIT",
        "folder": "icons",
        "stroke": 1.5,
        "glyphs": {
            "home": "outline/home",
            "library": "outline/books",
            "downloads": "outline/download",
            "settings": "outline/settings",
            "search": "outline/search",
            "searchOff": "outline/search-off",
            "sync": "outline/refresh",
            "synced": "outline/cloud-check",
            "syncProblem": "outline/refresh-alert",
            "syncOff": "outline/refresh-off",
            "cloud": "outline/cloud",
            "cloudOff": "outline/cloud-off",
            "cloudDownload": "outline/cloud-download",
            "download": "outline/download",
            "upload": "outline/upload",
            "installed": "outline/circle-check",
            "check": "outline/check",
            "checkCircle": "filled/circle-check",
            "heart": "filled/heart",
            "heartOutline": "outline/heart",
            "heartBroken": "outline/heart-broken",
            "gamepad": "outline/device-gamepad-2",
            "noEmulator": "outline/plug-off",
            "folder": "outline/folder",
            "folderOpen": "outline/folder-open",
            "folderAdd": "outline/folder-plus",
            "clock": "outline/clock",
            "timer": "outline/clock-hour-4",
            "timerOff": "outline/clock-off",
            "hourglass": "outline/hourglass-high",
            "history": "outline/history",
            "calendar": "outline/calendar-event",
            "bell": "outline/bell",
            "battery": "outline/battery-3",
            "batteryLow": "outline/battery-1",
            "batteryCharging": "outline/battery-charging",
            "wifi": "outline/wifi",
            "wifiOff": "outline/wifi-off",
            "play": "filled/player-play",
            "playCircle": "outline/player-play",
            "pause": "outline/player-pause",
            "options": "outline/dots",
            "back": "outline/arrow-left",
            "forward": "outline/arrow-right",
            "close": "outline/x",
            "info": "outline/info-circle",
            "infoFilled": "filled/info-circle",
            "error": "outline/alert-circle",
            "errorFilled": "filled/alert-circle",
            "warning": "outline/alert-triangle",
            "warningFilled": "filled/alert-triangle",
            "save": "outline/device-floppy",
            "light": "outline/sun",
            "dark": "outline/moon",
            "autoMode": "outline/brightness-half",
            "grid": "outline/layout-grid",
            "list": "outline/list",
            "apps": "outline/apps",
            "tune": "outline/adjustments-horizontal",
            "logout": "outline/logout",
            "key": "outline/key",
            "server": "outline/server",
            "delete": "outline/trash",
            "bug": "outline/bug",
            "tag": "outline/tag",
            "sort": "outline/arrows-sort",
            "sdCard": "outline/device-sd-card",
            "science": "outline/flask",
            "remove": "outline/circle-minus",
            "radioOn": "outline/circle-dot",
            "pin": "outline/pin",
            "user": "outline/user",
            "cpu": "outline/cpu",
            "link": "outline/link",
            "help": "outline/help-circle",
            "licence": "outline/gavel",
            "filter": "outline/filter",
            "devices": "outline/devices",
            "split": "outline/arrows-split",
            "tool": "outline/tool",
            "ban": "outline/ban",
            "sparkles": "outline/sparkles",
            "palette": "outline/palette",
            "speed": "outline/gauge",
            "accessibility": "outline/accessible",
            "bolt": "outline/bolt",
            "keyboard": "outline/keyboard",
            "layers": "outline/stack-2",
            "drop": "outline/droplet",
            "refresh": "outline/reload",
        },
    },
    # TODO(M2): the other looks' sets. Until they are here, their looks draw
    # Tabler glyphs. Packages and versions as the looks name them:
    #   lucide        lucide-static 1.73.0 (ISC)          daybreak
    #   phosphor      @phosphor-icons/core (MIT)          sherbet, beacon
    #   iconoir       iconoir (MIT)                       folio
    #   remix         remixicon (Apache-2.0)              marquee, gumball
    #   pixelarticons pixelarticons (MIT)                 amber
    #   ionicons      ionicons (MIT)                      moss
    #   bootstrap     bootstrap-icons (MIT)               afterglow
    #   mingcute      mingcute_icon (Apache-2.0)          lagoon, mochi
    #   carbon        @carbon/icons (Apache-2.0)          graphite
}

FIRST_CODE_POINT = 0xF0000


def fetch(package, version):
    meta_url = f"https://registry.npmjs.org/{package}/{version}"
    with urllib.request.urlopen(meta_url, timeout=60) as r:
        tarball = json.load(r)["dist"]["tarball"]
    with urllib.request.urlopen(tarball, timeout=300) as r:
        return tarfile.open(fileobj=io.BytesIO(r.read()), mode="r:gz")


def read(tar, path):
    member = tar.getmember(f"package/{path}")
    return tar.extractfile(member).read().decode("utf-8")


def tidy(svg, stroke):
    # Keep the drawing; drop the editor's class and set the look's stroke.
    svg = re.sub(r'\s+class="[^"]*"', "", svg)
    if stroke is not None:
        svg = re.sub(r'stroke-width="[0-9.]+"', f'stroke-width="{stroke}"', svg)
    return re.sub(r">\s+<", "><", svg.strip()) + "\n"


def main():
    names = [n for n, _ in VOCABULARY]
    subsets = {}
    for set_id, spec in SETS.items():
        unknown = set(spec["glyphs"]) - set(names)
        if unknown:
            sys.exit(f"{set_id}: not in the vocabulary: {sorted(unknown)}")
        tar = fetch(spec["package"], spec["version"])
        out = ASSETS / set_id
        out.mkdir(parents=True, exist_ok=True)
        for old in out.glob("*.svg"):
            old.unlink()
        for name, glyph in spec["glyphs"].items():
            svg = read(tar, f"{spec['folder']}/{glyph}.svg")
            (out / f"{name}.svg").write_text(tidy(svg, spec["stroke"]))
        (out / "LICENSE").write_text(read(tar, "LICENSE"))
        subsets[set_id] = [n for n in names if n in spec["glyphs"]]
        print(f"{set_id}: {len(spec['glyphs'])} icons")

    lines = [
        "// Generated by app/tool/icons/extract_icons.py. Do not edit.",
        "import 'package:material_ui/material_ui.dart';",
        "",
        "/// RommDeck's interface icon vocabulary (design 05 §5.7). Each look's",
        "/// icon set maps it to its own glyphs: `assets/icons/<set>/<name>.svg`.",
        "enum RdIcon {",
    ]
    for name, meaning in VOCABULARY:
        lines += [f"  /// {meaning}.", f"  {name},"]
    lines += [
        "}",
        "",
        "/// The vocabulary as [IconData], so an icon travels through any",
        "/// `IconData` parameter. These are keys, never drawn as a font:",
        "/// `RdIconView` draws the active look's SVG for them.",
        "abstract final class RdIcons {",
        f"  static const fontFamily = 'RdIcon';",
        f"  static const firstCodePoint = 0x{FIRST_CODE_POINT:X};",
        "",
    ]
    for i, (name, _) in enumerate(VOCABULARY):
        lines.append(
            f"  static const IconData {name} = IconData("
            f"0x{FIRST_CODE_POINT + i:X}, fontFamily: fontFamily);"
        )
    lines += [
        "}",
        "",
        "/// The icons each bundled set has. Others fall back to Tabler.",
        "const Map<String, Set<RdIcon>> kIconSubsets = {",
    ]
    for set_id, members in subsets.items():
        lines.append(f"  '{set_id}': {{")
        lines += [f"    RdIcon.{n}," for n in members]
        lines.append("  },")
    lines += ["};", ""]
    DART.write_text("\n".join(lines))
    print(f"wrote {DART.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
