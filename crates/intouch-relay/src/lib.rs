use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration as StdDuration;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::Utc;
use intouch_core::relay_client::{AckRequest, FetchRequest, RelayInfo};
use intouch_core::{Envelope, Error as CoreError, VERSION};
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::json;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

const MAX_FETCH_BATCH: usize = 100;
const REPLAY_WINDOW_SECONDS: i64 = 600;

#[derive(Clone, Debug)]
pub struct RelayConfig {
    pub database_path: String,
    pub max_envelope_bytes: usize,
    pub max_envelopes_per_recipient: i64,
}

impl Default for RelayConfig {
    fn default() -> Self {
        Self {
            database_path: "intouch-relay.db".into(),
            max_envelope_bytes: 128 * 1024,
            max_envelopes_per_recipient: 10_000,
        }
    }
}

#[derive(Clone)]
pub struct RelayState {
    db: Arc<Mutex<Connection>>,
    replay: Arc<Mutex<HashMap<String, i64>>>,
    pub max_envelope_bytes: usize,
    max_envelopes_per_recipient: i64,
    started_at: chrono::DateTime<Utc>,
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
                 ON envelopes (recipient_id, created_at);",
        )?;
        Ok(Self {
            db: Arc::new(Mutex::new(conn)),
            replay: Arc::new(Mutex::new(HashMap::new())),
            max_envelope_bytes: config.max_envelope_bytes,
            max_envelopes_per_recipient: config.max_envelopes_per_recipient,
            started_at: Utc::now(),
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
    let body_limit = state.max_envelope_bytes.saturating_add(16 * 1024);
    Router::new()
        .route("/", get(root))
        .route("/health", get(health))
        .route("/v1/info", get(info))
        .route("/v1/envelopes", post(post_envelope))
        .route("/v1/fetch", post(fetch_envelopes))
        .route("/v1/ack", post(ack_envelopes))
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

async fn root(State(state): State<RelayState>) -> impl IntoResponse {
    Json(json!({
        "name": "InTouch Relay",
        "version": VERSION,
        "protocol_version": intouch_core::PROTOCOL_VERSION,
        "started_at": state.started_at,
        "endpoints": ["/health", "/v1/info", "/v1/envelopes", "/v1/fetch", "/v1/ack"]
    }))
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn info(State(state): State<RelayState>) -> impl IntoResponse {
    Json(RelayInfo {
        name: "InTouch Relay".into(),
        version: VERSION.into(),
        protocol_version: intouch_core::PROTOCOL_VERSION,
        max_envelope_bytes: state.max_envelope_bytes,
        max_envelopes_per_recipient: state.max_envelopes_per_recipient,
    })
}

async fn post_envelope(
    State(state): State<RelayState>,
    Json(envelope): Json<Envelope>,
) -> Result<StatusCode, ApiError> {
    envelope.verify()?;
    let recipient_id = envelope.recipient_id().as_str();
    if state.envelope_count(recipient_id)? >= state.max_envelopes_per_recipient {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "recipient mailbox is full",
        ));
    }
    let envelope_json = envelope.to_json()?;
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
    )?;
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
}
