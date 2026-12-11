//! Optional NATS bridge for the relay.
//!
//! InTouch is local-first: the relay is a store-and-forward mailbox and the
//! product never depends on a message broker to work. When a NATS URL is
//! configured, the relay also publishes a small, non-sensitive event for every
//! accepted envelope so that push gateways, presence services and multi-region
//! relay clusters can react in real time. The event carries only identifiers and
//! timestamps, never message content or keys.
//!
//! The publisher speaks the NATS text protocol directly over TCP. That keeps
//! the relay free of a heavyweight client dependency and means `nats://` works
//! with a stock server. TLS is intentionally out of scope here; run NATS on a
//! private network or terminate TLS with a local proxy.

use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::mpsc;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const CHANNEL_DEPTH: usize = 1024;

/// A best-effort publisher. Cloning is cheap and every clone feeds the same
/// background worker. Publishing never blocks the request path.
#[derive(Clone)]
pub struct NatsBus {
    sender: mpsc::Sender<Event>,
}

#[derive(Clone, Debug)]
struct Event {
    subject: String,
    payload: String,
}

impl NatsBus {
    /// Create a publisher for `url` (e.g. `nats://127.0.0.1:4222`), or `None`
    /// when the URL is not a plain `nats://` address. If no Tokio runtime is
    /// running, the bus is disabled rather than panicking.
    pub fn connect(url: &str) -> Option<Self> {
        let (host, port) = parse_nats_url(url)?;
        if tokio::runtime::Handle::try_current().is_err() {
            return None;
        }
        let (sender, receiver) = mpsc::channel(CHANNEL_DEPTH);
        tokio::spawn(worker(format!("{host}:{port}"), receiver));
        Some(Self { sender })
    }

    /// Publish one event. Dropped silently if the queue is full.
    pub fn publish(&self, subject: impl Into<String>, payload: impl Into<String>) {
        let event = Event {
            subject: subject.into(),
            payload: payload.into(),
        };
        let _ = self.sender.try_send(event);
    }

    /// Wake every clustered relay that a mailbox has new mail.
    pub fn envelope_posted(&self, recipient_id: &str, envelope_id: &str, sender_id: &str) {
        self.publish(
            format!("intouch.envelopes.{recipient_id}"),
            format!(
                "{{\"type\":\"envelope\",\"recipient_id\":{recipient},\"envelope_id\":{id},\"sender_id\":{sender}}}",
                recipient = json_string(recipient_id),
                id = json_string(envelope_id),
                sender = json_string(sender_id),
            ),
        );
    }

    /// Announce a presence transition (active, away, focus, offline).
    #[allow(dead_code)]
    pub fn presence(&self, identity_id: &str, state: &str) {
        self.publish(
            format!("intouch.presence.{identity_id}"),
            format!(
                "{{\"type\":\"presence\",\"identity_id\":{id},\"state\":{state}}}",
                id = json_string(identity_id),
                state = json_string(state),
            ),
        );
    }
}

async fn worker(addr: String, mut receiver: mpsc::Receiver<Event>) {
    let mut connection: Option<TcpStream> = None;
    while let Some(event) = receiver.recv().await {
        for attempt in 0..2 {
            if connection.is_none() {
                connection = open_connection(&addr).await;
            }
            let Some(stream) = connection.as_mut() else {
                break;
            };
            match publish_on(stream, &event).await {
                Ok(()) => break,
                Err(error) => {
                    tracing::debug!(%error, attempt, "NATS publish failed");
                    connection = None;
                }
            }
        }
    }
}

async fn open_connection(addr: &str) -> Option<TcpStream> {
    match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(addr)).await {
        Ok(Ok(stream)) => {
            let mut stream = stream;
            let handshake = "CONNECT {\"verbose\":false,\"pedantic\":false,\"tls_required\":false,\"name\":\"intouch-relay\",\"lang\":\"rust\",\"protocol\":1}\r\nPING\r\n";
            if stream.write_all(handshake.as_bytes()).await.is_ok() {
                tracing::info!(addr, "connected to NATS");
                Some(stream)
            } else {
                None
            }
        }
        _ => None,
    }
}

async fn publish_on(stream: &mut TcpStream, event: &Event) -> std::io::Result<()> {
    let frame = format!(
        "PUB {} {}\r\n{}\r\n",
        event.subject,
        event.payload.len(),
        event.payload
    );
    stream.write_all(frame.as_bytes()).await
}

fn parse_nats_url(url: &str) -> Option<(String, u16)> {
    let rest = url.trim();
    let rest = rest
        .strip_prefix("nats://")
        .or_else(|| rest.strip_prefix("tcp://"))?;
    let authority = rest.split('/').next().unwrap_or(rest);
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (authority, 4222),
    };
    let host = host.trim();
    if host.is_empty() {
        return None;
    }
    Some((host.to_string(), port))
}

fn json_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nats_urls_are_parsed() {
        assert_eq!(
            parse_nats_url("nats://127.0.0.1:4222"),
            Some(("127.0.0.1".into(), 4222))
        );
        assert_eq!(
            parse_nats_url("nats://nats.internal"),
            Some(("nats.internal".into(), 4222))
        );
        assert_eq!(parse_nats_url("redis://localhost"), None);
    }
}
