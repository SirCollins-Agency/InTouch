//! JNI bridge between the Android client and `intouch-core`.
//!
//! The Kotlin side calls a single `execute(json)` entry point. Every call is a
//! JSON command and returns either `{"ok":true,"data":…}` or
//! `{"ok":false,"error":"…"}`. Panics are caught so a bug in Rust surfaces as a
//! recoverable error rather than terminating the Android process.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, MutexGuard, OnceLock};

use intouch_core::workflow::{send_message, sync_vault};
use intouch_core::{
    Contact, Envelope, IdentityId, Invite, PublicIdentity, RelayClient, StoredMessage, Vault,
    VaultPaths,
};
use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use serde_json::{Value, json};

type ApiResult = std::result::Result<Value, String>;

fn vault_slot() -> &'static Mutex<Option<Vault>> {
    static VAULT: OnceLock<Mutex<Option<Vault>>> = OnceLock::new();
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

fn lock_vault() -> std::result::Result<MutexGuard<'static, Option<Vault>>, String> {
    vault_slot()
        .lock()
        .map_err(|_| "the local vault lock is poisoned".to_string())
}

fn with_vault<T>(
    use_vault: impl FnOnce(&Vault) -> intouch_core::Result<T>,
) -> std::result::Result<T, String> {
    let guard = lock_vault()?;
    let vault = guard
        .as_ref()
        .ok_or_else(|| "the vault is locked".to_string())?;
    use_vault(vault).map_err(|error| error.to_string())
}

fn bootstrap(vault: &Vault) -> intouch_core::Result<Value> {
    let identity: PublicIdentity = vault.public_identity();
    let contacts: Vec<Contact> = vault.list_contacts()?;
    let messages: Vec<StoredMessage> = vault.list_messages(None, 500)?;
    Ok(json!({
        "version": intouch_core::VERSION,
        "protocol_version": intouch_core::PROTOCOL_VERSION,
        "identity": identity,
        "contacts": contacts,
        "messages": messages,
        "relay_url": vault.relay_url()?,
        "outbox_count": vault.outbox_count()?,
    }))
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
            *guard = Some(created);
            Ok(result)
        }

        "unlock" => {
            let home = required_string(&request, "home")?;
            let passphrase = required_string(&request, "passphrase")?;
            let vault = Vault::open(VaultPaths::new(home), &passphrase)
                .map_err(|error| error.to_string())?;
            let result = bootstrap(&vault).map_err(|error| error.to_string())?;
            let mut guard = lock_vault()?;
            *guard = Some(vault);
            Ok(result)
        }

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
            with_vault(|vault| {
                let relay = vault.relay_url()?;
                let invite = Invite::create(vault.identity(), &relay, ttl)?;
                Ok(json!({
                    "uri": invite.to_uri()?,
                    "relay_url": invite.payload.relay_url,
                    "expires_at": invite.payload.expires_at,
                }))
            })
        }

        "add_contact" => {
            let link = required_string(&request, "link")?;
            let invite = Invite::from_uri(&link).map_err(|error| error.to_string())?;
            let guard = lock_vault()?;
            let vault = guard
                .as_ref()
                .ok_or_else(|| "the vault is locked".to_string())?;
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
            let peer = IdentityId::parse(peer_id).map_err(|error| error.to_string())?;
            let contact = with_vault(|vault| vault.contact_by_id(&peer))?
                .ok_or_else(|| "contact not found".to_string())?;
            let guard = lock_vault()?;
            let vault = guard
                .as_ref()
                .ok_or_else(|| "the vault is locked".to_string())?;
            let outcome = runtime()
                .block_on(send_message(vault, &contact, &body, None))
                .map_err(|error| error.to_string())?;
            Ok(serde_json::to_value(outcome).map_err(|error| error.to_string())?)
        }

        "sync" => {
            let guard = lock_vault()?;
            let vault = guard
                .as_ref()
                .ok_or_else(|| "the vault is locked".to_string())?;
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
