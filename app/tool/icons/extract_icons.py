#!/usr/bin/env python3
"""Extracts RommDeck's interface icons from the icon sets' npm packages.

RommDeck uses a small, fixed vocabulary of interface icons (VOCABULARY). Each
look names an icon set and style (its `look.icons` token). For each bundled
subset (SETS: one set in one style) this script takes the set's npm package,
copies the SVG of every vocabulary icon the subset maps into
app/assets/icons/<subset>/<icon>.svg with the set's licence, and writes
app/lib/theme/rd_icons.dart: the vocabulary enum, which icons each subset
has and which subset a look's set and style draw from. An icon a subset does
not map falls back to Tabler, the default look's set;
app/test/icons_test.dart lists those fallbacks.

The glyphs are the packages' own drawings. The script only tidies them: it
drops editor classes and invisible frames, sets the stroke width the looks
ask for (design/looks/*.json, `icons.stroke`), fills an outline glyph where a
subset says so (`filled`), and splits a two-tone glyph into its main layer
(`<icon>.svg`) and its soft layer (`<icon>.soft.svg`), which the app colours
from the look (`duotone`).

Usage (from the repository root, with network access to registry.npmjs.org):

    python3 -I app/tool/icons/extract_icons.py [--cache DIR]

`--cache DIR` keeps the downloaded tarballs in DIR (outside the repository)
and reuses them on the next run.

Adding a set: add a subset with its package and a glyph for each vocabulary
icon to SETS (record a stand-in glyph's reason in `notes`), run this script,
add the folder to pubspec.yaml and NOTICE.md, and list its fallbacks in the
test.
"""

import argparse
import io
import json
import re
import shutil
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
ASSETS = ROOT / "app" / "assets" / "icons"
DART = ROOT / "app" / "lib" / "theme" / "rd_icons.dart"
LOOKS = ROOT / "docs" / "design" / "looks"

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
    ("carousel", "The carousel layout"),
    ("rows", "The rows layout"),
    ("image", "An image, a screenshot"),
    ("video", "A video"),
    ("chart", "A chart, activity"),
    ("add", "Add"),
    ("undo", "Undo"),
    ("move", "Move"),
    ("resize", "Resize"),
    ("ethernet", "A wired network"),
    ("cellular", "Mobile data"),
    ("quit", "Quit RommDeck"),
    ("menu", "The main menu"),
]

# The vocabulary icons Tabler draws filled. A subset in an outline style
# takes these from its set's filled style where it has one.
FILLED = {
    "checkCircle",
    "heart",
    "play",
    "infoFilled",
    "errorFilled",
    "warningFilled",
}

