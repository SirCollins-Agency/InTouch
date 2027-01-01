//! Transport workflows shared by every InTouch client.
//!
//! These functions own the "compose → encrypt → queue → deliver" and
//! "fetch → decrypt → acknowledge" loops. Clients (CLI, mobile, future
//! desktop) provide UI and platform integration but never reimplement the
//! delivery semantics.

use std::collections::BTreeSet;

use uuid::Uuid;

use crate::attachment::{
    FILE_CONTENT_TYPE, FilePayload, MAX_ATTACHMENT_BYTES, open_file, seal_file,
};
use crate::message::{MESSAGE_CONTENT_TYPE, MessagePayload};
use crate::space::{
    ChannelKind, Permission, SPACE_MESSAGE_CONTENT_TYPE, SpaceMessage, SpaceMessageRecord,
};
use crate::{
    Contact, Envelope, Identity, IngestOutcome, MessageDirection, RelayClient, Result,
    StoredMessage, Vault,
};

/// Summary of a synchronization pass across every relay the vault knows about.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SyncReport {
    pub received: usize,
    pub duplicates: usize,
    pub delivered: usize,
    pub errors: Vec<String>,
}

/// Result of attempting to deliver one new message.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SendOutcome {
    pub message: StoredMessage,
    /// True when the relay accepted the envelope immediately.
    pub delivered: bool,
    /// Relay or network error when the message was queued instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Result of sending one encrypted file.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FileSendOutcome {
    pub message: StoredMessage,
    pub delivered: bool,
    pub size: u64,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Result of posting to a Space channel.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SpaceSendOutcome {
    pub message: SpaceMessageRecord,
    pub delivered: usize,
    pub queued: usize,
    pub errors: Vec<String>,
}

/// Encrypt a message for a verified contact, persist it and attempt delivery.
///
/// The message is always written to the local vault and outbox first. If the
/// relay is unreachable the envelope stays queued and the next [`sync_vault`]
/// pass will retry it.
pub async fn send_message(
    vault: &Vault,
    contact: &Contact,
    body: &str,
    relay_override: Option<&str>,
) -> Result<SendOutcome> {
    send_message_with_reply(vault, contact, body, None, relay_override).await
}

/// Send a message that may quote another message as reply context.
///
/// Plain messages keep the v0.3 `text/plain` envelope content type. A reply
/// carries a versioned JSON payload inside the same encrypted envelope, so the
/// relay still learns nothing about the reply relationship.
pub async fn send_message_with_reply(
    vault: &Vault,
    contact: &Contact,
    body: &str,
    reply_to: Option<Uuid>,
    relay_override: Option<&str>,
) -> Result<SendOutcome> {
    let body = body.trim_end();
    let (sealed_body, content_type) = if reply_to.is_some() {
        let payload = MessagePayload::new(body, reply_to)?;
        (payload.to_json()?, MESSAGE_CONTENT_TYPE)
    } else {
        (body.to_string(), "text/plain; charset=utf-8")
    };
    let envelope = Envelope::seal_with_type(vault.identity(), contact, &sealed_body, content_type)?;
    let relay_url = relay_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&contact.relay_url)
        .to_string();

    let mut message =
        vault.insert_outgoing_with_reply(contact, body, &envelope, "queued", reply_to)?;
    vault.enqueue_outbox(&envelope, &relay_url)?;

    let error = match RelayClient::new(&relay_url) {
        Ok(client) => match client.post_envelope(&envelope).await {
            Ok(()) => {
                vault.mark_outbox_sent(envelope.id())?;
                message.status = "sent".into();
                None
            }
            Err(error) => {
                vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
                Some(error.to_string())
            }
        },
        Err(error) => {
            vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
            Some(error.to_string())
        }
    };

    Ok(SendOutcome {
        delivered: error.is_none(),
        error,
        message,
    })
}

