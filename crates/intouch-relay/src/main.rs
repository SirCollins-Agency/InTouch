use std::net::SocketAddr;
use std::path::PathBuf;

use clap::Parser;
use intouch_relay::{RelayConfig, RelayState, run};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(
    name = "intouch-relay",
    version,
    about = "InTouch store-and-forward relay"
)]
struct Args {
    /// Address to listen on.
    #[arg(long, env = "INTOUCH_RELAY_ADDR", default_value = "127.0.0.1:8788")]
    addr: SocketAddr,

    /// SQLite database path for opaque encrypted envelopes.
    #[arg(long, env = "INTOUCH_RELAY_DB", default_value = "intouch-relay.db")]
    db: PathBuf,

    /// Maximum accepted envelope size in bytes.
    #[arg(
        long,
        env = "INTOUCH_RELAY_MAX_ENVELOPE_BYTES",
        default_value_t = 128 * 1024
    )]
    max_envelope_bytes: usize,

    /// Maximum encrypted attachment size in bytes (default 8 MiB).
    #[arg(
        long,
        env = "INTOUCH_RELAY_MAX_BLOB_BYTES",
        default_value_t = 8 * 1024 * 1024
    )]
    max_blob_bytes: usize,

    /// Maximum queued envelopes per recipient.
    #[arg(long, env = "INTOUCH_RELAY_MAX_ENVELOPES", default_value_t = 10_000)]
    max_envelopes: i64,

    /// Optional NATS URL for real-time event fan-out (e.g. nats://127.0.0.1:4222).
    #[arg(long, env = "INTOUCH_RELAY_NATS_URL")]
    nats_url: Option<String>,

    /// Public origin used when minting short links (e.g. https://relay.example).
    #[arg(long, env = "INTOUCH_RELAY_PUBLIC_URL")]
    public_url: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("intouch_relay=info,tower_http=info")),
        )
        .init();

    let args = Args::parse();
    let state = RelayState::open(&RelayConfig {
        database_path: args.db.to_string_lossy().to_string(),
        max_envelope_bytes: args.max_envelope_bytes,
        max_blob_bytes: args.max_blob_bytes,
        max_envelopes_per_recipient: args.max_envelopes,
        nats_url: args.nats_url,
        public_url: args.public_url,
    })?;

    tracing::info!(
        version = intouch_core::VERSION,
        database = %args.db.display(),
        "starting InTouch relay"
    );
    run(args.addr, state).await
}