# Per subset (one set in one style): the set and style a look names, the npm
# package (the version the looks name), its licence and licence file, the
# folder holding the SVGs, the stroke width to draw stroked glyphs with
# (from the looks), and a glyph for each vocabulary icon. A glyph is a path
# under the folder ("outline/home") or a file name found anywhere under it
# ("home-line"). `notes` records why a glyph stands in for a missing one.
SETS = {
    "tabler": {
        "set": "tabler",
        "style": "outline",
        "package": "@tabler/icons",
        "version": "3.52.0",
        "licence": "MIT",
        "folder": "icons",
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
            "carousel": "outline/carousel-horizontal",
            "rows": "outline/layout-rows",
            "image": "outline/photo",
            "video": "outline/movie",
            "chart": "outline/chart-bar",
            "add": "outline/plus",
            "undo": "outline/arrow-back-up",
            "move": "outline/arrows-move",
            "resize": "outline/arrows-maximize",
            "ethernet": "outline/network",
            "cellular": "outline/antenna-bars-5",
            "quit": "outline/power",
            "menu": "outline/menu-2",
        },
        "notes": {
            "ethernet": "no ethernet port: network",
        },
    },
    "lucide": {
        "set": "lucide",
        "style": "outline",
        "package": "lucide-static",
        "version": "1.73.0",
        "licence": "ISC",
        "folder": "icons",
        "glyphs": {
            "home": "house",
            "library": "library-big",
            "downloads": "download",
            "settings": "settings",
            "search": "search",
            "searchOff": "search-x",
            "sync": "refresh-cw",
            "synced": "cloud-check",
            "syncProblem": "cloud-alert",
            "syncOff": "refresh-cw-off",
            "cloud": "cloud",
            "cloudOff": "cloud-off",
            "cloudDownload": "cloud-download",
            "download": "download",
            "upload": "upload",
            "installed": "circle-check",
            "check": "check",
            "checkCircle": "circle-check",
            "heart": "heart",
            "heartOutline": "heart",
            "heartBroken": "heart-crack",
            "gamepad": "gamepad-2",
            "noEmulator": "unplug",
            "folder": "folder",
            "folderOpen": "folder-open",
            "folderAdd": "folder-plus",
            "clock": "clock",
            "timer": "timer",
            "timerOff": "timer-off",
            "hourglass": "hourglass",
            "history": "history",
            "calendar": "calendar-days",
            "bell": "bell",
            "battery": "battery-full",
            "batteryLow": "battery-low",
            "batteryCharging": "battery-charging",
            "wifi": "wifi",
            "wifiOff": "wifi-off",
            "play": "play",
            "playCircle": "circle-play",
            "pause": "pause",
            "options": "ellipsis",
            "back": "arrow-left",
            "forward": "arrow-right",
            "close": "x",
            "info": "info",
            "infoFilled": "info",
            "error": "circle-alert",
            "errorFilled": "circle-alert",
            "warning": "triangle-alert",
            "warningFilled": "triangle-alert",
            "save": "save",
            "light": "sun",
            "dark": "moon",
            "autoMode": "sun-moon",
            "grid": "layout-grid",
            "list": "list",
            "apps": "blocks",
            "tune": "sliders-horizontal",
            "logout": "log-out",
            "key": "key-round",
            "server": "server",
            "delete": "trash-2",
            "bug": "bug",
            "tag": "tag",
            "sort": "arrow-up-down",
            "sdCard": "card-sim",
            "science": "flask-conical",
            "remove": "circle-minus",
            "radioOn": "circle-dot",
            "pin": "pin",
            "user": "user",
            "cpu": "cpu",
            "link": "link",
            "help": "circle-question-mark",
            "licence": "gavel",
            "filter": "funnel",
            "devices": "monitor-smartphone",
            "split": "split",
            "tool": "wrench",
            "ban": "ban",
            "sparkles": "sparkles",
            "palette": "palette",
            "speed": "gauge",
            "accessibility": "accessibility",
            "bolt": "zap",
            "keyboard": "keyboard",
            "layers": "layers",
            "drop": "droplet",
            "refresh": "rotate-cw",
            "carousel": "gallery-horizontal",
            "rows": "rows-3",
            "image": "image",
            "video": "film",
            "chart": "chart-column",
            "add": "plus",
            "undo": "undo-2",
            "move": "move",
            "resize": "maximize-2",
            "ethernet": "ethernet-port",
            "cellular": "signal",
            "quit": "power",
            "menu": "menu",
        },
        # Lucide has no filled glyphs; these are filled the way Lucide
        # documents (`fill="currentColor"`), so a favourite stays distinct.
        "filled": ["heart", "play"],
        "notes": {
            "checkCircle": "no filled glyphs: the outline circle-check",
            "infoFilled": "no filled glyphs: the outline info",
            "errorFilled": "no filled glyphs: the outline circle-alert",
            "warningFilled": "no filled glyphs: the outline triangle-alert",
            "sdCard": "no SD card: card-sim",
        },
    },
    "phosphor-duotone": None,  # phosphor("duotone"), below
    "phosphor-bold": None,  # phosphor("bold"), below
    "iconoir": {
        "set": "iconoir",
        "style": "regular",
        "package": "iconoir",
        "version": "7.12.2",
        "licence": "MIT",
        "folder": "icons",
        "glyphs": {
            "home": "regular/home-simple-door",
            "library": "regular/book-stack",
            "downloads": "regular/download",
            "settings": "regular/settings",
            "search": "regular/search",
            "searchOff": "regular/search",
            "sync": "regular/refresh-double",
            "synced": "regular/cloud-check",
            "syncProblem": "regular/cloud-desync",
            "syncOff": "regular/cloud-xmark",
            "cloud": "regular/cloud",
            "cloudOff": "regular/cloud-xmark",
            "cloudDownload": "regular/cloud-download",
            "download": "regular/download",
            "upload": "regular/upload",
            "installed": "regular/check-circle",
            "check": "regular/check",
            "checkCircle": "solid/check-circle",
            "heart": "solid/heart",
            "heartOutline": "regular/heart",
            "heartBroken": "regular/heart",
            "gamepad": "regular/gamepad",
            "noEmulator": "regular/ev-plug-xmark",
            "folder": "regular/folder",
            "folderOpen": "regular/folder",
            "folderAdd": "regular/folder-plus",
            "clock": "regular/clock",
            "timer": "regular/timer",
            "timerOff": "regular/timer-off",
            "hourglass": "regular/hourglass",
            "history": "regular/clock-rotate-right",
            "calendar": "regular/calendar",
            "bell": "regular/bell",
            "battery": "regular/battery-75",
            "batteryLow": "regular/battery-25",
            "batteryCharging": "regular/battery-charging",
            "wifi": "regular/wifi",
            "wifiOff": "regular/wifi-off",
            "play": "solid/play",
            "playCircle": "regular/play",
            "pause": "regular/pause",
            "options": "regular/more-horiz",
            "back": "regular/arrow-left",
            "forward": "regular/arrow-right",
            "close": "regular/xmark",
            "info": "regular/info-circle",
            "infoFilled": "solid/info-circle",
            "error": "regular/warning-circle",
            "errorFilled": "solid/warning-circle",
            "warning": "regular/warning-triangle",
            "warningFilled": "solid/warning-triangle",
            "save": "regular/floppy-disk",
            "light": "regular/sun-light",
            "dark": "regular/half-moon",
            "autoMode": "regular/brightness",
            "grid": "regular/view-grid",
            "list": "regular/list",
            "apps": "regular/dots-grid-3x3",
            "tune": "regular/dimmer-switch",
            "logout": "regular/log-out",
            "key": "regular/key",
            "server": "regular/server",
            "delete": "regular/trash",
            "bug": "regular/bug",
            "tag": "regular/label",
            "sort": "regular/sort",
            "sdCard": "regular/hard-drive",
            "science": "regular/flask",
            "remove": "regular/minus-circle",
            "radioOn": "regular/one-point-circle",
            "pin": "regular/pin",
            "user": "regular/user",
            "cpu": "regular/cpu",
            "link": "regular/link",
            "help": "regular/help-circle",
            "licence": "regular/page",
            "filter": "regular/filter",
            "devices": "regular/multi-window",
            "split": "regular/git-fork",
            "tool": "regular/wrench",
            "ban": "regular/prohibition",
            "sparkles": "regular/sparks",
            "palette": "regular/palette",
            "speed": "regular/dashboard-speed",
            "accessibility": "regular/accessibility",
            "bolt": "regular/flash",
            "layers": "regular/copy",
            "drop": "regular/droplet",
            "refresh": "regular/refresh",
            "carousel": "regular/album-carousel",
            "rows": "regular/table-rows",
            "image": "regular/media-image",
            "video": "regular/media-video",
            "chart": "regular/graph-up",
            "add": "regular/plus",
            "undo": "regular/undo",
            "move": "regular/drag",
            "resize": "regular/enlarge",
            "ethernet": "regular/server-connection",
            "cellular": "regular/antenna-signal",
            "quit": "regular/system-shut",
            "menu": "regular/menu",
        },
        "notes": {
            "searchOff": "no crossed-out search: search",
            "syncOff": "no crossed-out sync: cloud-xmark, as cloudOff",
            "heartBroken": "no broken heart: the outline heart (not a favourite)",
            "noEmulator": "no crossed-out plug: ev-plug-xmark",
            "folderOpen": "no open folder: folder",
            "history": "no history: clock-rotate-right",
            "playCircle": "no play circle: the outline play (as Tabler)",
            "tune": "no sliders: dimmer-switch",
            "sdCard": "no SD card: hard-drive",
            "licence": "no gavel: page",
            "devices": "no devices: multi-window",
            "layers": "no layers: copy",
            "carousel": "no plain carousel: album-carousel",
            "move": "no four-way arrows: drag",
            "ethernet": "no ethernet port: server-connection",
            # keyboard: no keyboard; Tabler's.
        },
    },
    "remix-line": None,  # remix("line"), below
    "remix-fill": None,  # remix("fill"), below
    "pixelarticons": {
        "set": "pixelarticons",
        "style": "pixel",
        "package": "pixelarticons",
        "version": "2.4.2",
        "licence": "MIT",
        "folder": "svg",
        "glyphs": {
            "home": "home",
            "library": "library",
            "downloads": "download",
            "settings": "gear",
            "search": "search",
            "searchOff": "search",
            "sync": "refresh",
            "synced": "cloud",
            "syncProblem": "square-alert",
            "syncOff": "unlink",
            "cloud": "cloud",
            "cloudOff": "unlink",
            "cloudDownload": "download",
            "download": "download",
            "upload": "upload",
            "installed": "checkbox-on",
            "check": "check",
            "checkCircle": "checkbox-on",
            "heartOutline": "heart",
            "heartBroken": "heart",
            "gamepad": "gamepad",
            "noEmulator": "plug",
            "folder": "folder",
            "folderOpen": "folder",
            "folderAdd": "folder-plus",
            "clock": "clock",
            "timer": "alarm-clock",
            "timerOff": "hourglass",
            "hourglass": "hourglass",
            "history": "undo",
            "calendar": "calendar",
            "bell": "bell",
            "battery": "battery-full",
            "batteryLow": "battery-low",
            "batteryCharging": "battery-medium",
            "wifi": "wifi",
            "play": "play",
            "playCircle": "play",
            "pause": "pause",
            "options": "more-horizontal",
            "back": "arrow-left",
            "forward": "arrow-right",
            "close": "close",
            "info": "circle-info",
            "infoFilled": "circle-info-solid",
            "error": "square-alert",
            "errorFilled": "square-alert",
            "warning": "warning-diamond",
            "warningFilled": "warning-diamond",
            "save": "save",
            "light": "sun",
            "dark": "moon",
            "autoMode": "invert",
            "grid": "grid-2x2-2",
            "list": "bulletlist",
            "apps": "grid-3x3",
            "tune": "sliders-horizontal",
            "logout": "logout",
            "key": "key",
            "server": "server",
            "delete": "trash",
            "bug": "bug",
            "tag": "label",
            "sort": "sort-vertical",
            "sdCard": "memory-stick",
            "science": "test-tube",
            "remove": "minus-box",
            "radioOn": "target",
            "pin": "map-pin",
            "user": "user",
            "cpu": "cpu",
            "link": "link",
            "help": "circle-question",
            "licence": "file-text",
            "filter": "filter",
            "devices": "computer",
            "split": "git-branch",
            "tool": "tools",
            "ban": "cancel",
            "sparkles": "sparkles",
            "palette": "colors-swatch",
            "speed": "speed-fast",
            "accessibility": "human",
            "bolt": "zap",
            "keyboard": "keyboard",
            "layers": "copy",
            "drop": "pipette",
            "refresh": "reload",
            "carousel": "gallery-thumbnails",
            "rows": "align-vertical-space-around",
            "image": "image",
            "video": "video",
            "chart": "chart",
            "add": "plus",
            "undo": "undo",
            "move": "move",
            "resize": "scale",
            "ethernet": "modem",
            "cellular": "cellular-signal-3",
            "quit": "power",
            "menu": "menu",
        },
        "notes": {
            "searchOff": "no crossed-out search: search",
            "synced": "no cloud with a check: cloud",
            "syncProblem": "no sync alert: square-alert, as error",
            "syncOff": "no crossed-out sync: unlink (disconnected)",
            "cloudOff": "no crossed-out cloud: unlink (disconnected)",
            "cloudDownload": "no cloud download: download",
            "installed": "no check in a circle: checkbox-on",
            "checkCircle": "no check in a circle: checkbox-on",
            "heartBroken": "no broken heart: the heart (not a favourite)",
            "noEmulator": "no crossed-out plug: plug",
            "folderOpen": "no open folder: folder",
            "timerOff": "no crossed-out timer: hourglass (time ran out)",
            "history": "no history: undo",
            "batteryCharging": "no charging battery: battery-medium",
            "playCircle": "no play circle: play",
            "error": "no alert circle: square-alert",
            "errorFilled": "no filled alert: square-alert",
            "warningFilled": "no filled warning: warning-diamond",
            "sdCard": "no SD card: memory-stick",
            "remove": "no minus circle: minus-box",
            "radioOn": "no radio button: target",
            "pin": "no push pin: map-pin",
            "licence": "no gavel: file-text",
            "devices": "no devices: computer",
            "split": "no split arrows: git-branch",
            "accessibility": "no accessibility sign: human",
            "layers": "no layers: copy",
            "drop": "no droplet: pipette (pick a colour)",
            "carousel": "no carousel: gallery-thumbnails",
            "rows": "no rows: align-vertical-space-around",
            "ethernet": "no ethernet port: modem",
            # heart (filled) and wifiOff: Tabler's. Its heart is an outline
            # and its signal glyphs never read as off.
        },
    },
    "ionicons": {
        "set": "ionicons",
        "style": "outline",
        "package": "ionicons",
        "version": "8.1.0",
        "licence": "MIT",
        "folder": "dist/svg",
        "glyphs": {
            "home": "home-outline",
            "library": "library-outline",
            "downloads": "download-outline",
            "settings": "settings-outline",
            "search": "search-outline",
            "searchOff": "search-outline",
            "sync": "sync-outline",
            "synced": "cloud-done-outline",
            "syncProblem": "alert-circle-outline",
            "syncOff": "cloud-offline-outline",
            "cloud": "cloud-outline",
            "cloudOff": "cloud-offline-outline",
            "cloudDownload": "cloud-download-outline",
            "download": "download-outline",
            "upload": "push-outline",
            "installed": "checkmark-circle-outline",
            "check": "checkmark-outline",
            "checkCircle": "checkmark-circle",
            "heart": "heart",
            "heartOutline": "heart-outline",
            "heartBroken": "heart-dislike-outline",
            "gamepad": "game-controller-outline",
            "noEmulator": "extension-puzzle-outline",
            "folder": "folder-outline",
            "folderOpen": "folder-open-outline",
            "folderAdd": "folder-outline",
            "clock": "time-outline",
            "timer": "timer-outline",
            "timerOff": "hourglass-outline",
            "hourglass": "hourglass-outline",
            "history": "arrow-undo-outline",
            "calendar": "calendar-outline",
            "bell": "notifications-outline",
            "battery": "battery-full-outline",
            "batteryLow": "battery-dead-outline",
            "batteryCharging": "battery-charging-outline",
            "wifi": "wifi-outline",
            "wifiOff": "cloud-offline-outline",
            "play": "play",
            "playCircle": "play-circle-outline",
            "pause": "pause-outline",
            "options": "ellipsis-horizontal-outline",
            "back": "arrow-back-outline",
            "forward": "arrow-forward-outline",
            "close": "close-outline",
            "info": "information-circle-outline",
            "infoFilled": "information-circle",
            "error": "alert-circle-outline",
            "errorFilled": "alert-circle",
            "warning": "warning-outline",
            "warningFilled": "warning",
            "save": "save-outline",
            "light": "sunny-outline",
            "dark": "moon-outline",
            "autoMode": "contrast-outline",
            "grid": "grid-outline",
            "list": "list-outline",
            "apps": "apps-outline",
            "tune": "options-outline",
            "logout": "log-out-outline",
            "key": "key-outline",
            "server": "server-outline",
            "delete": "trash-outline",
            "bug": "bug-outline",
            "tag": "pricetag-outline",
            "sort": "swap-vertical-outline",
            "sdCard": "save-outline",
            "science": "flask-outline",
            "remove": "remove-circle-outline",
            "radioOn": "radio-button-on-outline",
            "pin": "pin-outline",
            "user": "person-outline",
            "cpu": "hardware-chip-outline",
            "link": "link-outline",
            "help": "help-circle-outline",
            "licence": "document-text-outline",
            "filter": "funnel-outline",
            "devices": "phone-portrait-outline",
            "split": "git-branch-outline",
            "tool": "build-outline",
            "ban": "ban-outline",
            "sparkles": "sparkles-outline",
            "palette": "color-palette-outline",
            "speed": "speedometer-outline",
            "accessibility": "accessibility-outline",
            "bolt": "flash-outline",
            "layers": "layers-outline",
            "drop": "water-outline",
            "refresh": "refresh-outline",
            "carousel": "albums-outline",
            "rows": "file-tray-stacked-outline",
            "image": "image-outline",
            "video": "film-outline",
            "chart": "bar-chart-outline",
            "add": "add-outline",
            "undo": "arrow-undo-outline",
            "move": "move-outline",
            "resize": "resize-outline",
            "ethernet": "git-network-outline",
            "cellular": "cellular-outline",
            "quit": "power-outline",
            "menu": "menu-outline",
        },
        "notes": {
            "searchOff": "no crossed-out search: search",
            "syncProblem": "no sync alert: alert-circle, as error",
            "syncOff": "no crossed-out sync: cloud-offline, as cloudOff",
            "wifiOff": "no crossed-out wifi: cloud-offline",
            "noEmulator": "no crossed-out plug: extension-puzzle (the missing piece)",
            "folderAdd": "no folder with a plus: folder",
            "timerOff": "no crossed-out timer: hourglass (time ran out)",
            "history": "no history: arrow-undo",
            "batteryLow": "no low battery: battery-dead",
            "sdCard": "no SD card: save",
            "licence": "no gavel: document-text",
            "devices": "no devices: phone-portrait",
            "split": "no split arrows: git-branch",
            "carousel": "no carousel: albums",
            "rows": "no rows: file-tray-stacked",
            "ethernet": "no ethernet port: git-network",
            # keyboard: no keyboard; Tabler's.
        },
    },
    "bootstrap": {
        "set": "bootstrap",
        "style": "fill",
        "package": "bootstrap-icons",
        "version": "1.13.2",
        "licence": "MIT",
        "folder": "icons",
        "glyphs": {
            "home": "house-fill",
            "library": "collection-fill",
            "downloads": "download",
            "settings": "gear-fill",
            "search": "search",
            "searchOff": "search",
            "sync": "arrow-repeat",
            "synced": "cloud-check-fill",
            "syncProblem": "exclamation-diamond-fill",
            "syncOff": "cloud-slash-fill",
            "cloud": "cloud-fill",
            "cloudOff": "cloud-slash-fill",
            "cloudDownload": "cloud-arrow-down-fill",
            "download": "download",
            "upload": "upload",
            "installed": "check-circle-fill",
            "check": "check-lg",
            "checkCircle": "check-circle-fill",
            "heart": "heart-fill",
            "heartOutline": "heart",
            "heartBroken": "heartbreak-fill",
            "gamepad": "controller",
            "noEmulator": "plug-fill",
            "folder": "folder-fill",
            "folderOpen": "folder2-open",
            "folderAdd": "folder-plus",
            "clock": "clock-fill",
            "timer": "stopwatch-fill",
            "timerOff": "hourglass-bottom",
            "hourglass": "hourglass-split",
            "history": "clock-history",
            "calendar": "calendar-event-fill",
            "bell": "bell-fill",
            "battery": "battery-full",
            "batteryLow": "battery-low",
            "batteryCharging": "battery-charging",
            "wifi": "wifi",
            "wifiOff": "wifi-off",
            "play": "play-fill",
            "playCircle": "play-circle-fill",
            "pause": "pause-fill",
            "options": "three-dots",
            "back": "arrow-left",
            "forward": "arrow-right",
            "close": "x-lg",
            "info": "info-circle-fill",
            "infoFilled": "info-circle-fill",
            "error": "exclamation-circle-fill",
            "errorFilled": "exclamation-circle-fill",
            "warning": "exclamation-triangle-fill",
            "warningFilled": "exclamation-triangle-fill",
            "save": "floppy-fill",
            "light": "sun-fill",
            "dark": "moon-fill",
            "autoMode": "circle-half",
            "grid": "grid-fill",
            "list": "list-ul",
            "apps": "grid-3x3-gap-fill",
            "tune": "sliders",
            "logout": "box-arrow-right",
            "key": "key-fill",
            "server": "hdd-stack-fill",
            "delete": "trash-fill",
            "bug": "bug-fill",
            "tag": "tag-fill",
            "sort": "sort-down",
            "sdCard": "sd-card-fill",
            "science": "flask-fill",
            "remove": "dash-circle-fill",
            "radioOn": "record-circle-fill",
            "pin": "pin-fill",
            "user": "person-fill",
            "cpu": "cpu-fill",
            "link": "link-45deg",
            "help": "question-circle-fill",
            "licence": "file-earmark-text-fill",
            "filter": "funnel-fill",
            "devices": "phone-fill",
            "split": "signpost-split-fill",
            "tool": "wrench",
            "ban": "ban-fill",
            "sparkles": "stars",
            "palette": "palette-fill",
            "speed": "speedometer2",
            "accessibility": "universal-access-circle",
            "bolt": "lightning-fill",
            "keyboard": "keyboard-fill",
            "layers": "layers-fill",
            "drop": "droplet-fill",
            "refresh": "arrow-clockwise",
            "carousel": "distribute-horizontal",
            "rows": "view-stacked",
            "image": "image-fill",
            "video": "play-btn-fill",
            "chart": "bar-chart-fill",
            "add": "plus-lg",
            "undo": "arrow-counterclockwise",
            "move": "arrows-move",
            "resize": "arrows-angle-expand",
            "ethernet": "ethernet",
            "cellular": "reception-4",
            "quit": "power",
            "menu": "list",
        },
        "notes": {
            "library": "no books: collection-fill",
            "searchOff": "no crossed-out search: search",
            "syncProblem": "no sync alert: exclamation-diamond-fill",
            "noEmulator": "no crossed-out plug: plug-fill",
            "timerOff": "no crossed-out timer: hourglass-bottom (time ran out)",
            "licence": "no gavel: file-earmark-text-fill",
            "devices": "no devices: phone-fill",
            "split": "no split arrows: signpost-split-fill",
            "carousel": "no carousel: distribute-horizontal",
            "video": "no filled film: play-btn-fill",
        },
    },
    "mingcute-line": None,  # mingcute("line"), below
    "mingcute-fill": None,  # mingcute("fill"), below
    "carbon": {
        "set": "carbon",
        "style": "outline (32 px grid)",
        "package": "@carbon/icons",
        "version": "11.92.0",
        "licence": "Apache-2.0",
        "folder": "svg/32",
        "glyphs": {
            "home": "home",
            "library": "book",
            "downloads": "download",
            "settings": "settings",
            "search": "search",
            "searchOff": "search",
            "sync": "renew",
            "synced": "cloud",
            "syncProblem": "warning",
            "syncOff": "cloud--offline",
            "cloud": "cloud",
            "cloudOff": "cloud--offline",
            "cloudDownload": "cloud--download",
            "download": "download",
            "upload": "upload",
            "installed": "checkmark--outline",
            "check": "checkmark",
            "checkCircle": "checkmark--filled",
            "heart": "favorite--filled",
            "heartOutline": "favorite",
            "heartBroken": "favorite",
            "gamepad": "game--console",
            "noEmulator": "unplug",
            "folder": "folder",
            "folderOpen": "folder--open",
            "folderAdd": "folder--add",
            "clock": "time",
            "timer": "timer",
            "timerOff": "hourglass",
            "hourglass": "hourglass",
            "history": "recently-viewed",
            "calendar": "calendar",
            "bell": "notification",
            "battery": "battery--full",
            "batteryLow": "battery--low",
            "batteryCharging": "battery--charging",
            "wifi": "wifi",
            "wifiOff": "wifi--off",
            "play": "play--filled--alt",
            "playCircle": "play--outline",
            "pause": "pause",
            "options": "overflow-menu--horizontal",
            "back": "arrow--left",
            "forward": "arrow--right",
            "close": "close",
            "info": "information",
            "infoFilled": "information--filled",
            "error": "warning",
            "errorFilled": "warning--filled",
            "warning": "warning--alt",
            "warningFilled": "warning--alt--filled",
            "save": "save",
            "light": "light",
            "dark": "asleep",
            "autoMode": "contrast",
            "grid": "grid",
            "list": "list",
            "apps": "apps",
            "tune": "settings--adjust",
            "logout": "logout",
            "key": "password",
            "server": "bare-metal-server",
            "delete": "trash-can",
            "bug": "debug",
            "tag": "tag",
            "sort": "arrows--vertical",
            "sdCard": "sim-card",
            "science": "chemistry",
            "remove": "subtract--alt",
            "radioOn": "radio-button--checked",
            "pin": "pin",
            "user": "user",
            "cpu": "chip",
            "link": "link",
            "help": "help",
            "licence": "license",
            "filter": "filter",
            "devices": "devices",
            "split": "direction--fork",
            "tool": "tools",
            "ban": "error",
            "sparkles": "magic-wand",
            "palette": "color-palette",
            "speed": "meter",
            "accessibility": "accessibility",
            "bolt": "flash",
            "keyboard": "keyboard",
            "layers": "layers",
            "drop": "rain-drop",
            "refresh": "restart",
            "carousel": "carousel--horizontal",
            "rows": "row",
            "image": "image",
            "video": "video",
            "chart": "chart--column",
            "add": "add",
            "undo": "undo",
            "move": "move",
            "resize": "maximize",
            "ethernet": "network--2",
            "cellular": "signal-strength",
            "quit": "power",
            "menu": "menu",
        },
        "notes": {
            "searchOff": "no crossed-out search: search",
            "synced": "no cloud with a check: cloud",
            "syncProblem": "no sync alert: warning (Carbon's alert circle), as error",
            "heartBroken": "no broken heart: favorite (not a favourite)",
            "timerOff": "no crossed-out timer: hourglass (time ran out)",
            "error": "Carbon's alert circle is called warning",
            "warning": "Carbon's alert triangle is warning--alt",
            "ban": "Carbon's crossed-out circle is called error",
            "sparkles": "no sparkles: magic-wand",
            "sdCard": "no SD card: sim-card",
            "ethernet": "no ethernet port: network--2",
        },
    },
}


