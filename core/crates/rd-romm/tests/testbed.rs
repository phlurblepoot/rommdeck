//! Integration tests against the local RomM testbed (`./testbed/bootstrap.sh`).
//!
//! ```text
//! RD_TESTBED_54=http://localhost:8541 RD_TESTBED_55=http://localhost:8550 \
//!     cargo test -p rd-romm --test testbed -- --ignored
//! ```

mod common;

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

use chrono::{SubsecRound, Utc};
use common::*;
use futures::StreamExt;
use rd_model::{DeviceId, GameId};
use rd_romm::*;

// ---- pairing -------------------------------------------------------------------

async fn pairing(server: ServerUrl, expect_v2: bool) {
    let admin = Admin::new(&server);
    let client = RommClient::new(server.clone(), ClientConfig::default()).unwrap();
    let info = client.heartbeat().await.unwrap();
    info.ensure_supported().unwrap();
    assert_eq!(info.save_sync_v2, expect_v2, "SAVE_SYNC presence");
    assert_eq!(info.supports_rom_ids_filter(), expect_v2);

    // Device flow: pending, then too fast, then approved by the admin.
    let identifier = uuid::Uuid::new_v4().to_string();
    let request = DeviceAuthRequest::new(&identifier, unique("rd-romm-it-pair"));
    let auth = client.start_device_authorization(&request).await.unwrap();
    assert_eq!(auth.user_code.len(), 8);
    assert!(
        auth.verification_url_complete(&server)
            .as_str()
            .contains(&auth.user_code)
    );
    assert!(matches!(
        client.poll_device_token(&auth).await.unwrap(),
        DevicePoll::Pending
    ));
    assert!(matches!(
        client.poll_device_token(&auth).await.unwrap(),
        DevicePoll::SlowDown
    ));
    admin.approve_device(&auth.user_code).await;
    tokio::time::sleep(auth.interval).await;
    let paired = client.wait_for_device_token(&auth).await.unwrap();
    assert!(paired.token.is_client_token());
    assert_eq!(
        paired.token_id.is_some(),
        expect_v2,
        "5.4.1 does not send the token id"
    );
    let mut scopes = paired.scopes.clone();
    scopes.sort();
    let mut wanted: Vec<String> = DEFAULT_SCOPES.iter().map(|s| (*s).to_owned()).collect();
    wanted.sort();
    assert_eq!(scopes, wanted);

    client.set_token(Some(paired.token.clone()));
    let me = client.current_user().await.unwrap();
    assert_eq!(me.username, ADMIN_USER);
    assert_eq!(
        me.device_id(),
        Some(paired.device_id.clone()),
        "the token is device-bound"
    );

    // Pairing again with the same install identifier reuses the device.
    let anon = RommClient::new(server.clone(), ClientConfig::default()).unwrap();
    let again = anon.start_device_authorization(&request).await.unwrap();
    admin.approve_device(&again.user_code).await;
    let repaired = anon.wait_for_device_token(&again).await.unwrap();
    assert_eq!(repaired.device_id, paired.device_id);

    // A denied request.
    let denied = anon
        .start_device_authorization(&DeviceAuthRequest::new(
            uuid::Uuid::new_v4().to_string(),
            "denied",
        ))
        .await
        .unwrap();
    admin.deny_device(&denied.user_code).await;
    assert!(matches!(
        anon.wait_for_device_token(&denied).await,
        Err(RommError::AccessDenied)
    ));

    // Fallback: a pair code for an existing client token, then device registration.
    let token_id = admin.create_client_token(&unique("rd-romm-it-token")).await;
    let code = admin.pair_code(token_id).await;
    let exchanged = anon.exchange_pair_code(&code.to_lowercase()).await.unwrap();
    assert_eq!(exchanged.token_id.0, token_id);
    assert!(
        exchanged.device_id.is_none(),
        "pair-code tokens are not device-bound"
    );
    let pasted =
        RommClient::with_token(server.clone(), ClientConfig::default(), exchanged.token).unwrap();
    let me = pasted.current_user().await.unwrap();
    assert_eq!(me.current_device_id, None);
    let host = unique("rd-romm-it-host");
    let first = pasted
        .register_device(&DeviceRegistration::new("rd-romm pasted", &host))
        .await
        .unwrap();
    let second = pasted
        .register_device(&DeviceRegistration::new("rd-romm pasted", &host))
        .await
        .unwrap();
    assert!(!first.existing && second.existing);
    assert_eq!(first.device_id, second.device_id);
    // Device rename (Settings → Server → This device).
    let renamed = pasted
        .rename_device(&first.device_id, "rd-romm renamed")
        .await
        .unwrap();
    assert_eq!(renamed.name.as_deref(), Some("rd-romm renamed"));
    let listed = pasted.devices().await.unwrap();
    assert!(
        listed
            .iter()
            .any(|d| d.id == first.device_id.0 && d.name.as_deref() == Some("rd-romm renamed"))
    );
    admin.delete_client_token(token_id).await;
    assert!(pasted.current_user().await.unwrap_err().is_unauthorized());

    // A bad token is a 401.
    let bogus = RommClient::with_token(
        server,
        ClientConfig::default(),
        ApiToken::new("rmm_bogus").unwrap(),
    )
    .unwrap();
    assert!(bogus.current_user().await.unwrap_err().is_unauthorized());
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn device_flow_pairing_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        pairing(s, false).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn device_flow_pairing_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        pairing(s, true).await;
    }
}

