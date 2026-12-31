//! Structured message payloads for v0.4 conversation features.
//!
//! Plain text messages keep the original `text/plain` envelope content type so
//! they remain readable by v0.3 clients. Replies and future richer payloads use
//! a versioned JSON content type; the encrypted envelope still carries the
//! entire payload, so the relay remains blind to reply context.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::envelope::MAX_MESSAGE_BYTES;
use crate::error::{Error, Result};

/// Envelope content type for a structured direct-message payload.
pub const MESSAGE_CONTENT_TYPE: &str = "application/intouch-message+json";
pub const MESSAGE_PAYLOAD_VERSION: u32 = 1;

/// Decrypted content of a structured direct message.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MessagePayload {
    pub version: u32,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Uuid>,
}

/// Displayable content parsed from a decrypted envelope.
#[derive(Clone, Debug)]
pub struct DecodedMessage {
    pub body: String,
    pub reply_to: Option<Uuid>,
}

impl MessagePayload {
    pub fn new(body: &str, reply_to: Option<Uuid>) -> Result<Self> {
        let body = body.trim_end();
        if body.trim().is_empty() {
            return Err(Error::InvalidEnvelope("message cannot be empty".into()));
        }
        if body.len() > MAX_MESSAGE_BYTES {
            return Err(Error::InvalidEnvelope(
                "message exceeds the maximum size".into(),
            ));
        }
        Ok(Self {
            version: MESSAGE_PAYLOAD_VERSION,
            body: body.to_string(),
            reply_to,
        })
    }

    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(value: &str) -> Result<Self> {
        let payload: Self = serde_json::from_str(value)?;
        if payload.version != MESSAGE_PAYLOAD_VERSION {
            return Err(Error::UnsupportedVersion(payload.version));
        }
        if payload.body.trim().is_empty() || payload.body.len() > MAX_MESSAGE_BYTES {
            return Err(Error::InvalidEnvelope(
                "structured message body is empty or too large".into(),
            ));
        }
        Ok(payload)
    }
}

/// Parse the content of a direct envelope according to its content type.
pub fn decode_direct_message(content_type: &str, body: &str) -> Result<DecodedMessage> {
    if content_type == MESSAGE_CONTENT_TYPE {
        let payload = MessagePayload::from_json(body)?;
        return Ok(DecodedMessage {
            body: payload.body,
            reply_to: payload.reply_to,
        });
    }
    if body.trim().is_empty() {
        return Err(Error::InvalidEnvelope("message cannot be empty".into()));
    }
    Ok(DecodedMessage {
        body: body.to_string(),
        reply_to: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_payload_round_trips_reply_context() {
        let id = Uuid::new_v4();
        let payload = MessagePayload::new("A reply", Some(id)).unwrap();
        let decoded =
            decode_direct_message(MESSAGE_CONTENT_TYPE, &payload.to_json().unwrap()).unwrap();
        assert_eq!(decoded.body, "A reply");
        assert_eq!(decoded.reply_to, Some(id));
    }

    #[test]
    fn plain_text_still_decodes_as_a_direct_message() {
        let decoded = decode_direct_message("text/plain; charset=utf-8", "Hello").unwrap();
        assert_eq!(decoded.body, "Hello");
        assert_eq!(decoded.reply_to, None);
    }
}
