#!/usr/bin/env python3
"""Record real RomM responses from the local testbed as rd-romm fixtures.

    python3 -I record.py http://localhost:8541 5.4.1
    python3 -I record.py http://localhost:8550 5.5.0-beta.1

Writes <version>/<name>.json next to this script. The testbed library is
synthetic (testbed/seed/make_library.py), so the data is safe to commit.
Secrets (tokens, device codes) are replaced with fixed placeholders. The
script creates uniquely named data and never assumes an empty server.
Only the standard library is used.
"""

import base64
import hashlib
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

ADMIN = ("admin", "rommdeck-test")
SCOPES = [
    "me.read", "me.write", "roms.read", "roms.user.read", "roms.user.write",
    "platforms.read", "firmware.read", "assets.read", "assets.write",
    "devices.read", "devices.write", "collections.read", "collections.write",
]
FAKE_TOKEN = "rmm_" + "0" * 64
FAKE_DEVICE_CODE = "d" * 64


class Server:
    def __init__(self, base):
        self.base = base.rstrip("/") + "/api"
        auth = base64.b64encode(f"{ADMIN[0]}:{ADMIN[1]}".encode()).decode()
        self.auth = f"Basic {auth}"

    def call(self, method, path, query=None, json_body=None, form=None, files=None, auth=True):
        url = self.base + path
        if query:
            url += "?" + urllib.parse.urlencode(query, doseq=True)
        headers = {}
        data = None
        if auth:
            headers["Authorization"] = self.auth
        if json_body is not None:
            data = json.dumps(json_body).encode()
            headers["Content-Type"] = "application/json"
        elif form is not None and files is None:
            data = urllib.parse.urlencode(form).encode()
            headers["Content-Type"] = "application/x-www-form-urlencoded"
        elif files is not None:
            boundary = uuid.uuid4().hex
            body = b""
            for name, value in (form or {}).items():
                body += (f"--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n").encode()
                body += value.encode() + b"\r\n"
            for name, (filename, content) in files.items():
                body += (
                    f"--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"{filename}\"\r\n"
                    "Content-Type: application/octet-stream\r\n\r\n"
                ).encode()
                body += content + b"\r\n"
            body += f"--{boundary}--\r\n".encode()
            data = body
            headers["Content-Type"] = f"multipart/form-data; boundary={boundary}"
        req = urllib.request.Request(url, data=data, method=method, headers=headers)
        try:
            with urllib.request.urlopen(req) as resp:
                raw = resp.read()
                status = resp.status
        except urllib.error.HTTPError as err:
            raw = err.read()
            status = err.code
        text = raw.decode() if raw else "null"
        return status, json.loads(text) if text.strip() else None


def redact(value):
    if isinstance(value, dict):
        out = {}
        for k, v in value.items():
            if k in ("access_token", "raw_token") and isinstance(v, str):
                out[k] = FAKE_TOKEN if v.startswith("rmm_") else "jwt-redacted"
            elif k == "refresh_token" and isinstance(v, str):
                out[k] = "jwt-redacted"
            elif k == "device_code" and isinstance(v, str):
                out[k] = FAKE_DEVICE_CODE
            else:
                out[k] = redact(v)
        return out
    if isinstance(value, list):
        return [redact(v) for v in value]
    return value


