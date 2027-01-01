use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration as StdDuration;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path as AxumPath, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use chrono::Utc;
use intouch_core::relay_auth::{BLOB_AUTH_HEADER, BlobUploadAuth, ShortenAuth, decode_blob_auth};
use intouch_core::relay_client::{AckRequest, FetchRequest, RelayInfo};
use intouch_core::{DirectoryRecord, Envelope, Error as CoreError, VERSION};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::json;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

mod nats;

use nats::NatsBus;

const MAX_FETCH_BATCH: usize = 100;
const REPLAY_WINDOW_SECONDS: i64 = 600;
const RATE_WINDOW_SECONDS: i64 = 60;
const ENVELOPES_PER_MINUTE: i64 = 180;
const BLOBS_PER_MINUTE: i64 = 30;
const SHORTEN_PER_MINUTE: i64 = 60;
const SHORT_ALPHABET: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ";
const SHORT_CODE_LEN: usize = 8;

#[derive(Clone, Debug)]
pub struct RelayConfig {
    pub database_path: String,
    pub max_envelope_bytes: usize,
    /// Largest encrypted attachment the relay will store (8 MiB by default).
    pub max_blob_bytes: usize,
    pub max_envelopes_per_recipient: i64,
    /// Optional NATS URL used for real-time fan-out between relay instances.
    pub nats_url: Option<String>,
    /// Optional public origin used when minting short links.
    pub public_url: Option<String>,
}

impl Default for RelayConfig {
    fn default() -> Self {
        Self {
            database_path: "intouch-relay.db".into(),
            max_envelope_bytes: 128 * 1024,
            max_blob_bytes: 8 * 1024 * 1024,
            max_envelopes_per_recipient: 10_000,
            nats_url: std::env::var("INTOUCH_RELAY_NATS_URL")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            public_url: std::env::var("INTOUCH_RELAY_PUBLIC_URL")
                .ok()
                .filter(|value| !value.trim().is_empty()),
        }
    }
}

#[derive(Clone)]
pub struct RelayState {
    db: Arc<Mutex<Connection>>,
    replay: Arc<Mutex<HashMap<String, i64>>>,
    rate: Arc<Mutex<HashMap<String, (i64, i64)>>>,
    pub max_envelope_bytes: usize,
    pub max_blob_bytes: usize,
    max_envelopes_per_recipient: i64,
    started_at: chrono::DateTime<Utc>,
    public_url: Option<String>,
    bus: Option<NatsBus>,
}

impl RelayState {
    pub fn open(config: &RelayConfig) -> anyhow::Result<Self> {
        if let Some(parent) = Path::new(&config.database_path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&config.database_path)?;
        conn.busy_timeout(StdDuration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS envelopes (
                 id TEXT PRIMARY KEY,
                 recipient_id TEXT NOT NULL,
                 sender_id TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 envelope_json TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS envelopes_recipient_time
                 ON envelopes (recipient_id, created_at);
             CREATE TABLE IF NOT EXISTS short_links (
                 code TEXT PRIMARY KEY,
                 kind TEXT NOT NULL,
                 payload TEXT NOT NULL,
                 expires_at TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 hits INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX IF NOT EXISTS short_links_expiry
                 ON short_links (expires_at);
             CREATE TABLE IF NOT EXISTS blobs (
                 id TEXT PRIMARY KEY,
                 body BLOB NOT NULL,
                 size INTEGER NOT NULL,
                 created_at TEXT NOT NULL,
                 expires_at TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS blobs_expiry
                 ON blobs (expires_at);
             CREATE TABLE IF NOT EXISTS users (
                 handle TEXT PRIMARY KEY,
                 identity_id TEXT NOT NULL,
                 record_json TEXT NOT NULL,
                 updated_at TEXT NOT NULL,
                 listed INTEGER NOT NULL
             );",
        )?;
        let bus = config.nats_url.as_deref().and_then(NatsBus::connect);
        if let Some(bus) = &bus {
            bus.publish("intouch.relay.started", "{\"type\":\"relay.started\"}");
        }
        Ok(Self {
            db: Arc::new(Mutex::new(conn)),
            replay: Arc::new(Mutex::new(HashMap::new())),
            rate: Arc::new(Mutex::new(HashMap::new())),
            max_envelope_bytes: config.max_envelope_bytes,
            max_blob_bytes: config.max_blob_bytes,
            max_envelopes_per_recipient: config.max_envelopes_per_recipient,
            started_at: Utc::now(),
            public_url: config
                .public_url
                .clone()
                .filter(|value| !value.trim().is_empty()),
            bus,
        })
    }

    fn connection(&self) -> Result<std::sync::MutexGuard<'_, Connection>, ApiError> {
        self.db
            .lock()
            .map_err(|_| ApiError::internal("relay database lock is poisoned"))
    }

    fn claim_nonce(&self, nonce: &str, timestamp: i64) -> Result<(), ApiError> {
        let mut replay = self
            .replay
            .lock()
            .map_err(|_| ApiError::internal("relay replay cache is poisoned"))?;
        let cutoff = Utc::now().timestamp() - REPLAY_WINDOW_SECONDS;
        replay.retain(|_, seen| *seen >= cutoff);
        if replay.contains_key(nonce) {
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "request nonce has already been used",
            ));
        }
        replay.insert(nonce.to_string(), timestamp);
        Ok(())
    }

