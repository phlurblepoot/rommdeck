#!/usr/bin/env python3
"""Generate a synthetic RomM library for tests.

Every "game" here is a few kilobytes of deterministic pseudo-random bytes with
the right extension and folder. RomM catalogues them like real games (they stay
unidentified, because no metadata provider is configured), which is all the
integration tests need. No real game data is ever created or downloaded.

Usage: make_library.py <output dir>
"""

import hashlib
import sys
from pathlib import Path

# RomM "structure A": <library>/roms/<platform fs_slug>/<files>, <library>/bios/<platform>/<files>
GAMES: dict[str, list[str]] = {
    "nes": ["Test Quest (USA).nes", "Pixel Racer (Europe).nes", "Lantern Keep (Japan).nes"],
    "snes": ["Test Quest II (USA).sfc", "Sky Garden (USA).sfc", "Harbor Lights (Europe).sfc"],
    "gb": ["Tiny Dungeon (World).gb", "Pocket Farm (USA).gb"],
    "gbc": ["Color Caves (USA).gbc"],
    "gba": ["Starfall Tactics (USA).gba", "River Run Advance (Europe).gba"],
    "genesis": ["Blast Track (USA).md"],
}

# Multi-disc and multi-file games live in their own folder.
MULTI: dict[str, dict[str, list[str]]] = {
    "psx": {
        "Twin Discs (USA)": [
            "Twin Discs (USA) (Disc 1).cue",
            "Twin Discs (USA) (Disc 1).bin",
            "Twin Discs (USA) (Disc 2).cue",
            "Twin Discs (USA) (Disc 2).bin",
        ],
    },
}

BIOS: dict[str, list[str]] = {"psx": ["scph-test.bin"]}


def payload(name: str, size: int) -> bytes:
    """Deterministic bytes, so file hashes are stable across runs and machines."""
    out = bytearray()
    counter = 0
    while len(out) < size:
        out += hashlib.sha256(f"{name}:{counter}".encode()).digest()
        counter += 1
    return bytes(out[:size])


def write(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    root = Path(sys.argv[1])
    for platform, names in GAMES.items():
        for name in names:
            write(root / "roms" / platform / name, payload(name, 64 * 1024))
    for platform, folders in MULTI.items():
        for folder, files in folders.items():
            for name in files:
                if name.endswith(".cue"):
                    bin_name = name[:-4] + ".bin"
                    data = f'FILE "{bin_name}" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n'.encode()
                else:
                    data = payload(name, 256 * 1024)
                write(root / "roms" / platform / folder / name, data)
    for platform, names in BIOS.items():
        for name in names:
            write(root / "bios" / platform / name, payload(name, 16 * 1024))
    print(f"synthetic library written to {root}")


if __name__ == "__main__":
    main()
