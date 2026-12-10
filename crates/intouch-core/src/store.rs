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

pub const MIN_PASSPHRASE_LEN: usize = 8;
const SCHEMA_VERSION: i64 = 1;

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

/// A local-first, SQLCipher-encrypted identity and message vault.
pub struct Vault {
    conn: Connection,
    identity: Identity,
    paths: VaultPaths,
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
            insert_identity(&conn, &identity)?;
            conn.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES ('relay_url', ?1)",
                params![DEFAULT_RELAY_URL],
            )?;
            Ok(Self {
                conn,
                identity,
                paths: vault_paths,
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
        let identity = load_identity(&conn)?;
        Ok(Self {
            conn,
            identity,
            paths,
        })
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
        let envelope_json = envelope.to_json()?;
        self.conn.execute(
            "INSERT OR REPLACE INTO messages (
                id, peer_id, peer_handle, direction, body, created_at,
                status, envelope_json
             ) VALUES (?1, ?2, ?3, 'out', ?4, ?5, ?6, ?7)",
            params![
                envelope.id().to_string(),
                contact.id.as_str(),
                contact.handle,
                body,
                envelope.created_at().to_rfc3339(),
                status,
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
            envelope_json: Some(envelope_json),
        })
    }

    /// Store an incoming message, returning false when it is a duplicate.
    pub fn insert_incoming(&self, envelope: &Envelope, body: &str) -> Result<bool> {
        let envelope_json = envelope.to_json()?;
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO messages (
                id, peer_id, peer_handle, direction, body, created_at,
                status, envelope_json
             ) VALUES (?1, ?2, ?3, 'in', ?4, ?5, 'received', ?6)",
            params![
                envelope.id().to_string(),
                envelope.sender_id().as_str(),
                envelope.sender_handle(),
                body,
                envelope.created_at().to_rfc3339(),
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
                        status, envelope_json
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
                        status, envelope_json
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
        let mut statement = self.conn.prepare(
            "SELECT id, envelope_json, relay_url, created_at, attempts, last_error
             FROM outbox ORDER BY created_at ASC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit], |row| {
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
        self.conn.execute(
            "UPDATE outbox
             SET attempts = attempts + 1, last_error = ?1
             WHERE id = ?2",
            params![error, id.to_string()],
        )?;
        self.conn.execute(
            "UPDATE messages SET status = 'queued' WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(())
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
             last_error TEXT
         );
         PRAGMA user_version = 1;
         COMMIT;",
    )?;
    Ok(())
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
    })
}

fn parse_db_time(value: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(value)
        .map_err(|error| Error::Vault(format!("invalid stored timestamp: {error}")))?
        .with_timezone(&Utc))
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
