use argon2::Argon2;
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use hkdf::Hkdf;
use rand::{RngCore, rngs::OsRng};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use crate::encoding::{b64_decode, b64_encode, identity_id_encode};
use crate::error::{Error, Result};

pub const SIGNING_KEY_LEN: usize = 32;
pub const ENCRYPTION_KEY_LEN: usize = 32;
pub const AEAD_KEY_LEN: usize = 32;
pub const AEAD_NONCE_LEN: usize = 24;
pub const ARGON2_SALT_LEN: usize = 16;

pub fn generate_signing_key() -> SigningKey {
    SigningKey::generate(&mut OsRng)
}

pub fn generate_encryption_key() -> StaticSecret {
    StaticSecret::random_from_rng(OsRng)
}

pub fn signing_key_from_bytes(bytes: &[u8]) -> Result<SigningKey> {
    let array: [u8; SIGNING_KEY_LEN] = bytes
        .try_into()
        .map_err(|_| Error::Crypto("Ed25519 secret key must be 32 bytes".into()))?;
    Ok(SigningKey::from_bytes(&array))
}

pub fn encryption_key_from_bytes(bytes: &[u8]) -> Result<StaticSecret> {
    let array: [u8; ENCRYPTION_KEY_LEN] = bytes
        .try_into()
        .map_err(|_| Error::Crypto("X25519 secret key must be 32 bytes".into()))?;
    Ok(StaticSecret::from(array))
}

pub fn signing_key_to_b64(key: &SigningKey) -> String {
    b64_encode(&key.to_bytes())
}

pub fn encryption_key_to_b64(key: &StaticSecret) -> String {
    b64_encode(&key.to_bytes())
}

pub fn signing_public_b64(key: &SigningKey) -> String {
    b64_encode(key.verifying_key().as_bytes())
}

pub fn encryption_public_b64(key: &StaticSecret) -> String {
    b64_encode(PublicKey::from(key).as_bytes())
}

pub fn signing_key_from_b64(value: &str) -> Result<SigningKey> {
    signing_key_from_bytes(&b64_decode(value)?)
}

pub fn encryption_key_from_b64(value: &str) -> Result<StaticSecret> {
    encryption_key_from_bytes(&b64_decode(value)?)
}

pub fn verifying_key_from_b64(value: &str) -> Result<VerifyingKey> {
    let bytes = b64_decode(value)?;
    let array: [u8; 32] = bytes
        .try_into()
        .map_err(|_| Error::Crypto("Ed25519 public key must be 32 bytes".into()))?;
    VerifyingKey::from_bytes(&array)
        .map_err(|error| Error::Crypto(format!("invalid Ed25519 public key: {error}")))
}

pub fn encryption_public_from_b64(value: &str) -> Result<PublicKey> {
    let bytes = b64_decode(value)?;
    let array: [u8; 32] = bytes
        .try_into()
        .map_err(|_| Error::Crypto("X25519 public key must be 32 bytes".into()))?;
    Ok(PublicKey::from(array))
}

/// Derive the stable InTouch identifier from an Ed25519 signing key.
pub fn identity_id_for_signing_key(key: &VerifyingKey) -> String {
    identity_id_encode(key.as_bytes())
}

pub fn sign_bytes(key: &SigningKey, message: &[u8]) -> String {
    b64_encode(&key.sign(message).to_bytes())
}

pub fn verify_bytes(public_key: &VerifyingKey, message: &[u8], signature: &str) -> Result<()> {
    let bytes = b64_decode(signature)?;
    let signature = Signature::from_slice(&bytes)
        .map_err(|error| Error::Crypto(format!("invalid Ed25519 signature: {error}")))?;
    public_key
        .verify_strict(message, &signature)
        .map_err(|error| Error::Crypto(format!("signature verification failed: {error}")))
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

pub fn random_aead_nonce() -> [u8; AEAD_NONCE_LEN] {
    random_bytes::<AEAD_NONCE_LEN>()
}

pub fn random_token() -> String {
    b64_encode(&random_bytes::<16>())
}

/// Derive a 256-bit key from a passphrase using Argon2id.
pub fn derive_vault_key(passphrase: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    if salt.len() < 8 {
        return Err(Error::Vault("Argon2 salt must be at least 8 bytes".into()));
    }
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|error| Error::Vault(format!("key derivation failed: {error}")))?;
    Ok(key)
}

/// Derive an AEAD key from an X25519 shared secret and contextual salt.
pub fn derive_aead_key(shared: &[u8; 32], salt: &[u8], info: &[u8]) -> Result<[u8; 32]> {
    let hkdf = Hkdf::<Sha256>::new(Some(salt), shared);
    let mut key = [0u8; AEAD_KEY_LEN];
    hkdf.expand(info, &mut key)
        .map_err(|_| Error::Crypto("HKDF expansion failed".into()))?;
    Ok(key)
}

pub fn aead_encrypt(key: &[u8; 32], nonce: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    if nonce.len() != AEAD_NONCE_LEN {
        return Err(Error::Crypto("nonce must be 24 bytes".into()));
    }
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| Error::Crypto("invalid AEAD key".into()))?;
    cipher
        .encrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| Error::Crypto("encryption failed".into()))
}

pub fn aead_decrypt(
    key: &[u8; 32],
    nonce: &[u8],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>> {
    if nonce.len() != AEAD_NONCE_LEN {
        return Err(Error::Crypto("nonce must be 24 bytes".into()));
    }
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| Error::Crypto("invalid AEAD key".into()))?;
    cipher
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| Error::Crypto("decryption failed or message was tampered with".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signing_round_trip() {
        let key = generate_signing_key();
        let signature = sign_bytes(&key, b"a message");
        verify_bytes(&key.verifying_key(), b"a message", &signature).unwrap();
        assert!(verify_bytes(&key.verifying_key(), b"different", &signature).is_err());
    }

    #[test]
    fn aead_round_trip_and_tamper_detection() {
        let key = [9u8; 32];
        let nonce = [3u8; AEAD_NONCE_LEN];
        let ciphertext = aead_encrypt(&key, &nonce, b"secret", b"header").unwrap();
        assert_eq!(
            aead_decrypt(&key, &nonce, &ciphertext, b"header").unwrap(),
            b"secret"
        );
        assert!(aead_decrypt(&key, &nonce, &ciphertext, b"other").is_err());
    }
}
