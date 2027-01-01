//! JNI bridge between the Android client and `intouch-core`.
//!
//! The Kotlin side calls a single `execute(json)` entry point. Every call is a
//! JSON command and returns either `{"ok":true,"data":…}` or
//! `{"ok":false,"error":"…"}`. Panics are caught so a bug in Rust surfaces as a
//! recoverable error rather than terminating the Android process.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use intouch_core::encoding::{b64_decode, b64_encode};
use intouch_core::workflow::{
    edit_message, fetch_attachment, forward_message, send_file, send_message_with_reply,
    send_space_message, sync_vault,
};
use intouch_core::{
    ChannelKind, Contact, DirectoryRecord, Envelope, IdentityId, Invite, Profile, PublicIdentity,
    QrMatrix, RelayClient, Space, SpaceInvite, SpaceKind, SpaceRole, StoredMessage, Vault,
    VaultPaths,
};
use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use serde_json::{Value, json};
use uuid::Uuid;

type ApiResult = std::result::Result<Value, String>;

struct ActiveVault {
    vault: Vault,
    /// `None` is an interactive foreground session. Headless/background
    /// sessions always carry a strict deadline and are dropped (zeroizing the
    /// vault key) as soon as it passes.
    deadline: Option<Instant>,
}

impl ActiveVault {
    fn interactive(vault: Vault) -> Self {
        Self {
            vault,
            deadline: None,
        }
    }

    fn headless(vault: Vault, ttl_seconds: u64) -> Self {
        let ttl = ttl_seconds.clamp(1, 900);
        Self {
            vault,
            deadline: Some(Instant::now() + Duration::from_secs(ttl)),
        }
    }

    fn expired(&self) -> bool {
        self.deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
    }
}

fn vault_slot() -> &'static Mutex<Option<ActiveVault>> {
    static VAULT: OnceLock<Mutex<Option<ActiveVault>>> = OnceLock::new();
    VAULT.get_or_init(|| Mutex::new(None))
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("the InTouch JNI runtime could not start")
    })
}

fn lock_vault() -> std::result::Result<MutexGuard<'static, Option<ActiveVault>>, String> {
    let mut guard = vault_slot()
        .lock()
        .map_err(|_| "the local vault lock is poisoned".to_string())?;
    if guard.as_ref().is_some_and(ActiveVault::expired) {
        guard.take();
    }
    Ok(guard)
}

fn with_vault<T>(
    use_vault: impl FnOnce(&Vault) -> intouch_core::Result<T>,
) -> std::result::Result<T, String> {
    let guard = lock_vault()?;
    let vault = &guard
        .as_ref()
        .ok_or_else(|| "the vault is locked".to_string())?
        .vault;
    use_vault(vault).map_err(|error| error.to_string())
}

fn with_vault_mut<T>(
    use_vault: impl FnOnce(&mut Vault) -> intouch_core::Result<T>,
) -> std::result::Result<T, String> {
    let mut guard = lock_vault()?;
    let vault = &mut guard
        .as_mut()
        .ok_or_else(|| "the vault is locked".to_string())?
        .vault;
    use_vault(vault).map_err(|error| error.to_string())
}

fn bootstrap(vault: &Vault) -> intouch_core::Result<Value> {
    let identity: PublicIdentity = vault.public_identity();
    let contacts: Vec<Contact> = vault.list_contacts()?;
    let messages: Vec<StoredMessage> = vault.list_messages(None, 500)?;
    let profile = vault.profile()?;
    let spaces = vault.list_space_summaries(vault.identity().id())?;
    Ok(json!({
        "version": intouch_core::VERSION,
        "protocol_version": intouch_core::PROTOCOL_VERSION,
        "identity": identity,
        "profile": profile,
        "contacts": contacts,
        "messages": messages,
        "spaces": spaces,
        "relay_url": vault.relay_url()?,
        "outbox_count": vault.outbox_count()?,
    }))
}