/// Edit one of our own outgoing messages and deliver the encrypted edit.
///
/// The edit is sealed as a structured payload carrying `edit_of`; the local
/// projection updates immediately and the outbox maps delivery state back onto
/// the original message row.
pub async fn edit_message(
    vault: &Vault,
    contact: &Contact,
    target_id: Uuid,
    body: &str,
    relay_override: Option<&str>,
) -> Result<SendOutcome> {
    let target = vault
        .message_by_id(target_id)?
        .ok_or_else(|| crate::Error::NotFound("message not found".into()))?;
    if target.peer_id != contact.id || target.direction != MessageDirection::Out {
        return Err(crate::Error::PermissionDenied(
            "only your own message in this conversation can be edited".into(),
        ));
    }
    let payload = MessagePayload::new_edit(body, target_id)?;
    let sealed = payload.to_json()?;
    let envelope =
        Envelope::seal_with_type(vault.identity(), contact, &sealed, MESSAGE_CONTENT_TYPE)?;
    let relay_url = relay_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&contact.relay_url)
        .to_string();

    let mut message =
        vault.apply_outgoing_edit(contact, target_id, &payload.body, &envelope, "queued")?;
    vault.enqueue_outbox_for_message(&envelope, &relay_url, target_id)?;

    let error = match RelayClient::new(&relay_url) {
        Ok(client) => match client.post_envelope(&envelope).await {
            Ok(()) => {
                vault.mark_outbox_sent(envelope.id())?;
                message.status = "sent".into();
                None
            }
            Err(error) => {
                vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
                Some(error.to_string())
            }
        },
        Err(error) => {
            vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
            Some(error.to_string())
        }
    };

    Ok(SendOutcome {
        delivered: error.is_none(),
        error,
        message,
    })
}

/// Forward a text message into another verified conversation.
pub async fn forward_message(
    vault: &Vault,
    contact: &Contact,
    body: &str,
    forwarded_from: Option<&str>,
    relay_override: Option<&str>,
) -> Result<SendOutcome> {
    let payload = MessagePayload::new_forward(body, forwarded_from)?;
    let sealed = payload.to_json()?;
    let envelope =
        Envelope::seal_with_type(vault.identity(), contact, &sealed, MESSAGE_CONTENT_TYPE)?;
    let relay_url = relay_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&contact.relay_url)
        .to_string();

    let mut message = vault.insert_outgoing_with_metadata(
        contact,
        &payload.body,
        &envelope,
        "queued",
        None,
        payload.forwarded_from.clone(),
    )?;
    vault.enqueue_outbox(&envelope, &relay_url)?;

    let error = match RelayClient::new(&relay_url) {
        Ok(client) => match client.post_envelope(&envelope).await {
            Ok(()) => {
                vault.mark_outbox_sent(envelope.id())?;
                message.status = "sent".into();
                None
            }
            Err(error) => {
                vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
                Some(error.to_string())
            }
        },
        Err(error) => {
            vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
            Some(error.to_string())
        }
    };

    Ok(SendOutcome {
        delivered: error.is_none(),
        error,
        message,
    })
}

/// Encrypt, upload and deliver one file to a verified contact.
///
/// The ciphertext is stored under a random identifier on the contact's relay.
/// Only the envelope, which carries the decryption key, reveals that the file
/// exists. When the blob upload fails the message is not created, so the user
/// can retry without leaving a dangling file card in the thread.
pub async fn send_file(
    vault: &Vault,
    contact: &Contact,
    name: &str,
    mime: &str,
    bytes: &[u8],
    relay_override: Option<&str>,
) -> Result<FileSendOutcome> {
    if bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(crate::Error::InvalidEnvelope(format!(
            "files must be {} MiB or smaller",
            MAX_ATTACHMENT_BYTES / (1024 * 1024)
        )));
    }
    let relay_url = relay_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&contact.relay_url)
        .to_string();
    let client = RelayClient::new(&relay_url)?;
    let blob_id = Uuid::new_v4().to_string();
    let sealed = seal_file(&blob_id, name, mime, bytes, &relay_url)?;
    client
        .put_blob(vault.identity(), &blob_id, sealed.ciphertext)
        .await?;

    let body = sealed.payload.to_json()?;
    let envelope = Envelope::seal_with_type(vault.identity(), contact, &body, FILE_CONTENT_TYPE)?;
    let mut message = vault.insert_outgoing(contact, &body, &envelope, "queued")?;
    vault.enqueue_outbox(&envelope, &relay_url)?;

    let error = match client.post_envelope(&envelope).await {
        Ok(()) => {
            vault.mark_outbox_sent(envelope.id())?;
            message.status = "sent".into();
            None
        }
        Err(error) => {
            vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
            Some(error.to_string())
        }
    };

    Ok(FileSendOutcome {
        message,
        delivered: error.is_none(),
        size: sealed.payload.size,
        name: sealed.payload.name,
        error,
    })
}

