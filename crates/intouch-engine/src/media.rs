//! Content-addressed encrypted media storage with iroh-blobs routing seams.
//!
//! Files are sealed by [`intouch_core::attachment`] before reaching this
//! module. The blob store only ever sees ciphertext and addresses it by its
//! BLAKE3 digest, verifying bytes on every write and read. A production iroh
//! transport implements [`IrohBlobBridge`]; [`FallbackBlobStore`] prefers it and
//! falls back to the local/relay store without exposing plaintext.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use intouch_core::attachment::{FilePayload, SealedFile, open_file, seal_file};
use intouch_core::protocol::BoxFuture;
use intouch_core::{Error, Result};

/// Maximum sealed blob size (8 MiB plaintext + AEAD overhead).
pub const MAX_BLOB_BYTES: usize = intouch_core::MAX_ATTACHMENT_BYTES + 1024;

/// Content-addressed blob storage keyed by the hex BLAKE3 digest of ciphertext.
pub trait BlobStore: Send + Sync {
    fn put(&self, bytes: &[u8]) -> Result<String>;
    fn get(&self, digest: &str) -> Result<Vec<u8>>;
    fn has(&self, digest: &str) -> bool;
    fn remove(&self, digest: &str) -> Result<bool>;
}

/// Local filesystem blob store rooted in an app-private directory.
#[derive(Clone, Debug)]
pub struct LocalBlobStore {
    root: PathBuf,
}

impl LocalBlobStore {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = fs::metadata(&root)?.permissions();
            permissions.set_mode(0o700);
            fs::set_permissions(&root, permissions)?;
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path_for(&self, digest: &str) -> Result<PathBuf> {
        validate_digest(digest)?;
        Ok(self.root.join(&digest[..2]).join(format!("{digest}.blob")))
    }
}

impl BlobStore for LocalBlobStore {
    fn put(&self, bytes: &[u8]) -> Result<String> {
        if bytes.is_empty() {
            return Err(Error::InvalidEnvelope("cannot store an empty blob".into()));
        }
        if bytes.len() > MAX_BLOB_BYTES {
            return Err(Error::InvalidEnvelope("blob exceeds the size limit".into()));
        }
        let digest = blake3::hash(bytes).to_hex().to_string();
        let path = self.path_for(&digest)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        if path.exists() {
            // Verify existing bytes rather than trusting the filename.
            let existing = fs::read(&path)?;
            if blake3::hash(&existing).to_hex().as_str() == digest {
                return Ok(digest);
            }
        }
        let temp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, &path)?;
        Ok(digest)
    }

    fn get(&self, digest: &str) -> Result<Vec<u8>> {
        let path = self.path_for(digest)?;
        if !path.exists() {
            return Err(Error::NotFound("media blob not found".into()));
        }
        let bytes = fs::read(path)?;
        if bytes.len() > MAX_BLOB_BYTES {
            return Err(Error::Crypto("media blob exceeds the size limit".into()));
        }
        let actual = blake3::hash(&bytes).to_hex().to_string();
        if actual != digest {
            return Err(Error::Crypto(
                "media blob digest does not match its address".into(),
            ));
        }
        Ok(bytes)
    }

    fn has(&self, digest: &str) -> bool {
        self.path_for(digest)
            .map(|path| path.exists())
            .unwrap_or(false)
    }

    fn remove(&self, digest: &str) -> Result<bool> {
        let path = self.path_for(digest)?;
        if !path.exists() {
            return Ok(false);
        }
        fs::remove_file(path)?;
        Ok(true)
    }
}