    /// Fixed-window per-identity rate limit for write endpoints.
    fn allow_rate(&self, bucket: &str, key: &str, limit: i64) -> Result<(), ApiError> {
        let now = Utc::now().timestamp();
        let window_start = now - RATE_WINDOW_SECONDS;
        let mut rate = self
            .rate
            .lock()
            .map_err(|_| ApiError::internal("relay rate limiter is poisoned"))?;
        rate.retain(|_, (seen, _)| *seen > window_start);
        let full_key = format!("{bucket}:{key}");
        let entry = rate.entry(full_key).or_insert((now, 0));
        if entry.0 <= window_start {
            *entry = (now, 0);
        }
        entry.1 += 1;
        if entry.1 > limit {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "relay rate limit reached",
            ));
        }
        Ok(())
    }

    fn envelope_count(&self, recipient_id: &str) -> Result<i64, ApiError> {
        let conn = self.connection()?;
        conn.query_row(
            "SELECT COUNT(*) FROM envelopes WHERE recipient_id = ?1",
            params![recipient_id],
            |row| row.get(0),
        )
        .map_err(ApiError::from)
    }
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

impl From<CoreError> for ApiError {
    fn from(error: CoreError) -> Self {
        let status = match error {
            CoreError::InvalidEnvelope(_)
            | CoreError::InvalidInvite(_)
            | CoreError::InvalidIdentity(_)
            | CoreError::InvalidHandle(_)
            | CoreError::UnsupportedVersion(_)
            | CoreError::Crypto(_) => StatusCode::BAD_REQUEST,
            CoreError::Relay(_) => StatusCode::UNAUTHORIZED,
            CoreError::NotFound(_) => StatusCode::NOT_FOUND,
            CoreError::Conflict(_) => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        Self::new(status, error.to_string())
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        Self::internal(format!("relay storage error: {error}"))
    }
}

pub fn app(state: RelayState) -> Router {
    let body_limit = state
        .max_envelope_bytes
        .saturating_add(16 * 1024)
        .max(state.max_blob_bytes.saturating_add(1024));
    Router::new()
        .route("/", get(root))
        .route("/health", get(health))
        .route("/v1/info", get(info))
        .route("/v1/envelopes", post(post_envelope))
        .route("/v1/fetch", post(fetch_envelopes))
        .route("/v1/ack", post(ack_envelopes))
        .route("/v1/shorten", post(shorten))
        .route("/v1/blobs/{id}", post(put_blob).put(put_blob).get(get_blob))
        .route("/v1/users/{handle}", get(get_user).put(put_user))
        .route("/v1/s/{code}", get(fetch_short))
        .route("/s/{code}", get(short_landing))
        .layer(RequestBodyLimitLayer::new(body_limit))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub async fn run(addr: SocketAddr, state: RelayState) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, version = VERSION, "InTouch relay listening");
    axum::serve(listener, app(state)).await?;
    Ok(())
}

