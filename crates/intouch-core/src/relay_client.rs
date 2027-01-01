use std::time::Duration;

use chrono::Utc;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::crypto;
use crate::directory::DirectoryRecord;
use crate::encoding::b64_decode;
use crate::envelope::Envelope;
use crate::error::{Error, Result};
use crate::identity::{Identity, IdentityId};
use crate::invite::normalise_relay_url;
use crate::relay_auth::{BLOB_AUTH_HEADER, BlobUploadAuth, ShortenAuth, encode_blob_auth};

const REQUEST_TIMEOUT_SECONDS: u64 = 20;
const MAX_CLOCK_SKEW_SECONDS: i64 = 300;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelayInfo {
    pub name: String,
    pub version: String,
    pub protocol_version: u32,
    pub max_envelope_bytes: usize,
    #[serde(default = "default_max_blob_bytes")]
    pub max_blob_bytes: usize,
    pub max_envelopes_per_recipient: i64,
}

fn default_max_blob_bytes() -> usize {
    8 * 1024 * 1024
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FetchRequest {
    pub recipient_id: IdentityId,
    pub public_key: String,
    pub timestamp: i64,
    pub nonce: String,
    pub signature: String,
}

impl FetchRequest {
    pub fn new(identity: &Identity) -> Self {
        let timestamp = Utc::now().timestamp();
        let nonce = crypto::random_token();
        let mut request = Self {
            recipient_id: identity.id().clone(),
            public_key: identity.public().signing_key,
            timestamp,
            nonce,
            signature: String::new(),
        };
        request.signature = crypto::sign_bytes(identity.signing_key(), &request.signing_bytes());
        request
    }

    pub fn signing_bytes(&self) -> Vec<u8> {
        format!(
            "intouch.relay.fetch.v1\n{}\n{}\n{}",
            self.recipient_id, self.timestamp, self.nonce
        )
        .into_bytes()
    }

    pub fn verify(&self) -> Result<()> {
        verify_signed_request(
            &self.recipient_id,
            &self.public_key,
            self.timestamp,
            &self.nonce,
            &self.signature,
            &self.signing_bytes(),
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AckRequest {
    pub recipient_id: IdentityId,
    pub public_key: String,
    pub timestamp: i64,
    pub nonce: String,
    pub ids: Vec<String>,
    pub signature: String,
}

impl AckRequest {
    pub fn new(identity: &Identity, ids: Vec<String>) -> Self {
        let timestamp = Utc::now().timestamp();
        let nonce = crypto::random_token();
        let mut ids = ids;
        ids.sort();
        ids.dedup();
        let mut request = Self {
            recipient_id: identity.id().clone(),
            public_key: identity.public().signing_key,
            timestamp,
            nonce,
            ids,
            signature: String::new(),
        };
        request.signature = crypto::sign_bytes(identity.signing_key(), &request.signing_bytes());
        request
    }

    pub fn signing_bytes(&self) -> Vec<u8> {
        format!(
            "intouch.relay.ack.v1\n{}\n{}\n{}\n{}",
            self.recipient_id,
            self.timestamp,
            self.nonce,
            self.ids.join(",")
        )
        .into_bytes()
    }

    pub fn verify(&self) -> Result<()> {
        verify_signed_request(
            &self.recipient_id,
            &self.public_key,
            self.timestamp,
            &self.nonce,
            &self.signature,
            &self.signing_bytes(),
        )
    }
}

fn verify_signed_request(
    recipient_id: &IdentityId,
    public_key: &str,
    timestamp: i64,
    nonce: &str,
    signature: &str,
    message: &[u8],
) -> Result<()> {
    if (Utc::now().timestamp() - timestamp).abs() > MAX_CLOCK_SKEW_SECONDS {
        return Err(Error::Relay(
            "request timestamp is outside the allowed window".into(),
        ));
    }
    if nonce.len() < 16 {
        return Err(Error::Relay("request nonce is too short".into()));
    }
    let signing_key = crypto::verifying_key_from_b64(public_key)?;
    if crypto::identity_id_for_signing_key(&signing_key) != recipient_id.as_str() {
        return Err(Error::Relay(
            "request public key does not match recipient identity".into(),
        ));
    }
    crypto::verify_bytes(&signing_key, message, signature)?;
    Ok(())
}

#[derive(Debug, Deserialize)]
struct FetchResponse {
    envelopes: Vec<Envelope>,
}

/// A shortened, expiring link stored by a relay.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShortLink {
    pub code: String,
    pub kind: String,
    pub payload: String,
    pub url: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Clone, Debug)]
pub struct RelayClient {
    http: reqwest::Client,
    base_url: String,
}

impl RelayClient {
    pub fn new(base_url: &str) -> Result<Self> {
        let base_url = normalise_relay_url(base_url)?;
        Url::parse(&base_url)?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECONDS))
            .user_agent(format!("InTouch/{}", crate::VERSION))
            .build()?;
        Ok(Self { http, base_url })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn endpoint(&self, path: &str) -> String {
        format!(
            "{}{}",
            self.base_url.trim_end_matches('/'),
            if path.starts_with('/') {
                path.to_string()
            } else {
                format!("/{path}")
            }
        )
    }

    pub async fn info(&self) -> Result<RelayInfo> {
        let response = self.http.get(self.endpoint("/v1/info")).send().await?;
        handle_response(response)
            .await?
            .json()
            .await
            .map_err(Error::from)
    }

    pub async fn health(&self) -> Result<()> {
        let response = self.http.get(self.endpoint("/health")).send().await?;
        handle_response(response).await?;
        Ok(())
    }

    pub async fn post_envelope(&self, envelope: &Envelope) -> Result<()> {
        let response = self
            .http
            .post(self.endpoint("/v1/envelopes"))
            .json(envelope)
            .send()
            .await?;
        handle_response(response).await?;
        Ok(())
    }

    pub async fn fetch(&self, identity: &Identity) -> Result<Vec<Envelope>> {
        let request = FetchRequest::new(identity);
        let response = self
            .http
            .post(self.endpoint("/v1/fetch"))
            .json(&request)
            .send()
            .await?;
        let response: FetchResponse = handle_response(response).await?.json().await?;
        for envelope in &response.envelopes {
            envelope.verify()?;
            if envelope.recipient_id() != identity.id() {
                return Err(Error::Relay(
                    "relay returned an envelope for a different recipient".into(),
                ));
            }
        }
        Ok(response.envelopes)
    }

    pub async fn ack(&self, identity: &Identity, ids: Vec<String>) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let request = AckRequest::new(identity, ids);
        let response = self
            .http
            .post(self.endpoint("/v1/ack"))
            .json(&request)
            .send()
            .await?;
        handle_response(response).await?;
        Ok(())
    }

    /// Upload an already-encrypted attachment under its opaque identifier.
    ///
    /// The upload is bound to the sender identity and ciphertext digest so a
    /// third party cannot overwrite or fill a relay with anonymous blobs.
    pub async fn put_blob(&self, identity: &Identity, id: &str, ciphertext: Vec<u8>) -> Result<()> {
        uuid::Uuid::parse_str(id)
            .map_err(|_| Error::Relay("attachment identifier is not a UUID".into()))?;
        let expires_at = Utc::now() + chrono::Duration::hours(1);
        let auth = BlobUploadAuth::new(identity, id, &ciphertext, expires_at)?;
        let header = encode_blob_auth(&auth)?;
        let response = self
            .http
            .put(self.endpoint(&format!("/v1/blobs/{id}")))
            .header("content-type", "application/octet-stream")
            .header(BLOB_AUTH_HEADER, header)
            .body(ciphertext)
            .send()
            .await?;
        handle_response(response).await?;
        Ok(())
    }

    /// Fetch an encrypted attachment. The caller decrypts and verifies it.
    pub async fn get_blob(&self, id: &str) -> Result<Vec<u8>> {
        uuid::Uuid::parse_str(id)
            .map_err(|_| Error::Relay("attachment identifier is not a UUID".into()))?;
        let response = self
            .http
            .get(self.endpoint(&format!("/v1/blobs/{id}")))
            .send()
            .await?;
        let response = handle_response(response).await?;
        Ok(response.bytes().await?.to_vec())
    }

    /// Publish or withdraw a signed directory record.
    pub async fn publish_directory(&self, record: &DirectoryRecord) -> Result<()> {
        record.verify()?;
        let response = self
            .http
            .put(self.endpoint(&format!("/v1/users/{}", record.bare_handle())))
            .json(record)
            .send()
            .await?;
        handle_response(response).await?;
        Ok(())
    }

    /// Resolve one handle. Returns `None` when the handle is unlisted or unknown.
    pub async fn resolve_directory(&self, handle: &str) -> Result<Option<DirectoryRecord>> {
        let handle = crate::identity::validate_handle(handle)?;
        let bare = handle.trim_start_matches('@');
        let response = self
            .http
            .get(self.endpoint(&format!("/v1/users/{bare}")))
            .send()
            .await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let record: DirectoryRecord = handle_response(response).await?.json().await?;
        record.verify()?;
        if record.handle != handle {
            return Err(Error::Relay(
                "directory returned a record for a different handle".into(),
            ));
        }
        if !record.listed {
            return Ok(None);
        }
        Ok(Some(record))
    }

    /// Ask the relay to store an invitation behind a short code.
    ///
    /// Short-link creation is a signed write bound to the requesting identity.
    pub async fn shorten(
        &self,
        identity: &Identity,
        kind: &str,
        payload: &str,
        expires_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<ShortLink> {
        let request = ShortenAuth::new(identity, kind, payload, expires_at)?;
        let response = self
            .http
            .post(self.endpoint("/v1/shorten"))
            .json(&request)
            .send()
            .await?;
        handle_response(response)
            .await?
            .json()
            .await
            .map_err(Error::from)
    }

    /// Resolve a short link (or bare code) back to its signed payload.
    pub async fn resolve_short(&self, link: &str) -> Result<ShortLink> {
        let link = link.trim();
        if link.starts_with("http://") || link.starts_with("https://") {
            // Resolve against the origin in the link so a shared link works
            // even when the local relay setting points somewhere else. The
            // origin keeps an explicit port (including IPv6 formatting).
            let (origin, code) = short_link_target(link)?;
            let client = Self::new(&origin)?;
            return client.fetch_short(&code).await;
        }
        let code = if let Some(rest) = link.strip_prefix("intouch://s/") {
            rest.split(['?', '#'])
                .next()
                .unwrap_or_default()
                .to_string()
        } else {
            link.rsplit('/').next().unwrap_or(link).to_string()
        };
        if code.is_empty() {
            return Err(Error::Relay("short link has no code".into()));
        }
        self.fetch_short(&code).await
    }

    async fn fetch_short(&self, code: &str) -> Result<ShortLink> {
        let response = self
            .http
            .get(self.endpoint(&format!("/v1/s/{code}")))
            .send()
            .await?;
        handle_response(response)
            .await?
            .json()
            .await
            .map_err(Error::from)
    }
}

/// Split an HTTP(S) short link into a relay origin and its code.
fn short_link_target(link: &str) -> Result<(String, String)> {
    let url = Url::parse(link)?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(Error::Relay("short link must use http or https".into()));
    }
    let code = url
        .path_segments()
        .and_then(|mut segments| segments.next_back())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Error::Relay("short link has no code".into()))?
        .to_string();
    if url.host_str().is_none() {
        return Err(Error::Relay("short link has no host".into()));
    }
    let origin = url.origin().ascii_serialization();
    Ok((origin, code))
}