/// Deterministic in-memory blob store used by tests and ephemeral sessions.
#[derive(Clone, Default)]
pub struct MemoryBlobStore {
    blobs: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl BlobStore for MemoryBlobStore {
    fn put(&self, bytes: &[u8]) -> Result<String> {
        if bytes.is_empty() {
            return Err(Error::InvalidEnvelope("cannot store an empty blob".into()));
        }
        if bytes.len() > MAX_BLOB_BYTES {
            return Err(Error::InvalidEnvelope("blob exceeds the size limit".into()));
        }
        let digest = blake3::hash(bytes).to_hex().to_string();
        let mut blobs = self
            .blobs
            .lock()
            .map_err(|_| Error::Crypto("blob store lock poisoned".into()))?;
        blobs.insert(digest.clone(), bytes.to_vec());
        Ok(digest)
    }

    fn get(&self, digest: &str) -> Result<Vec<u8>> {
        validate_digest(digest)?;
        let blobs = self
            .blobs
            .lock()
            .map_err(|_| Error::Crypto("blob store lock poisoned".into()))?;
        let bytes = blobs
            .get(digest)
            .cloned()
            .ok_or_else(|| Error::NotFound("media blob not found".into()))?;
        if blake3::hash(&bytes).to_hex().as_str() != digest {
            return Err(Error::Crypto(
                "media blob digest does not match its address".into(),
            ));
        }
        Ok(bytes)
    }

    fn has(&self, digest: &str) -> bool {
        self.blobs
            .lock()
            .map(|blobs| blobs.contains_key(digest))
            .unwrap_or(false)
    }

    fn remove(&self, digest: &str) -> Result<bool> {
        let mut blobs = self
            .blobs
            .lock()
            .map_err(|_| Error::Crypto("blob store lock poisoned".into()))?;
        Ok(blobs.remove(digest).is_some())
    }
}

/// Runtime port implemented by an iroh-blobs endpoint.
pub trait IrohBlobBridge: Send + Sync {
    fn provide_blob<'a>(&'a self, bytes: &'a [u8]) -> BoxFuture<'a, Result<String>>;
    fn fetch_blob<'a>(&'a self, digest: &'a str) -> BoxFuture<'a, Result<Vec<u8>>>;
}

/// iroh-blobs adapter over an injected endpoint bridge.
#[derive(Clone)]
pub struct IrohBlobStore<B> {
    bridge: B,
}

impl<B: IrohBlobBridge> IrohBlobStore<B> {
    pub fn new(bridge: B) -> Self {
        Self { bridge }
    }
}

impl<B: IrohBlobBridge> BlobStore for IrohBlobStore<B> {
    fn put(&self, bytes: &[u8]) -> Result<String> {
        if bytes.is_empty() || bytes.len() > MAX_BLOB_BYTES {
            return Err(Error::InvalidEnvelope(
                "blob must be non-empty and within the size limit".into(),
            ));
        }
        let expected = blake3::hash(bytes).to_hex().to_string();
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(self.bridge.provide_blob(bytes))
        })?;
        Ok(expected)
    }

    fn get(&self, digest: &str) -> Result<Vec<u8>> {
        validate_digest(digest)?;
        let bytes = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(self.bridge.fetch_blob(digest))
        })?;
        if blake3::hash(&bytes).to_hex().as_str() != digest {
            return Err(Error::Crypto(
                "fetched iroh blob does not match its digest".into(),
            ));
        }
        Ok(bytes)
    }

    fn has(&self, _digest: &str) -> bool {
        false
    }

    fn remove(&self, _digest: &str) -> Result<bool> {
        Ok(false)
    }
}

/// In-memory iroh-blobs bridge for local tests/harnesses.
#[derive(Clone, Default)]
pub struct InMemoryIrohBlobs {
    blobs: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl IrohBlobBridge for InMemoryIrohBlobs {
    fn provide_blob<'a>(&'a self, bytes: &'a [u8]) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            let digest = blake3::hash(bytes).to_hex().to_string();
            let mut blobs = self
                .blobs
                .lock()
                .map_err(|_| Error::Crypto("iroh blob lock poisoned".into()))?;
            blobs.insert(digest.clone(), bytes.to_vec());
            Ok(digest)
        })
    }

    fn fetch_blob<'a>(&'a self, digest: &'a str) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            validate_digest(digest)?;
            let blobs = self
                .blobs
                .lock()
                .map_err(|_| Error::Crypto("iroh blob lock poisoned".into()))?;
            blobs
                .get(digest)
                .cloned()
                .ok_or_else(|| Error::NotFound("iroh blob not found".into()))
        })
    }
}

/// Prefer a primary (e.g. iroh) blob store and fall back to a secondary one.
#[derive(Clone)]
pub struct FallbackBlobStore<P, F> {
    primary: P,
    fallback: F,
}

