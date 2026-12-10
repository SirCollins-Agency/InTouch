mod web;

use std::collections::BTreeSet;
use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;

use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use intouch_core::{Envelope, RelayClient, StoredMessage, Vault, VaultPaths, invite::Invite};

#[derive(Debug, Parser)]
#[command(
    name = "intouch",
    version,
    about = "InTouch — connect. communicate. collaborate. coordinate.",
    long_about = "A local-first, end-to-end encrypted communication client for the InTouch network."
)]
struct Cli {
    /// Directory containing the local vault.
    #[arg(long, global = true, env = "INTOUCH_HOME")]
    home: Option<PathBuf>,

    /// Vault passphrase. Prefer the interactive prompt or INTOUCH_PASSPHRASE.
    #[arg(
        long,
        global = true,
        env = "INTOUCH_PASSPHRASE",
        hide_env_values = true
    )]
    passphrase: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create a new personal identity and encrypted local vault.
    Init {
        /// Personal handle, for example @alice.
        handle: String,
        /// Display name shown to contacts.
        #[arg(long)]
        name: Option<String>,
        /// Relay used in invitations.
        #[arg(long)]
        relay: Option<String>,
    },

    /// Show the local identity and vault location.
    Whoami,

    /// Create a signed invitation link for a new contact.
    Invite {
        /// Invitation lifetime in hours.
        #[arg(long, default_value_t = 168)]
        ttl: i64,
    },

    /// Manage verified contacts.
    Contact {
        #[command(subcommand)]
        command: ContactCommand,
    },

    /// Encrypt and send a message to a verified contact.
    Send {
        /// Contact handle or identity ID.
        recipient: String,
        /// Message text, or - to read from standard input.
        message: String,
        /// Override the recipient's advertised relay.
        #[arg(long)]
        relay: Option<String>,
    },

    /// Fetch new messages and deliver queued envelopes.
    Sync,

    /// Print recent messages.
    Messages {
        /// Limit the view to one contact handle or identity ID.
        #[arg(long = "with")]
        peer: Option<String>,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },

    /// Show or change the default relay.
    Relay {
        #[command(subcommand)]
        command: RelayCommand,
    },

    /// Open the local InTouch web client.
    Web {
        /// Port to listen on.
        #[arg(long, default_value_t = 8787)]
        port: u16,
        /// Address to bind. Keep the default for local-only access.
        #[arg(long, default_value = "127.0.0.1")]
        bind: std::net::IpAddr,
    },

    /// Export the public vault contents as JSON.
    Export {
        /// Write to a file instead of standard output.
        #[arg(long)]
        output: Option<PathBuf>,
    },

    /// Check vault, relay and queue health.
    Doctor,
}

#[derive(Debug, Subcommand)]
enum ContactCommand {
    /// Verify an invitation and add the sender as a contact.
    Add {
        /// intouch://invite/... link.
        link: String,
    },
    /// List verified contacts.
    List,
}

#[derive(Debug, Subcommand)]
enum RelayCommand {
    /// Set the default relay used in new invitations.
    Set { url: String },
    /// Show the configured relay.
    Show,
}

#[derive(Debug, Default)]
struct SyncReport {
    received: usize,
    duplicates: usize,
    delivered: usize,
    errors: Vec<String>,
}

