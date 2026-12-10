use std::collections::BTreeSet;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard};

use axum::{
    Json, Router,
    extract::{Query, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post, put},
};
use intouch_core::invite::Invite;
use intouch_core::{Contact, Envelope, Error as CoreError, IdentityId, RelayClient, Vault};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const INDEX_HTML: &str = include_str!("web/index.html");
const APP_JS: &str = include_str!("web/app.js");
const STYLES_CSS: &str = include_str!("web/styles.css");

#[derive(Clone)]
struct WebState {
    vault: Arc<Mutex<Vault>>,
}

impl WebState {
    fn new(vault: Vault) -> Self {
        Self {
            vault: Arc::new(Mutex::new(vault)),
        }
    }

    fn vault(&self) -> Result<MutexGuard<'_, Vault>, WebError> {
        self.vault
            .lock()
            .map_err(|_| WebError::internal("local vault lock is poisoned"))
    }
}

pub async fn serve(bind: IpAddr, port: u16, vault: Vault) -> anyhow::Result<()> {
    let app = router(WebState::new(vault));
    let address = SocketAddr::new(bind, port);
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("InTouch web client: http://{address}");
    println!("Press Ctrl+C to stop.");
    axum::serve(listener, app).await?;
    Ok(())
}

fn router(state: WebState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/app.js", get(app_js))
        .route("/styles.css", get(styles))
        .route("/api/health", get(health))
        .route("/api/bootstrap", get(bootstrap))
        .route("/api/invite", get(invite))
        .route("/api/contacts", post(add_contact))
        .route("/api/messages", post(send_message))
        .route("/api/sync", post(sync))
        .route("/api/relay", put(set_relay))
        .with_state(state)
}

async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn app_js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        APP_JS,
    )
}

async fn styles() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        STYLES_CSS,
    )
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "version": intouch_core::VERSION,
        "protocol_version": intouch_core::PROTOCOL_VERSION
    }))
}

async fn bootstrap(State(state): State<WebState>) -> Result<Json<Value>, WebError> {
    let vault = state.vault()?;
    let identity = vault.public_identity();
    let contacts = vault.list_contacts()?;
    let messages = vault.list_messages(None, 500)?;
    let relay_url = vault.relay_url()?;
    let outbox = vault.outbox_count()?;
    Ok(Json(json!({
        "version": intouch_core::VERSION,
        "protocol_version": intouch_core::PROTOCOL_VERSION,
        "identity": identity,
        "contacts": contacts,
        "messages": messages,
        "relay_url": relay_url,
        "outbox_count": outbox
    })))
}

#[derive(Debug, Deserialize)]
struct InviteQuery {
    #[serde(default = "default_ttl")]
    ttl: i64,
}

fn default_ttl() -> i64 {
    168
}

async fn invite(
    State(state): State<WebState>,
    Query(query): Query<InviteQuery>,
) -> Result<Json<Value>, WebError> {
    let vault = state.vault()?;
    let relay = vault.relay_url()?;
    let invite = Invite::create(vault.identity(), &relay, query.ttl)?;
    Ok(Json(json!({
        "uri": invite.to_uri()?,
        "relay_url": invite.payload.relay_url,
        "expires_at": invite.payload.expires_at
    })))
}

#[derive(Debug, Deserialize)]
struct AddContactRequest {
    link: String,
}

async fn add_contact(
    State(state): State<WebState>,
    Json(request): Json<AddContactRequest>,
) -> Result<Json<Contact>, WebError> {
    let invite = Invite::from_uri(&request.link)?;
    let vault = state.vault()?;
    if invite.payload.id == *vault.identity().id() {
        return Err(WebError::new(
            StatusCode::BAD_REQUEST,
            "that invitation belongs to your own identity",
        ));
    }
    let contact = vault.add_invite(&invite)?;
    Ok(Json(contact))
}

#[derive(Debug, Deserialize)]
struct SendMessageRequest {
    recipient_id: String,
    body: String,
}

async fn send_message(
    State(state): State<WebState>,
    Json(request): Json<SendMessageRequest>,
) -> Result<Json<Value>, WebError> {
    let recipient_id = IdentityId::parse(request.recipient_id)?;
    let body = request.body.trim_end().to_string();
    if body.trim().is_empty() {
        return Err(WebError::new(
            StatusCode::BAD_REQUEST,
            "message cannot be empty",
        ));
    }

    let (mut message, envelope, relay_url) = {
        let vault = state.vault()?;
        let contact = vault
            .contact_by_id(&recipient_id)?
            .ok_or_else(|| WebError::new(StatusCode::NOT_FOUND, "contact not found"))?;
        let envelope = Envelope::seal(vault.identity(), &contact, &body)?;
        let relay_url = contact.relay_url.clone();
        let message = vault.insert_outgoing(&contact, &body, &envelope, "queued")?;
        vault.enqueue_outbox(&envelope, &relay_url)?;
        (message, envelope, relay_url)
    };

    let delivery = match RelayClient::new(&relay_url) {
        Ok(client) => match client.post_envelope(&envelope).await {
            Ok(()) => {
                let vault = state.vault()?;
                vault.mark_outbox_sent(envelope.id())?;
                message.status = "sent".into();
                json!({ "state": "sent" })
            }
            Err(error) => {
                let vault = state.vault()?;
                vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
                message.status = "queued".into();
                json!({ "state": "queued", "error": error.to_string() })
            }
        },
        Err(error) => {
            let vault = state.vault()?;
            vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
            message.status = "queued".into();
            json!({ "state": "queued", "error": error.to_string() })
        }
    };

    Ok(Json(json!({
        "message": message,
        "delivery": delivery
    })))
}

