use base64::{Engine, engine::general_purpose};

use crate::error::{Error, Result};

/// Encode bytes using URL-safe base64 without padding.
pub fn b64_encode(bytes: &[u8]) -> String {
    general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Decode URL-safe base64, with or without padding.
pub fn b64_decode(value: &str) -> Result<Vec<u8>> {
    general_purpose::URL_SAFE_NO_PAD
        .decode(value)
        .or_else(|_| general_purpose::URL_SAFE.decode(value))
        .map_err(Error::from)
}

/// Encode bytes using standard base64 without padding.
pub fn b64_std_encode(bytes: &[u8]) -> String {
    general_purpose::STANDARD_NO_PAD.encode(bytes)
}

/// Decode standard base64, with or without padding.
pub fn b64_std_decode(value: &str) -> Result<Vec<u8>> {
    general_purpose::STANDARD_NO_PAD
        .decode(value)
        .or_else(|_| general_purpose::STANDARD.decode(value))
        .map_err(Error::from)
}

/// Encode an Ed25519 identity public key as an InTouch identifier.
pub fn identity_id_encode(bytes: &[u8; 32]) -> String {
    let encoded = data_encoding::BASE32_NOPAD
        .encode(bytes)
        .to_ascii_lowercase();
    format!("itk1{encoded}")
}

/// Decode an InTouch identifier into the underlying 32-byte public key.
pub fn identity_id_decode(value: &str) -> Result<[u8; 32]> {
    let Some(encoded) = value.strip_prefix("itk1") else {
        return Err(Error::InvalidIdentity(
            "identifiers must begin with itk1".into(),
        ));
    };
    if encoded.len() != 52 {
        return Err(Error::InvalidIdentity(
            "identifiers must contain 52 base32 characters".into(),
        ));
    }
    let bytes = data_encoding::BASE32_NOPAD
        .decode(encoded.to_ascii_uppercase().as_bytes())
        .map_err(|error| Error::InvalidIdentity(format!("invalid base32: {error}")))?;
    bytes
        .try_into()
        .map_err(|_| Error::InvalidIdentity("identifier is not 32 bytes".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_id_round_trip() {
        let bytes = [7u8; 32];
        let id = identity_id_encode(&bytes);
        assert!(id.starts_with("itk1"));
        assert_eq!(identity_id_decode(&id).unwrap(), bytes);
    }

    #[test]
    fn base64_round_trip() {
        let value = b"hello InTouch";
        let encoded = b64_encode(value);
        assert_eq!(b64_decode(&encoded).unwrap(), value);
    }
}