/// Publish one signed handle record. A handle stays bound to the first
/// identity that claimed it, and only newer records from that identity win.
async fn put_user(
    State(state): State<RelayState>,
    AxumPath(handle): AxumPath<String>,
    Json(record): Json<DirectoryRecord>,
) -> Result<StatusCode, ApiError> {
    record.verify()?;
    let canonical = intouch_core::identity::validate_handle(&handle)?;
    if record.handle != canonical {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "record handle does not match the path",
        ));
    }
    let existing: Option<(String, String)> = {
        let conn = state.connection()?;
        conn.query_row(
            "SELECT identity_id, updated_at FROM users WHERE handle = ?1",
            params![canonical],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
    };
    if let Some((identity_id, updated_at)) = existing {
        if identity_id != record.identity_id {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "that handle belongs to another identity",
            ));
        }
        let previous = chrono::DateTime::parse_from_rfc3339(&updated_at)
            .map(|value| value.with_timezone(&Utc))
            .unwrap_or(record.updated_at);
        if record.updated_at <= previous {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "a newer directory record is already published",
            ));
        }
    }
    let json = serde_json::to_string(&record)
        .map_err(|error| ApiError::internal(format!("could not store record: {error}")))?;
    {
        let conn = state.connection()?;
        conn.execute(
            "INSERT OR REPLACE INTO users (handle, identity_id, record_json, updated_at, listed)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                canonical,
                record.identity_id,
                json,
                record.updated_at.to_rfc3339(),
                record.listed as i64,
            ],
        )?;
    }
    Ok(StatusCode::OK)
}

async fn get_user(
    State(state): State<RelayState>,
    AxumPath(handle): AxumPath<String>,
) -> Result<Json<DirectoryRecord>, ApiError> {
    let canonical = intouch_core::identity::validate_handle(&handle)?;
    let row: Option<(String, bool)> = {
        let conn = state.connection()?;
        conn.query_row(
            "SELECT record_json, listed FROM users WHERE handle = ?1",
            params![canonical],
            |row| Ok((row.get(0)?, row.get::<_, i64>(1)? != 0)),
        )
        .optional()?
    };
    let Some((json, listed)) = row else {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "handle not found"));
    };
    if !listed {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "handle is not listed"));
    }
    let record: DirectoryRecord = serde_json::from_str(&json)
        .map_err(|error| ApiError::internal(format!("stored record is invalid: {error}")))?;
    record.verify()?;
    Ok(Json(record))
}

async fn root(State(state): State<RelayState>) -> impl IntoResponse {
    Json(json!({
        "name": "InTouch Relay",
        "version": VERSION,
        "protocol_version": intouch_core::PROTOCOL_VERSION,
        "started_at": state.started_at,
        "endpoints": [
            "/health",
            "/v1/info",
            "/v1/envelopes",
            "/v1/fetch",
            "/v1/ack",
            "/v1/shorten",
            "/v1/blobs/{id}",
            "/v1/users/{handle}",
            "/v1/s/{code}",
            "/s/{code}"
        ]
    }))
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

/// Store one opaque, already-encrypted attachment. Identifiers are random
/// UUIDs supplied by the sender; the relay never holds a decryption key.
async fn put_blob(
    State(state): State<RelayState>,
    AxumPath(id): AxumPath<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    if uuid::Uuid::parse_str(&id).is_err() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "attachment identifier must be a UUID",
        ));
    }
    if body.is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "attachment body is empty",
        ));
    }
    if body.len() > state.max_blob_bytes {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "attachment exceeds the relay limit",
        ));
    }
    let header = headers
        .get(BLOB_AUTH_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::UNAUTHORIZED,
                "attachment upload requires a signed authorization header",
            )
        })?;
    let auth: BlobUploadAuth = decode_blob_auth(header)?;
    auth.verify(&id, &body)?;
    state.claim_nonce(&auth.nonce, auth.timestamp)?;
    state.allow_rate("blob", auth.owner_id.as_str(), BLOBS_PER_MINUTE)?;
    let now = Utc::now();
    let expires = now + chrono::Duration::days(30);
    {
        let conn = state.connection()?;
        conn.execute(
            "DELETE FROM blobs WHERE expires_at < ?1",
            params![now.to_rfc3339()],
        )?;
        conn.execute(
            "INSERT OR REPLACE INTO blobs (id, body, size, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                body.to_vec(),
                body.len() as i64,
                now.to_rfc3339(),
                expires.to_rfc3339(),
            ],
        )?;
    }
    if let Some(bus) = state.bus.as_ref() {
        bus.publish(
            "intouch.relay.blob",
            json!({ "type": "blob.stored", "id": id }).to_string(),
        );
    }
    Ok(StatusCode::CREATED)
}

