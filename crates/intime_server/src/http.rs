use std::collections::HashMap;
use std::convert::Infallible;
use std::fs;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use bytes::Bytes;
use http::{header, Method, Request, Response, StatusCode};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::server::conn::http1::Builder as Http1Builder;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tokio::net::TcpListener;

use crate::db::{now_unix_ts, SyncObjectPayload};
use crate::gemini::mask_api_key;
use crate::worker::{process_due_batch, process_single_object};
use crate::ServerState;

type RespBody = Full<Bytes>;
const DASHBOARD_HTML: &str = include_str!("dashboard.html");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SyncObjectsRequest {
    space_id: String,
    client_id: String,
    #[serde(default)]
    device_name: Option<String>,
    objects: Vec<SyncObjectPayload>,
    #[serde(default)]
    api_keys: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ProcessNowRequest {
    space_id: Option<String>,
    #[serde(default = "default_true")]
    ignore_debounce: bool,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddKeyRequest {
    api_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoveKeyRequest {
    index: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReembedObjectRequest {
    space_id: String,
    object_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeviceStatusRequest {
    client_id: String,
    status: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CreatePairingRequest {
    space_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct UpdateConfigRequest {
    debounce_seconds: Option<i64>,
    soul_md: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusResponse {
    online: bool,
    model: String,
    debounce_seconds: i64,
    key_count: usize,
    healthy_key_count: usize,
    total_objects: usize,
    embedded_count: usize,
    pending_count: usize,
    ready_now_count: usize,
    next_eligible_in_sec: Option<i64>,
    server_time: i64,
}

fn parse_query(query: Option<&str>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(q) = query else {
        return map;
    };
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(percent_decode(k), percent_decode(v));
        } else {
            map.insert(percent_decode(pair), String::new());
        }
    }
    map
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn json_response<T: Serialize>(status: StatusCode, payload: &T) -> Response<RespBody> {
    let body = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::ACCESS_CONTROL_ALLOW_METHODS, "GET, POST, OPTIONS")
        .header(header::ACCESS_CONTROL_ALLOW_HEADERS, "Content-Type")
        .body(Full::new(Bytes::from(body)))
        .unwrap()
}

fn html_response(html: &str) -> Response<RespBody> {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Full::new(Bytes::from(html.as_bytes().to_vec())))
        .unwrap()
}

fn error_response(status: StatusCode, msg: &str) -> Response<RespBody> {
    json_response(status, &serde_json::json!({ "error": msg }))
}

async fn read_json<T: DeserializeOwned>(req: Request<Incoming>) -> Result<T, Response<RespBody>> {
    let body_bytes = req
        .into_body()
        .collect()
        .await
        .map_err(|e| error_response(StatusCode::BAD_REQUEST, &format!("Failed to read body: {e}")))?
        .to_bytes();
    serde_json::from_slice::<T>(&body_bytes)
        .map_err(|e| error_response(StatusCode::BAD_REQUEST, &format!("Invalid JSON payload: {e}")))
}

fn file_size_or_zero(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn wal_size_or_zero(db_path: &Path) -> u64 {
    let mut os = db_path.as_os_str().to_os_string();
    os.push("-wal");
    file_size_or_zero(Path::new(&os))
}

pub async fn handle_request(
    req: Request<Incoming>,
    state: Arc<ServerState>,
) -> Result<Response<RespBody>, Infallible> {
    if req.method() == Method::OPTIONS {
        return Ok(Response::builder()
            .status(StatusCode::NO_CONTENT)
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .header(header::ACCESS_CONTROL_ALLOW_METHODS, "GET, POST, OPTIONS")
            .header(header::ACCESS_CONTROL_ALLOW_HEADERS, "Content-Type")
            .body(Full::new(Bytes::new()))
            .unwrap());
    }

    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let query_params = parse_query(req.uri().query());
    let ua_header = req
        .headers()
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    match (method, path.as_str()) {
        (Method::GET, "/") | (Method::GET, "/dashboard") => Ok(html_response(DASHBOARD_HTML)),

        (Method::GET, "/api/v1/health") | (Method::GET, "/api/v1/embeddings/status") => {
            let space_id = query_params.get("space_id").map(String::as_str);
            let now = now_unix_ts();
            let eff_debounce = state.effective_debounce_secs();
            let (key_count, healthy_key_count) = state.embedder.key_stats();
            let stats = {
                let Ok(db) = state.db.lock() else {
                    return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB lock poisoned"));
                };
                match db.get_status(space_id, eff_debounce, now) {
                    Ok(s) => s,
                    Err(e) => return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, &e)),
                }
            };
            Ok(json_response(
                StatusCode::OK,
                &StatusResponse {
                    online: true,
                    model: state.config.embedding_model.clone(),
                    debounce_seconds: eff_debounce,
                    key_count,
                    healthy_key_count,
                    total_objects: stats.total_objects,
                    embedded_count: stats.embedded_count,
                    pending_count: stats.pending_count,
                    ready_now_count: stats.ready_now_count,
                    next_eligible_in_sec: stats.next_eligible_in_sec,
                    server_time: now,
                },
            ))
        }

        (Method::POST, "/api/v1/sync/objects") => {
            let payload: SyncObjectsRequest = match read_json(req).await {
                Ok(p) => p,
                Err(resp) => return Ok(resp),
            };
            if !payload.api_keys.is_empty() {
                state.embedder.merge_keys(&payload.api_keys);
            }
            let now = now_unix_ts();
            let device_hint = payload
                .device_name
                .as_deref()
                .or(ua_header.as_deref());
            let result = {
                let Ok(mut db) = state.db.lock() else {
                    return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB lock poisoned"));
                };
                match db.record_device_sync(&payload.client_id, &payload.space_id, device_hint, now) {
                    Ok(true) => {}
                    Ok(false) => {
                        state.push_event(
                            "warn",
                            "auth",
                            format!("Відхилено синк від заблокованого пристрою {}", payload.client_id),
                        );
                        return Ok(error_response(StatusCode::FORBIDDEN, "Device access revoked"));
                    }
                    Err(e) => return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, &e)),
                }
                db.sync_objects(&payload.space_id, &payload.client_id, &payload.objects, now)
            };
            match result {
                Ok(res) => {
                    if res.updated > 0 || res.deleted > 0 {
                        state.push_event(
                            "info",
                            "sync",
                            format!(
                                "Синк [{}] від {}: оновлено {}, видалено {}, без змін {}",
                                payload.space_id,
                                payload.client_id.chars().take(8).collect::<String>(),
                                res.updated,
                                res.deleted,
                                res.unchanged
                            ),
                        );
                    }
                    Ok(json_response(StatusCode::OK, &res))
                }
                Err(e) => Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, &e)),
            }
        }

        (Method::GET, "/api/v1/sync/embeddings") => {
            let space_id = query_params
                .get("space_id")
                .map(String::as_str)
                .unwrap_or("default");
            let client_id = query_params.get("client_id").map(String::as_str);
            let since_ts = query_params.get("since").and_then(|s| s.parse::<i64>().ok());
            let now = now_unix_ts();
            let list = {
                let Ok(db) = state.db.lock() else {
                    return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB lock poisoned"));
                };
                if let Some(cid) = client_id {
                    if db.is_device_revoked(cid).unwrap_or(false) {
                        return Ok(error_response(StatusCode::FORBIDDEN, "Device access revoked"));
                    }
                }
                match db.list_embeddings_since(space_id, since_ts) {
                    Ok(items) => items,
                    Err(e) => return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, &e)),
                }
            };
            Ok(json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "model": state.config.embedding_model,
                    "serverTime": now,
                    "embeddings": list,
                }),
            ))
        }

        (Method::POST, "/api/v1/embeddings/process-now") => {
            let req_opts: ProcessNowRequest = match req.into_body().collect().await {
                Ok(c) => {
                    let b = c.to_bytes();
                    if b.is_empty() {
                        ProcessNowRequest::default()
                    } else {
                        match serde_json::from_slice(&b) {
                            Ok(p) => p,
                            Err(e) => {
                                return Ok(error_response(
                                    StatusCode::BAD_REQUEST,
                                    &format!("Invalid JSON payload: {e}"),
                                ))
                            }
                        }
                    }
                }
                Err(e) => {
                    return Ok(error_response(
                        StatusCode::BAD_REQUEST,
                        &format!("Failed to read body: {e}"),
                    ))
                }
            };

            let batch = process_due_batch(
                &state,
                req_opts.space_id.as_deref(),
                req_opts.ignore_debounce,
                req_opts.limit.unwrap_or(100),
            )
            .await;

            let sid = req_opts.space_id.as_deref().unwrap_or("default");
            let embeddings = state
                .db
                .lock()
                .ok()
                .and_then(|db| db.list_embeddings_since(sid, None).ok())
                .unwrap_or_default();

            Ok(json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "model": state.config.embedding_model,
                    "processed": batch.processed,
                    "failed": batch.failed,
                    "remainingPending": batch.remaining_pending,
                    "lastError": batch.last_error,
                    "embeddings": embeddings,
                }),
            ))
        }

        (Method::GET, "/api/v1/dashboard/overview") => {
            let space_filter = query_params
                .get("space_id")
                .map(String::as_str)
                .filter(|s| !s.is_empty() && *s != "__all__");
            let now = now_unix_ts();
            let eff_debounce = state.effective_debounce_secs();
            let keys = state.embedder.list_key_summaries();
            let activity_log = state.list_events();
            let soul_md = state.read_soul_md();

            let (queue, spaces, devices, pairing_tokens, objects, tombstones_count) = {
                let Ok(db) = state.db.lock() else {
                    return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB lock poisoned"));
                };
                let queue = db
                    .get_status(space_filter, eff_debounce, now)
                    .map_err(|e| error_response(StatusCode::INTERNAL_SERVER_ERROR, &e));
                let queue = match queue {
                    Ok(v) => v,
                    Err(resp) => return Ok(resp),
                };
                let spaces = db.list_spaces_summary(eff_debounce, now).unwrap_or_default();
                let devices = db.list_devices().unwrap_or_default();
                let pairing = db.list_active_pairing_tokens(now).unwrap_or_default();
                let objects = db
                    .list_dashboard_objects(space_filter, eff_debounce, now)
                    .unwrap_or_default();
                let tombstones = db.count_deleted_tombstones().unwrap_or(0);
                (queue, spaces, devices, pairing, objects, tombstones)
            };

            Ok(json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "online": true,
                    "version": env!("CARGO_PKG_VERSION"),
                    "bindAddr": state.config.bind_addr,
                    "dbPath": state.config.db_path.to_string_lossy(),
                    "dbSizeBytes": file_size_or_zero(&state.config.db_path),
                    "walSizeBytes": wal_size_or_zero(&state.config.db_path),
                    "tombstonesCount": tombstones_count,
                    "uptimeSec": (now - state.started_at).max(0),
                    "serverTime": now,
                    "model": state.config.embedding_model,
                    "debounceSeconds": eff_debounce,
                    "pollIntervalSeconds": state.config.poll_interval_secs,
                    "queue": queue,
                    "spaces": spaces,
                    "keys": keys,
                    "devices": devices,
                    "pairingTokens": pairing_tokens,
                    "objects": objects,
                    "activityLog": activity_log,
                    "soulMd": soul_md,
                }),
            ))
        }

        (Method::POST, "/api/v1/dashboard/keys/add") => {
            let body: AddKeyRequest = match read_json(req).await {
                Ok(p) => p,
                Err(resp) => return Ok(resp),
            };
            let trimmed = body.api_key.trim();
            if trimmed.is_empty() {
                return Ok(error_response(StatusCode::BAD_REQUEST, "API key must not be empty"));
            }
            state.embedder.merge_keys(&[trimmed.to_string()]);
            state.push_event(
                "ok",
                "keys",
                format!("Додано API-ключ {}", mask_api_key(trimmed)),
            );
            Ok(json_response(
                StatusCode::OK,
                &serde_json::json!({ "ok": true, "keys": state.embedder.list_key_summaries() }),
            ))
        }

        (Method::POST, "/api/v1/dashboard/keys/remove") => {
            let body: RemoveKeyRequest = match read_json(req).await {
                Ok(p) => p,
                Err(resp) => return Ok(resp),
            };
            let removed = state.embedder.remove_key(body.index);
            if removed {
                state.push_event("warn", "keys", format!("Видалено API-ключ #{}", body.index + 1));
            }
            Ok(json_response(
                StatusCode::OK,
                &serde_json::json!({ "ok": removed, "keys": state.embedder.list_key_summaries() }),
            ))
        }

        (Method::POST, "/api/v1/dashboard/keys/reset") => {
            state.embedder.reset_cooldowns();
            state.push_event("ok", "keys", "Скинуто cooldown для всіх API-ключів");
            Ok(json_response(
                StatusCode::OK,
                &serde_json::json!({ "ok": true, "keys": state.embedder.list_key_summaries() }),
            ))
        }

        (Method::POST, "/api/v1/dashboard/objects/reembed") => {
            let body: ReembedObjectRequest = match read_json(req).await {
                Ok(p) => p,
                Err(resp) => return Ok(resp),
            };
            match process_single_object(&state, &body.space_id, &body.object_id).await {
                Ok(updated) => Ok(json_response(
                    StatusCode::OK,
                    &serde_json::json!({ "ok": updated }),
                )),
                Err(e) => Ok(error_response(StatusCode::BAD_GATEWAY, &e)),
            }
        }

        (Method::POST, "/api/v1/dashboard/devices/status") => {
            let body: DeviceStatusRequest = match read_json(req).await {
                Ok(p) => p,
                Err(resp) => return Ok(resp),
            };
            let updated = {
                let Ok(db) = state.db.lock() else {
                    return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB lock poisoned"));
                };
                match db.set_device_status(&body.client_id, &body.status) {
                    Ok(u) => u,
                    Err(e) => return Ok(error_response(StatusCode::BAD_REQUEST, &e)),
                }
            };
            if updated {
                state.push_event(
                    if body.status == "revoked" { "warn" } else { "ok" },
                    "auth",
                    format!(
                        "Статус пристрою {} змінено на «{}»",
                        body.client_id.chars().take(10).collect::<String>(),
                        body.status
                    ),
                );
            }
            Ok(json_response(StatusCode::OK, &serde_json::json!({ "ok": updated })))
        }

        (Method::POST, "/api/v1/dashboard/pairing") => {
            let body: CreatePairingRequest = match req.into_body().collect().await {
                Ok(c) => {
                    let b = c.to_bytes();
                    if b.is_empty() {
                        CreatePairingRequest::default()
                    } else {
                        serde_json::from_slice(&b).unwrap_or_default()
                    }
                }
                Err(_) => CreatePairingRequest::default(),
            };
            let sid = body.space_id.as_deref().unwrap_or("default");
            let now = now_unix_ts();
            let token = {
                let Ok(db) = state.db.lock() else {
                    return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB lock poisoned"));
                };
                match db.create_pairing_token(sid, now) {
                    Ok(t) => t,
                    Err(e) => return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, &e)),
                }
            };
            state.push_event(
                "info",
                "auth",
                format!("Згенеровано Pairing-код {} для простору «{}»", token.code, token.space_id),
            );
            Ok(json_response(StatusCode::OK, &token))
        }

        (Method::POST, "/api/v1/dashboard/config") => {
            let body: UpdateConfigRequest = match read_json(req).await {
                Ok(p) => p,
                Err(resp) => return Ok(resp),
            };
            let now = now_unix_ts();
            if let Some(secs) = body.debounce_seconds {
                let clamped = secs.max(0);
                if let Ok(db) = state.db.lock() {
                    if let Err(e) = db.set_setting("debounce_secs", &clamped.to_string(), now) {
                        return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, &e));
                    }
                }
                state.set_debounce_secs(clamped);
                state.push_event(
                    "ok",
                    "config",
                    format!("Змінено затримку ембедингів на {} с", clamped),
                );
            }
            if let Some(soul) = body.soul_md {
                if let Err(e) = state.write_soul_md(&soul) {
                    return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, &e));
                }
                state.push_event("ok", "config", "Оновлено серверний файл soul.md");
            }
            Ok(json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "ok": true,
                    "debounceSeconds": state.effective_debounce_secs(),
                }),
            ))
        }

        (Method::POST, "/api/v1/dashboard/storage/compact") => {
            let purged = {
                let Ok(db) = state.db.lock() else {
                    return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB lock poisoned"));
                };
                match db.compact_storage() {
                    Ok(n) => n,
                    Err(e) => return Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, &e)),
                }
            };
            state.push_event(
                "ok",
                "storage",
                format!("Очищено tombstones ({}) і виконано WAL checkpoint + VACUUM", purged),
            );
            Ok(json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "ok": true,
                    "purgedTombstones": purged,
                    "dbSizeBytes": file_size_or_zero(&state.config.db_path),
                    "walSizeBytes": wal_size_or_zero(&state.config.db_path),
                }),
            ))
        }

        _ => Ok(error_response(StatusCode::NOT_FOUND, "Route not found")),
    }
}

pub async fn serve(listener: TcpListener, state: Arc<ServerState>) -> Result<(), String> {
    loop {
        let (stream, _addr): (tokio::net::TcpStream, SocketAddr) = listener
            .accept()
            .await
            .map_err(|e| format!("accept error: {e}"))?;
        let io = TokioIo::new(stream);
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let svc = service_fn(move |req| handle_request(req, Arc::clone(&st)));
            if let Err(err) = Http1Builder::new().serve_connection(io, svc).await {
                eprintln!("[intime_server] connection error: {err}");
            }
        });
    }
}