impl<P, F> FallbackBlobStore<P, F> {
    pub fn new(primary: P, fallback: F) -> Self {
        Self { primary, fallback }
    }
}

impl<P: BlobStore, F: BlobStore> BlobStore for FallbackBlobStore<P, F> {
    fn put(&self, bytes: &[u8]) -> Result<String> {
        let digest = self.primary.put(bytes)?;
        let _ = self.fallback.put(bytes);
        Ok(digest)
    }

    fn get(&self, digest: &str) -> Result<Vec<u8>> {
        self.primary
            .get(digest)
            .or_else(|_| self.fallback.get(digest))
    }

    fn has(&self, digest: &str) -> bool {
        self.primary.has(digest) || self.fallback.has(digest)
    }

    fn remove(&self, digest: &str) -> Result<bool> {
        let primary = self.primary.remove(digest)?;
        let fallback = self.fallback.remove(digest)?;
        Ok(primary || fallback)
    }
}

/// A sealed media message plus the content address of its ciphertext.
#[derive(Clone, Debug)]
pub struct StoredMedia {
    pub payload: FilePayload,
    pub blob_digest: String,
}

/// Seal a photo/voice/file payload and store its ciphertext in `store`.
pub fn store_media<S: BlobStore + ?Sized>(
    store: &S,
    file_id: &str,
    name: &str,
    mime: &str,
    plaintext: &[u8],
    relay_url: &str,
) -> Result<StoredMedia> {
    let sealed = seal_file(file_id, name, mime, plaintext, relay_url)?;
    store_sealed(store, sealed)
}

pub fn store_sealed<S: BlobStore + ?Sized>(store: &S, sealed: SealedFile) -> Result<StoredMedia> {
    let blob_digest = store.put(&sealed.ciphertext)?;
    Ok(StoredMedia {
        payload: sealed.payload,
        blob_digest,
    })
}

/// Fetch by content address, verify the digest, then decrypt and verify the
/// plaintext digest carried in the message payload.
pub fn load_media<S: BlobStore + ?Sized>(
    store: &S,
    payload: &FilePayload,
    blob_digest: &str,
) -> Result<Vec<u8>> {
    let ciphertext = store.get(blob_digest)?;
    open_file(payload, &ciphertext)
}

fn validate_digest(digest: &str) -> Result<()> {
    if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::InvalidEnvelope(
            "blob digest must be 64 hex characters".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_store_round_trips_and_detects_corruption() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalBlobStore::new(dir.path()).unwrap();
        let sealed = seal_file(
            "photo-1",
            "photo.jpg",
            "image/jpeg",
            b"fake jpeg bytes for testing",
            "https://relay.example",
        )
        .unwrap();
        let stored = store_sealed(&store, sealed).unwrap();
        assert!(store.has(&stored.blob_digest));
        let opened = load_media(&store, &stored.payload, &stored.blob_digest).unwrap();
        assert_eq!(opened, b"fake jpeg bytes for testing");

        // Overwrite the addressed file with different bytes: reads must fail.
        let path = store.path_for(&stored.blob_digest).unwrap();
        fs::write(&path, b"tampered").unwrap();
        assert!(store.get(&stored.blob_digest).is_err());
        assert!(store.remove(&stored.blob_digest).unwrap());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn iroh_adapter_and_fallback_verify_content_addresses() {
        let store = IrohBlobStore::new(InMemoryIrohBlobs::default());
        let stored = store_media(
            &store,
            "voice-1",
            "note.m4a",
            "audio/mp4",
            b"voice note bytes",
            "https://relay.example",
        )
        .unwrap();
        let opened = load_media(&store, &stored.payload, &stored.blob_digest).unwrap();
        assert_eq!(opened, b"voice note bytes");

        let fallback = FallbackBlobStore::new(
            IrohBlobStore::new(InMemoryIrohBlobs::default()),
            MemoryBlobStore::default(),
        );
        let bytes = b"backup copy";
        let digest = fallback.fallback.put(bytes).unwrap();
        assert_eq!(fallback.get(&digest).unwrap(), bytes);
    }
}