async fn get_blob(
    State(state): State<RelayState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, ApiError> {
    let body: Option<(Vec<u8>, String)> = {
        let conn = state.connection()?;
        conn.query_row(
            "SELECT body, expires_at FROM blobs WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
    };
    let Some((bytes, expires_at)) = body else {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "attachment not found"));
    };
    let expires_at = chrono::DateTime::parse_from_rfc3339(&expires_at)
        .map_err(|_| ApiError::internal("stored attachment has an invalid expiry"))?
        .with_timezone(&Utc);
    if expires_at < Utc::now() {
        let conn = state.connection()?;
        conn.execute("DELETE FROM blobs WHERE id = ?1", params![id])?;
        return Err(ApiError::new(StatusCode::NOT_FOUND, "attachment expired"));
    }
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, bytes.len())
        .body(axum::body::Body::from(bytes))
        .map_err(|error| {
            ApiError::internal(format!("could not build attachment response: {error}"))
        })
}

async fn info(State(state): State<RelayState>) -> impl IntoResponse {
    Json(RelayInfo {
        name: "InTouch Relay".into(),
        version: VERSION.into(),
        protocol_version: intouch_core::PROTOCOL_VERSION,
        max_envelope_bytes: state.max_envelope_bytes,
        max_blob_bytes: state.max_blob_bytes,
        max_envelopes_per_recipient: state.max_envelopes_per_recipient,
    })
}

async fn post_envelope(
    State(state): State<RelayState>,
    Json(envelope): Json<Envelope>,
) -> Result<StatusCode, ApiError> {
    envelope.verify()?;
    state.allow_rate(
        "envelope",
        envelope.sender_id().as_str(),
        ENVELOPES_PER_MINUTE,
    )?;
    let recipient_id = envelope.recipient_id().as_str();
    if state.envelope_count(recipient_id)? >= state.max_envelopes_per_recipient {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "recipient mailbox is full",
        ));
    }
    let envelope_json = envelope.to_json()?;
    let inserted = {
        let conn = state.connection()?;
        conn.execute(
            "INSERT OR IGNORE INTO envelopes (
                id, recipient_id, sender_id, created_at, envelope_json
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                envelope.id().to_string(),
                recipient_id,
                envelope.sender_id().as_str(),
                envelope.created_at().to_rfc3339(),
                envelope_json,
            ],
        )?
    };
    if inserted > 0
        && let Some(bus) = &state.bus
    {
        bus.envelope_posted(
            recipient_id,
            &envelope.id().to_string(),
            envelope.sender_id().as_str(),
        );
    }
    Ok(StatusCode::ACCEPTED)
}

#[derive(Serialize)]
struct FetchResponse {
    envelopes: Vec<Envelope>,
}

async fn fetch_envelopes(
    State(state): State<RelayState>,
    Json(request): Json<FetchRequest>,
) -> Result<Json<FetchResponse>, ApiError> {
    request.verify()?;
    state.claim_nonce(&request.nonce, request.timestamp)?;
    let rows: Vec<String> = {
        let conn = state.connection()?;
        let mut statement = conn.prepare(
            "SELECT envelope_json FROM envelopes
             WHERE recipient_id = ?1
             ORDER BY created_at ASC
             LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![request.recipient_id.as_str(), MAX_FETCH_BATCH as i64],
            |row| row.get(0),
        )?;
        rows.collect::<std::result::Result<Vec<String>, _>>()?
    };
    let mut envelopes = Vec::with_capacity(rows.len());
    for raw in rows {
        match serde_json::from_str::<Envelope>(&raw) {
            Ok(envelope) if envelope.verify().is_ok() => envelopes.push(envelope),
            Ok(_) | Err(_) => {
                tracing::warn!("discarding an invalid stored envelope");
            }
        }
    }
    Ok(Json(FetchResponse { envelopes }))
}

async fn ack_envelopes(
    State(state): State<RelayState>,
    Json(request): Json<AckRequest>,
) -> Result<StatusCode, ApiError> {
    request.verify()?;
    state.claim_nonce(&request.nonce, request.timestamp)?;
    let mut conn = state.connection()?;
    let transaction = conn.transaction()?;
    {
        let mut statement =
            transaction.prepare("DELETE FROM envelopes WHERE id = ?1 AND recipient_id = ?2")?;
        for id in &request.ids {
            statement.execute(params![id, request.recipient_id.as_str()])?;
        }
    }
    transaction.commit()?;
    Ok(StatusCode::NO_CONTENT)
}