#[tokio::main]
async fn main() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("intouch=info")),
        )
        .try_init();

    let cli = Cli::parse();
    if let Err(error) = run(cli).await {
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    let Cli {
        home,
        passphrase,
        command,
    } = cli;
    let paths = home
        .map(VaultPaths::new)
        .unwrap_or_else(VaultPaths::default_location);

    match command {
        Command::Init {
            handle,
            name,
            relay,
        } => {
            let passphrase = read_passphrase(&passphrase, true)?;
            let display_name = name.unwrap_or_else(|| {
                handle
                    .trim_start_matches('@')
                    .replace(['.', '_', '-'], " ")
                    .trim()
                    .to_string()
            });
            let vault = Vault::create(paths.clone(), &passphrase, &handle, &display_name)
                .context("could not create the InTouch vault")?;
            if let Some(relay) = relay {
                vault.set_relay_url(&relay)?;
            }
            let identity = vault.identity();
            println!("InTouch identity created.");
            println!("  Handle:       {}", identity.handle());
            println!("  Display name: {}", identity.display_name());
            println!("  Identity:     {}", identity.id());
            println!("  Vault:        {}", paths.dir().display());
            println!("  Relay:        {}", vault.relay_url()?);
            println!();
            println!("Next: run `intouch invite` to create a signed invitation.");
        }

        Command::Whoami => {
            let vault = open_vault(&paths, &passphrase)?;
            let identity = vault.identity();
            println!("Handle:       {}", identity.handle());
            println!("Display name: {}", identity.display_name());
            println!("Identity:     {}", identity.id());
            println!("Created:      {}", identity.created_at().to_rfc3339());
            println!("Vault:        {}", paths.dir().display());
            println!("Relay:        {}", vault.relay_url()?);
        }

        Command::Invite { ttl } => {
            let vault = open_vault(&paths, &passphrase)?;
            let relay = vault.relay_url()?;
            let invite = Invite::create(vault.identity(), &relay, ttl)?;
            let uri = invite.to_uri()?;
            println!("{uri}");
            println!();
            println!("Relay:   {}", invite.payload.relay_url);
            println!("Expires: {}", invite.payload.expires_at.to_rfc3339());
            println!("Share this link with a person you want to connect with.");
        }

        Command::Contact { command } => match command {
            ContactCommand::Add { link } => {
                let vault = open_vault(&paths, &passphrase)?;
                let invite = Invite::from_uri(&link)?;
                if invite.payload.id == *vault.identity().id() {
                    bail!("that invitation belongs to your own identity");
                }
                let contact = vault.add_invite(&invite)?;
                println!(
                    "Added {} ({}) to contacts.",
                    contact.handle,
                    contact.id.short()
                );
                println!("Relay: {}", contact.relay_url);
            }
            ContactCommand::List => {
                let vault = open_vault(&paths, &passphrase)?;
                let contacts = vault.list_contacts()?;
                if contacts.is_empty() {
                    println!("No contacts yet. Add one with `intouch contact add <link>`.");
                } else {
                    for contact in contacts {
                        println!(
                            "{}  {}  {}",
                            contact.handle,
                            contact.display_name,
                            contact.id.short()
                        );
                    }
                }
            }
        },

        Command::Send {
            recipient,
            message,
            relay,
        } => {
            let vault = open_vault(&paths, &passphrase)?;
            let contact = vault
                .find_contact(&recipient)?
                .with_context(|| format!("no verified contact matches {recipient}"))?;
            let body = read_message(message)?;
            if body.trim().is_empty() {
                bail!("message cannot be empty");
            }
            let envelope = Envelope::seal(vault.identity(), &contact, &body)?;
            let relay_url = relay
                .clone()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| contact.relay_url.clone());
            vault.insert_outgoing(&contact, &body, &envelope, "queued")?;
            vault.enqueue_outbox(&envelope, &relay_url)?;

            let client = RelayClient::new(&relay_url)?;
            match client.post_envelope(&envelope).await {
                Ok(()) => {
                    vault.mark_outbox_sent(envelope.id())?;
                    println!("Sent to {} via {relay_url}", contact.handle);
                }
                Err(error) => {
                    vault.mark_outbox_failed(envelope.id(), &error.to_string())?;
                    println!("Queued for {} — relay unavailable: {error}", contact.handle);
                    println!("Run `intouch sync` when the relay is reachable.");
                }
            }
        }

        Command::Sync => {
            let vault = open_vault(&paths, &passphrase)?;
            let report = sync_vault(&vault).await?;
            println!(
                "Sync complete: {} new, {} duplicate, {} delivered, {} queued error(s).",
                report.received,
                report.duplicates,
                report.delivered,
                report.errors.len()
            );
            for error in report.errors {
                eprintln!("  warning: {error}");
            }
        }

        Command::Messages { peer, limit } => {
            let vault = open_vault(&paths, &passphrase)?;
            let peer_id = match peer {
                Some(peer) => Some(
                    vault
                        .find_contact(&peer)?
                        .with_context(|| format!("no verified contact matches {peer}"))?
                        .id
                        .to_string(),
                ),
                None => None,
            };
            let messages = vault.list_messages(peer_id.as_deref(), limit)?;
            if messages.is_empty() {
                println!("No messages yet.");
            } else {
                print_messages(&messages);
            }
        }

        Command::Relay { command } => match command {
            RelayCommand::Set { url } => {
                let vault = open_vault(&paths, &passphrase)?;
                let relay = vault.set_relay_url(&url)?;
                println!("Default relay set to {relay}");
            }
            RelayCommand::Show => {
                let vault = open_vault(&paths, &passphrase)?;
                println!("{}", vault.relay_url()?);
            }
        },

        Command::Web { port, bind } => {
            let vault = open_vault(&paths, &passphrase)?;
            web::serve(bind, port, vault).await?;
        }

        Command::Export { output } => {
            let vault = open_vault(&paths, &passphrase)?;
            let json = vault.export_json()?;
            match output {
                Some(path) => {
                    std::fs::write(&path, json)
                        .with_context(|| format!("could not write {}", path.display()))?;
                    println!("Exported vault to {}", path.display());
                }
                None => println!("{json}"),
            }
        }

        Command::Doctor => {
            let vault = open_vault(&paths, &passphrase)?;
            let identity = vault.identity();
            let contacts = vault.list_contacts()?;
            let messages = vault.list_messages(None, 5000)?;
            let outbox = vault.outbox_count()?;
            let relay = vault.relay_url()?;
            println!("Vault:     {}", paths.dir().display());
            println!(
                "Identity:  {} ({})",
                identity.handle(),
                identity.id().short()
            );
            println!("Contacts:  {}", contacts.len());
            println!("Messages:  {}", messages.len());
            println!("Outbox:    {outbox}");
            println!("Relay:     {relay}");
            match RelayClient::new(&relay)?.info().await {
                Ok(info) => println!(
                    "Relay OK:  {} {} (protocol {})",
                    info.name, info.version, info.protocol_version
                ),
                Err(error) => println!("Relay:     unavailable ({error})"),
            }
        }
    }

    Ok(())
}