// ---- library -------------------------------------------------------------------

async fn lists_every_game(server: ServerUrl) {
    let client = admin_client(&server).await;
    let index = client.rom_id_index(&RomFilter::default()).await.unwrap();
    assert!(
        index.ids.len() >= SEED_GAMES.len(),
        "{} ROMs",
        index.ids.len()
    );
    assert_eq!(index.total, Some(index.ids.len() as i64));
    let identifiers: HashSet<GameId> = client
        .rom_identifiers()
        .await
        .unwrap()
        .into_iter()
        .collect();
    assert_eq!(
        identifiers,
        index.ids.iter().copied().collect::<HashSet<_>>()
    );

    // Every game, hydrated with files, exactly once.
    let mut fetcher = client.fetch_roms(RomFilter::default());
    let mut all = Vec::new();
    while let Some(batch) = fetcher.next_batch().await.unwrap() {
        all.extend(batch);
    }
    assert_eq!(fetcher.total(), Some(index.ids.len()));
    let ids: HashSet<GameId> = all.iter().map(|r| r.id).collect();
    assert_eq!(ids.len(), all.len(), "no duplicates");
    assert_eq!(ids, identifiers);
    let names: HashSet<&str> = all.iter().map(|r| r.fs_name.as_str()).collect();
    for game in SEED_GAMES {
        assert!(names.contains(game), "{game} missing");
    }
    for rom in &all {
        assert!(!rom.files.is_empty(), "{} has no files", rom.fs_name);
        assert!(
            rom.files
                .iter()
                .all(|f| f.sha1_hash.is_some() && f.file_size_bytes > 0)
        );
        assert!(rom.updated_at.is_some());
    }
    let twin = all
        .iter()
        .find(|r| r.fs_name == "Twin Discs (USA)")
        .unwrap();
    assert!(twin.has_multiple_files);
    assert_eq!(twin.files.len(), 4);
    for f in &twin.files {
        assert_eq!(twin.file_rel_path(f), f.file_name);
        assert!(f.is_game_content());
    }

    // Per platform, smallest first, the union is the whole library.
    let mut platforms = client.platforms(None).await.unwrap();
    platforms.retain(|p| p.rom_count > 0);
    platforms.sort_by_key(|p| p.rom_count);
    let mut union = HashSet::new();
    for p in &platforms {
        let roms = client
            .fetch_roms(RomFilter::platform(p.id))
            .collect_all()
            .await
            .unwrap();
        assert_eq!(roms.len() as i64, p.rom_count, "{}", p.slug);
        assert!(roms.iter().all(|r| r.platform_id == p.id));
        union.extend(roms.iter().map(|r| r.id));
    }
    assert_eq!(union, ids);

    // Hydrating a few ids keeps their order (rom_ids on 5.5, per id on 5.4).
    let some: Vec<GameId> = index.ids.iter().rev().take(5).copied().collect();
    let hydrated = client.roms_by_ids(&some).await.unwrap();
    assert_eq!(hydrated.iter().map(|r| r.id).collect::<Vec<_>>(), some);
    assert!(hydrated.iter().all(|r| !r.files.is_empty()));

    // Detail of one game.
    let detail = client.rom_detail(twin.id).await.unwrap();
    assert_eq!(detail.rom.files.len(), 4);
    assert!(detail.raw.get("user_saves").is_some());

    // Deltas: nothing changes in the future, and a hidden or missing id is a 404.
    let future = Utc::now() + chrono::Duration::days(1);
    assert!(client.platforms(Some(future)).await.unwrap().is_empty());
    let none = client
        .rom_id_index(&RomFilter {
            updated_after: Some(future),
            ..RomFilter::default()
        })
        .await
        .unwrap();
    assert!(none.ids.is_empty());
    assert!(
        client
            .rom_detail(GameId(9_999_999))
            .await
            .unwrap_err()
            .is_not_found()
    );
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn library_lists_every_game_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        lists_every_game(s).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn library_lists_every_game_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        lists_every_game(s).await;
    }
}

