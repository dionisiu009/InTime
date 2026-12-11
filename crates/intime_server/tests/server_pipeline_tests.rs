use intime_core::GEMINI_EMBEDDING_2_MODEL;
use intime_server::db::{ServerStorage, SyncObjectPayload};
use intime_server::gemini::{mask_api_key, GeminiKeyPool};

fn make_payload(id: &str, title: &str, hash: &str) -> SyncObjectPayload {
    SyncObjectPayload {
        object_id: id.to_string(),
        object_type: "note".to_string(),
        project_id: "proj-1".to_string(),
        title: title.to_string(),
        description: "Body".to_string(),
        tags: vec!["Rust".to_string()],
        metadata_json: "{}".to_string(),
        attachment_mime: None,
        attachment_base64: None,
        content_hash: hash.to_string(),
        deleted: false,
    }
}

#[test]
fn test_one_hour_idle_debounce_and_multi_client_reset() {
    let mut db = ServerStorage::open_in_memory().unwrap();
    let t0 = 10_000i64;
    let debounce = 3600i64;

    // 1. Client A pushes object at t0 -> NOT immediately due
    let res1 = db
        .sync_objects(
            "default",
            "client-a",
            &[make_payload("obj-1", "Draft v1", "hash-v1")],
            t0,
        )
        .unwrap();
    assert_eq!(res1.updated, 1);
    assert_eq!(res1.pending_embeddings, 1);

    // At t0 + 3599 -> still NOT due
    let due_before = db
        .list_due_objects(Some("default"), debounce, t0 + 3599, 10)
        .unwrap();
    assert!(due_before.is_empty());

    // 2. Client B re-syncs SAME content_hash at t0 + 1800 -> timer must NOT reset!
    let res2 = db
        .sync_objects(
            "default",
            "client-b",
            &[make_payload("obj-1", "Draft v1", "hash-v1")],
            t0 + 1800,
        )
        .unwrap();
    assert_eq!(res2.unchanged, 1);

    let due_at_1h = db
        .list_due_objects(Some("default"), debounce, t0 + 3600, 10)
        .unwrap();
    assert_eq!(due_at_1h.len(), 1);
    assert_eq!(due_at_1h[0].object_id, "obj-1");

    // 3. Client B edits object (new content_hash) at t0 + 3500 -> timer resets to t0 + 3500!
    let res3 = db
        .sync_objects(
            "default",
            "client-b",
            &[make_payload("obj-1", "Draft v2", "hash-v2")],
            t0 + 3500,
        )
        .unwrap();
    assert_eq!(res3.updated, 1);

    // At t0 + 3600 -> NOT due because Client B touched it 100s ago!
    let due_reset = db
        .list_due_objects(Some("default"), debounce, t0 + 3600, 10)
        .unwrap();
    assert!(due_reset.is_empty());

    // At t0 + 3500 + 3600 -> NOW due!
    let due_after_edit = db
        .list_due_objects(Some("default"), debounce, t0 + 3500 + 3600, 10)
        .unwrap();
    assert_eq!(due_after_edit.len(), 1);
    assert_eq!(due_after_edit[0].content_hash, "hash-v2");
}

