# Testbed

Two disposable RomM servers for development and integration tests:

| Server | URL | Why |
|---|---|---|
| RomM 5.4.1 | http://localhost:8541 | The stable API: slots plus negotiate save sync |
| RomM 5.5.0-beta.1 | http://localhost:8550 | Adds channels and snapshots |

```bash
./bootstrap.sh          # start both, create the admin, scan the library
./bootstrap.sh 54       # only 5.4.1
./bootstrap.sh down     # stop and delete everything
```

- **Admin login:** `admin` / `rommdeck-test`. For local testing only.
- **The library is synthetic.** `seed/make_library.py` writes deterministic random bytes under the right names and folders: 13 games across NES, SNES, GB, GBC, GBA, Genesis and a two-disc PlayStation game, plus one BIOS file. RomM catalogues them as unidentified games. They are not playable, and no real game data is ever used.
- **All server data lives in tmpfs**, so every start is a clean slate.
- Requires Docker. `IPV4_ONLY=true` is set because some CI and sandbox hosts have no IPv6.
