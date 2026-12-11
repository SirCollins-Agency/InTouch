//! Transport workflows shared by every InTouch client.
//!
//! These functions own the "compose → encrypt → queue → deliver" and
//! "fetch → decrypt → acknowledge" loops. Clients (CLI, mobile, future
//! desktop) provide UI and platform integration but never reimplement the
//! delivery semantics.

use std::collections::BTreeSet;

use crate::{
    Contact, Envelope, Identity, MessageDirection, RelayClient, Result, StoredMessage, Vault,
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
    let body = body.trim_end();
    let envelope = Envelope::seal(vault.identity(), contact, body)?;
    let relay_url = relay_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&contact.relay_url)
        .to_string();

    let mut message = vault.insert_outgoing(contact, body, &envelope, "queued")?;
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
                Err(error) => report
                    .errors
                    .push(format!("could not decrypt message: {error}")),
            }
        }
        for (envelope, body) in pending {
            if vault.insert_incoming(&envelope, &body)? {
                report.received += 1;
            } else {
                report.duplicates += 1;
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
                report
                    .errors
                    .push(format!("invalid queued envelope: {error}"));
                continue;
            }
        };
        let client = match RelayClient::new(&item.relay_url) {
            Ok(client) => client,
            Err(error) => {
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