def phosphor(style):
    """Phosphor in `style`; the FILLED icons from its fill weight."""
    glyphs = {
        "home": "house",
        "library": "books",
        "downloads": "download-simple",
        "settings": "gear",
        "search": "magnifying-glass",
        "searchOff": "magnifying-glass",
        "sync": "arrows-clockwise",
        "synced": "cloud-check",
        "syncProblem": "cloud-warning",
        "syncOff": "cloud-x",
        "cloud": "cloud",
        "cloudOff": "cloud-slash",
        "cloudDownload": "cloud-arrow-down",
        "download": "download-simple",
        "upload": "upload-simple",
        "installed": "check-circle",
        "check": "check",
        "checkCircle": "check-circle",
        "heart": "heart",
        "heartOutline": "heart",
        "heartBroken": "heart-break",
        "gamepad": "game-controller",
        "noEmulator": "plugs",
        "folder": "folder",
        "folderOpen": "folder-open",
        "folderAdd": "folder-plus",
        "clock": "clock",
        "timer": "timer",
        "timerOff": "hourglass-low",
        "hourglass": "hourglass-high",
        "history": "clock-counter-clockwise",
        "calendar": "calendar-dot",
        "bell": "bell",
        "battery": "battery-high",
        "batteryLow": "battery-low",
        "batteryCharging": "battery-charging",
        "wifi": "wifi-high",
        "wifiOff": "wifi-slash",
        "play": "play",
        "playCircle": "play-circle",
        "pause": "pause",
        "options": "dots-three",
        "back": "arrow-left",
        "forward": "arrow-right",
        "close": "x",
        "info": "info",
        "infoFilled": "info",
        "error": "warning-circle",
        "errorFilled": "warning-circle",
        "warning": "warning",
        "warningFilled": "warning",
        "save": "floppy-disk",
        "light": "sun",
        "dark": "moon",
        "autoMode": "circle-half",
        "grid": "squares-four",
        "list": "list-bullets",
        "apps": "dots-nine",
        "tune": "sliders-horizontal",
        "logout": "sign-out",
        "key": "key",
        "server": "hard-drives",
        "delete": "trash",
        "bug": "bug",
        "tag": "tag",
        "sort": "arrows-down-up",
        "sdCard": "sim-card",
        "science": "flask",
        "remove": "minus-circle",
        "radioOn": "radio-button",
        "pin": "push-pin",
        "user": "user",
        "cpu": "cpu",
        "link": "link",
        "help": "question",
        "licence": "gavel",
        "filter": "funnel",
        "devices": "devices",
        "split": "arrows-split",
        "tool": "wrench",
        "ban": "prohibit",
        "sparkles": "sparkle",
        "palette": "palette",
        "speed": "gauge",
        "accessibility": "person-arms-spread",
        "bolt": "lightning",
        "keyboard": "keyboard",
        "layers": "stack",
        "drop": "drop",
        "refresh": "arrow-clockwise",
        "carousel": "slideshow",
        "rows": "rows",
        "image": "image",
        "video": "film-strip",
        "chart": "chart-bar",
        "add": "plus",
        "undo": "arrow-u-up-left",
        "move": "arrows-out-cardinal",
        "resize": "arrows-out-simple",
        "ethernet": "network",
        "cellular": "cell-signal-full",
        "quit": "power",
        "menu": "list",
    }
    return {
        "set": "phosphor",
        "style": style,
        "package": "@phosphor-icons/core",
        "version": "2.1.1",
        "licence": "MIT",
        "folder": "assets",
        "glyphs": {
            name: (f"fill/{g}-fill" if name in FILLED else f"{style}/{g}-{style}")
            for name, g in glyphs.items()
        },
        # The duotone glyphs' soft layer is drawn in a colour of its own.
        "duotone": style == "duotone",
        "notes": {
            "searchOff": "no crossed-out search: magnifying-glass",
            "syncOff": "no crossed-out sync: cloud-x",
            "noEmulator": "no crossed-out plug: plugs (unplugged)",
            "timerOff": "no crossed-out timer: hourglass-low (time ran out)",
            "server": "no server: hard-drives",
            "sdCard": "no SD card: sim-card",
            "accessibility": "no accessibility sign: person-arms-spread",
            "carousel": "no carousel: slideshow",
            "ethernet": "no ethernet port: network",
        },
    }