/// Download and verify one file message body. Returns the plaintext bytes.
pub async fn fetch_attachment(body: &str) -> Result<Vec<u8>> {
    let payload = FilePayload::from_json(body)?;
    let client = RelayClient::new(&payload.relay)?;
    let ciphertext = client.get_blob(&payload.id).await?;
    open_file(&payload, &ciphertext)
}

/// Post to a Space channel and fan the sealed payload out to every member.
///
/// The local copy is written before any network call, so the message is never
/// lost when the relay is unreachable. Each member receives an ordinary
/// one-to-one envelope; the relay therefore cannot tell a group message from a
/// direct one.
pub async fn send_space_message(
    vault: &Vault,
    space_id: &str,
    channel_id: &str,
    body: &str,
) -> Result<SpaceSendOutcome> {
    let space = vault
        .load_space(space_id)?
        .ok_or_else(|| crate::Error::NotFound("Space not found".into()))?;
    let role = space.require(vault.identity().id(), Permission::SendMessages)?;
    let channel = space
        .channels
        .iter()
        .find(|channel| channel.id == channel_id)
        .ok_or_else(|| crate::Error::NotFound("channel not found".into()))?;
    if channel.kind == ChannelKind::Announcement && !role.can_announce() {
        return Err(crate::Error::PermissionDenied(
            "only moderators and admins can post announcements".into(),
        ));
    }

    let payload = SpaceMessage::new(&space, channel_id, vault.identity(), body)?;
    let payload_json = payload.to_json()?;
    let created_at = payload.sent_at;
    let mut record = SpaceMessageRecord {
        id: Uuid::new_v4(),
        space_id: space.id.clone(),
        channel_id: channel_id.to_string(),
        sender_id: vault.identity().id().clone(),
        sender_name: vault.identity().display_name().to_string(),
        body: payload.body.clone(),
        created_at,
        direction: "out".into(),
        status: "queued".into(),
        envelope_json: None,
    };
    vault.insert_space_message(&record)?;

    let mut delivered = 0usize;
    let mut queued = 0usize;
    let mut errors = Vec::new();
    let mut first_envelope = None;
    for member in &space.members {
        if &member.id == vault.identity().id() {
            continue;
        }
        let Some(contact) = vault.contact_by_id(&member.id)? else {
            errors.push(format!(
                "{} is not yet a verified contact; skipped",
                member.display_name
            ));
            continue;
        };
        let envelope = Envelope::seal_with_type(
            vault.identity(),
            &contact,
            &payload_json,
            SPACE_MESSAGE_CONTENT_TYPE,
        )?;
        if first_envelope.is_none() {
            first_envelope = Some(envelope.to_json()?);
        }
        vault.enqueue_outbox(&envelope, &contact.relay_url)?;
        match RelayClient::new(&contact.relay_url) {
            Ok(client) => match client.post_envelope(&envelope).await {
                Ok(()) => {
                    vault.mark_outbox_sent(envelope.id())?;
                    delivered += 1;
                }
                Err(error) => {
                    vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
                    queued += 1;
                    errors.push(format!("{}: {error}", member.display_name));
                }
            },
            Err(error) => {
                let _ = vault.mark_outbox_failed(envelope.id(), &error.to_string());
                queued += 1;
                errors.push(format!("{}: {error}", member.display_name));
            }
        }
    }

    record.envelope_json = first_envelope;
    if queued == 0 {
        vault.mark_space_message_sent(record.id)?;
        record.status = "sent".into();
    }
    Ok(SpaceSendOutcome {
        message: record,
        delivered,
        queued,
        errors,
    })
}