const SHORT_KINDS: [&str; 4] = ["invite", "space", "profile", "card"];
const MAX_SHORT_PAYLOAD: usize = 64 * 1024;
const MAX_SHORT_TTL_DAYS: i64 = 365;

fn short_code() -> String {
    let token = intouch_core::crypto::random_token();
    let mut code = String::with_capacity(SHORT_CODE_LEN);
    for byte in token.bytes().take(SHORT_CODE_LEN) {
        code.push(SHORT_ALPHABET[byte as usize % SHORT_ALPHABET.len()] as char);
    }
    code
}

async fn shorten(
    State(state): State<RelayState>,
    headers: HeaderMap,
    Json(body): Json<ShortenAuth>,
) -> Result<Json<intouch_core::ShortLink>, ApiError> {
    body.verify()?;
    state.claim_nonce(&body.nonce, body.timestamp)?;
    state.allow_rate("shorten", body.owner_id.as_str(), SHORTEN_PER_MINUTE)?;
    if !SHORT_KINDS.contains(&body.kind.as_str()) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "unsupported link kind",
        ));
    }
    if body.payload.trim().is_empty() || body.payload.len() > MAX_SHORT_PAYLOAD {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "link payload is empty or too large",
        ));
    }
    let now = Utc::now();
    if body.expires_at <= now {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "link expiry must be in the future",
        ));
    }
    if body.expires_at - now > chrono::Duration::days(MAX_SHORT_TTL_DAYS) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "link expiry is too far away",
        ));
    }
    let code = short_code();
    {
        let conn = state.connection()?;
        conn.execute(
            "DELETE FROM short_links WHERE expires_at <= ?1",
            params![now.to_rfc3339()],
        )?;
        conn.execute(
            "INSERT INTO short_links (code, kind, payload, expires_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                code,
                body.kind,
                body.payload,
                body.expires_at.to_rfc3339(),
                now.to_rfc3339()
            ],
        )?;
    }
    let link = intouch_core::ShortLink {
        url: public_link(&state, &code, Some(&headers)),
        code,
        kind: body.kind,
        payload: body.payload,
        expires_at: body.expires_at,
    };
    Ok(Json(link))
}

fn public_link(state: &RelayState, code: &str, headers: Option<&HeaderMap>) -> String {
    if let Some(base) = &state.public_url {
        return format!("{}/s/{code}", base.trim_end_matches('/'));
    }
    match headers.and_then(request_origin) {
        Some(origin) => format!("{origin}/s/{code}"),
        None => format!("/s/{code}"),
    }
}

fn request_origin(headers: &HeaderMap) -> Option<String> {
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get("host"))?
        .to_str()
        .ok()?
        .split(',')
        .next()?
        .trim();
    if host.is_empty() {
        return None;
    }
    let local =
        host.starts_with("127.0.0.1") || host.starts_with("localhost") || host.starts_with("[::1]");
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| *value == "http" || *value == "https")
        .unwrap_or(if local { "http" } else { "https" });
    Some(format!("{proto}://{host}"))
}

fn load_short(state: &RelayState, code: &str) -> Result<intouch_core::ShortLink, ApiError> {
    let row: Option<(String, String, String, String)> = {
        let conn = state.connection()?;
        conn.query_row(
            "SELECT kind, payload, expires_at, code FROM short_links WHERE code = ?1",
            params![code],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .ok()
    };
    let Some((kind, payload, expires_at, code)) = row else {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "link not found"));
    };
    let expires_at = chrono::DateTime::parse_from_rfc3339(&expires_at)
        .map_err(|error| ApiError::internal(format!("invalid stored expiry: {error}")))?
        .with_timezone(&Utc);
    if expires_at <= Utc::now() {
        return Err(ApiError::new(StatusCode::GONE, "link has expired"));
    }
    Ok(intouch_core::ShortLink {
        url: public_link(state, &code, None),
        code,
        kind,
        payload,
        expires_at,
    })
}

async fn fetch_short(
    State(state): State<RelayState>,
    headers: HeaderMap,
    AxumPath(code): AxumPath<String>,
) -> Result<Json<intouch_core::ShortLink>, ApiError> {
    let mut link = load_short(&state, &code)?;
    link.url = public_link(&state, &code, Some(&headers));
    {
        let conn = state.connection()?;
        conn.execute(
            "UPDATE short_links SET hits = hits + 1 WHERE code = ?1",
            params![code],
        )?;
    }
    Ok(Json(link))
}