# Remix Icon is used at 4.8.0, its last Apache-2.0 release: from 4.9.0 the
# package ships under the "Remix Icon License v1.0", which restricts use and
# says it may be incompatible with copyleft licences such as RommDeck's.
REMIX_VERSION = "4.8.0"

# Remix's editor glyphs have one style and no suffix.
REMIX_PLAIN = {"list": "list-unordered", "link": "link", "carousel": "carousel-view"}


def remix(style):
    """Remix Icon in `style` (line or fill)."""
    glyphs = {
        "home": "home-4",
        "library": "book-shelf",
        "downloads": "download",
        "settings": "settings-3",
        "search": "search",
        "searchOff": "search",
        "sync": "refresh",
        "synced": "cloud",
        "syncProblem": "error-warning",
        "syncOff": "cloud-off",
        "cloud": "cloud",
        "cloudOff": "cloud-off",
        "cloudDownload": "download-cloud-2",
        "download": "download",
        "upload": "upload",
        "installed": "checkbox-circle",
        "check": "check",
        "checkCircle": "checkbox-circle",
        "heart": "heart-3",
        "heartOutline": "heart-3",
        "heartBroken": "dislike",
        "gamepad": "gamepad",
        "noEmulator": "plug",
        "folder": "folder",
        "folderOpen": "folder-open",
        "folderAdd": "folder-add",
        "clock": "time",
        "timer": "timer",
        "timerOff": "hourglass-2",
        "hourglass": "hourglass",
        "history": "history",
        "calendar": "calendar-event",
        "bell": "notification-3",
        "battery": "battery",
        "batteryLow": "battery-low",
        "batteryCharging": "battery-charge",
        "wifi": "wifi",
        "wifiOff": "wifi-off",
        "play": "play",
        "playCircle": "play-circle",
        "pause": "pause",
        "options": "more",
        "back": "arrow-left",
        "forward": "arrow-right",
        "close": "close",
        "info": "information",
        "infoFilled": "information",
        "error": "error-warning",
        "errorFilled": "error-warning",
        "warning": "alert",
        "warningFilled": "alert",
        "save": "save-3",
        "light": "sun",
        "dark": "moon",
        "autoMode": "contrast-2",
        "grid": "layout-grid",
        "apps": "apps",
        "tune": "equalizer-2",
        "logout": "logout-box-r",
        "key": "key-2",
        "server": "server",
        "delete": "delete-bin",
        "bug": "bug",
        "tag": "price-tag-3",
        "sort": "arrow-up-down",
        "sdCard": "sd-card",
        "science": "flask",
        "remove": "indeterminate-circle",
        "radioOn": "radio-button",
        "pin": "pushpin",
        "user": "user",
        "cpu": "cpu",
        "help": "question",
        "licence": "auction",
        "filter": "filter",
        "devices": "device",
        "split": "git-fork",
        "tool": "tools",
        "ban": "forbid",
        "sparkles": "sparkling",
        "palette": "palette",
        "speed": "dashboard-3",
        "accessibility": "accessibility",
        "bolt": "flashlight",
        "keyboard": "keyboard",
        "layers": "stack",
        "drop": "drop",
        "refresh": "reset-right",
        "carousel": "carousel-view",
        "rows": "layout-row",
        "image": "image",
        "video": "film",
        "chart": "bar-chart-2",
        "add": "add",
        "undo": "arrow-go-back",
        "move": "drag-move-2",
        "resize": "expand-diagonal",
        "ethernet": "network",
        "cellular": "signal-cellular-3",
        "quit": "shut-down",
        "menu": "menu",
    }

    def pick(name, g):
        if name == "heartOutline":
            return f"{g}-line"
        return f"{g}-fill" if style == "fill" or name in FILLED else f"{g}-line"

    out = {name: pick(name, g) for name, g in glyphs.items()}
    out.update(REMIX_PLAIN)
    return {
        "set": "remix",
        "style": style,
        "package": "remixicon",
        "version": REMIX_VERSION,
        "licence": "Apache-2.0",
        "licence_file": "License",
        "folder": "icons",
        "glyphs": {n: out[n] for n, _ in VOCABULARY if n in out},
        "notes": {
            "searchOff": "no crossed-out search: search",
            "synced": "no cloud with a check: cloud",
            "syncProblem": "no sync alert: error-warning, as error",
            "syncOff": "no crossed-out sync: cloud-off, as cloudOff",
            "noEmulator": "no crossed-out plug: plug",
            "timerOff": "no crossed-out timer: hourglass-2 (time ran out)",
            "battery": "no part-full battery: battery (empty)",
            "ethernet": "no ethernet port: network",
        },
    }


