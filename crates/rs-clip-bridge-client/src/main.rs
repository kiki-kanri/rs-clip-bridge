use std::{
    io::Write,
    sync::Arc,
    time::Duration,
};

use anyhow::{
    Context,
    bail,
};
use clap::{
    Parser,
    Subcommand,
};
use kikiutils::{
    global_allocator::GlobalAllocator,
    logger::{
        init_logger,
        options::LoggerInitOptions,
    },
    task::manager::TaskManager,
};
use url::Url;

mod clipboard;
mod config;
mod content;
mod crypto;
mod protocol;
mod room;
mod sync;
mod transport;

use self::{
    clipboard::Clipboard,
    config::{
        Config,
        Pairing,
    },
    content::received_files::ReceivedFiles,
    crypto::keys::RoomKeys,
    room::Room,
    sync::SyncEngine,
    transport::{
        blobs::BlobClient,
        ws_io,
    },
};

// Constants/Statics
#[global_allocator]
static GLOBAL: GlobalAllocator = GlobalAllocator;

// Enums
#[derive(Subcommand)]
enum Command {
    /// Set up the first device. Reads the auth key of the server from stdin.
    Create { server_url: Url },
    /// Set up another device. Reads the pairing code from stdin.
    Join,
    /// Print the code that sets up another device. It contains every key.
    PairingCode,
}

// Structs

/// Syncs the clipboard with your other devices, end-to-end encrypted. Runs the sync when no command is given.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

// Main

// Enough for I/O. The default is one per CPU, and each takes about 4 MB of memory.
#[tokio::main(worker_threads = 2)]
async fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Some(Command::Create { server_url }) => {
            Config::create(Pairing::new(server_url, read_secret("Auth key")?)).await
        },
        Some(Command::Join) => Config::create(Pairing::from_code(&read_secret("Pairing code")?)?).await,
        Some(Command::PairingCode) => {
            let code = Config::load().await?.pairing.to_code()?;
            Ok(writeln!(std::io::stdout(), "{code}")?)
        },
        None => run().await,
    }
}

// Functions

/// Not taken as arguments, which other users of the machine can see.
fn read_secret(name: &str) -> anyhow::Result<String> {
    write!(std::io::stderr(), "{name}: ")?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

async fn run() -> anyhow::Result<()> {
    let logger_guard = init_logger(LoggerInitOptions::from_env()?).context("failed to initialize logger")?;
    let Config {
        max_content_bytes,
        pairing,
        sync_secrets,
    } = Config::load().await?;

    let _instance_lock = config::lock_instance()?;
    let keys = RoomKeys::derive(&pairing.sync_key);
    let room_id = keys.room_id.clone();
    let clipboard = Arc::new(Clipboard::new(sync_secrets).context("failed to open the clipboard")?);
    let engine = Arc::new(SyncEngine::new(
        Room::new(keys),
        BlobClient::new(&pairing)?,
        Arc::clone(&clipboard),
        ReceivedFiles::open().context("failed to open the directory for received files")?,
        max_content_bytes,
    ));

    let client = ws_io::new_client(pairing, room_id, &engine)?;
    let task_manager = TaskManager::new();
    let client_task = task_manager.spawn_critical(async move |token| {
        client.connect().await;
        let stopped = client.cancel_token();
        tokio::select! {
            () = token.cancelled() => {
                client.disconnect().await;
                Ok(())
            },
            // The server only ends a run for a wrong auth key. In other cases, the client reconnects.
            () = stopped.cancelled() => bail!("the server rejected the auth key"),
        }
    });

    // Not a blocking task, which the runtime would wait for at exit.
    let (watch_ended_tx, watch_ended_rx) = tokio::sync::oneshot::channel();
    let runtime = tokio::runtime::Handle::current();
    std::thread::spawn(move || {
        let _guard = runtime.enter();
        let _ = watch_ended_tx.send(clipboard.watch(|item| engine.handle_local_change(item)));
    });

    let watch_task = task_manager.spawn_critical(async move |token| {
        tokio::select! {
            () = token.cancelled() => Ok(()),
            result = watch_ended_rx => {
                result?.context("failed to watch the clipboard")?;
                bail!("the clipboard is no longer watched")
            },
        }
    });

    task_manager
        .shutdown_on_signal_or_exit(Duration::from_secs(5), &logger_guard)
        .await?;

    client_task.await??;
    watch_task.await?
}