#[test]
fn test_new_embedding_overwrites_old_and_cas_protects_concurrent_edit() {
    let mut db = ServerStorage::open_in_memory().unwrap();
    let t0 = 50_000i64;

    db.sync_objects(
        "default",
        "client-a",
        &[make_payload("obj-1", "Title v1", "hash-1")],
        t0,
    )
    .unwrap();

    // Save embedding v1
    let mut v1 = vec![0.0f64; 768];
    v1[0] = 1.0;
    assert!(db
        .save_embedding("default", "obj-1", "hash-1", &v1, t0 + 3700)
        .unwrap());

    let pulled_v1 = db.list_embeddings_since("default", None).unwrap();
    assert_eq!(pulled_v1.len(), 1);
    assert_eq!(pulled_v1[0].model, GEMINI_EMBEDDING_2_MODEL);
    assert!((pulled_v1[0].vector[0] - 1.0).abs() < 1e-6);

    // Client edits object to hash-2 while another worker tries saving stale hash-1
    db.sync_objects(
        "default",
        "client-b",
        &[make_payload("obj-1", "Title v2", "hash-2")],
        t0 + 4000,
    )
    .unwrap();

    assert!(
        !db.save_embedding("default", "obj-1", "hash-1", &v1, t0 + 4001)
            .unwrap(),
        "Stale embedding for hash-1 must be rejected when object moved to hash-2"
    );
    let status_mid = db.get_status(Some("default"), 3600, t0 + 4002).unwrap();
    assert_eq!(status_mid.pending_count, 1);

    // Save new embedding v2 for hash-2 -> overwrites old v1 row cleanly
    let mut v2 = vec![0.0f64; 768];
    v2[5] = 1.0;
    assert!(db
        .save_embedding("default", "obj-1", "hash-2", &v2, t0 + 7700)
        .unwrap());

    let pulled_v2 = db.list_embeddings_since("default", None).unwrap();
    assert_eq!(pulled_v2.len(), 1);
    assert_eq!(pulled_v2[0].content_hash, "hash-2");
    assert!(pulled_v2[0].vector[0].abs() < 1e-6);
    assert!((pulled_v2[0].vector[5] - 1.0).abs() < 1e-6);

    let status_end = db.get_status(Some("default"), 3600, t0 + 7701).unwrap();
    assert_eq!(status_end.pending_count, 0);
}

#[test]
fn test_key_pool_failover_and_cooldown_recovery() {
    let mut pool = GeminiKeyPool::new(vec!["key-alpha".into(), "key-beta".into()]);
    let t = 1_000i64;

    let (idx1, k1) = pool.pick_key(t).unwrap();
    assert_eq!(k1, "key-alpha");

    // Quota / 429 on first key -> puts key-alpha in 60s cooldown, immediate failover to key-beta
    pool.mark_rate_limited(idx1, t, 60);
    let (idx2, k2) = pool.pick_key(t).unwrap();
    assert_eq!(k2, "key-beta");

    // If key-beta also hits 429 -> returns None until cooldown expires
    pool.mark_rate_limited(idx2, t, 60);
    assert!(pool.pick_key(t + 10).is_none());

    // After 60s cooldown -> key-alpha recovers cleanly
    let (_, recovered) = pool.pick_key(t + 60).unwrap();
    assert_eq!(recovered, "key-alpha");
}

#[test]
fn test_trusted_device_revoke_and_pairing_token() {
    let db = ServerStorage::open_in_memory().unwrap();
    let t0 = 100_000i64;

    assert!(db
        .record_device_sync("dev-laptop", "default", Some("Linux Desktop"), t0)
        .unwrap());
    assert!(db
        .record_device_sync("dev-laptop", "default", None, t0 + 20)
        .unwrap());

    let list1 = db.list_devices().unwrap();
    assert_eq!(list1.len(), 1);
    assert_eq!(list1[0].sync_count, 2);
    assert_eq!(list1[0].status, "active");

    assert!(db.set_device_status("dev-laptop", "revoked").unwrap());
    assert!(db.is_device_revoked("dev-laptop").unwrap());
    assert!(!db
        .record_device_sync("dev-laptop", "default", None, t0 + 30)
        .unwrap());

    assert!(db.set_device_status("dev-laptop", "active").unwrap());
    assert!(!db.is_device_revoked("dev-laptop").unwrap());

    let tok = db.create_pairing_token("default", t0).unwrap();
    assert_eq!(tok.code.len(), 6);
    assert!(tok.code.chars().all(|c| c.is_ascii_digit()));
    assert_eq!(tok.expires_at, t0 + 600);
    assert_eq!(db.list_active_pairing_tokens(t0 + 100).unwrap().len(), 1);
    assert!(db.list_active_pairing_tokens(t0 + 601).unwrap().is_empty());
}