def mingcute(style):
    """MingCute in `style` (line or fill)."""
    glyphs = {
        "home": "home_4",
        "library": "book_2",
        "downloads": "download_2",
        "settings": "settings_3",
        "search": "search",
        "searchOff": "search_none",
        "sync": "refresh_2",
        "synced": "cloud",
        "syncProblem": "alert_diamond",
        "syncOff": "unlink",
        "cloud": "cloud",
        "cloudOff": "unlink_2",
        "cloudDownload": "download_3",
        "download": "download_2",
        "upload": "upload_2",
        "installed": "check_circle",
        "check": "check",
        "checkCircle": "check_circle",
        "heart": "heart",
        "heartOutline": "heart",
        "heartBroken": "heart_crack",
        "gamepad": "game_2",
        "noEmulator": "plugin_2",
        "folder": "folder",
        "folderOpen": "folder_open",
        "folderAdd": "new_folder",
        "clock": "time",
        "timer": "stopwatch",
        "timerOff": "stopwatch_2_off",
        "hourglass": "sandglass",
        "history": "history",
        "calendar": "calendar",
        "bell": "notification",
        "battery": "battery_3",
        "batteryLow": "battery_1",
        "batteryCharging": "battery_charging",
        "wifi": "wifi",
        "wifiOff": "wifi_off",
        "play": "play",
        "playCircle": "play_circle",
        "pause": "pause",
        "options": "more_1",
        "back": "arrow_left",
        "forward": "arrow_right",
        "close": "close",
        "info": "information",
        "infoFilled": "information",
        "error": "warning",
        "errorFilled": "warning",
        "warning": "alert",
        "warningFilled": "alert",
        "save": "save_2",
        "light": "sun",
        "dark": "moon",
        "autoMode": "brightness",
        "grid": "grid",
        "list": "list_check",
        "apps": "dot_grid",
        "tune": "settings_6",
        "logout": "exit",
        "key": "key_2",
        "server": "server",
        "delete": "delete_2",
        "bug": "bug",
        "tag": "tag",
        "sort": "sort_descending",
        "sdCard": "storage",
        "science": "flask",
        "remove": "minus_circle",
        "radioOn": "radiobox",
        "pin": "pin",
        "user": "user_3",
        "cpu": "chip",
        "link": "link",
        "help": "question",
        "licence": "auction",
        "filter": "filter",
        "devices": "device",
        "split": "git_branch",
        "tool": "tool",
        "ban": "forbid_circle",
        "sparkles": "sparkles",
        "palette": "palette",
        "speed": "dashboard_2",
        "accessibility": "wheelchair",
        "bolt": "flash",
        "keyboard": "keyboard",
        "layers": "layers",
        "drop": "drop",
        "refresh": "refresh_1",
        "carousel": "distribute_spacing_horizontal",
        "rows": "rows_3",
        "image": "pic",
        "video": "film",
        "chart": "chart_bar",
        "add": "add",
        "undo": "back_2",
        "move": "move",
        "resize": "fullscreen_2",
        "ethernet": "router_modem",
        "cellular": "signal",
        "quit": "power",
        "menu": "menu",
    }

    def pick(name, g):
        if name == "heartOutline":
            return f"{g}_line"
        return f"{g}_fill" if style == "fill" or name in FILLED else f"{g}_line"

    return {
        "set": "mingcute",
        "style": style,
        "package": "mingcute_icon",
        "version": "2.9.72",
        "licence": "Apache-2.0",
        "folder": "svg",
        "glyphs": {name: pick(name, g) for name, g in glyphs.items()},
        "notes": {
            "library": "no books: book_2",
            "synced": "no cloud with a check: cloud",
            "syncOff": "no crossed-out sync: unlink",
            "cloudOff": "no crossed-out cloud: unlink_2",
            "noEmulator": "no crossed-out plug: plugin_2 (the missing piece)",
            "sdCard": "no SD card: storage",
            "accessibility": "no accessibility sign: wheelchair",
            "carousel": "no carousel: distribute_spacing_horizontal",
            "ethernet": "no ethernet port: router_modem",
        },
    }