async fn short_landing(
    State(state): State<RelayState>,
    AxumPath(code): AxumPath<String>,
) -> Result<Html<String>, ApiError> {
    let link = load_short(&state, &code)?;
    // The landing page only hands the deep link to the app. It never exposes
    // the signed payload to the browser or to link scanners. Opening is a
    // deliberate tap so browsers do not block it, and copying works even when
    // InTouch is not installed yet.
    let deep = format!("intouch://s/{}?kind={}", link.code, link.kind);
    let escaped = html_escape(&deep);
    let deep_json = serde_json::to_string(&deep).unwrap_or_else(|_| "\"intouch://\"".into());
    let code_json = serde_json::to_string(&link.code).unwrap_or_else(|_| "\"\"".into());
    Ok(Html(format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1,viewport-fit=cover\">\
<meta name=\"robots\" content=\"noindex,nofollow\">\
<meta name=\"color-scheme\" content=\"dark\">\
<title>Open in InTouch</title>\
<style>\
:root{{color-scheme:dark;--bg:#04100f;--panel:#0b1d1a;--ink:#e8fbf7;--muted:#93b8b0;\
--accent:#2dd4bf;--accent-strong:#0d9488;--on-accent:#03201c;--line:#1b3a34}}\
*{{box-sizing:border-box}}\
body{{margin:0;min-height:100vh;min-height:100dvh;display:grid;place-items:center;\
font:16px/1.55 system-ui,sans-serif;background:radial-gradient(900px 520px at 75% -10%,#134e4a 0,transparent 65%),var(--bg);color:var(--ink)}}\
main{{width:min(100% - 32px,25rem);padding:2rem;text-align:center;background:var(--panel);\
border:1px solid var(--line);border-radius:28px;box-shadow:0 24px 60px -30px #000}}\
.badge{{display:inline-flex;align-items:center;gap:.5rem;padding:.4rem .75rem;border-radius:999px;\
background:#0f2f2a;color:var(--accent);font-size:.8rem;font-weight:650;letter-spacing:.02em}}\
h1{{font-size:1.65rem;line-height:1.2;margin:1rem 0 .5rem}}\
p{{color:var(--muted);margin:.5rem 0}}\
a.button,button{{display:inline-flex;align-items:center;justify-content:center;width:100%;\
min-height:3rem;margin-top:1rem;padding:.8rem 1.4rem;border-radius:999px;border:0;\
font:inherit;font-weight:700;text-decoration:none;cursor:pointer}}\
a.button{{background:linear-gradient(135deg,var(--accent),var(--accent-strong));color:var(--on-accent)}}\
button{{background:transparent;color:var(--ink);border:1px solid var(--line)}}\
a.button:focus-visible,button:focus-visible{{outline:3px solid var(--accent);outline-offset:3px}}\
.help{{margin-top:1.25rem;font-size:.85rem}}\
.help a{{color:var(--accent)}}\
code{{color:var(--accent);font-weight:650;letter-spacing:.08em}}\
</style></head><body><main>\
<span class=\"badge\">InTouch private link</span>\
<h1>Open in InTouch</h1>\
<p>This short link unlocks a signed invitation in the app. The relay never sees who sent it or what it contains.</p>\
<a class=\"button\" href=\"{escaped}\">Open InTouch</a>\
<button type=\"button\" id=\"copy\">Copy link</button>\
<p class=\"help\" id=\"status\" role=\"status\" aria-live=\"polite\">No app yet? <a href=\"https://sircollins-agency.github.io/InTouch/\">Install InTouch</a>, then open this link again.</p>\
<p><small>Link code <code>{code}</code></small></p></main>\
<script>\
(function(){{var deep={deep_json},code={code_json},status=document.getElementById('status');\
async function copy(){{var text=location.href;try{{await navigator.clipboard.writeText(text);}}\
catch(e){{var t=document.createElement('textarea');t.value=text;document.body.appendChild(t);\
t.select();try{{document.execCommand('copy');}}catch(_){{}}t.remove();}}\
status.textContent='Link copied. Open InTouch and paste it there if the button does not respond.';}}\
document.getElementById('copy').addEventListener('click',copy);\
}})();\
</script></body></html>",
        code = html_escape(&code),
    )))
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Open a relay database and return its state. Used by tests and embedders.
pub fn open_state(path: impl AsRef<Path>) -> anyhow::Result<RelayState> {
    RelayState::open(&RelayConfig {
        database_path: path.as_ref().to_string_lossy().to_string(),
        ..RelayConfig::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, header};
    use http_body_util::BodyExt;
    use intouch_core::Identity;
    use intouch_core::invite::Invite;
    use tower::ServiceExt;

    async fn test_state() -> (RelayState, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("relay.db");
        let state = open_state(path).unwrap();
        (state, dir)
    }

    fn test_envelope_for(recipient: &Identity) -> Envelope {
        let alice = Identity::new("alice", "Alice").unwrap();
        let invite = Invite::create(recipient, "http://127.0.0.1:8788", 24).unwrap();
        Envelope::seal(&alice, &invite.contact().unwrap(), "hello").unwrap()
    }

    #[tokio::test]
    async fn health_endpoint_responds() {
        let (state, _dir) = test_state().await;
        let app = app(state);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn envelope_can_be_posted_and_fetched() {
        let (state, _dir) = test_state().await;
        let app = app(state);
        let bob = Identity::new("bob", "Bob").unwrap();
        let envelope = test_envelope_for(&bob);
        let payload = serde_json::to_vec(&envelope).unwrap();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/envelopes")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::ACCEPTED);

        let request = FetchRequest::new(&bob);
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/fetch")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&request).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let envelopes = body["envelopes"].as_array().unwrap();
        assert_eq!(envelopes.len(), 1);
        let fetched: Envelope = serde_json::from_value(envelopes[0].clone()).unwrap();
        assert_eq!(fetched.open(&bob).unwrap(), "hello");
    }

    #[tokio::test]
    async fn blob_round_trips_and_rejects_bad_ids() {
        let (state, _dir) = test_state().await;
        let app = app(state);
        let id = uuid::Uuid::new_v4().to_string();
        let payload = b"sealed-ciphertext".to_vec();
        let alice = Identity::new("alice", "Alice").unwrap();
        let auth = BlobUploadAuth::new(
            &alice,
            &id,
            &payload,
            Utc::now() + chrono::Duration::hours(1),
        )
        .unwrap();
        let header_value = intouch_core::relay_auth::encode_blob_auth(&auth).unwrap();

        let unsigned = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/v1/blobs/{id}"))
                    .header(header::CONTENT_TYPE, "application/octet-stream")
                    .body(Body::from(payload.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unsigned.status(), StatusCode::UNAUTHORIZED);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/v1/blobs/{id}"))
                    .header(header::CONTENT_TYPE, "application/octet-stream")
                    .header(BLOB_AUTH_HEADER, header_value)
                    .body(Body::from(payload.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/v1/blobs/{id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(bytes.to_vec(), payload);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v1/blobs/not-a-uuid")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn directory_pins_handles_and_honours_withdrawal() {
        let (state, _dir) = test_state().await;
        let app = app(state);
        let alice = Identity::new("alice", "Alice").unwrap();
        let mut record =
            intouch_core::directory::DirectoryRecord::new(&alice, "http://127.0.0.1:8788", true)
                .unwrap();
        record.sign(&alice).unwrap();
        let handle = record.handle.clone();

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/v1/users/{handle}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&record).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/v1/users/{handle}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let resolved: intouch_core::directory::DirectoryRecord =
            serde_json::from_slice(&bytes).unwrap();
        assert_eq!(resolved.identity_id, record.identity_id);
        resolved.verify().unwrap();

        let bob = Identity::new("bob", "Bob").unwrap();
        let mut squatter = record.clone();
        squatter.identity_id = bob.id().as_str().to_string();
        squatter.display_name = "Bob".into();
        squatter.signing_key = bob.public().signing_key;
        squatter.encryption_key = bob.public().encryption_key;
        squatter.updated_at = record.updated_at + chrono::Duration::seconds(5);
        squatter.sign(&bob).unwrap();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/v1/users/{handle}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&squatter).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);

        let mut withdrawn = record.clone();
        withdrawn.listed = false;
        withdrawn.updated_at = record.updated_at + chrono::Duration::seconds(10);
        withdrawn.sign(&alice).unwrap();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/v1/users/{handle}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&withdrawn).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        let response = app
            .oneshot(
                Request::builder()
                    .uri(format!("/v1/users/{handle}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
