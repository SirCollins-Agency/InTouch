use std::path::Path;
use std::time::Duration as StdDuration;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::config::{DEFAULT_RELAY_URL, VaultFile, VaultPaths};
use crate::crypto::derive_vault_key;
use crate::envelope::Envelope;
use crate::error::{Error, Result};
use crate::identity::{Identity, IdentityId, PublicIdentity};
use crate::invite::{Contact, Invite, normalise_relay_url};
use crate::profile::Profile;
use crate::space::{
    SPACE_MESSAGE_CONTENT_TYPE, Space, SpaceMessage, SpaceMessageRecord, SpaceSummary,
};

pub const MIN_PASSPHRASE_LEN: usize = 8;
const SCHEMA_VERSION: i64 = 3;
const MAX_OUTBOX_ATTEMPTS: i64 = 20;
const OUTBOX_BASE_BACKOFF_SECONDS: i64 = 5;
const OUTBOX_MAX_BACKOFF_SECONDS: i64 = 3600;

/// Direction of a stored message relative to the local identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageDirection {
    In,
    Out,
}

impl MessageDirection {
    fn parse(value: &str) -> Result<Self> {
        match value {
            "in" => Ok(Self::In),
            "out" => Ok(Self::Out),
            other => Err(Error::Vault(format!("unknown message direction: {other}"))),
        }
    }
}

/// A message retained in the encrypted local vault.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoredMessage {
    pub id: Uuid,
    pub peer_id: IdentityId,
    pub peer_handle: String,
    pub direction: MessageDirection,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub envelope_json: Option<String>,
}

/// An encrypted envelope waiting to be delivered to a relay.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OutboxItem {
    pub id: Uuid,
    pub envelope_json: String,
    pub relay_url: String,
    pub created_at: DateTime<Utc>,
    pub attempts: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

/// What happened to an incoming envelope after it was decrypted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IngestOutcome {
    /// A direct message was stored. `false` means it was a duplicate.
    Direct(bool),
    /// A Space message was stored. `false` means it was a duplicate.
    Space(bool),
}

/// A local-first, SQLCipher-encrypted identity and message vault.
pub struct Vault {
    conn: Connection,
    identity: Identity,
    paths: VaultPaths,
    /// The derived database key, retained only while the vault is unlocked so a
    /// trusted platform authenticator can wrap it for quick unlock. It is
    /// zeroized when the vault is dropped or locked.
    key: Zeroizing<[u8; 32]>,
}

impl Vault {
    pub fn create(
        paths: VaultPaths,
        passphrase: &str,
        handle: &str,
        display_name: &str,
    ) -> Result<Self> {
        if passphrase.chars().count() < MIN_PASSPHRASE_LEN {
            return Err(Error::Vault(format!(
                "passphrase must contain at least {MIN_PASSPHRASE_LEN} characters"
            )));
        }
        paths.ensure_dir()?;
        if paths.exists() {
            return Err(Error::Conflict(format!(
                "an InTouch vault already exists at {}",
                paths.dir().display()
            )));
        }
        if paths.vault_file().exists() || paths.database_file().exists() {
            return Err(Error::Conflict(
                "partial vault files already exist; remove them before initialising".into(),
            ));
        }

        let identity = Identity::new(handle, display_name)?;
        let vault_file = VaultFile::create()?;
        vault_file.write(&paths.vault_file())?;

        let vault_paths = paths.clone();
        let result = (|| -> Result<Self> {
            let salt = vault_file.salt_bytes()?;
            let key = derive_vault_key(passphrase, &salt)?;
            let conn = open_connection(&vault_paths.database_file(), &key, true)?;
            initialise_schema(&conn)?;
            migrate_schema(&conn)?;
            insert_identity(&conn, &identity)?;
            conn.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES ('relay_url', ?1)",
                params![DEFAULT_RELAY_URL],
            )?;
            Ok(Self {
                conn,
                identity,
                paths: vault_paths,
                key,
            })
        })();