async fn collections_props_and_firmware(server: ServerUrl) {
    let client = admin_client(&server).await;
    let a = seed_rom(&client, "Sky Garden (USA).sfc").await;
    let b = seed_rom(&client, "Pixel Racer (Europe).nes").await;
    let before = Utc::now() - chrono::Duration::hours(1);

    // A regular collection: create, add, remove, delete.
    let name = unique("rd-romm-it-col");
    let col = client
        .create_collection(&NewCollection {
            name: name.clone(),
            description: "integration test".into(),
            ..NewCollection::default()
        })
        .await
        .unwrap();
    let col = client
        .add_roms_to_collection(col.id, &[a.id, b.id])
        .await
        .unwrap();
    assert_eq!(
        col.rom_ids.iter().copied().collect::<HashSet<_>>(),
        HashSet::from([a.id, b.id])
    );
    let listed = client.collections(Some(before)).await.unwrap();
    assert!(listed.iter().any(|c| c.id == col.id && c.name == name));
    assert!(
        client
            .collection_identifiers()
            .await
            .unwrap()
            .contains(&col.id)
    );
    let col = client
        .remove_roms_from_collection(col.id, &[b.id])
        .await
        .unwrap();
    assert_eq!(col.rom_ids, vec![a.id]);
    client.delete_collection(col.id).await.unwrap();
    assert!(
        !client
            .collection_identifiers()
            .await
            .unwrap()
            .contains(&col.id)
    );
    client.smart_collections(None).await.unwrap();
    client.smart_collection_identifiers().await.unwrap();

    // Per-user props: only the patched field changes; then restore.
    let original = client
        .rom_simple(a.id)
        .await
        .unwrap()
        .rom_user
        .unwrap_or_default();
    let patched = client
        .update_rom_user(
            a.id,
            &RomUserPatch {
                difficulty: Some(7),
                mark_played_now: true,
                ..RomUserPatch::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(patched.difficulty, 7);
    assert_eq!(patched.rating, original.rating, "untouched fields stay");
    assert!(patched.last_played.is_some());
    let recent = client.recently_played(50).await.unwrap();
    assert!(recent.iter().any(|r| r.id == a.id));
    client
        .update_rom_user(
            a.id,
            &RomUserPatch {
                difficulty: Some(original.difficulty.clamp(0, 10) as u8),
                ..RomUserPatch::default()
            },
        )
        .await
        .unwrap();

    // Firmware.
    let firmware = client.firmware(None).await.unwrap();
    let bios = firmware
        .iter()
        .find(|f| f.file_name == "scph-test.bin")
        .expect("seed BIOS");
    assert!(
        client
            .firmware_identifiers()
            .await
            .unwrap()
            .contains(&bios.id)
    );
    let only_psx = client.firmware(Some(bios.platform_id)).await.unwrap();
    assert!(only_psx.iter().all(|f| f.platform_id == bios.platform_id));
    let bytes = client
        .download_firmware(bios.id, &bios.file_name, &DownloadRequest::full())
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(Some(sha1_hex(&bytes)), bios.sha1_hash);
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn library_collections_props_and_firmware_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        collections_props_and_firmware(s).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn library_collections_props_and_firmware_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        collections_props_and_firmware(s).await;
    }
}

// ---- downloads -----------------------------------------------------------------

async fn resumable_download(server: ServerUrl) {
    let client = admin_client(&server).await;
    let twin = seed_rom(&client, "Twin Discs (USA)").await;
    let file = twin
        .files
        .iter()
        .max_by_key(|f| (f.file_size_bytes, f.file_name.clone()))
        .unwrap();
    let size = file.file_size_bytes as u64;
    let cut = size / 3 + 7;

    // Start, then break off part-way.
    let first = client
        .download_rom_file(file.id, &file.file_name, &DownloadRequest::full())
        .await
        .unwrap();
    assert_eq!(
        (first.kind, first.offset, first.total_length),
        (DownloadKind::Full, 0, Some(size))
    );
    let validator = first.validator().expect("ETag or Last-Modified");
    let mut part = Vec::new();
    let mut stream = first.into_stream();
    while (part.len() as u64) < cut {
        part.extend_from_slice(&stream.next().await.unwrap().unwrap());
    }
    drop(stream);
    part.truncate(cut as usize);

    // Resume from the cut with If-Range.
    let rest = client
        .download_rom_file(
            file.id,
            &file.file_name,
            &DownloadRequest::resume(cut, Some(validator.clone())),
        )
        .await
        .unwrap();
    assert_eq!(rest.kind, DownloadKind::Partial);
    assert_eq!(
        (rest.offset, rest.total_length, rest.content_length),
        (cut, Some(size), Some(size - cut))
    );
    part.extend_from_slice(&rest.bytes().await.unwrap());
    assert_eq!(part.len() as u64, size);
    assert_eq!(Some(sha1_hex(&part)), file.sha1_hash, "SHA-1 after resume");

    // A stale validator gets the whole file again.
    let stale = client
        .download_rom_file(
            file.id,
            &file.file_name,
            &DownloadRequest::resume(cut, Some(Validator::ETag("\"stale-0\"".into()))),
        )
        .await
        .unwrap();
    assert_eq!((stale.kind, stale.offset), (DownloadKind::Full, 0));
    drop(stale);

    // Resuming a complete file is a 416 that reports the size.
    let done = client
        .download_rom_file(
            file.id,
            &file.file_name,
            &DownloadRequest::resume(size, Some(validator)),
        )
        .await
        .unwrap();
    assert_eq!(
        (done.kind, done.total_length),
        (DownloadKind::RangeNotSatisfiable, Some(size))
    );

    // A single-file game through the same path, with a name full of spaces and parentheses.
    let gb = seed_rom(&client, "Pocket Farm (USA).gb").await;
    let f = &gb.files[0];
    let bytes = client
        .download_rom_file(f.id, &f.file_name, &DownloadRequest::full())
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(Some(sha1_hex(&bytes)), f.sha1_hash);
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn interrupted_download_resumes_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        resumable_download(s).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn interrupted_download_resumes_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        resumable_download(s).await;
    }
}