SETS["phosphor-duotone"] = phosphor("duotone")
SETS["phosphor-bold"] = phosphor("bold")
SETS["remix-line"] = remix("line")
SETS["remix-fill"] = remix("fill")
SETS["mingcute-line"] = mingcute("line")
SETS["mingcute-fill"] = mingcute("fill")

FIRST_CODE_POINT = 0xF0000


def fetch(package, version, cache):
    name = f"{package.replace('/', '_').lstrip('@')}-{version}.tgz"
    if cache and (cache / name).is_file():
        data = (cache / name).read_bytes()
    else:
        meta_url = f"https://registry.npmjs.org/{package}/{version}"
        with urllib.request.urlopen(meta_url, timeout=60) as r:
            tarball = json.load(r)["dist"]["tarball"]
        with urllib.request.urlopen(tarball, timeout=300) as r:
            data = r.read()
        if cache:
            cache.mkdir(parents=True, exist_ok=True)
            (cache / name).write_bytes(data)
    return tarfile.open(fileobj=io.BytesIO(data), mode="r:gz")


class Package:
    """An npm package's files, and its SVGs by file name."""

    def __init__(self, tar, folder):
        self.tar = tar
        self.folder = folder
        self.by_name = {}
        prefix = f"package/{folder}/"
        for m in tar.getmembers():
            if m.isfile() and m.name.startswith(prefix) and m.name.endswith(".svg"):
                self.by_name.setdefault(Path(m.name).stem, []).append(m.name)

    def read(self, path):
        member = self.tar.getmember(f"package/{path}")
        return self.tar.extractfile(member).read().decode("utf-8")

    def glyph(self, glyph):
        if "/" in glyph:
            return self.read(f"{self.folder}/{glyph}.svg")
        found = self.by_name.get(glyph, [])
        if len(found) != 1:
            raise KeyError(f"{glyph}: {len(found)} files")
        return self.read(found[0][len("package/"):])