#[test]
fn test_dashboard_object_statuses_reembed_and_storage_compact() {
    let mut db = ServerStorage::open_in_memory().unwrap();
    let t0 = 200_000i64;

    let mut del_payload = make_payload("obj-del", "Deleted note", "hash-del");
    del_payload.deleted = false;
    db.sync_objects(
        "default",
        "client-a",
        &[
            make_payload("obj-live", "Live note", "hash-live"),
            del_payload,
        ],
        t0,
    )
    .unwrap();

    // Waiting debounce at t0 + 100
    let rows_wait = db.list_dashboard_objects(Some("default"), 3600, t0 + 100).unwrap();
    assert_eq!(rows_wait.len(), 2);
    let live_wait = rows_wait.iter().find(|r| r.object_id == "obj-live").unwrap();
    assert_eq!(live_wait.status, "waiting_debounce");
    assert_eq!(live_wait.remaining_debounce_sec, 3500);

    // Ready now at t0 + 3600
    let rows_ready = db.list_dashboard_objects(Some("default"), 3600, t0 + 3600).unwrap();
    let live_ready = rows_ready.iter().find(|r| r.object_id == "obj-live").unwrap();
    assert_eq!(live_ready.status, "ready_now");

    // Save embedding -> becomes embedded
    let mut vec = vec![0.0f64; 768];
    vec[0] = 1.0;
    db.save_embedding("default", "obj-live", "hash-live", &vec, t0 + 3605)
        .unwrap();
    let rows_done = db.list_dashboard_objects(Some("default"), 3600, t0 + 3610).unwrap();
    let live_done = rows_done.iter().find(|r| r.object_id == "obj-live").unwrap();
    assert_eq!(live_done.status, "embedded");

    // Manual reembed marks it ready_now immediately
    assert!(db.mark_object_for_reembed("default", "obj-live").unwrap());
    let rows_re = db.list_dashboard_objects(Some("default"), 3600, t0 + 3611).unwrap();
    let live_re = rows_re.iter().find(|r| r.object_id == "obj-live").unwrap();
    assert_eq!(live_re.status, "ready_now");

    // Mark obj-del as tombstone and compact_storage()
    let mut tomb = make_payload("obj-del", "Deleted note", "hash-del");
    tomb.deleted = true;
    db.sync_objects("default", "client-a", &[tomb], t0 + 3620)
        .unwrap();
    assert_eq!(db.count_deleted_tombstones().unwrap(), 1);
    let purged = db.compact_storage().unwrap();
    assert_eq!(purged, 1);
    assert_eq!(db.count_deleted_tombstones().unwrap(), 0);
}

#[test]
fn test_key_pool_masked_summaries_and_remove_reset() {
    assert_eq!(mask_api_key("short"), "••••••••");
    assert_eq!(mask_api_key("AIzaSyA1B2C3D4E5F6G7H8I9J0"), "AIzaSy••••••I9J0");

    let t = 5_000i64;
    let mut pool = GeminiKeyPool::new(vec![
        "AIzaSyFirstKeyValue1234".into(),
        "AIzaSySecondKeyValue5678".into(),
    ]);
    pool.mark_rate_limited(0, t, 60);
    pool.mark_success(1);

    let sum1 = pool.list_summaries(t + 5);
    assert_eq!(sum1.len(), 2);
    assert_eq!(sum1[0].status, "rate_limited");
    assert_eq!(sum1[0].cooldown_remaining_sec, 55);
    assert_eq!(sum1[1].status, "healthy");
    assert_eq!(sum1[1].ok_count, 1);

    pool.reset_cooldowns();
    let sum2 = pool.list_summaries(t + 5);
    assert_eq!(sum2[0].status, "healthy");
    assert_eq!(sum2[0].cooldown_remaining_sec, 0);

    assert!(pool.remove_key(0));
    assert!(!pool.remove_key(99));
    assert_eq!(pool.len(), 1);
}
