use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::crypto::{ARGON2_SALT_LEN, random_bytes};
use crate::encoding::{b64_decode, b64_encode};
use crate::error::{Error, Result};

pub const DEFAULT_RELAY_URL: &str = "http://127.0.0.1:8788";
pub const VAULT_FILE_VERSION: u32 = 1;
pub const KDF_ARGON2ID: &str = "argon2id";
pub const KDF_ARGON2ID_VERSION: u32 = 1;

fn default_kdf_version() -> u32 {
    KDF_ARGON2ID_VERSION
}

/// Filesystem locations belonging to one local InTouch vault.
#[derive(Clone, Debug)]
pub struct VaultPaths {
    dir: PathBuf,
}

impl VaultPaths {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn default_location() -> Self {
        if let Ok(value) = std::env::var("INTOUCH_HOME")
            && !value.trim().is_empty()
        {
            return Self::new(value);
        }
        if let Some(home) = dirs::home_dir() {
            return Self::new(home.join(".intouch"));
        }
        Self::new(".intouch")
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn vault_file(&self) -> PathBuf {
        self.dir.join("vault.json")
    }

    pub fn database_file(&self) -> PathBuf {
        self.dir.join("intouch.db")
    }

    pub fn ensure_dir(&self) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = fs::metadata(&self.dir)?.permissions();
            permissions.set_mode(0o700);
            fs::set_permissions(&self.dir, permissions)?;
        }
        Ok(())
    }

    pub fn exists(&self) -> bool {
        self.vault_file().exists() && self.database_file().exists()
    }
}

/// Public vault metadata. This file contains no secret key material.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VaultFile {
    pub version: u32,
    pub kdf: String,
    /// Version of the KDF parameter set. Field defaults to 1 so vaults written
    /// by v0.3 keep opening while future parameter changes can be migrated
    /// explicitly instead of silently deriving a different key.
    #[serde(default = "default_kdf_version")]
    pub kdf_version: u32,
    pub salt: String,
    pub created_at: DateTime<Utc>,
}

impl VaultFile {
    pub fn create() -> Result<Self> {
        Ok(Self {
            version: VAULT_FILE_VERSION,
            kdf: KDF_ARGON2ID.into(),
            kdf_version: KDF_ARGON2ID_VERSION,
            salt: b64_encode(&random_bytes::<ARGON2_SALT_LEN>()),
            created_at: Utc::now(),
        })
    }

    pub fn load(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        let vault: Self = serde_json::from_slice(&bytes)?;
        if vault.version != VAULT_FILE_VERSION {
            return Err(Error::UnsupportedVersion(vault.version));
        }
        if vault.kdf != KDF_ARGON2ID {
            return Err(Error::Vault(format!(
                "unsupported vault key derivation function: {}",
                vault.kdf
            )));
        }
        if vault.kdf_version != KDF_ARGON2ID_VERSION {
            return Err(Error::UnsupportedVersion(vault.kdf_version));
        }
        let salt = b64_decode(&vault.salt)?;
        if salt.len() < 8 {
            return Err(Error::Vault("vault salt is too short".into()));
        }
        Ok(vault)
    }

    pub fn salt_bytes(&self) -> Result<Vec<u8>> {
        b64_decode(&self.salt)
    }

    pub fn write(&self, path: &Path) -> Result<()> {
        if path.exists() {
            return Err(Error::Conflict(format!(
                "vault already exists at {}",
                path.display()
            )));
        }
        let json = serde_json::to_vec_pretty(self)?;
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(path)?;
        file.write_all(&json)?;
        file.sync_all()?;
        Ok(())
    }
}