def tidy(svg, stroke):
    """Keep the drawing; drop editor classes and invisible frames, set the
    look's stroke width and draw every colour as currentColor (the app tints
    the whole glyph)."""
    svg = re.sub(r"<\?xml[^>]*\?>", "", svg)
    svg = re.sub(r'\s+class="[^"]*"', "", svg)
    if "viewBox" not in svg:
        size = re.search(
            r'<svg[^>]*\swidth="([0-9.]+)"[^>]*\sheight="([0-9.]+)"', svg
        )
        svg = svg.replace("<svg", f'<svg viewBox="0 0 {size[1]} {size[2]}"', 1)
    svg = re.sub(r'\s+data-[a-z-]+="[^"]*"', "", svg)
    # MingCute's 24 px frame and grid marks, drawn with fill="none".
    svg = re.sub(r'<path d="M24 0v24H0V0z[^"]*"\s*/>', "", svg)
    svg = re.sub(r'(fill|stroke)="#[0-9A-Fa-f]{3,8}"', r'\1="currentColor"', svg)
    svg = re.sub(r'stroke-width="([0-9.]+)px"', r'stroke-width="\1"', svg)
    if stroke is not None:
        svg = re.sub(r'stroke-width="[0-9.]+"', f'stroke-width="{stroke}"', svg)
    return re.sub(r">\s+<", "><", svg.strip()) + "\n"