/// Fetch, decrypt and acknowledge envelopes, then flush the outbox.
///
/// Relay-level failures are collected in [`SyncReport::errors`] rather than
/// aborting the whole pass, so one unreachable relay does not block another.
pub async fn sync_vault(vault: &Vault) -> Result<SyncReport> {
    let mut report = SyncReport::default();
    let identity = vault.identity().clone();
    let mut relays = BTreeSet::new();
    relays.insert(vault.relay_url()?);
    for contact in vault.list_contacts()? {
        relays.insert(contact.relay_url);
    }

    for relay in relays {
        let client = match RelayClient::new(&relay) {
            Ok(client) => client,
            Err(error) => {
                report.errors.push(format!("{relay}: {error}"));
                continue;
            }
        };
        let envelopes = match client.fetch(&identity).await {
            Ok(envelopes) => envelopes,
            Err(error) => {
                report.errors.push(format!("{relay}: {error}"));
                continue;
            }
        };
        if envelopes.is_empty() {
            continue;
        }

        let mut ack_ids = Vec::new();
        let mut pending = Vec::new();
        for envelope in envelopes {
            match envelope.open(&identity) {
                Ok(body) => pending.push((envelope, body)),
                Err(error) => {
                    // A verified envelope addressed to us that cannot be
                    // decrypted would otherwise be re-fetched forever and
                    // poison every later sync. Quarantine it by acknowledging
                    // it while surfacing the error to the caller.
                    report
                        .errors
                        .push(format!("could not decrypt message: {error}"));
                    ack_ids.push(envelope.id().to_string());
                }
            }
        }
        for (envelope, body) in pending {
            match vault.ingest_incoming(&envelope, &body) {
                Ok(IngestOutcome::Direct(true)) | Ok(IngestOutcome::Space(true)) => {
                    report.received += 1;
                }
                Ok(IngestOutcome::Direct(false)) | Ok(IngestOutcome::Space(false)) => {
                    report.duplicates += 1;
                }
                Err(error) => report
                    .errors
                    .push(format!("could not store message: {error}")),
            }
            ack_ids.push(envelope.id().to_string());
        }
        if !ack_ids.is_empty()
            && let Err(error) = client.ack(&identity, ack_ids).await
        {
            report
                .errors
                .push(format!("{relay}: could not acknowledge messages: {error}"));
        }
    }

    for item in vault.outbox_items(100)? {
        let envelope = match Envelope::from_json(&item.envelope_json) {
            Ok(envelope) => envelope,
            Err(error) => {
                let _ = vault.mark_outbox_abandoned(item.id, &error.to_string());
                report
                    .errors
                    .push(format!("invalid queued envelope: {error}"));
                continue;
            }
        };
        let client = match RelayClient::new(&item.relay_url) {
            Ok(client) => client,
            Err(error) => {
                let _ = vault.mark_outbox_failed(item.id, &error.to_string());
                report.errors.push(format!("{}: {error}", item.relay_url));
                continue;
            }
        };
        match client.post_envelope(&envelope).await {
            Ok(()) => {
                vault.mark_outbox_sent(item.id)?;
                report.delivered += 1;
            }
            Err(error) => {
                vault.mark_outbox_failed(item.id, &error.to_string())?;
                report.errors.push(format!("{}: {error}", item.relay_url));
            }
        }
    }

    Ok(report)
}

/// Recent messages ordered oldest-first, optionally filtered to one peer.
pub fn conversation(vault: &Vault, peer_id: &str, limit: usize) -> Result<Vec<StoredMessage>> {
    let mut messages = vault.list_messages(Some(peer_id), limit)?;
    messages.sort_by_key(|message| message.created_at);
    Ok(messages)
}

/// Direction marker for presentation layers.
pub fn direction_symbol(direction: MessageDirection) -> &'static str {
    match direction {
        MessageDirection::In => "←",
        MessageDirection::Out => "→",
    }
}

/// Public identity view plus identity fingerprint for UI headers.
pub fn identity_summary(identity: &Identity) -> crate::PublicIdentity {
    identity.public()
}