fn open_vault(paths: &VaultPaths, passphrase: &Option<String>) -> anyhow::Result<Vault> {
    let passphrase = read_passphrase(passphrase, false)?;
    Vault::open(paths.clone(), &passphrase).map_err(Into::into)
}

fn read_passphrase(passphrase: &Option<String>, confirm: bool) -> anyhow::Result<String> {
    if let Some(passphrase) = passphrase {
        if passphrase.is_empty() {
            bail!("passphrase cannot be empty");
        }
        return Ok(passphrase.clone());
    }
    if let Ok(passphrase) = std::env::var("INTOUCH_PASSPHRASE")
        && !passphrase.is_empty()
    {
        return Ok(passphrase);
    }
    if !std::io::stdin().is_terminal() {
        bail!("no passphrase available; set INTOUCH_PASSPHRASE or run interactively");
    }
    let passphrase = rpassword::prompt_password("Vault passphrase: ")?;
    if calculate_len(&passphrase) < intouch_core::store::MIN_PASSPHRASE_LEN {
        bail!(
            "passphrase must contain at least {} characters",
            intouch_core::store::MIN_PASSPHRASE_LEN
        );
    }
    if confirm {
        let again = rpassword::prompt_password("Confirm passphrase: ")?;
        if passphrase != again {
            bail!("passphrases do not match");
        }
    }
    Ok(passphrase)
}

fn calculate_len(value: &str) -> usize {
    value.chars().count()
}

fn read_message(message: String) -> anyhow::Result<String> {
    if message != "-" {
        return Ok(message);
    }
    let mut body = String::new();
    std::io::stdin().read_to_string(&mut body)?;
    Ok(body)
}

fn print_messages(messages: &[StoredMessage]) {
    for message in messages {
        let marker = match message.direction {
            intouch_core::MessageDirection::In => "←",
            intouch_core::MessageDirection::Out => "→",
        };
        println!(
            "{} {} {}  {}",
            marker,
            message.peer_handle,
            message.created_at.format("%Y-%m-%d %H:%M"),
            message.body.replace('\n', "\n  ")
        );
    }
    let _ = std::io::stdout().flush();
}

async fn sync_vault(vault: &Vault) -> anyhow::Result<SyncReport> {
    let mut report = SyncReport::default();
    let identity = vault.identity().clone();
    let mut relays = BTreeSet::new();
    relays.insert(vault.relay_url()?);
    for contact in vault.list_contacts()? {
        relays.insert(contact.relay_url);
    }

    for relay in relays {
        let client = match RelayClient::new(&relay) {
            Ok(client) => client,
            Err(error) => {
                report.errors.push(format!("{relay}: {error}"));
                continue;
            }
        };
        let envelopes = match client.fetch(&identity).await {
            Ok(envelopes) => envelopes,
            Err(error) => {
                report.errors.push(format!("{relay}: {error}"));
                continue;
            }
        };
        if envelopes.is_empty() {
            continue;
        }

        let mut ack_ids = Vec::new();
        let mut pending = Vec::new();
        for envelope in envelopes {
            match envelope.open(&identity) {
                Ok(body) => pending.push((envelope, body)),
                Err(error) => report
                    .errors
                    .push(format!("could not decrypt message: {error}")),
            }
        }
        for (envelope, body) in pending {
            if vault.insert_incoming(&envelope, &body)? {
                report.received += 1;
            } else {
                report.duplicates += 1;
            }
            ack_ids.push(envelope.id().to_string());
        }
        if !ack_ids.is_empty()
            && let Err(error) = client.ack(&identity, ack_ids).await
        {
            report
                .errors
                .push(format!("{relay}: could not acknowledge messages: {error}"));
        }
    }

    let items = vault.outbox_items(100)?;
    for item in items {
        let envelope = Envelope::from_json(&item.envelope_json)?;
        let client = match RelayClient::new(&item.relay_url) {
            Ok(client) => client,
            Err(error) => {
                report.errors.push(format!("{}: {error}", item.relay_url));
                continue;
            }
        };
        match client.post_envelope(&envelope).await {
            Ok(()) => {
                vault.mark_outbox_sent(item.id)?;
                report.delivered += 1;
            }
            Err(error) => {
                vault.mark_outbox_failed(item.id, &error.to_string())?;
                report.errors.push(format!("{}: {error}", item.relay_url));
            }
        }
    }

    Ok(report)
}