fn parse_space_kind(value: &str) -> SpaceKind {
    match value.to_ascii_lowercase().as_str() {
        "agency" => SpaceKind::Agency,
        "platform" => SpaceKind::Platform,
        _ => SpaceKind::Community,
    }
}

fn parse_space_role(value: &str) -> Option<SpaceRole> {
    match value.to_ascii_lowercase().as_str() {
        "admin" => Some(SpaceRole::Admin),
        "moderator" => Some(SpaceRole::Moderator),
        "member" => Some(SpaceRole::Member),
        "guest" => Some(SpaceRole::Guest),
        _ => None,
    }
}

fn qr_for(value: &str, level: Option<String>) -> intouch_core::Result<QrMatrix> {
    intouch_core::qr::encode(value, level.as_deref())
}

/// Turn a relay-relative short link into an absolute link clients can share.
fn absolute_short_url(relay_url: &str, url: &str) -> String {
    let url = url.trim();
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_string()
    } else if url.starts_with('/') {
        format!("{}{}", relay_url.trim_end_matches('/'), url)
    } else {
        format!("{}/{}", relay_url.trim_end_matches('/'), url)
    }
}

fn dispatch(request: &str) -> ApiResult {
    let request: Value =
        serde_json::from_str(request).map_err(|error| format!("invalid request JSON: {error}"))?;
    let op = request
        .get("op")
        .and_then(Value::as_str)
        .ok_or_else(|| "request is missing an op".to_string())?;

    match op {
        "init" => {
            let home = required_string(&request, "home")?;
            let passphrase = required_string(&request, "passphrase")?;
            let handle = required_string(&request, "handle")?;
            let display_name = required_string(&request, "display_name")?;
            let relay = optional_string(&request, "relay");

            let mut guard = lock_vault()?;
            if guard.is_some() {
                return Err("an identity is already unlocked".into());
            }
            let paths = VaultPaths::new(home.clone());
            let created = Vault::create(paths, &passphrase, &handle, &display_name)
                .map_err(|error| error.to_string())?;
            if let Some(relay) = relay.filter(|value| !value.trim().is_empty()) {
                created
                    .set_relay_url(&relay)
                    .map_err(|error| error.to_string())?;
            }
            let result = bootstrap(&created).map_err(|error| error.to_string())?;
            *guard = Some(ActiveVault::interactive(created));
            Ok(result)
        }

        "unlock" => {
            let home = required_string(&request, "home")?;
            let passphrase = required_string(&request, "passphrase")?;
            let vault = Vault::open(VaultPaths::new(home), &passphrase)
                .map_err(|error| error.to_string())?;
            let result = bootstrap(&vault).map_err(|error| error.to_string())?;
            let mut guard = lock_vault()?;
            *guard = Some(ActiveVault::interactive(vault));
            Ok(result)
        }

        "unlock_key" => {
            let home = required_string(&request, "home")?;
            let encoded = required_string(&request, "key")?;
            let key = b64_decode(&encoded).map_err(|error| error.to_string())?;
            let vault = Vault::open_with_key(VaultPaths::new(home), &key)
                .map_err(|error| error.to_string())?;
            let result = bootstrap(&vault).map_err(|error| error.to_string())?;
            let mut guard = lock_vault()?;
            *guard = Some(ActiveVault::interactive(vault));
            Ok(result)
        }

        // Headless/background unlock: same wrapped vault key, but the session
        // has a strict server-side deadline and is evicted (zeroizing key
        // material) on expiry even if the UI never calls lock.
        "unlock_key_headless" => {
            let home = required_string(&request, "home")?;
            let encoded = required_string(&request, "key")?;
            let ttl_seconds = request
                .get("ttl_seconds")
                .and_then(Value::as_u64)
                .unwrap_or(120)
                .clamp(1, 900);
            let key = b64_decode(&encoded).map_err(|error| error.to_string())?;
            let vault = Vault::open_with_key(VaultPaths::new(home), &key)
                .map_err(|error| error.to_string())?;
            let mut result = bootstrap(&vault).map_err(|error| error.to_string())?;
            if let Some(object) = result.as_object_mut() {
                object.insert("headless".into(), Value::Bool(true));
                object.insert("expires_in_seconds".into(), Value::from(ttl_seconds));
            }
            let mut guard = lock_vault()?;
            *guard = Some(ActiveVault::headless(vault, ttl_seconds));
            Ok(result)
        }

        // Return the derived vault key for a platform quick-unlock store (for
        // example an Android Keystore entry gated by biometrics). Only
        // available while the vault is unlocked; the caller must not persist it
        // outside a user-authenticated, hardware-backed wrapper.
        "export_key" => with_vault(|vault| Ok(json!({ "key": b64_encode(vault.key()) }))),

        "lock" => {
            let mut guard = lock_vault()?;
            guard.take();
            Ok(json!({ "locked": true }))
        }

        "bootstrap" => with_vault(bootstrap),

        "invite" => {
            let ttl = request
                .get("ttl_hours")
                .and_then(Value::as_i64)
                .unwrap_or(168);
            let compact = request
                .get("compact")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let want_short = request
                .get("short")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let level = optional_string(&request, "qr_level");
            let (uri, relay_url, expires_at, signer) = with_vault(|vault| {
                let relay = vault.relay_url()?;
                let invite = if compact {
                    Invite::create_compact(vault.identity(), &relay, ttl)?
                } else {
                    Invite::create(vault.identity(), &relay, ttl)?
                };
                Ok((
                    invite.to_uri()?,
                    invite.payload.relay_url.clone(),
                    invite.payload.expires_at,
                    vault.identity().clone(),
                ))
            })?;

            let mut short_url = None;
            let mut share_url = uri.clone();
            let mut short_error = None;
            if want_short {
                let result = runtime().block_on(async {
                    let client = RelayClient::new(&relay_url).map_err(|e| e.to_string())?;
                    client
                        .shorten(&signer, "invite", &uri, expires_at)
                        .await
                        .map_err(|e| e.to_string())
                });
                match result {
                    Ok(link) => {
                        let absolute = absolute_short_url(&relay_url, &link.url);
                        short_url = Some(absolute.clone());
                        share_url = absolute;
                    }
                    Err(error) => short_error = Some(error),
                }
            }
            let qr = qr_for(&share_url, level.clone()).map_err(|e| e.to_string())?;
            Ok(json!({
                "uri": uri,
                "share_url": share_url,
                "short_url": short_url,
                "relay_url": relay_url,
                "expires_at": expires_at,
                "qr": qr,
                "short_error": short_error,
            }))
        }

        "render_qr" => {
            let content = required_string(&request, "content")?;
            let level = optional_string(&request, "level");
            let matrix = qr_for(&content, level).map_err(|error| error.to_string())?;
            Ok(serde_json::to_value(matrix).map_err(|error| error.to_string())?)
        }

        "resolve_link" => {
            let link = required_string(&request, "link")?;
            let uri = if link.starts_with("http://")
                || link.starts_with("https://")
                || link.starts_with("intouch://s/")
            {
                let relay = with_vault(|vault| vault.relay_url())?;
                runtime().block_on(async {
                    let client = RelayClient::new(&relay).map_err(|e| e.to_string())?;
                    client
                        .resolve_short(&link)
                        .await
                        .map(|resolved| resolved.payload)
                        .map_err(|e| e.to_string())
                })?
            } else {
                link
            };
            Ok(json!({ "uri": uri }))
        }

        "add_contact" => {
            let mut link = required_string(&request, "link")?;
            if link.starts_with("http://")
                || link.starts_with("https://")
                || link.starts_with("intouch://s/")
            {
                let relay = with_vault(|vault| vault.relay_url())?;
                let resolved = runtime().block_on(async {
                    let client = RelayClient::new(&relay).map_err(|e| e.to_string())?;
                    client.resolve_short(&link).await.map_err(|e| e.to_string())
                })?;
                link = resolved.payload;
            }
            let invite = Invite::from_uri(&link).map_err(|error| error.to_string())?;
            let guard = lock_vault()?;
            let vault = &guard
                .as_ref()
                .ok_or_else(|| "the vault is locked".to_string())?
                .vault;
            if invite.payload.id == *vault.identity().id() {
                return Err("that invitation belongs to your own identity".into());
            }
            let contact = vault
                .add_invite(&invite)
                .map_err(|error| error.to_string())?;
            Ok(serde_json::to_value(contact).map_err(|error| error.to_string())?)
        }

        "send" => {
            let peer_id = required_string(&request, "peer_id")?;
            let body = required_string(&request, "body")?;
            if body.trim().is_empty() {
                return Err("message cannot be empty".into());
            }
            let reply_to = optional_string(&request, "reply_to")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    Uuid::parse_str(value.trim())
                        .map_err(|_| "reply reference is not a valid message id".to_string())
                })
                .transpose()?;
            let edit_of = optional_string(&request, "edit_of")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    Uuid::parse_str(value.trim())
                        .map_err(|_| "edited message id is invalid".to_string())
                })
                .transpose()?;
            let forward = request
                .get("forward")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let forwarded_from = optional_string(&request, "forwarded_from");
            let peer = IdentityId::parse(peer_id).map_err(|error| error.to_string())?;
            let contact = with_vault(|vault| vault.contact_by_id(&peer))?
                .ok_or_else(|| "contact not found".to_string())?;
            let guard = lock_vault()?;
            let vault = &guard
                .as_ref()
                .ok_or_else(|| "the vault is locked".to_string())?
                .vault;
            let outcome = runtime()
                .block_on(async {
                    if let Some(target) = edit_of {
                        edit_message(vault, &contact, target, &body, None).await
                    } else if forward {
                        forward_message(vault, &contact, &body, forwarded_from.as_deref(), None)
                            .await
                    } else {
                        send_message_with_reply(vault, &contact, &body, reply_to, None).await
                    }
                })
                .map_err(|error| error.to_string())?;
            Ok(serde_json::to_value(outcome).map_err(|error| error.to_string())?)
        }

        "delete_message" => {
            let id = Uuid::parse_str(&required_string(&request, "id")?)
                .map_err(|_| "message id is invalid".to_string())?;
            with_vault(|vault| Ok(json!({ "deleted": vault.delete_message(id)? })))
        }

        "send_file" => {
            let peer_id = required_string(&request, "peer_id")?;
            let name = required_string(&request, "name")?;
            let mime = request
                .get("mime")
                .and_then(Value::as_str)
                .unwrap_or("application/octet-stream")
                .to_string();
            let path = required_string(&request, "path")?;
            let peer = IdentityId::parse(peer_id).map_err(|error| error.to_string())?;
            let contact = with_vault(|vault| vault.contact_by_id(&peer))?
                .ok_or_else(|| "contact not found".to_string())?;
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("could not read the selected file: {error}"))?;
            let guard = lock_vault()?;
            let vault = &guard
                .as_ref()
                .ok_or_else(|| "the vault is locked".to_string())?
                .vault;
            let outcome = runtime()
                .block_on(send_file(vault, &contact, &name, &mime, &bytes, None))
                .map_err(|error| error.to_string())?;
            Ok(serde_json::to_value(outcome).map_err(|error| error.to_string())?)
        }

        "fetch_attachment" => {
            let body = required_string(&request, "body")?;
            let target = required_string(&request, "path")?;
            let bytes = runtime()
                .block_on(fetch_attachment(&body))
                .map_err(|error| error.to_string())?;
            std::fs::write(&target, &bytes)
                .map_err(|error| format!("could not save the attachment: {error}"))?;
            Ok(json!({ "path": target, "size": bytes.len() }))
        }

        "publish_directory" => {
            let listed = request
                .get("listed")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let guard = lock_vault()?;
            let vault = &guard
                .as_ref()
                .ok_or_else(|| "the vault is locked".to_string())?
                .vault;
            let relay_url = vault.relay_url().map_err(|error| error.to_string())?;
            let mut record = DirectoryRecord::new(vault.identity(), &relay_url, listed)
                .map_err(|error| error.to_string())?;
            record
                .sign(vault.identity())
                .map_err(|error| error.to_string())?;
            let client = RelayClient::new(&relay_url).map_err(|error| error.to_string())?;
            runtime()
                .block_on(client.publish_directory(&record))
                .map_err(|error| error.to_string())?;
            Ok(serde_json::to_value(record).map_err(|error| error.to_string())?)
        }

        "resolve_directory" => {
            let handle = required_string(&request, "handle")?;
            let relay_url = with_vault(|vault| vault.relay_url())?;
            let client = RelayClient::new(&relay_url).map_err(|error| error.to_string())?;
            let record = runtime()
                .block_on(client.resolve_directory(&handle))
                .map_err(|error| error.to_string())?
                .ok_or_else(|| "that handle is not listed on this relay".to_string())?;
            let contact = record.contact().map_err(|error| error.to_string())?;
            Ok(json!({ "record": record, "contact": contact }))
        }

        "add_directory_contact" => {
            let handle = required_string(&request, "handle")?;
            let relay_url = with_vault(|vault| vault.relay_url())?;
            let client = RelayClient::new(&relay_url).map_err(|error| error.to_string())?;
            let record = runtime()
                .block_on(client.resolve_directory(&handle))
                .map_err(|error| error.to_string())?
                .ok_or_else(|| "that handle is not listed on this relay".to_string())?;
            let contact = record.contact().map_err(|error| error.to_string())?;
            with_vault(|vault| vault.add_contact(&contact))?;
            Ok(serde_json::to_value(contact).map_err(|error| error.to_string())?)
        }

        "sync" => {
            let guard = lock_vault()?;
            let vault = &guard
                .as_ref()
                .ok_or_else(|| "the vault is locked".to_string())?
                .vault;
            let report = runtime()
                .block_on(sync_vault(vault))
                .map_err(|error| error.to_string())?;
            Ok(serde_json::to_value(report).map_err(|error| error.to_string())?)
        }

        "set_relay" => {
            let url = required_string(&request, "url")?;
            with_vault(|vault| {
                let relay_url = vault.set_relay_url(&url)?;
                Ok(json!({ "relay_url": relay_url }))
            })
        }

        "relay_info" => {
            let url = with_vault(|vault| vault.relay_url())?;
            let info = runtime().block_on(async {
                RelayClient::new(&url)
                    .map_err(|error| error.to_string())?
                    .info()
                    .await
                    .map_err(|error| error.to_string())
            })?;
            Ok(json!({
                "name": info.name,
                "version": info.version,
                "protocol_version": info.protocol_version,
                "max_envelope_bytes": info.max_envelope_bytes,
                "max_envelopes_per_recipient": info.max_envelopes_per_recipient,
            }))
        }

        "conversation" => {
            let peer_id = required_string(&request, "peer_id")?;
            let limit = request
                .get("limit")
                .and_then(Value::as_u64)
                .map(|value| value as usize)
                .unwrap_or(200);
            let peer = IdentityId::parse(peer_id).map_err(|error| error.to_string())?;
            with_vault(|vault| {
                let messages = vault.list_messages(Some(peer.as_str()), limit)?;
                Ok(json!({ "messages": messages }))
            })
        }

        "decode_envelope" => {
            let envelope_json = required_string(&request, "envelope_json")?;
            let envelope =
                Envelope::from_json(&envelope_json).map_err(|error| error.to_string())?;
            with_vault(|vault| {
                let body = envelope.open(vault.identity())?;
                Ok(json!({ "body": body }))
            })
        }

        "profile" => with_vault(|vault| {
            let profile = vault.profile()?;
            Ok(serde_json::to_value(profile)?)
        }),

        "update_profile" => {
            let raw = request
                .get("profile")
                .ok_or_else(|| "missing profile object".to_string())?;
            let profile: Profile =
                serde_json::from_value(raw.clone()).map_err(|error| error.to_string())?;
            with_vault_mut(|vault| {
                let saved = vault.update_profile(profile)?;
                Ok(serde_json::to_value(saved)?)
            })
        }

        "set_presence" => {
            let presence = required_string(&request, "presence")?;
            with_vault_mut(|vault| {
                let profile = vault.update_presence(&presence)?;
                Ok(json!({ "presence": profile.avatar.presence }))
            })
        }

        "space_create" => {
            let kind = parse_space_kind(&optional_string(&request, "kind").unwrap_or_default());
            let name = required_string(&request, "name")?;
            let handle = required_string(&request, "handle")?;
            let description = optional_string(&request, "description").unwrap_or_default();
            let color = optional_string(&request, "color");
            with_vault(|vault| {
                let space = Space::new(
                    kind,
                    &name,
                    &handle,
                    &description,
                    vault.identity(),
                    color.as_deref(),
                )?;
                vault.save_space(&space)?;
                let view = space.view_for(vault.identity().id());
                Ok(serde_json::to_value(view)?)
            })
        }

        "spaces" => with_vault(|vault| {
            let summaries = vault.list_space_summaries(vault.identity().id())?;
            Ok(json!({ "spaces": summaries }))
        }),

        "space" => {
            let space_id = required_string(&request, "space_id")?;
            with_vault(|vault| {
                let space = vault
                    .load_space(&space_id)?
                    .ok_or_else(|| intouch_core::Error::NotFound("Space not found".into()))?;
                Ok(serde_json::to_value(space.view_for(vault.identity().id()))?)
            })
        }

        "space_invite" => {
            let space_id = required_string(&request, "space_id")?;
            let ttl = request
                .get("ttl_hours")
                .and_then(Value::as_i64)
                .unwrap_or(168);
            let want_short = request
                .get("short")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let level = optional_string(&request, "qr_level");
            let (uri, relay_url, expires_at, signer) = with_vault(|vault| {
                let space = vault
                    .load_space(&space_id)?
                    .ok_or_else(|| intouch_core::Error::NotFound("Space not found".into()))?;
                let invite = space.invite(vault.identity(), ttl)?;
                let uri = invite.to_uri()?;
                Ok((
                    uri,
                    vault.relay_url()?,
                    invite.expires_at,
                    vault.identity().clone(),
                ))
            })?;

            let mut short_url = None;
            let mut share_url = uri.clone();
            let mut short_error = None;
            if want_short {
                let result = runtime().block_on(async {
                    let client = RelayClient::new(&relay_url).map_err(|e| e.to_string())?;
                    client
                        .shorten(&signer, "space", &uri, expires_at)
                        .await
                        .map_err(|e| e.to_string())
                });
                match result {
                    Ok(link) => {
                        let absolute = absolute_short_url(&relay_url, &link.url);
                        short_url = Some(absolute.clone());
                        share_url = absolute;
                    }
                    Err(error) => short_error = Some(error),
                }
            }
            let qr = qr_for(&share_url, level).map_err(|e| e.to_string())?;
            Ok(json!({
                "uri": uri,
                "share_url": share_url,
                "short_url": short_url,
                "expires_at": expires_at,
                "qr": qr,
                "short_error": short_error,
            }))
        }

        "space_join" => {
            let mut link = required_string(&request, "link")?;
            if link.starts_with("http://")
                || link.starts_with("https://")
                || link.starts_with("intouch://s/")
            {
                let relay = with_vault(|vault| vault.relay_url())?;
                let resolved = runtime().block_on(async {
                    let client = RelayClient::new(&relay).map_err(|e| e.to_string())?;
                    client.resolve_short(&link).await.map_err(|e| e.to_string())
                })?;
                link = resolved.payload;
            }
            let invite = SpaceInvite::from_uri(&link).map_err(|error| error.to_string())?;
            with_vault(|vault| {
                let space = invite.accept(vault.identity())?;
                vault.save_space(&space)?;
                Ok(serde_json::to_value(space.view_for(vault.identity().id()))?)
            })
        }

        "space_add_channel" => {
            let space_id = required_string(&request, "space_id")?;
            let name = required_string(&request, "name")?;
            let topic = optional_string(&request, "topic").unwrap_or_default();
            let kind = match optional_string(&request, "kind")
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "announcement" => ChannelKind::Announcement,
                "stage" => ChannelKind::Stage,
                _ => ChannelKind::Text,
            };
            with_vault(|vault| {
                let mut space = vault
                    .load_space(&space_id)?
                    .ok_or_else(|| intouch_core::Error::NotFound("Space not found".into()))?;
                let channel = space.add_channel(vault.identity().id(), &name, kind, &topic)?;
                vault.save_space(&space)?;
                Ok(serde_json::to_value(channel)?)
            })
        }

        "space_set_role" => {
            let space_id = required_string(&request, "space_id")?;
            let member_id = required_string(&request, "member_id")?;
            let role = parse_space_role(&required_string(&request, "role")?)
                .ok_or_else(|| "unknown role".to_string())?;
            let member = IdentityId::parse(member_id).map_err(|error| error.to_string())?;
            with_vault(|vault| {
                let mut space = vault
                    .load_space(&space_id)?
                    .ok_or_else(|| intouch_core::Error::NotFound("Space not found".into()))?;
                space.set_role(vault.identity().id(), &member, role)?;
                vault.save_space(&space)?;
                Ok(json!({ "updated": true }))
            })
        }

        "space_announce" => {
            let space_id = required_string(&request, "space_id")?;
            let title = required_string(&request, "title")?;
            let body = required_string(&request, "body")?;
            let channel_id = optional_string(&request, "channel_id").unwrap_or_default();
            with_vault(|vault| {
                let mut space = vault
                    .load_space(&space_id)?
                    .ok_or_else(|| intouch_core::Error::NotFound("Space not found".into()))?;
                let announcement =
                    space.post_announcement(vault.identity(), &channel_id, &title, &body)?;
                vault.save_space(&space)?;
                Ok(serde_json::to_value(announcement)?)
            })
        }

        "space_add_event" => {
            let space_id = required_string(&request, "space_id")?;
            let title = required_string(&request, "title")?;
            let starts_at = required_string(&request, "starts_at")?;
            let starts_at = chrono::DateTime::parse_from_rfc3339(&starts_at)
                .map_err(|error| error.to_string())?
                .with_timezone(&chrono::Utc);
            let description = optional_string(&request, "description").unwrap_or_default();
            let location = optional_string(&request, "location").unwrap_or_default();
            let ends_at = optional_string(&request, "ends_at")
                .map(|value| chrono::DateTime::parse_from_rfc3339(&value))
                .transpose()
                .map_err(|error| error.to_string())?
                .map(|value| value.with_timezone(&chrono::Utc));
            with_vault(|vault| {
                let mut space = vault
                    .load_space(&space_id)?
                    .ok_or_else(|| intouch_core::Error::NotFound("Space not found".into()))?;
                let event = space.add_event(
                    vault.identity().id(),
                    &title,
                    &description,
                    starts_at,
                    ends_at,
                    &location,
                )?;
                vault.save_space(&space)?;
                Ok(serde_json::to_value(event)?)
            })
        }

        "space_add_resource" => {
            let space_id = required_string(&request, "space_id")?;
            let title = required_string(&request, "title")?;
            let reference = required_string(&request, "reference")?;
            let kind = optional_string(&request, "kind").unwrap_or_default();
            with_vault(|vault| {
                let mut space = vault
                    .load_space(&space_id)?
                    .ok_or_else(|| intouch_core::Error::NotFound("Space not found".into()))?;
                let resource =
                    space.add_resource(vault.identity().id(), &title, &reference, &kind)?;
                vault.save_space(&space)?;
                Ok(serde_json::to_value(resource)?)
            })
        }

        "space_add_boundary" => {
            let space_id = required_string(&request, "space_id")?;
            let name = required_string(&request, "name")?;
            let description = optional_string(&request, "description").unwrap_or_default();
            let channel_id = optional_string(&request, "channel_id").unwrap_or_default();
            with_vault(|vault| {
                let mut space = vault
                    .load_space(&space_id)?
                    .ok_or_else(|| intouch_core::Error::NotFound("Space not found".into()))?;
                let boundary =
                    space.add_boundary(vault.identity().id(), &name, &description, &channel_id)?;
                vault.save_space(&space)?;
                Ok(serde_json::to_value(boundary)?)
            })
        }

        "space_send" => {
            let space_id = required_string(&request, "space_id")?;
            let channel_id = required_string(&request, "channel_id")?;
            let body = required_string(&request, "body")?;
            let guard = lock_vault()?;
            let vault = &guard
                .as_ref()
                .ok_or_else(|| "the vault is locked".to_string())?
                .vault;
            let outcome = runtime()
                .block_on(send_space_message(vault, &space_id, &channel_id, &body))
                .map_err(|error| error.to_string())?;
            Ok(serde_json::to_value(outcome).map_err(|error| error.to_string())?)
        }

        "space_messages" => {
            let space_id = required_string(&request, "space_id")?;
            let channel_id = optional_string(&request, "channel_id");
            let limit = request
                .get("limit")
                .and_then(Value::as_u64)
                .map(|value| value as usize)
                .unwrap_or(200);
            with_vault(|vault| {
                let messages =
                    vault.list_space_messages(&space_id, channel_id.as_deref(), limit)?;
                Ok(json!({ "messages": messages }))
            })
        }

        "space_leave" => {
            let space_id = required_string(&request, "space_id")?;
            with_vault(|vault| {
                vault.remove_space(&space_id)?;
                Ok(json!({ "left": true }))
            })
        }

        other => Err(format!("unknown op: {other}")),
    }
}

fn required_string(request: &Value, key: &str) -> std::result::Result<String, String> {
    request
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("missing string field: {key}"))
}

fn optional_string(request: &Value, key: &str) -> Option<String> {
    request.get(key).and_then(Value::as_str).map(str::to_string)
}

fn respond(request: &str) -> String {
    let result = catch_unwind(AssertUnwindSafe(|| dispatch(request)))
        .unwrap_or_else(|_| Err("an internal error interrupted the request".into()));
    match result {
        Ok(data) => json!({ "ok": true, "data": data }).to_string(),
        Err(error) => json!({ "ok": false, "error": error }).to_string(),
    }
}

/// Entry point called by `agency.oneorigin.intouch.NativeCore.execute`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_agency_oneorigin_intouch_NativeCore_execute<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    request: JString<'local>,
) -> jstring {
    let response = match env.get_string(&request) {
        Ok(value) => {
            let text: String = value.into();
            respond(&text)
        }
        Err(error) => json!({
            "ok": false,
            "error": format!("could not read the request: {error}")
        })
        .to_string(),
    };
    match env.new_string(response) {
        Ok(output) => output.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