// ---- saves (5.4 API, also on 5.5) ------------------------------------------------

const EMULATOR: &str = "rd-romm-it";

/// Let a second pass between two devices' actions. RomM (on MariaDB) keeps
/// `updated_at` and `last_synced_at` to the second, and negotiate decides
/// "changed since the last sync" by comparing them strictly, so actions in
/// the same second as a sync look unchanged. Real devices are never that fast.
async fn tick() {
    tokio::time::sleep(Duration::from_millis(1100)).await;
}

fn client_save(rom: GameId, file_name: &str, slot: &str, bytes: &[u8]) -> ClientSave {
    ClientSave {
        rom_id: rom,
        file_name: file_name.to_owned(),
        slot: Some(slot.to_owned()),
        emulator: Some(EMULATOR.to_owned()),
        content_hash: Some(md5_hex(bytes)),
        updated_at: Utc::now(),
        file_size_bytes: bytes.len() as i64,
    }
}

fn upload(rom: GameId, file_name: &str, slot: &str, device: &DeviceId, bytes: &[u8]) -> SaveUpload {
    let mut up = SaveUpload::new(rom, UploadFile::new(file_name, bytes.to_vec()));
    up.slot = Some(slot.to_owned());
    up.emulator = Some(EMULATOR.to_owned());
    up.device_id = Some(device.clone());
    up.content_hash = Some(md5_hex(bytes));
    up
}