def fill_outline(svg):
    """Fills a stroked glyph's outline (Lucide's `fill="currentColor"`)."""
    return re.sub(r'(<svg[^>]*?)fill="none"', r'\1fill="currentColor"', svg, count=1)


def split_duotone(svg):
    """(main layer, soft layer, soft opacity) of a two-tone glyph, or
    (svg, None, None) when it has no soft layer."""
    m = re.match(r"(<svg[^>]*>)(.*)(</svg>)\s*$", svg, re.S)
    head, body, tail = m.groups()
    parts = re.findall(r"<[a-z]+[^>]*/>", body)
    if "".join(parts) != body:
        raise ValueError("a two-tone glyph must be flat")
    soft = [p for p in parts if 'opacity="' in p]
    if not soft:
        return svg, None, None
    opacities = {re.search(r'opacity="([0-9.]+)"', p).group(1) for p in soft}
    if len(opacities) != 1:
        raise ValueError(f"soft layers with opacities {opacities}")
    main = [p for p in parts if p not in soft]
    soft = [re.sub(r'\s*opacity="[0-9.]+"', "", p) for p in soft]
    return (
        head + "".join(main) + tail + "\n",
        head + "".join(soft) + tail + "\n",
        float(opacities.pop()),
    )


def look_icons():
    """(look, its icons token) for every look in docs/design/looks."""
    return [
        (f.stem, json.loads(f.read_text())["look"]["icons"])
        for f in sorted(LOOKS.glob("*.json"))
    ]


def check_looks():
    """Every look's set and style is bundled, from the package and version it
    names, with its stroke width. Returns the stroke per subset."""
    strokes = {}
    by_key = {(s["set"], s["style"]): sid for sid, s in SETS.items()}
    for look, icons in look_icons():
        sid = by_key.get((icons["set"], icons["style"]))
        if sid is None:
            sys.exit(f"{look}: {icons['set']} {icons['style']} is not in SETS")
        spec = SETS[sid]
        wanted = (icons.get("package"), icons.get("version"))
        if wanted != (spec["package"], spec["version"]):
            sys.exit(f"{look}: names {wanted}, SETS has {sid} {spec['version']}")
        stroke = icons.get("stroke")
        if strokes.setdefault(sid, stroke) != stroke:
            sys.exit(f"{sid}: looks ask for strokes {strokes[sid]} and {stroke}")
    return strokes


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cache", type=Path, help="keep tarballs here")
    args = parser.parse_args()

    names = [n for n, _ in VOCABULARY]
    strokes = check_looks()
    subsets, soft_layers, soft_opacity = {}, {}, {}
    packages = {}
    for sid, spec in SETS.items():
        unknown = set(spec["glyphs"]) - set(names)
        unknown |= set(spec.get("filled", [])) - set(spec["glyphs"])
        unknown |= set(spec.get("notes", {})) - set(spec["glyphs"])
        if unknown:
            sys.exit(f"{sid}: not in the vocabulary: {sorted(unknown)}")
        key = (spec["package"], spec["version"])
        if key not in packages:
            packages[key] = fetch(*key, args.cache)
        pkg = Package(packages[key], spec["folder"])
        out = ASSETS / sid
        out.mkdir(parents=True, exist_ok=True)
        for old in out.glob("*.svg"):
            old.unlink()
        softs = []
        for name, glyph in spec["glyphs"].items():
            svg = tidy(pkg.glyph(glyph), strokes.get(sid))
            if name in spec.get("filled", []):
                svg = fill_outline(svg)
            if spec.get("duotone"):
                svg, soft, opacity = split_duotone(svg)
                if soft is not None:
                    (out / f"{name}.soft.svg").write_text(soft)
                    softs.append(name)
                    if soft_opacity.setdefault(sid, opacity) != opacity:
                        sys.exit(f"{sid}: soft layers differ in opacity")
            (out / f"{name}.svg").write_text(svg)
        (out / "LICENSE").write_text(pkg.read(spec.get("licence_file", "LICENSE")))
        subsets[sid] = [n for n in names if n in spec["glyphs"]]
        if softs:
            soft_layers[sid] = [n for n in names if n in softs]
        missing = [n for n in names if n not in spec["glyphs"]]
        print(f"{sid}: {len(spec['glyphs'])} icons, falls back for {missing}")

    lines = [
        "// Generated by app/tool/icons/extract_icons.py. Do not edit.",
        "import 'package:material_ui/material_ui.dart';",
        "",
        "/// RommDeck's interface icon vocabulary (design 05 §5.7). Each look's",
        "/// icon set maps it to its own glyphs: `assets/icons/<subset>/<name>.svg`.",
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
        "/// The bundled subsets (`assets/icons/<subset>/`) by a look's icon",
        "/// set and style.",
        "const Map<String, Map<String, String>> kIconSubsetIds = {",
    ]
    by_set = {}
    for sid, spec in SETS.items():
        by_set.setdefault(spec["set"], []).append((spec["style"], sid))
    for set_id, styles in by_set.items():
        lines.append(f"  '{set_id}': {{")
        lines += [f"    '{style}': '{sid}'," for style, sid in styles]
        lines.append("  },")
    lines += [
        "};",
        "",
        "/// The icons each subset has. Others fall back to Tabler.",
        "const Map<String, Set<RdIcon>> kIconSubsets = {",
    ]
    for sid, members in subsets.items():
        lines.append(f"  '{sid}': {{")
        lines += [f"    RdIcon.{n}," for n in members]
        lines.append("  },")
    lines += [
        "};",
        "",
        "/// Two-tone subsets: the icons whose soft layer is a file of its own",
        "/// (`<name>.soft.svg`), drawn under the main layer in its own colour.",
        "const Map<String, Set<RdIcon>> kIconSoftLayers = {",
    ]
    for sid, members in soft_layers.items():
        lines.append(f"  '{sid}': {{")
        lines += [f"    RdIcon.{n}," for n in members]
        lines.append("  },")
    lines += [
        "};",
        "",
        "/// The opacity the set draws its soft layers with.",
        "const Map<String, double> kIconSoftOpacity = {",
    ]
    lines += [f"  '{sid}': {o}," for sid, o in soft_opacity.items()]
    lines += ["};", ""]
    DART.write_text("\n".join(lines))
    # Format it as the rest of the app is, when Dart is on the PATH.
    if shutil.which("dart"):
        subprocess.run(["dart", "format", str(DART)], check=True)
    print(f"wrote {DART.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
