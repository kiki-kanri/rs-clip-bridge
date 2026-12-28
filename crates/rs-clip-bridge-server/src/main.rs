use std::{
    sync::{
        Arc,
        LazyLock,
    },
    time::Duration,
};

use anyhow::Context;
use axum::{
    Router,
    http::StatusCode,
    routing::get,
    serve,
};
use kikiutils::{
    env,
    global_allocator::GlobalAllocator,
    logger::{
        init_logger,
        options::LoggerInitOptions,
    },
    task::manager::TaskManager,
};
use tokio::net::TcpListener;

mod auth;
mod blobs;
mod ws_io;

use self::{
    blobs::store::BlobStore,
    ws_io::WS_IO_SERVER,
};

// Constants/Statics
static APP_TASK_MANAGER: LazyLock<TaskManager> = LazyLock::new(TaskManager::new);

#[global_allocator]
static GLOBAL: GlobalAllocator = GlobalAllocator;

// Main
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Production gets its environment from the container.
    if cfg!(debug_assertions)
        && let Err(error) = dotenvy::from_filename("./.env.development.local")
        && !error.not_found()
    {
        return Err(error).context("failed to load development environment file");
    }

    let logger_guard = init_logger(LoggerInitOptions::from_env()?).context("failed to initialize logger")?;

    auth::init_auth_keys()?;
    let host = env::required("RS_CLIP_BRIDGE_HOST")?;
    let port: u16 = env::required_parse("RS_CLIP_BRIDGE_PORT")?;
    let listener = TcpListener::bind((host.as_str(), port))
        .await
        .with_context(|| format!("failed to bind {host}:{port}"))?;

    // After binding, so that starting a second instance by mistake fails before it deletes the blobs of the first.
    let blob_store = Arc::new(BlobStore::from_env().await?);
    tracing::info!(component = "server", addr = %listener.local_addr()?, "listening");

    let server_task = APP_TASK_MANAGER.spawn_critical(async move |token| {
        let app = Router::new()
            .route("/health", get(StatusCode::OK))
            .merge(blobs::routes::router(blob_store))
            .layer(ws_io::init_and_get_tower_layer());

        // Axum does not wait for upgraded connections, so close those first.
        let shutdown = async move {
            token.cancelled().await;
            WS_IO_SERVER.shutdown().await;
        };

        serve(listener, app).with_graceful_shutdown(shutdown).await
    });

    // Below Docker's default stop timeout of 10 seconds.
    APP_TASK_MANAGER
        .shutdown_on_signal_or_exit(Duration::from_secs(5), &logger_guard)
        .await?;

    server_task.await??;
    tracing::info!(component = "shutdown", "complete");
    Ok(())
}