        if result.is_err() {
            let _ = std::fs::remove_file(paths.database_file());
            let _ = std::fs::remove_file(paths.vault_file());
        }
        result
    }

    pub fn open(paths: VaultPaths, passphrase: &str) -> Result<Self> {
        if !paths.exists() {
            return Err(Error::NotFound(format!(
                "no InTouch vault at {}; run `intouch init` first",
                paths.dir().display()
            )));
        }
        let vault_file = VaultFile::load(&paths.vault_file())?;
        let salt = vault_file.salt_bytes()?;
        let key = derive_vault_key(passphrase, &salt)?;
        let conn = open_connection(&paths.database_file(), &key, false)?;
        initialise_schema(&conn)?;
        migrate_schema(&conn)?;
        let identity = load_identity(&conn)?;
        Ok(Self {
            conn,
            identity,
            paths,
            key,
        })
    }

    /// Re-open a vault from an already-derived 256-bit key.
    ///
    /// This exists for platform quick-unlock flows: the Android client wraps
    /// this key with a user-authenticated Keystore entry instead of retaining
    /// the passphrase. The key must come from [`Vault::key`] and never be
    /// persisted in plaintext.
    pub fn open_with_key(paths: VaultPaths, key: &[u8]) -> Result<Self> {
        if !paths.exists() {
            return Err(Error::NotFound(format!(
                "no InTouch vault at {}",
                paths.dir().display()
            )));
        }
        let key: [u8; 32] = key
            .try_into()
            .map_err(|_| Error::Vault("vault key must be exactly 32 bytes".into()))?;
        let conn = open_connection(&paths.database_file(), &key, false)?;
        initialise_schema(&conn)?;
        migrate_schema(&conn)?;
        let identity = load_identity(&conn)?;
        Ok(Self {
            conn,
            identity,
            paths,
            key: Zeroizing::new(key),
        })
    }

    /// The vault key while unlocked. Callers must treat it as secret and must
    /// not write it anywhere except a hardware-backed wrapped store.
    pub fn key(&self) -> &[u8; 32] {
        &self.key
    }

    pub fn paths(&self) -> &VaultPaths {
        &self.paths
    }

    pub fn identity(&self) -> &Identity {
        &self.identity
    }

    pub fn public_identity(&self) -> PublicIdentity {
        self.identity.public()
    }

    pub fn relay_url(&self) -> Result<String> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'relay_url'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.unwrap_or_else(|| DEFAULT_RELAY_URL.to_string()))
    }

    pub fn set_relay_url(&self, value: &str) -> Result<String> {
        let value = normalise_relay_url(value)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('relay_url', ?1)",
            params![value],
        )?;
        Ok(value)
    }

    /// The structured profile for this identity, or a fresh one derived from it.
    pub fn profile(&self) -> Result<Profile> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT value FROM meta WHERE key = 'profile'", [], |row| {
                row.get(0)
            })
            .optional()?;
        match raw {
            Some(raw) => match serde_json::from_str::<Profile>(&raw) {
                Ok(mut profile) => {
                    profile.handle = self.identity.handle().to_string();
                    profile.display_name = self.identity.display_name().to_string();
                    Ok(profile)
                }
                Err(_) => Ok(Profile::for_identity(&self.identity)),
            },
            None => Ok(Profile::for_identity(&self.identity)),
        }
    }

    /// Persist a validated profile and mirror the name/handle into the identity.
    pub fn update_profile(&mut self, profile: Profile) -> Result<Profile> {
        let profile = profile.sanitised(&self.identity)?;
        self.identity.set_handle(&profile.handle)?;
        self.identity.set_display_name(&profile.display_name)?;
        self.conn.execute(
            "UPDATE identity SET handle = ?1, display_name = ?2 WHERE singleton = 1",
            params![self.identity.handle(), self.identity.display_name()],
        )?;
        let json = serde_json::to_string(&profile)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('profile', ?1)",
            params![json],
        )?;
        Ok(profile)
    }

    pub fn update_presence(&mut self, presence: &str) -> Result<Profile> {
        let presence = match presence {
            "active" | "away" | "focus" | "offline" => presence,
            _ => "active",
        };
        let mut profile = self.profile()?;
        profile.avatar.presence = presence.to_string();
        profile.updated_at = Utc::now();
        let json = serde_json::to_string(&profile)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('profile', ?1)",
            params![json],
        )?;
        Ok(profile)
    }

    pub fn save_space(&self, space: &Space) -> Result<()> {
        let json = serde_json::to_string(space)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO spaces (id, name, kind, updated_at, space_json)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                space.id,
                space.name,
                format!("{:?}", space.kind).to_ascii_lowercase(),
                space.updated_at.to_rfc3339(),
                json
            ],
        )?;
        Ok(())
    }

    pub fn load_space(&self, id: &str) -> Result<Option<Space>> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT space_json FROM spaces WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(raw) => Ok(Some(serde_json::from_str(&raw)?)),
            None => Ok(None),
        }
    }

    pub fn list_space_models(&self) -> Result<Vec<Space>> {
        let mut statement = self
            .conn
            .prepare("SELECT space_json FROM spaces ORDER BY updated_at DESC")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        let mut spaces = Vec::new();
        for row in rows {
            spaces.push(serde_json::from_str(&row?)?);
        }
        Ok(spaces)
    }

    pub fn list_space_summaries(&self, viewer: &IdentityId) -> Result<Vec<SpaceSummary>> {
        let spaces = self.list_space_models()?;
        let mut summaries = Vec::with_capacity(spaces.len());
        for space in spaces {
            let last_activity = self.latest_space_activity(&space.id)?;
            summaries.push(space.summary_for(viewer, last_activity));
        }
        summaries.sort_by_key(|summary| std::cmp::Reverse(summary.last_activity));
        Ok(summaries)
    }

    pub fn remove_space(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM spaces WHERE id = ?1", params![id])?;
        self.conn.execute(
            "DELETE FROM space_messages WHERE space_id = ?1",
            params![id],
        )?;
        Ok(())
    }

    pub fn insert_space_message(&self, message: &SpaceMessageRecord) -> Result<bool> {
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO space_messages (
                id, space_id, channel_id, sender_id, sender_name, body,
                created_at, direction, status, envelope_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                message.id.to_string(),
                message.space_id,
                message.channel_id,
                message.sender_id.as_str(),
                message.sender_name,
                message.body,
                message.created_at.to_rfc3339(),
                message.direction,
                message.status,
                message.envelope_json,
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn mark_space_message_sent(&self, id: Uuid) -> Result<()> {
        self.conn.execute(
            "UPDATE space_messages SET status = 'sent' WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(())
    }

    pub fn mark_space_message_queued(&self, id: Uuid) -> Result<()> {
        self.conn.execute(
            "UPDATE space_messages SET status = 'queued' WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(())
    }

    pub fn list_space_messages(
        &self,
        space_id: &str,
        channel_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<SpaceMessageRecord>> {
        let limit = limit.clamp(1, 1000) as i64;
        let mut messages = Vec::new();
        if let Some(channel_id) = channel_id {
            let mut statement = self.conn.prepare(
                "SELECT id, space_id, channel_id, sender_id, sender_name, body,
                        created_at, direction, status, envelope_json
                 FROM space_messages
                 WHERE space_id = ?1 AND channel_id = ?2
                 ORDER BY created_at DESC, rowid DESC LIMIT ?3",
            )?;
            let rows =
                statement.query_map(params![space_id, channel_id, limit], row_to_space_message)?;
            for row in rows {
                messages.push(row?);
            }
        } else {
            let mut statement = self.conn.prepare(
                "SELECT id, space_id, channel_id, sender_id, sender_name, body,
                        created_at, direction, status, envelope_json
                 FROM space_messages
                 WHERE space_id = ?1
                 ORDER BY created_at DESC, rowid DESC LIMIT ?2",
            )?;
            let rows = statement.query_map(params![space_id, limit], row_to_space_message)?;
            for row in rows {
                messages.push(row?);
            }
        }
        messages.reverse();
        Ok(messages)
    }

    pub fn latest_space_activity(&self, space_id: &str) -> Result<Option<DateTime<Utc>>> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT MAX(created_at) FROM space_messages WHERE space_id = ?1",
                params![space_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        match value {
            Some(value) => Ok(Some(parse_db_time(&value)?)),
            None => Ok(None),
        }
    }

    /// Route a decrypted envelope into either the direct inbox or a Space.
    pub fn ingest_incoming(&self, envelope: &Envelope, body: &str) -> Result<IngestOutcome> {
        if envelope.content_type() != SPACE_MESSAGE_CONTENT_TYPE {
            let decoded = crate::message::decode_direct_message(envelope.content_type(), body)?;
            return Ok(IngestOutcome::Direct(self.insert_incoming_with_reply(
                envelope,
                &decoded.body,
                decoded.reply_to,
            )?));
        }
        let payload = SpaceMessage::from_json(body)?;
        let Some(mut space) = self.load_space(&payload.space_id)? else {
            return Err(Error::NotFound(format!(
                "message for unknown Space {}",
                payload.space_id
            )));
        };
        // The encrypted envelope signature binds the sender identity. Never
        // trust the self-declared sender/time fields in the inner payload.
        if payload.sender_id != *envelope.sender_id() {
            return Err(Error::PermissionDenied(
                "Space payload sender does not match the signed envelope".into(),
            ));
        }
        if payload.sent_at > Utc::now() + chrono::Duration::minutes(10) {
            return Err(Error::InvalidEnvelope(
                "Space message timestamp is in the future".into(),
            ));
        }
        let role = space.require(envelope.sender_id(), crate::space::Permission::SendMessages)?;
        let channel = space
            .channels
            .iter()
            .find(|channel| channel.id == payload.channel_id)
            .ok_or_else(|| Error::NotFound("Space channel not found".into()))?;
        if channel.archived {
            return Err(Error::PermissionDenied("this channel is archived".into()));
        }
        if channel.kind == crate::space::ChannelKind::Announcement && !role.can_announce() {
            return Err(Error::PermissionDenied(
                "only moderators and admins can post announcements".into(),
            ));
        }
        let sender_name = space
            .members
            .iter()
            .find(|member| &member.id == envelope.sender_id())
            .map(|member| member.display_name.clone())
            .unwrap_or_else(|| payload.sender_name.clone());
        space.touch_member(envelope.sender_id());
        self.save_space(&space)?;
        let record = SpaceMessageRecord {
            id: envelope.id(),
            space_id: payload.space_id,
            channel_id: payload.channel_id,
            sender_id: envelope.sender_id().clone(),
            sender_name,
            body: payload.body,
            created_at: envelope.created_at(),
            direction: "in".into(),
            status: "received".into(),
            envelope_json: Some(envelope.to_json()?),
        };
        Ok(IngestOutcome::Space(self.insert_space_message(&record)?))
    }

    pub fn add_contact(&self, contact: &Contact) -> Result<()> {
        self.conn.execute(
            "INSERT INTO contacts (
                id, handle, display_name, signing_key, encryption_key,
                relay_url, verified_at, source
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                handle = excluded.handle,
                display_name = excluded.display_name,
                signing_key = excluded.signing_key,
                encryption_key = excluded.encryption_key,
                relay_url = excluded.relay_url,
                verified_at = excluded.verified_at,
                source = excluded.source",
            params![
                contact.id.as_str(),
                contact.handle,
                contact.display_name,
                contact.signing_key,
                contact.encryption_key,
                contact.relay_url,
                contact.verified_at.to_rfc3339(),
                contact.source,
            ],
        )?;
        Ok(())
    }

    pub fn add_invite(&self, invite: &Invite) -> Result<Contact> {
        let contact = invite.contact()?;
        self.add_contact(&contact)?;
        Ok(contact)
    }

    pub fn list_contacts(&self) -> Result<Vec<Contact>> {
        let mut statement = self.conn.prepare(
            "SELECT id, handle, display_name, signing_key, encryption_key,
                    relay_url, verified_at, source
             FROM contacts
             ORDER BY display_name COLLATE NOCASE, handle COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], row_to_contact)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Error::from)
    }

    pub fn find_contact(&self, query: &str) -> Result<Option<Contact>> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(None);
        }
        let handle = if query.starts_with('@') {
            Some(crate::identity::validate_handle(query)?)
        } else {
            crate::identity::validate_handle(query).ok()
        };
        let contact = self
            .conn
            .query_row(
                "SELECT id, handle, display_name, signing_key, encryption_key,
                        relay_url, verified_at, source
                 FROM contacts
                 WHERE id = ?1 OR handle = ?2 OR handle = ?3
                 LIMIT 1",
                params![query, query, handle],
                row_to_contact,
            )
            .optional()?;
        Ok(contact)
    }

    pub fn contact_by_id(&self, id: &IdentityId) -> Result<Option<Contact>> {
        let contact = self
            .conn
            .query_row(
                "SELECT id, handle, display_name, signing_key, encryption_key,
                        relay_url, verified_at, source
                 FROM contacts WHERE id = ?1",
                params![id.as_str()],
                row_to_contact,
            )
            .optional()?;
        Ok(contact)
    }

    pub fn insert_outgoing(
        &self,
        contact: &Contact,
        body: &str,
        envelope: &Envelope,
        status: &str,
    ) -> Result<StoredMessage> {
        self.insert_outgoing_with_reply(contact, body, envelope, status, None)
    }

    pub fn insert_outgoing_with_reply(
        &self,
        contact: &Contact,
        body: &str,
        envelope: &Envelope,
        status: &str,
        reply_to: Option<Uuid>,
    ) -> Result<StoredMessage> {
        let envelope_json = envelope.to_json()?;
        self.conn.execute(
            "INSERT OR REPLACE INTO messages (
                id, peer_id, peer_handle, direction, body, created_at,
                status, reply_to, envelope_json
             ) VALUES (?1, ?2, ?3, 'out', ?4, ?5, ?6, ?7, ?8)",
            params![
                envelope.id().to_string(),
                contact.id.as_str(),
                contact.handle,
                body,
                envelope.created_at().to_rfc3339(),
                status,
                reply_to.map(|id| id.to_string()),
                envelope_json,
            ],
        )?;
        Ok(StoredMessage {
            id: envelope.id(),
            peer_id: contact.id.clone(),
            peer_handle: contact.handle.clone(),
            direction: MessageDirection::Out,
            body: body.to_string(),
            created_at: envelope.created_at(),
            status: status.to_string(),
            reply_to,
            envelope_json: Some(envelope_json),
        })
    }

    /// Store an incoming message, returning false when it is a duplicate.
    pub fn insert_incoming(&self, envelope: &Envelope, body: &str) -> Result<bool> {
        self.insert_incoming_with_reply(envelope, body, None)
    }

    /// Store an incoming message with optional reply context.
    pub fn insert_incoming_with_reply(
        &self,
        envelope: &Envelope,
        body: &str,
        reply_to: Option<Uuid>,
    ) -> Result<bool> {
        let envelope_json = envelope.to_json()?;
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO messages (
                id, peer_id, peer_handle, direction, body, created_at,
                status, reply_to, envelope_json
             ) VALUES (?1, ?2, ?3, 'in', ?4, ?5, 'received', ?6, ?7)",
            params![
                envelope.id().to_string(),
                envelope.sender_id().as_str(),
                envelope.sender_handle(),
                body,
                envelope.created_at().to_rfc3339(),
                reply_to.map(|id| id.to_string()),
                envelope_json,
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn list_messages(&self, peer_id: Option<&str>, limit: usize) -> Result<Vec<StoredMessage>> {
        let limit = limit.clamp(1, 5000) as i64;
        let mut messages = Vec::new();
        if let Some(peer_id) = peer_id {
            let mut statement = self.conn.prepare(
                "SELECT id, peer_id, peer_handle, direction, body, created_at,
                        status, envelope_json, reply_to
                 FROM messages
                 WHERE peer_id = ?1
                 ORDER BY created_at ASC, rowid ASC
                 LIMIT ?2",
            )?;
            let rows = statement.query_map(params![peer_id, limit], row_to_message)?;
            for row in rows {
                messages.push(row?);
            }
        } else {
            let mut statement = self.conn.prepare(
                "SELECT id, peer_id, peer_handle, direction, body, created_at,
                        status, envelope_json, reply_to
                 FROM messages
                 ORDER BY created_at ASC, rowid ASC
                 LIMIT ?1",
            )?;
            let rows = statement.query_map(params![limit], row_to_message)?;
            for row in rows {
                messages.push(row?);
            }
        }
        Ok(messages)
    }

    pub fn enqueue_outbox(&self, envelope: &Envelope, relay_url: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO outbox (
                id, envelope_json, relay_url, created_at, attempts, last_error
             ) VALUES (?1, ?2, ?3, ?4, 0, NULL)",
            params![
                envelope.id().to_string(),
                envelope.to_json()?,
                relay_url,
                Utc::now().to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn outbox_items(&self, limit: usize) -> Result<Vec<OutboxItem>> {
        let limit = limit.clamp(1, 1000) as i64;
        let now = Utc::now().to_rfc3339();
        let mut statement = self.conn.prepare(
            "SELECT id, envelope_json, relay_url, created_at, attempts, last_error
             FROM outbox
             WHERE attempts < ?1
               AND (next_attempt_at IS NULL OR next_attempt_at <= ?2)
             ORDER BY created_at ASC LIMIT ?3",
        )?;
        let rows = statement.query_map(params![MAX_OUTBOX_ATTEMPTS, now, limit], |row| {
            let id: String = row.get(0)?;
            let created_at: String = row.get(3)?;
            Ok(OutboxItem {
                id: Uuid::parse_str(&id).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })?,
                envelope_json: row.get(1)?,
                relay_url: row.get(2)?,
                created_at: parse_db_time(&created_at).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        3,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })?,
                attempts: row.get(4)?,
                last_error: row.get(5)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Error::from)
    }

    pub fn outbox_count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM outbox", [], |row| row.get(0))?)
    }

    pub fn mark_outbox_sent(&self, id: Uuid) -> Result<()> {
        self.conn.execute(
            "UPDATE messages SET status = 'sent' WHERE id = ?1",
            params![id.to_string()],
        )?;
        self.conn
            .execute("DELETE FROM outbox WHERE id = ?1", params![id.to_string()])?;
        Ok(())
    }

    pub fn mark_outbox_failed(&self, id: Uuid, error: &str) -> Result<()> {
        let current: Option<i64> = self
            .conn
            .query_row(
                "SELECT attempts FROM outbox WHERE id = ?1",
                params![id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        let Some(current) = current else {
            return Ok(());
        };
        let attempts = current + 1;
        if attempts >= MAX_OUTBOX_ATTEMPTS {
            self.conn
                .execute("DELETE FROM outbox WHERE id = ?1", params![id.to_string()])?;
            self.conn.execute(
                "UPDATE messages SET status = 'failed' WHERE id = ?1",
                params![id.to_string()],
            )?;
            return Ok(());
        }
        let exponent = attempts.clamp(1, 12) as u32;
        let delay = OUTBOX_BASE_BACKOFF_SECONDS
            .saturating_mul(1i64 << exponent)
            .min(OUTBOX_MAX_BACKOFF_SECONDS);
        let next_attempt_at = (Utc::now() + chrono::Duration::seconds(delay)).to_rfc3339();
        self.conn.execute(
            "UPDATE outbox
             SET attempts = ?1, last_error = ?2, next_attempt_at = ?3
             WHERE id = ?4",
            params![attempts, error, next_attempt_at, id.to_string()],
        )?;
        self.conn.execute(
            "UPDATE messages SET status = 'queued' WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(())
    }

    /// Permanently give up on a queued envelope that can never be retried.
    pub fn mark_outbox_abandoned(&self, id: Uuid, _error: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM outbox WHERE id = ?1", params![id.to_string()])?;
        self.conn.execute(
            "UPDATE messages SET status = 'failed' WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(())
    }

    /// Remove a message from the local vault only. Remote copies are untouched.
    pub fn delete_message(&self, id: Uuid) -> Result<bool> {
        self.conn
            .execute("DELETE FROM outbox WHERE id = ?1", params![id.to_string()])?;
        let changed = self.conn.execute(
            "DELETE FROM messages WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(changed > 0)
    }

    pub fn export_json(&self) -> Result<String> {
        #[derive(Serialize)]
        struct Export {
            version: u32,
            exported_at: DateTime<Utc>,
            identity: PublicIdentity,
            relay_url: String,
            contacts: Vec<Contact>,
            messages: Vec<StoredMessage>,
        }
        let export = Export {
            version: SCHEMA_VERSION as u32,
            exported_at: Utc::now(),
            identity: self.public_identity(),
            relay_url: self.relay_url()?,
            contacts: self.list_contacts()?,
            messages: self.list_messages(None, 5000)?,
        };
        Ok(serde_json::to_string_pretty(&export)?)
    }
}

fn open_connection(path: &Path, key: &[u8; 32], create: bool) -> Result<Connection> {
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let conn = Connection::open_with_flags(path, flags)?;
    conn.busy_timeout(StdDuration::from_secs(5))?;
    let hex_key = Zeroizing::new(hex::encode(key));
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", hex_key.as_str()))?;
    let _ = conn.execute_batch("PRAGMA cipher_memory_security = ON;");
    let check: std::result::Result<i64, _> =
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get(0));
    if check.is_err() {
        return Err(Error::WrongPassphrase);
    }
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA secure_delete = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;",
    )?;
    Ok(conn)
}

fn initialise_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "BEGIN;
         CREATE TABLE IF NOT EXISTS meta (
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS identity (
             singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
             id TEXT NOT NULL,
             handle TEXT NOT NULL,
             display_name TEXT NOT NULL,
             signing_secret TEXT NOT NULL,
             encryption_secret TEXT NOT NULL,
             created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS contacts (
             id TEXT PRIMARY KEY,
             handle TEXT NOT NULL,
             display_name TEXT NOT NULL,
             signing_key TEXT NOT NULL,
             encryption_key TEXT NOT NULL,
             relay_url TEXT NOT NULL,
             verified_at TEXT NOT NULL,
             source TEXT NOT NULL DEFAULT ''
         );
         CREATE TABLE IF NOT EXISTS messages (
             id TEXT PRIMARY KEY,
             peer_id TEXT NOT NULL,
             peer_handle TEXT NOT NULL,
             direction TEXT NOT NULL CHECK (direction IN ('in', 'out')),
             body TEXT NOT NULL,
             created_at TEXT NOT NULL,
             status TEXT NOT NULL,
             reply_to TEXT,
             envelope_json TEXT
         );
         CREATE INDEX IF NOT EXISTS messages_peer_time
             ON messages (peer_id, created_at);
         CREATE TABLE IF NOT EXISTS outbox (
             id TEXT PRIMARY KEY,
             envelope_json TEXT NOT NULL,
             relay_url TEXT NOT NULL,
             created_at TEXT NOT NULL,
             attempts INTEGER NOT NULL DEFAULT 0,
             last_error TEXT,
             next_attempt_at TEXT
         );
         CREATE TABLE IF NOT EXISTS spaces (
             id TEXT PRIMARY KEY,
             name TEXT NOT NULL,
             kind TEXT NOT NULL,
             updated_at TEXT NOT NULL,
             space_json TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS space_messages (
             id TEXT PRIMARY KEY,
             space_id TEXT NOT NULL,
             channel_id TEXT NOT NULL,
             sender_id TEXT NOT NULL,
             sender_name TEXT NOT NULL,
             body TEXT NOT NULL,
             created_at TEXT NOT NULL,
             direction TEXT NOT NULL CHECK (direction IN ('in', 'out')),
             status TEXT NOT NULL,
             envelope_json TEXT
         );
         CREATE INDEX IF NOT EXISTS space_messages_channel_time
             ON space_messages (space_id, channel_id, created_at);
         COMMIT;",
    )?;
    Ok(())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut statement = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
    for name in rows {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Bring an existing encrypted vault up to the current schema.
///
/// Migrations are additive and idempotent so a crash between `ALTER TABLE` and
/// the `user_version` bump simply re-checks the column on the next open.
fn migrate_schema(conn: &Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > SCHEMA_VERSION {
        return Err(Error::Vault(format!(
            "vault schema {version} is newer than this app supports ({SCHEMA_VERSION})"
        )));
    }
    if version == SCHEMA_VERSION && column_exists(conn, "messages", "reply_to")? {
        return Ok(());
    }
    conn.execute_batch("BEGIN IMMEDIATE;")?;
    let result = (|| -> Result<()> {
        if !column_exists(conn, "messages", "reply_to")? {
            conn.execute_batch("ALTER TABLE messages ADD COLUMN reply_to TEXT;")?;
        }
        if !column_exists(conn, "outbox", "next_attempt_at")? {
            conn.execute_batch("ALTER TABLE outbox ADD COLUMN next_attempt_at TEXT;")?;
        }
        conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            conn.execute_batch("COMMIT;")?;
            Ok(())
        }
        Err(error) => {
            let _ = conn.execute_batch("ROLLBACK;");
            Err(error)
        }
    }
}

fn insert_identity(conn: &Connection, identity: &Identity) -> Result<()> {
    conn.execute(
        "INSERT INTO identity (
            singleton, id, handle, display_name, signing_secret,
            encryption_secret, created_at
         ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            identity.id().as_str(),
            identity.handle(),
            identity.display_name(),
            identity.signing_secret_b64(),
            identity.encryption_secret_b64(),
            identity.created_at().to_rfc3339(),
        ],
    )?;
    Ok(())
}

fn load_identity(conn: &Connection) -> Result<Identity> {
    let (handle, display_name, signing_secret, encryption_secret, created_at): (
        String,
        String,
        String,
        String,
        String,
    ) = conn.query_row(
        "SELECT handle, display_name, signing_secret, encryption_secret, created_at
         FROM identity WHERE singleton = 1",
        [],
        |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        },
    )?;
    let created_at = parse_db_time(&created_at)?;
    Identity::restore(
        &handle,
        &display_name,
        &signing_secret,
        &encryption_secret,
        created_at,
    )
}

fn row_to_contact(row: &rusqlite::Row<'_>) -> rusqlite::Result<Contact> {
    let id: String = row.get(0)?;
    let verified_at: String = row.get(6)?;
    Ok(Contact {
        id: IdentityId::parse(id).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        handle: row.get(1)?,
        display_name: row.get(2)?,
        signing_key: row.get(3)?,
        encryption_key: row.get(4)?,
        relay_url: row.get(5)?,
        verified_at: parse_db_time(&verified_at).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                6,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        source: row.get(7)?,
    })
}

fn row_to_message(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMessage> {
    let id: String = row.get(0)?;
    let peer_id: String = row.get(1)?;
    let direction: String = row.get(3)?;
    let created_at: String = row.get(5)?;
    Ok(StoredMessage {
        id: Uuid::parse_str(&id).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        peer_id: IdentityId::parse(peer_id).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                1,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        peer_handle: row.get(2)?,
        direction: MessageDirection::parse(&direction).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                3,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        body: row.get(4)?,
        created_at: parse_db_time(&created_at).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                5,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        status: row.get(6)?,
        envelope_json: row.get(7)?,
        reply_to: row
            .get::<_, Option<String>>(8)?
            .filter(|value| !value.is_empty())
            .map(|value| {
                Uuid::parse_str(&value).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        8,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })
            })
            .transpose()?,
    })
}

fn parse_db_time(value: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(value)
        .map_err(|error| Error::Vault(format!("invalid stored timestamp: {error}")))?
        .with_timezone(&Utc))
}

fn row_to_space_message(row: &rusqlite::Row<'_>) -> rusqlite::Result<SpaceMessageRecord> {
    let id: String = row.get(0)?;
    let sender_id: String = row.get(3)?;
    let created_at: String = row.get(6)?;
    Ok(SpaceMessageRecord {
        id: Uuid::parse_str(&id).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        space_id: row.get(1)?,
        channel_id: row.get(2)?,
        sender_id: IdentityId::parse(sender_id).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                3,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        sender_name: row.get(4)?,
        body: row.get(5)?,
        created_at: parse_db_time(&created_at).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                6,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        direction: row.get(7)?,
        status: row.get(8)?,
        envelope_json: row.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invite::Invite;

    #[test]
    fn vault_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let paths = VaultPaths::new(dir.path());
        let vault =
            Vault::create(paths.clone(), "correct horse battery", "alice", "Alice").unwrap();
        let alice_id = vault.identity().id().clone();

        let bob = Identity::new("bob", "Bob").unwrap();
        let invite = Invite::create(&bob, "http://127.0.0.1:8788", 24).unwrap();
        let bob_contact = vault.add_invite(&invite).unwrap();
        assert_eq!(bob_contact.handle, "@bob");

        let envelope = Envelope::seal(vault.identity(), &bob_contact, "Hello").unwrap();
        vault
            .insert_outgoing(&bob_contact, "Hello", &envelope, "queued")
            .unwrap();
        vault
            .enqueue_outbox(&envelope, "http://127.0.0.1:8788")
            .unwrap();
        assert_eq!(vault.outbox_count().unwrap(), 1);

        drop(vault);
        let reopened = Vault::open(paths, "correct horse battery").unwrap();
        assert_eq!(reopened.identity().id(), &alice_id);
        assert_eq!(reopened.list_messages(None, 10).unwrap().len(), 1);
    }

    #[test]
    fn wrong_passphrase_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let paths = VaultPaths::new(dir.path());
        Vault::create(paths.clone(), "correct horse battery", "alice", "Alice").unwrap();
        assert!(matches!(
            Vault::open(paths, "wrong passphrase"),
            Err(Error::WrongPassphrase)
        ));
    }

    #[test]
    fn vault_reopens_with_derived_key() {
        let dir = tempfile::tempdir().unwrap();
        let paths = VaultPaths::new(dir.path());
        let vault =
            Vault::create(paths.clone(), "correct horse battery", "alice", "Alice").unwrap();
        let id = vault.identity().id().clone();
        let key = *vault.key();
        drop(vault);

        let reopened = Vault::open_with_key(paths.clone(), &key).unwrap();
        assert_eq!(reopened.identity().id(), &id);
        drop(reopened);

        assert!(matches!(
            Vault::open_with_key(paths, &key[..16]),
            Err(Error::Vault(_))
        ));
    }

    #[test]
    fn reply_context_round_trips_and_local_delete_removes_it() {
        let dir = tempfile::tempdir().unwrap();
        let paths = VaultPaths::new(dir.path());
        let alice_vault = Vault::create(paths, "correct horse battery", "alice", "Alice").unwrap();
        let bob = Identity::new("bob", "Bob").unwrap();
        let invite = Invite::create(&bob, "http://127.0.0.1:8788", 24).unwrap();
        let alice_contact = invite.contact().unwrap();
        let reply_id = Uuid::new_v4();
        let payload = crate::message::MessagePayload::new("Replying", Some(reply_id)).unwrap();
        let envelope = Envelope::seal_with_type(
            &bob,
            &alice_contact,
            &payload.to_json().unwrap(),
            crate::message::MESSAGE_CONTENT_TYPE,
        )
        .unwrap();
        assert!(matches!(
            alice_vault.ingest_incoming(&envelope, &payload.to_json().unwrap()),
            Ok(IngestOutcome::Direct(true))
        ));
        let stored = alice_vault.list_messages(None, 10).unwrap();
        assert_eq!(stored[0].reply_to, Some(reply_id));
        assert!(alice_vault.delete_message(stored[0].id).unwrap());
        assert!(alice_vault.list_messages(None, 10).unwrap().is_empty());
    }

    #[test]
    fn incoming_duplicate_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let paths = VaultPaths::new(dir.path());
        let alice_vault =
            Vault::create(paths.clone(), "correct horse battery", "alice", "Alice").unwrap();
        let bob = Identity::new("bob", "Bob").unwrap();
        let invite = Invite::create(&bob, "http://127.0.0.1:8788", 24).unwrap();
        let alice_contact = invite.contact().unwrap();
        let envelope = Envelope::seal(&bob, &alice_contact, "Hi Alice").unwrap();
        assert!(alice_vault.insert_incoming(&envelope, "Hi Alice").unwrap());
        assert!(!alice_vault.insert_incoming(&envelope, "Hi Alice").unwrap());
    }
}