def main():
    base, version = sys.argv[1], sys.argv[2]
    out_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)), version)
    os.makedirs(out_dir, exist_ok=True)
    s = Server(base)
    v55 = version.startswith("5.5")
    tag = uuid.uuid4().hex[:8]

    def save(name, status, body, expect=None):
        if expect is not None and status != expect:
            raise SystemExit(f"{name}: expected {expect}, got {status}: {body}")
        with open(os.path.join(out_dir, f"{name}.json"), "w") as f:
            json.dump(redact(body), f, indent=1, sort_keys=True)
            f.write("\n")
        print(f"  {name} ({status})")

    def get(name, path, query=None, expect=200):
        status, body = s.call("GET", path, query)
        save(name, status, body, expect)
        return body

    list_flags = {"with_char_index": "false", "with_filter_values": "false"}

    # Capabilities and the user.
    save("heartbeat", *s.call("GET", "/heartbeat", auth=False), 200)
    get("users_me", "/users/me")
    status, body = s.call("POST", "/token", form={
        "grant_type": "password", "username": ADMIN[0], "password": ADMIN[1], "scope": " ".join(SCOPES)}, auth=False)
    save("oauth_token", status, body, 200)

    # Library.
    get("platforms", "/platforms")
    get("platforms_identifiers", "/platforms/identifiers")
    get("roms_identifiers", "/roms/identifiers")
    index = get("roms_id_index", "/roms", {
        **list_flags, "with_rom_id_index": "true", "limit": 1, "with_files": "false",
        "with_provider_metadata": "false"})
    get("roms_page", "/roms", {
        **list_flags, "with_rom_id_index": "false", "limit": 50, "order_by": "id", "with_files": "true",
        "with_provider_metadata": "false"})
    if v55:
        get("roms_by_ids", "/roms", {
            **list_flags, "rom_ids": index["rom_id_index"][:5], "with_files": "true",
            "with_provider_metadata": "false", "with_rom_id_index": "false", "with_total": "false", "limit": 5})
    roms = s.call("GET", "/roms", {**list_flags, "limit": 100, "with_rom_id_index": "false"})[1]["items"]
    by_name = {r["fs_name"]: r for r in roms}
    twin = by_name["Twin Discs (USA)"]
    farm = by_name["Pocket Farm (USA).gb"]
    dungeon = by_name["Tiny Dungeon (World).gb"]
    get("rom_simple", f"/roms/{twin['id']}/simple")
    status, props = s.call("PUT", f"/roms/{farm['id']}/props", {"update_last_played": "true"},
                           json_body={"backlogged": True})
    save("rom_props", status, props, 200)
    get("roms_recently_played", "/roms", {
        **list_flags, "order_by": "last_played", "order_dir": "desc", "last_played": "true", "limit": 10,
        "with_rom_id_index": "false", "with_total": "false", "with_provider_metadata": "false"})

    status, col = s.call("POST", "/collections", {"is_public": "false"}, form={
        "name": f"fixture-{tag}", "description": "recorded fixture"}, files={})
    save("collection_create", status, col, 200)
    status, col = s.call("POST", f"/collections/{col['id']}/roms",
                         json_body={"rom_ids": [farm["id"], twin["id"]]})
    save("collection_add_roms", status, col, 200)
    status, smart = s.call("POST", "/collections/smart", form={
        "name": f"fixture-smart-{tag}", "description": "",
        "filter_criteria": json.dumps({"platform_ids": [farm["platform_id"]]})})
    save("smart_collection_create", status, smart, 200)
    get("collections", "/collections")
    get("collections_smart", "/collections/smart")
    get("collections_identifiers", "/collections/identifiers")
    get("firmware", "/firmware")

    # Pairing.
    ident = str(uuid.uuid4())
    status, init = s.call("POST", "/auth/device/init", json_body={
        "client_device_identifier": ident, "name": f"fixture {tag}", "client": "RommDeck",
        "platform": "linux", "client_version": "0.1.0", "requested_scopes": SCOPES}, auth=False)
    save("device_auth_init", status, init, 201)
    status, body = s.call("POST", "/auth/device/token", json_body={"device_code": init["device_code"]}, auth=False)
    save("device_auth_token_pending", status, body, 400)
    s.call("POST", "/auth/device/approve", json_body={"user_code": init["user_code"], "approved_scopes": SCOPES})
    time.sleep(init["interval"] + 0.5)
    status, token = s.call("POST", "/auth/device/token", json_body={"device_code": init["device_code"]}, auth=False)
    save("device_auth_token", status, token, 200)
    device_id = token["device_id"]

    status, created = s.call("POST", "/client-tokens", json_body={
        "name": f"fixture-{tag}", "scopes": SCOPES, "expires_in": "30d"})
    status, pair = s.call("POST", f"/client-tokens/{created['id']}/pair")
    status, exchanged = s.call("POST", "/client-tokens/exchange", json_body={"code": pair["code"]}, auth=False)
    save("client_token_exchange", status, exchanged, 200)
    s.call("DELETE", f"/client-tokens/{created['id']}")
    status, reg = s.call("POST", "/devices", json_body={
        "name": "fixture device", "platform": "linux", "client": "RommDeck", "client_version": "0.1.0",
        "hostname": f"fixture-{tag}", "sync_mode": "api", "allow_existing": True})
    save("device_register", status, reg, 201)
    get("devices", "/devices")

    # Saves and states (5.4 API).
    slot = f"fixture-{tag}"
    content = os.urandom(1024)
    md5 = hashlib.md5(content).hexdigest()
    status, neg = s.call("POST", "/sync/negotiate", json_body={
        "device_id": device_id, "rom_ids": [farm["id"]], "emulators": ["fixture"],
        "saves": [{"rom_id": farm["id"], "file_name": "Pocket Farm (USA).srm", "slot": slot, "emulator": "fixture",
                   "content_hash": md5, "updated_at": "2026-11-30T12:00:00+00:00", "file_size_bytes": len(content)}]})
    save("sync_negotiate", status, neg, 200)
    status, up = s.call("POST", "/saves", {
        "rom_id": farm["id"], "slot": slot, "emulator": "fixture", "device_id": device_id, "content_hash": md5,
        "overwrite": "false", "session_id": neg["session_id"]}, files={"saveFile": ("Pocket Farm (USA).srm", content)})
    save("save_upload", status, up, 200)
    status, conflict = s.call("POST", "/saves", {
        "rom_id": farm["id"], "slot": slot, "emulator": "fixture", "device_id": reg["device_id"],
        "content_hash": hashlib.md5(b"other").hexdigest(), "overwrite": "false"},
        files={"saveFile": ("Pocket Farm (USA).srm", b"other")})
    save("save_upload_conflict", status, conflict, 409)
    status, done = s.call("POST", f"/sync/sessions/{neg['session_id']}/complete", json_body={
        "operations_completed": 1, "operations_failed": 0,
        "play_sessions": [{"rom_id": farm["id"], "start_time": "2026-11-29T10:00:00Z",
                           "end_time": "2026-11-29T10:30:00Z", "duration_ms": 1800000}]})
    save("sync_complete", status, done, 200)
    status, conf = s.call("POST", f"/saves/{up['id']}/downloaded", json_body={
        "device_id": reg["device_id"], "content_hash": md5})
    save("save_downloaded", status, conf, 200)
    get("saves_list", "/saves", {"rom_id": farm["id"], "device_id": device_id, "slot": slot})
    status, st = s.call("POST", "/states", {"rom_id": farm["id"], "emulator": "fixture", "device_id": device_id},
                        files={"stateFile": (f"Pocket Farm (USA).{tag}.state", os.urandom(512))})
    save("state_upload", status, st, 200)
    get("states_list", "/states", {"rom_id": farm["id"]})

    # Play sessions and activity.
    status, ingest = s.call("POST", "/play-sessions", json_body={"device_id": device_id, "sessions": [
        {"rom_id": farm["id"], "save_slot": "autosave", "start_time": "2026-11-28T20:00:00Z",
         "end_time": "2026-11-28T21:00:00Z", "duration_ms": 3600000}]})
    save("play_sessions_ingest", status, ingest, 201)
    status, again = s.call("POST", "/play-sessions", json_body={"device_id": device_id, "sessions": [
        {"rom_id": farm["id"], "save_slot": "autosave", "start_time": "2026-11-28T20:00:00Z",
         "end_time": "2026-11-28T21:00:00Z", "duration_ms": 3600000}]})
    save("play_sessions_ingest_duplicate", status, again, 201)
    get("play_sessions_list", "/play-sessions", {"device_id": device_id, "rom_id": farm["id"]})
    status, act = s.call("POST", "/activity/heartbeat", json_body={"rom_id": farm["id"], "device_id": device_id})
    save("activity_heartbeat", status, act, 200)
    s.call("DELETE", "/activity/heartbeat", {"device_id": device_id})

    if v55:
        file_id = dungeon_file = s.call("GET", f"/roms/{dungeon['id']}/simple")[1]["files"][0]["id"]
        channel_id = str(uuid.uuid4())
        status, channel = s.call("POST", "/channels", json_body={
            "rom_file_id": dungeon_file, "label": f"fixture-{tag}", "id": channel_id})
        save("channel_create", status, channel, 201)
        save_bytes, state_bytes = os.urandom(2048), os.urandom(1024)
        manifest = {
            "rom_file_id": file_id, "channel_id": channel_id, "expected_current_id": None,
            "save": {"hash": hashlib.md5(save_bytes).hexdigest(), "shape": "SINGLE", "format": "native"},
            "states": {"fixture-core": {"1": hashlib.md5(state_bytes).hexdigest()}},
            "emulator": "fixture", "core": "fixture-core"}
        q = {"device_id": device_id}
        status, missing = s.call("POST", "/snapshots", q, form={"manifest": json.dumps(manifest)}, files={})
        save("snapshot_push_missing", status, missing, 400)
        status, snap1 = s.call("POST", "/snapshots", q, form={"manifest": json.dumps(manifest)}, files={
            "save": ("Tiny Dungeon (World).srm", save_bytes),
            "state:fixture-core:1": ("Tiny Dungeon (World).state1", state_bytes)})
        save("snapshot_push_created", status, snap1, 201)
        manifest["expected_current_id"] = snap1["id"]
        status, same = s.call("POST", "/snapshots", q, form={"manifest": json.dumps(manifest)}, files={})
        save("snapshot_push_unchanged", status, same, 200)
        newer = os.urandom(2048)
        manifest2 = {**manifest, "save": {"hash": hashlib.md5(newer).hexdigest(), "shape": "SINGLE",
                                          "format": "native"}, "states": {}}
        status, snap2 = s.call("POST", "/snapshots", {"device_id": reg["device_id"]},
                               form={"manifest": json.dumps(manifest2)},
                               files={"save": ("Tiny Dungeon (World).srm", newer)})
        save("snapshot_push_second", status, snap2, 201)
        stale = os.urandom(2048)
        manifest3 = {**manifest, "save": {"hash": hashlib.md5(stale).hexdigest(), "shape": "SINGLE",
                                          "format": "native"}, "states": {}}
        status, branched = s.call("POST", "/snapshots", q, form={"manifest": json.dumps(manifest3)},
                                  files={"save": ("Tiny Dungeon (World).srm", stale)})
        save("snapshot_push_branched", status, branched, 409)
        get("snapshot_get_hold", f"/snapshots/{snap2['id']}", {"hold": "true", "device_id": device_id})
        get("snapshot_history", "/snapshots", {"channel_id": channel_id, "device_id": device_id})
        get("channels_list", "/channels", {"rom_file_id": [file_id], "device_id": device_id})
        s.call("DELETE", f"/channels/{channel_id}")

    # Detail last, so it lists the saves, states and channels made above.
    get("rom_detail", f"/roms/{farm['id']}")
    get("rom_detail_multi_file", f"/roms/{twin['id']}")


if __name__ == "__main__":
    main()