#[derive(Debug, Serialize)]
struct SyncSummary {
    received: usize,
    duplicates: usize,
    delivered: usize,
    errors: Vec<String>,
}

async fn sync(State(state): State<WebState>) -> Result<Json<SyncSummary>, WebError> {
    let mut summary = SyncSummary {
        received: 0,
        duplicates: 0,
        delivered: 0,
        errors: Vec::new(),
    };

    let (identity, relays, outbox) = {
        let vault = state.vault()?;
        let identity = vault.identity().clone();
        let mut relays = BTreeSet::new();
        relays.insert(vault.relay_url()?);
        for contact in vault.list_contacts()? {
            relays.insert(contact.relay_url);
        }
        (identity, relays, vault.outbox_items(100)?)
    };

    for relay in relays {
        let client = match RelayClient::new(&relay) {
            Ok(client) => client,
            Err(error) => {
                summary.errors.push(format!("{relay}: {error}"));
                continue;
            }
        };
        let envelopes = match client.fetch(&identity).await {
            Ok(envelopes) => envelopes,
            Err(error) => {
                summary.errors.push(format!("{relay}: {error}"));
                continue;
            }
        };
        let mut ack_ids = Vec::new();
        let mut pending = Vec::new();
        for envelope in envelopes {
            match envelope.open(&identity) {
                Ok(body) => pending.push((envelope, body)),
                Err(error) => summary
                    .errors
                    .push(format!("could not decrypt message: {error}")),
            }
        }
        if !pending.is_empty() {
            {
                let vault = state.vault()?;
                for (envelope, body) in pending {
                    if vault.insert_incoming(&envelope, &body)? {
                        summary.received += 1;
                    } else {
                        summary.duplicates += 1;
                    }
                    ack_ids.push(envelope.id().to_string());
                }
            }
        }
        if !ack_ids.is_empty()
            && let Err(error) = client.ack(&identity, ack_ids).await
        {
            summary
                .errors
                .push(format!("{relay}: could not acknowledge messages: {error}"));
        }
    }

    for item in outbox {
        let envelope = match Envelope::from_json(&item.envelope_json) {
            Ok(envelope) => envelope,
            Err(error) => {
                summary
                    .errors
                    .push(format!("invalid queued envelope: {error}"));
                continue;
            }
        };
        let client = match RelayClient::new(&item.relay_url) {
            Ok(client) => client,
            Err(error) => {
                summary.errors.push(format!("{}: {error}", item.relay_url));
                continue;
            }
        };
        match client.post_envelope(&envelope).await {
            Ok(()) => {
                let vault = state.vault()?;
                vault.mark_outbox_sent(item.id)?;
                summary.delivered += 1;
            }
            Err(error) => {
                let vault = state.vault()?;
                vault.mark_outbox_failed(item.id, &error.to_string())?;
                summary.errors.push(format!("{}: {error}", item.relay_url));
            }
        }
    }

    Ok(Json(summary))
}

#[derive(Debug, Deserialize)]
struct RelayRequest {
    url: String,
}

async fn set_relay(
    State(state): State<WebState>,
    Json(request): Json<RelayRequest>,
) -> Result<Json<Value>, WebError> {
    let vault = state.vault()?;
    let relay_url = vault.set_relay_url(&request.url)?;
    Ok(Json(json!({ "relay_url": relay_url })))
}

#[derive(Debug)]
struct WebError {
    status: StatusCode,
    message: String,
}

impl WebError {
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

impl IntoResponse for WebError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

impl From<CoreError> for WebError {
    fn from(error: CoreError) -> Self {
        let status = match error {
            CoreError::InvalidEnvelope(_)
            | CoreError::InvalidInvite(_)
            | CoreError::InvalidIdentity(_)
            | CoreError::InvalidHandle(_)
            | CoreError::UnsupportedVersion(_)
            | CoreError::Crypto(_) => StatusCode::BAD_REQUEST,
            CoreError::NotFound(_) => StatusCode::NOT_FOUND,
            CoreError::Conflict(_) => StatusCode::CONFLICT,
            CoreError::InviteExpired => StatusCode::GONE,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        Self::new(status, error.to_string())
    }
}