async fn save_round_trip(server: ServerUrl, expect_state_hash: bool) {
    let client = admin_client(&server).await;
    let dev_a = new_device(&client, "a").await;
    let dev_b = new_device(&client, "b").await;
    let rom = seed_rom(&client, "Pocket Farm (USA).gb").await.id;
    let slot = unique("it");
    let file_name = "Pocket Farm (USA).srm";
    let x = random_bytes(8192);
    let in_slot = |ops: &[SyncOperation]| -> Vec<SyncOperation> {
        ops.iter()
            .filter(|o| o.slot.as_deref() == Some(slot.as_str()))
            .cloned()
            .collect()
    };

    // Device A: a new local save, nothing on the server: upload.
    let neg = client
        .negotiate(&NegotiateRequest {
            device_id: Some(dev_a.clone()),
            saves: vec![client_save(rom, file_name, &slot, &x)],
            rom_ids: Some(vec![rom]),
            emulators: Some(vec![EMULATOR.into()]),
            ..NegotiateRequest::default()
        })
        .await
        .unwrap();
    let ops = in_slot(&neg.operations);
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].action, SyncAction::Upload, "{:?}", ops[0]);
    let mut up = upload(rom, file_name, &slot, &dev_a, &x);
    up.session_id = Some(neg.session_id);
    let saved = client.upload_save(&up).await.unwrap();
    assert_eq!(saved.content_hash.as_deref(), Some(md5_hex(&x).as_str()));
    assert_eq!(saved.slot.as_deref(), Some(slot.as_str()));
    assert_eq!(saved.origin_device_id.as_deref(), Some(dev_a.0.as_str()));
    assert_ne!(
        saved.file_name, file_name,
        "slotted uploads get a datetime tag"
    );
    let done = client
        .complete_sync_session(
            neg.session_id,
            &SyncComplete {
                operations_completed: 1,
                ..SyncComplete::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(done.session.status, SyncSessionStatus::Completed);

    tick().await;

    // Device B has nothing: the server offers the download.
    let neg_b = client
        .negotiate(&NegotiateRequest {
            device_id: Some(dev_b.clone()),
            saves: vec![],
            rom_ids: Some(vec![rom]),
            emulators: Some(vec![EMULATOR.into()]),
            ..NegotiateRequest::default()
        })
        .await
        .unwrap();
    let ops = in_slot(&neg_b.operations);
    assert_eq!(ops.len(), 1);
    assert_eq!(
        (ops[0].action, ops[0].save_id),
        (SyncAction::Download, Some(saved.id))
    );
    assert_eq!(
        ops[0].server_content_hash.as_deref(),
        Some(md5_hex(&x).as_str())
    );
    let bytes = client
        .download_save(
            saved.id,
            &SaveDownloadOptions {
                device_id: Some(dev_b.clone()),
                session_id: Some(neg_b.session_id),
                optimistic: false,
            },
        )
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(bytes.as_ref(), &x[..]);
    client
        .confirm_save_downloaded(saved.id, &dev_b, Some(&md5_hex(&bytes)))
        .await
        .unwrap();
    client
        .complete_sync_session(
            neg_b.session_id,
            &SyncComplete {
                operations_completed: 1,
                ..SyncComplete::default()
            },
        )
        .await
        .unwrap();

    tick().await;

    // B plays on and uploads: B holds the slot's head, so no conflict.
    let y = random_bytes(8192);
    let from_b = client
        .upload_save(&upload(rom, file_name, &slot, &dev_b, &y))
        .await
        .unwrap();
    assert_eq!(from_b.origin_device_id.as_deref(), Some(dev_b.0.as_str()));

    tick().await;

    // A also played on its old copy. The slot's head is now B's version, a
    // row A has no baseline for, so negotiate falls back to timestamps and
    // says "upload" (A's copy is newer). The guarded upload is the safety
    // net: it refuses with 409 because the slot moved past A's last sync.
    let z = random_bytes(8192);
    let neg_a = client
        .negotiate(&NegotiateRequest {
            device_id: Some(dev_a.clone()),
            saves: vec![client_save(rom, file_name, &slot, &z)],
            rom_ids: Some(vec![rom]),
            emulators: Some(vec![EMULATOR.into()]),
            ..NegotiateRequest::default()
        })
        .await
        .unwrap();
    let ops = in_slot(&neg_a.operations);
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].save_id, Some(from_b.id), "the head is B's upload");
    assert!(
        matches!(ops[0].action, SyncAction::Upload | SyncAction::Conflict),
        "{:?}",
        ops[0]
    );
    let mut guarded = upload(rom, file_name, &slot, &dev_a, &z);
    guarded.session_id = Some(neg_a.session_id);
    match client.upload_save(&guarded).await {
        Err(RommError::Conflict { detail, .. }) => {
            assert!(detail.unwrap_or_default().contains("since your last sync"))
        }
        other => panic!("expected a 409 conflict, got {other:?}"),
    }
    // "Keep mine" overwrites.
    let mut keep_mine = upload(rom, file_name, &slot, &dev_a, &z);
    keep_mine.overwrite = true;
    let kept = client.upload_save(&keep_mine).await.unwrap();
    client
        .complete_sync_session(
            neg_a.session_id,
            &SyncComplete {
                operations_completed: 1,
                operations_failed: 1,
                ..SyncComplete::default()
            },
        )
        .await
        .unwrap();

    // The same holds the other way round: B's stale copy is "newer" to
    // negotiate (no baseline for A's new row), and the guarded upload refuses it.
    tick().await;
    let stale_b = random_bytes(8192);
    let neg_b = client
        .negotiate(&NegotiateRequest {
            device_id: Some(dev_b.clone()),
            saves: vec![client_save(rom, file_name, &slot, &stale_b)],
            rom_ids: Some(vec![rom]),
            emulators: Some(vec![EMULATOR.into()]),
            ..NegotiateRequest::default()
        })
        .await
        .unwrap();
    let ops = in_slot(&neg_b.operations);
    assert_eq!(ops[0].save_id, Some(kept.id));
    assert_ne!(ops[0].action, SyncAction::Download, "{:?}", ops[0]);
    assert!(
        client
            .upload_save(&upload(rom, file_name, &slot, &dev_b, &stale_b))
            .await
            .unwrap_err()
            .is_conflict()
    );
    client
        .complete_sync_session(neg_b.session_id, &SyncComplete::default())
        .await
        .unwrap();

    let listed = client
        .saves(&SaveQuery {
            rom_id: Some(rom),
            device_id: Some(dev_a.clone()),
            slot: Some(slot.clone()),
            ..SaveQuery::default()
        })
        .await
        .unwrap();
    assert_eq!(listed.len(), 3);
    let head = listed.iter().max_by_key(|s| s.updated_at).unwrap();
    assert_eq!(head.id, kept.id);
    assert_eq!(head.content_hash.as_deref(), Some(md5_hex(&z).as_str()));
    assert!(head.device_syncs.iter().any(|d| d.device_id == dev_a.0));

    // States: upload, list, download.
    let state_bytes = random_bytes(4096);
    let state_name = format!("Pocket Farm (USA).{slot}.state");
    let state = client
        .upload_state(&StateUpload {
            rom_id: rom,
            file: UploadFile::new(&state_name, state_bytes.clone()),
            screenshot: None,
            emulator: Some(EMULATOR.into()),
            emulator_version: None,
            core: Some("gambatte".into()),
            core_version: None,
            device_id: Some(dev_a.clone()),
        })
        .await
        .unwrap();
    assert_eq!(state.file_name, state_name);
    let states = client
        .states(&StateQuery {
            rom_id: Some(rom),
            ..StateQuery::default()
        })
        .await
        .unwrap();
    let listed_state = states.iter().find(|s| s.id == state.id).unwrap();
    assert_eq!(
        listed_state.content_hash.is_some(),
        expect_state_hash,
        "5.4.1 states carry no content_hash"
    );
    if let Some(hash) = &listed_state.content_hash {
        assert_eq!(hash, &md5_hex(&state_bytes));
    }
    let got = client
        .download_state(state.id)
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(got.as_ref(), &state_bytes[..]);

    // Clean up what this run created.
    client.delete_states(&[state.id]).await.unwrap();
    let ids: Vec<SaveId> = listed.iter().map(|s| s.id).collect();
    client.delete_saves(&ids).await.unwrap();
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn save_sync_round_trip_two_devices_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        save_round_trip(s, false).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn save_sync_round_trip_two_devices_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        save_round_trip(s, true).await;
    }
}

