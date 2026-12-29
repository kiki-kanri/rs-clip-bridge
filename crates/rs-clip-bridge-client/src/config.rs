use std::fs::{
    File,
    OpenOptions,
    TryLockError,
};

use anyhow::{
    Context,
    bail,
    ensure,
};
use base64::{
    Engine,
    prelude::BASE64_URL_SAFE_NO_PAD,
};
use pathkit::{
    Path,
    async_fs_ops::AsyncFsOps,
    sync_fs_ops::SyncFsOps,
};
use reqwest::header::HeaderValue;
use serde::{
    Deserialize,
    Serialize,
};
use serde_with::{
    base64::Base64,
    serde_as,
};
use url::Url;

// Structs

/// `scripts/setup-client.ts` edits the file too, so its fields and path have to match there.
#[derive(Deserialize, Serialize)]
pub(crate) struct Config {
    /// Applies to the uncompressed content, in both directions.
    pub(crate) max_content_bytes: u64,
    pub(crate) pairing: Pairing,
    /// Whether to send contents that a password manager marks as secret.
    pub(crate) sync_secrets: bool,
}

impl Config {
    pub(crate) async fn load() -> anyhow::Result<Self> {
        let path = config_path()?;
        let context = || format!("failed to read {path}");
        let json = path
            .read_if_exists()
            .await
            .with_context(context)?
            .context("not set up yet; run the create or join command first")?;

        let config: Self = serde_json::from_slice(&json).with_context(context)?;
        // Users may edit the file.
        config
            .pairing
            .validate()
            .with_context(|| format!("invalid settings in {path}"))?;

        Ok(config)
    }

    /// Refuses to replace an existing configuration, whose sync key may exist nowhere else.
    pub(crate) async fn create(pairing: Pairing) -> anyhow::Result<()> {
        pairing.validate()?;

        let path = config_path()?;
        ensure!(!path.try_exists().await?, "already set up; delete {path} to start over");

        let json = serde_json::to_vec_pretty(&Self {
            max_content_bytes: 100 * 1024 * 1024,
            pairing,
            sync_secrets: false,
        })?;

        path.create_parent_dir_all().await?;
        #[cfg(unix)]
        let written = path.write_atomic_with_mode(json, 0o600).await;
        #[cfg(not(unix))]
        let written = path.write_atomic(json).await;
        written.with_context(|| format!("failed to write {path}"))
    }
}

/// Everything another device needs to join. Whoever has it can read and send clipboard contents.
#[serde_as]
#[derive(Deserialize, Serialize)]
pub(crate) struct Pairing {
    pub(crate) auth_key: String,
    pub(crate) server_url: Url,
    #[serde_as(as = "Base64")]
    pub(crate) sync_key: [u8; 32],
}

impl Pairing {
    pub(crate) fn new(server_url: Url, auth_key: String) -> Self {
        Self {
            auth_key,
            server_url,
            sync_key: rand::random(),
        }
    }

    pub(crate) fn from_code(code: &str) -> anyhow::Result<Self> {
        let json = BASE64_URL_SAFE_NO_PAD.decode(code).context("invalid pairing code")?;
        serde_json::from_slice(&json).context("invalid pairing code")
    }

    pub(crate) fn to_code(&self) -> anyhow::Result<String> {
        Ok(BASE64_URL_SAFE_NO_PAD.encode(serde_json::to_vec(self)?))
    }

    // Private methods
    fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            matches!(self.server_url.scheme(), "ws" | "wss"),
            "the server URL must start with ws:// or wss://"
        );

        ensure!(
            self.server_url.path() == "/" && self.server_url.query().is_none(),
            "the server URL must not have a path or query"
        );

        ensure!(
            !self.auth_key.is_empty() && HeaderValue::from_bytes(self.auth_key.as_bytes()).is_ok(),
            "the auth key is empty or contains control characters"
        );

        Ok(())
    }
}

// Functions

/// Keeps a second client of the same user from running, which would send every content twice. The system releases the
/// lock when the file is closed, even after a crash. Requires an existing configuration.
pub(crate) fn lock_instance() -> anyhow::Result<File> {
    let path = config_path()?.with_file_name("client.lock");
    let context = || format!("failed to lock {path}");
    let file = path
        .open_with_options_sync(OpenOptions::new().create(true).truncate(false).write(true))
        .with_context(context)?;

    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => bail!("already running"),
        Err(TryLockError::Error(error)) => Err(error).with_context(context),
    }
}

fn config_path() -> anyhow::Result<Path> {
    // Not the roaming directory on Windows, which would copy the keys to other machines.
    let directory = dirs::config_local_dir().context("failed to find the configuration directory")?;
    Ok(Path::from(directory).join("rs-clip-bridge").join("config.json"))
}
