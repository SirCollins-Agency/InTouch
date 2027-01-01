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
///
/// v0.5 adds optional edit and forward metadata inside the same encrypted
/// payload. Older clients still decrypt the body and ignore the extra fields,
/// so the envelope wire format and content type stay compatible.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MessagePayload {
    pub version: u32,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_of: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forwarded_from: Option<String>,
}

/// Displayable content parsed from a decrypted envelope.
#[derive(Clone, Debug)]
pub struct DecodedMessage {
    pub body: String,
    pub reply_to: Option<Uuid>,
    pub edit_of: Option<Uuid>,
    pub forwarded_from: Option<String>,
}

impl MessagePayload {
    pub fn new(body: &str, reply_to: Option<Uuid>) -> Result<Self> {
        Self::build(body, reply_to, None, None)
    }

    pub fn new_edit(body: &str, edit_of: Uuid) -> Result<Self> {
        Self::build(body, None, Some(edit_of), None)
    }

    pub fn new_forward(body: &str, forwarded_from: Option<&str>) -> Result<Self> {
        Self::build(body, None, None, forwarded_from)
    }

    fn build(
        body: &str,
        reply_to: Option<Uuid>,
        edit_of: Option<Uuid>,
        forwarded_from: Option<&str>,
    ) -> Result<Self> {
        let body = body.trim_end();
        if body.trim().is_empty() {
            return Err(Error::InvalidEnvelope("message cannot be empty".into()));
        }
        if body.len() > MAX_MESSAGE_BYTES {
            return Err(Error::InvalidEnvelope(
                "message exceeds the maximum size".into(),
            ));
        }
        let forwarded_from = forwarded_from
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| {
                if value.chars().count() > 120 {
                    Err(Error::InvalidEnvelope(
                        "forwarded-from label is too long".into(),
                    ))
                } else {
                    Ok(value.to_string())
                }
            })
            .transpose()?;
        Ok(Self {
            version: MESSAGE_PAYLOAD_VERSION,
            body: body.to_string(),
            reply_to,
            edit_of,
            forwarded_from,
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
        if payload
            .forwarded_from
            .as_ref()
            .is_some_and(|value| value.chars().count() > 120)
        {
            return Err(Error::InvalidEnvelope(
                "forwarded-from label is too long".into(),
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
            edit_of: payload.edit_of,
            forwarded_from: payload.forwarded_from,
        });
    }
    if body.trim().is_empty() {
        return Err(Error::InvalidEnvelope("message cannot be empty".into()));
    }
    Ok(DecodedMessage {
        body: body.to_string(),
        reply_to: None,
        edit_of: None,
        forwarded_from: None,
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
        assert_eq!(decoded.edit_of, None);
    }

    #[test]
    fn edit_and_forward_metadata_round_trip() {
        let original = Uuid::new_v4();
        let edit = MessagePayload::new_edit("Fixed typo", original).unwrap();
        let decoded =
            decode_direct_message(MESSAGE_CONTENT_TYPE, &edit.to_json().unwrap()).unwrap();
        assert_eq!(decoded.body, "Fixed typo");
        assert_eq!(decoded.edit_of, Some(original));

        let forward = MessagePayload::new_forward("Pass it on", Some("Ada")).unwrap();
        let decoded =
            decode_direct_message(MESSAGE_CONTENT_TYPE, &forward.to_json().unwrap()).unwrap();
        assert_eq!(decoded.forwarded_from.as_deref(), Some("Ada"));
    }

    #[test]
    fn plain_text_still_decodes_as_a_direct_message() {
        let decoded = decode_direct_message("text/plain; charset=utf-8", "Hello").unwrap();
        assert_eq!(decoded.body, "Hello");
        assert_eq!(decoded.reply_to, None);
    }
}