// ---- play sessions -------------------------------------------------------------

async fn play_sessions(server: ServerUrl) {
    let client = admin_client(&server).await;
    let device = new_device(&client, "play").await;
    let rom = seed_rom(&client, "Color Caves (USA).gbc").await.id;
    let start = (Utc::now() - chrono::Duration::hours(3)).trunc_subsecs(0)
        + chrono::Duration::milliseconds(400);
    let sessions: Vec<PlaySessionEntry> = (0..3)
        .map(|i| PlaySessionEntry {
            rom_id: Some(rom),
            save_slot: Some("autosave".into()),
            start_time: start + chrono::Duration::minutes(20 * i),
            end_time: start + chrono::Duration::minutes(20 * i + 15),
            duration_ms: 15 * 60 * 1000,
        })
        .collect();

    let first = client
        .record_play_sessions(Some(&device), &sessions)
        .await
        .unwrap();
    assert_eq!(
        (first.created_count, first.skipped_count),
        (3, 0),
        "{first:?}"
    );
    let retry = client
        .record_play_sessions(Some(&device), &sessions)
        .await
        .unwrap();
    assert_eq!(
        (retry.created_count, retry.skipped_count),
        (0, 3),
        "a retry is de-duplicated"
    );

    let listed = client
        .play_sessions(&PlaySessionQuery {
            rom_id: Some(rom),
            device_id: Some(device.clone()),
            start_after: Some(start - chrono::Duration::seconds(5)),
            ..PlaySessionQuery::default()
        })
        .await
        .unwrap();
    assert_eq!(listed.len(), 3);
    let starts: HashSet<_> = listed.iter().filter_map(|s| s.start_time).collect();
    assert!(starts.contains(&start.trunc_subsecs(0)));
    assert!(listed.iter().all(|s| s.duration_ms == 15 * 60 * 1000));

    // Play time can also ride along with a sync session, idempotently.
    let extra = PlaySessionEntry {
        rom_id: Some(rom),
        save_slot: None,
        start_time: start + chrono::Duration::hours(1) + chrono::Duration::minutes(1),
        end_time: start + chrono::Duration::hours(1) + chrono::Duration::minutes(2),
        duration_ms: 60_000,
    };
    for expect_created in [1, 0] {
        let neg = client
            .negotiate(&NegotiateRequest {
                device_id: Some(device.clone()),
                rom_ids: Some(vec![rom]),
                emulators: Some(vec![unique("none")]),
                ..NegotiateRequest::default()
            })
            .await
            .unwrap();
        let done = client
            .complete_sync_session(
                neg.session_id,
                &SyncComplete {
                    play_sessions: Some(vec![extra.clone()]),
                    ..SyncComplete::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(
            done.play_session_ingest.unwrap().created_count,
            expect_created
        );
    }

    // "Now playing".
    let activity = client.activity_heartbeat(rom, &device).await.unwrap();
    assert_eq!(activity.rom_id, Some(rom.0));
    client.clear_activity(&device).await.unwrap();
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn play_sessions_are_idempotent_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        play_sessions(s).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn play_sessions_are_idempotent_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        play_sessions(s).await;
    }
}

// ---- snapshots (5.5) -------------------------------------------------------------

const CORE: &str = "rd-it-core";

fn push(
    file: rd_model::FileId,
    channel: ChannelId,
    device: &DeviceId,
    expected: Tri<SnapshotId>,
    save: &[u8],
    state: Option<&[u8]>,
) -> SnapshotPush {
    let mut manifest = SnapshotManifest::new(file);
    manifest.channel_id = Some(channel);
    manifest.expected_current_id = expected;
    manifest.save = ManifestSave::Hash {
        hash: md5_hex(save),
        shape: SaveShape::Single,
        format: SaveFormat::Native,
    };
    manifest.emulator = Some(EMULATOR.into());
    manifest.core = Some(CORE.into());
    let mut p = SnapshotPush::new(manifest);
    p.device_id = Some(device.clone());
    p.save = Some(UploadFile::new("Tiny Dungeon (World).srm", save.to_vec()));
    if let Some(state) = state {
        p.manifest.states = BTreeMap::from([(
            CORE.to_owned(),
            BTreeMap::from([("1".to_owned(), md5_hex(state))]),
        )]);
        p.states.insert(
            (CORE.into(), "1".into()),
            UploadFile::new("Tiny Dungeon (World).state1", state.to_vec()),
        );
    }
    p
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn snapshot_push_and_pull_55() {
    let Some(server) = testbed("RD_TESTBED_55") else {
        return;
    };
    let client = admin_client(&server).await;
    assert!(client.heartbeat().await.unwrap().save_sync_v2);
    let dev_a = new_device(&client, "snap-a").await;
    let dev_b = new_device(&client, "snap-b").await;
    let rom = seed_rom(&client, "Tiny Dungeon (World).gb").await;
    let file = rom.files[0].id;

    // A channel with a client-chosen UUIDv7.
    let channel_id = ChannelId::new_v7();
    let label = unique("it");
    let channel = client
        .create_channel(file, &label, Some(channel_id))
        .await
        .unwrap();
    assert_eq!(
        (channel.id, channel.label.as_str()),
        (channel_id, label.as_str())
    );
    assert_eq!(channel.current_snapshot_id, None);
    assert!(
        client
            .create_channel(file, &label, Some(channel_id))
            .await
            .unwrap_err()
            .is_conflict()
    );

    // First push into the empty channel; the server asks for the content.
    let (s1, t1) = (random_bytes(2048), random_bytes(4096));
    let first = client
        .push_snapshot(&push(file, channel_id, &dev_a, Tri::Null, &s1, Some(&t1)))
        .await
        .unwrap();
    let PushOutcome::Created(snap1) = first else {
        panic!("{first:?}")
    };
    assert_eq!(snap1.channel_id, Some(channel_id));
    assert_eq!(
        snap1.save.as_ref().unwrap().content_hash.as_deref(),
        Some(md5_hex(&s1).as_str())
    );
    assert_eq!(
        snap1.states[CORE]["1"].content_hash.as_deref(),
        Some(md5_hex(&t1).as_str())
    );
    assert!(snap1.digest.starts_with("sha256:"));

    // The same content again is unchanged.
    let same = client
        .push_snapshot(&push(
            file,
            channel_id,
            &dev_a,
            Tri::Value(snap1.id),
            &s1,
            Some(&t1),
        ))
        .await
        .unwrap();
    assert!(
        matches!(same, PushOutcome::Unchanged(ref s) if s.id == snap1.id),
        "{same:?}"
    );

    // B pulls snapshot 1, holds it and pushes a new save; states carry over.
    let pulled = client.snapshot(snap1.id, true, Some(&dev_b)).await.unwrap();
    assert!(
        pulled
            .held_by
            .iter()
            .any(|h| h.device.id.as_deref() == Some(dev_b.0.as_str()))
    );
    let s2 = random_bytes(2048);
    let second = client
        .push_snapshot(&push(
            file,
            channel_id,
            &dev_b,
            Tri::Value(snap1.id),
            &s2,
            None,
        ))
        .await
        .unwrap();
    let PushOutcome::Created(snap2) = second else {
        panic!("{second:?}")
    };
    assert_eq!(snap2.parent_snapshot_id, Some(snap1.id));
    assert_eq!(
        snap2.states[CORE]["1"].id, snap1.states[CORE]["1"].id,
        "states are carried"
    );

    // A pushes on top of the old snapshot: kept as a branch, 409.
    let s3 = random_bytes(2048);
    let stale = client
        .push_snapshot(&push(
            file,
            channel_id,
            &dev_a,
            Tri::Value(snap1.id),
            &s3,
            None,
        ))
        .await
        .unwrap();
    let PushOutcome::Branched {
        current,
        branch,
        reason,
    } = stale
    else {
        panic!("{stale:?}")
    };
    assert_eq!(current.unwrap().id, snap2.id);
    assert_eq!(branch.kind, SnapshotKind::Branch);
    assert_ne!(reason, ConflictReason::Unknown);

    // A pulls the current snapshot: download its save and state, then hold it.
    let current = client.snapshot(snap2.id, false, None).await.unwrap();
    let save_bytes = client
        .download_save(
            current.save.as_ref().unwrap().id,
            &SaveDownloadOptions::default(),
        )
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(save_bytes.as_ref(), &s2[..]);
    let state_bytes = client
        .download_state(current.states[CORE]["1"].id)
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(state_bytes.as_ref(), &t1[..]);
    let held = client.snapshot(snap2.id, true, Some(&dev_a)).await.unwrap();
    assert!(
        held.held_by
            .iter()
            .any(|h| h.device.id.as_deref() == Some(dev_a.0.as_str()))
    );

    // Discovery by ROM file, and history newest first.
    let channels = client
        .channels(&ChannelQuery {
            rom_file_ids: vec![file],
            device_id: Some(dev_a.clone()),
            ..ChannelQuery::default()
        })
        .await
        .unwrap();
    let ours = channels
        .iter()
        .find(|c| c.id == channel_id)
        .expect("channel listed");
    assert_eq!(ours.current_snapshot_id, Some(snap2.id));
    assert_eq!(ours.current.as_ref().map(|s| s.id), Some(snap2.id));
    let history = client
        .snapshot_history(channel_id, &HistoryQuery::default())
        .await
        .unwrap();
    let pos = |id| history.iter().position(|s| s.id == id).unwrap();
    assert!(pos(snap2.id) < pos(snap1.id));
    let page = client
        .snapshot_history(
            channel_id,
            &HistoryQuery {
                limit: Some(1),
                cursor: Some(history[0].id),
                ..HistoryQuery::default()
            },
        )
        .await
        .unwrap();
    assert!(page.len() <= 1 && page.iter().all(|s| s.id != history[0].id));

    // Pin, unpin, then delete the channel.
    assert!(
        client
            .set_snapshot_pinned(snap2.id, true)
            .await
            .unwrap()
            .is_pinned
    );
    assert!(
        !client
            .set_snapshot_pinned(snap2.id, false)
            .await
            .unwrap()
            .is_pinned
    );
    client.delete_channel(channel_id).await.unwrap();
    tokio::time::sleep(Duration::from_millis(10)).await;
}