async fn handle_response(response: reqwest::Response) -> Result<reqwest::Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.text().await.unwrap_or_default();
    let detail = if body.trim().is_empty() {
        status.to_string()
    } else {
        format!("{status}: {body}")
    };
    let message = match status {
        StatusCode::BAD_REQUEST => format!("relay rejected the request: {detail}"),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            format!("relay denied the request: {detail}")
        }
        StatusCode::NOT_FOUND => format!("relay endpoint not found: {detail}"),
        StatusCode::PAYLOAD_TOO_LARGE => "relay rejected an oversized payload".into(),
        StatusCode::TOO_MANY_REQUESTS => "relay rate limit reached".into(),
        _ => format!("relay returned an error: {detail}"),
    };
    Err(Error::Relay(message))
}

/// Decode a base64 public key only to validate relay metadata lengths.
pub fn validate_public_key(value: &str) -> Result<()> {
    b64_decode(value)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_request_verifies() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let request = FetchRequest::new(&identity);
        request.verify().unwrap();
    }

    #[test]
    fn short_link_target_preserves_explicit_port() {
        let (origin, code) =
            short_link_target("http://127.0.0.1:8788/s/AbCd1234?kind=invite").unwrap();
        assert_eq!(origin, "http://127.0.0.1:8788");
        assert_eq!(code, "AbCd1234");

        let (origin, code) = short_link_target("https://relay.example/s/Code9999").unwrap();
        assert_eq!(origin, "https://relay.example");
        assert_eq!(code, "Code9999");

        assert!(short_link_target("ftp://relay.example/s/x").is_err());
    }

    #[test]
    fn tampered_fetch_request_is_rejected() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let mut request = FetchRequest::new(&identity);
        request.timestamp += 1;
        assert!(request.verify().is_err());
    }
}
