use std::{
    io,
    sync::Arc,
    time::Duration,
};

use anyhow::Context;
use axum::body::BodyDataStream;
use foldhash::HashMap;
use futures_util::StreamExt;
use kikiutils::env;
use pathkit::{
    Path,
    async_fs_ops::AsyncFsOps,
    sync_fs_ops::SyncFsOps,
};
use tokio::{
    fs::{
        File,
        OpenOptions,
    },
    io::AsyncWriteExt,
    sync::{
        OwnedSemaphorePermit,
        Semaphore,
    },
};

// Constants/Statics
const BLOB_LIFETIME: Duration = Duration::from_mins(10);
const MAX_CONCURRENT_UPLOADS: usize = 16;
const UPLOAD_IDLE_TIMEOUT: Duration = Duration::from_secs(30);

// Enums
#[derive(Debug, thiserror::Error)]
pub(crate) enum UploadError {
    #[error("too many concurrent uploads")]
    Busy,
    #[error("upload interrupted")]
    Interrupted(#[source] axum::Error),
    #[error("failed to store the blob")]
    Io(#[from] io::Error),
    #[error("upload stalled")]
    Stalled,
    #[error("blob storage is full")]
    StorageFull,
    #[error("blob is too large")]
    TooLarge,
}

// Structs

/// An encrypted file on disk. Dropping the last reference deletes it and releases its space.
#[must_use]
pub(crate) struct Blob {
    path: Path,
    /// One permit per byte.
    space: OwnedSemaphorePermit,
}

impl Blob {
    pub(crate) async fn open(&self) -> io::Result<File> {
        self.path.open().await
    }

    pub(crate) fn size(&self) -> usize {
        self.space.num_permits()
    }
}

impl Drop for Blob {
    fn drop(&mut self) {
        if let Err(error) = self.path.remove_file_if_exists_sync() {
            tracing::error!(component = "blobs", %error, "failed to delete a blob");
        }
    }
}

pub(crate) struct BlobStore {
    blobs: parking_lot::Mutex<HashMap<String, Arc<Blob>>>,
    dir: Path,
    free_space: Arc<Semaphore>,
    max_blob_bytes: usize,
    upload_slots: Semaphore,
}

impl BlobStore {
    pub(crate) async fn from_env() -> anyhow::Result<Self> {
        // A subdirectory of its own, because it is emptied.
        let dir = Path::new(env::required("RS_CLIP_BRIDGE_BLOB_DIR")?).join("rs-clip-bridge-blobs");
        dir.empty_dir()
            .await
            .with_context(|| format!("failed to prepare the blob directory {dir}"))?;

        Ok(Self {
            blobs: parking_lot::Mutex::default(),
            dir,
            free_space: Arc::new(Semaphore::new(env::required_parse(
                "RS_CLIP_BRIDGE_BLOB_MAX_TOTAL_BYTES",
            )?)),
            max_blob_bytes: env::required_parse("RS_CLIP_BRIDGE_BLOB_MAX_BYTES")?,
            upload_slots: Semaphore::new(MAX_CONCURRENT_UPLOADS),
        })
    }

    pub(crate) fn find_blob(&self, id: &str) -> Option<Arc<Blob>> {
        self.blobs.lock().get(id).cloned()
    }

    pub(crate) async fn upload(self: &Arc<Self>, mut body: BodyDataStream) -> anyhow::Result<String, UploadError> {
        let _slot = self.upload_slots.try_acquire().map_err(|_| UploadError::Busy)?;
        let id = format!("{:032x}", rand::random::<u128>());
        let mut blob = Blob {
            path: self.dir.join(&id),
            space: self.reserve_space(0)?,
        };

        let mut file = blob
            .path
            .open_with_options(OpenOptions::new().write(true).create_new(true))
            .await?;

        while let Some(chunk) = tokio::time::timeout(UPLOAD_IDLE_TIMEOUT, body.next())
            .await
            .map_err(|_| UploadError::Stalled)?
        {
            let chunk = chunk.map_err(UploadError::Interrupted)?;
            if blob.size() + chunk.len() > self.max_blob_bytes {
                return Err(UploadError::TooLarge);
            }

            blob.space.merge(self.reserve_space(chunk.len())?);
            file.write_all(&chunk).await?;
        }

        // Tokio files finish writes in the background, and dropping one discards their errors.
        file.flush().await?;

        self.publish(id.clone(), blob);
        Ok(id)
    }

    // Private methods
    fn publish(self: &Arc<Self>, id: String, blob: Blob) {
        self.blobs.lock().insert(id.clone(), Arc::new(blob));

        let store = Arc::clone(self);
        tokio::task::spawn(async move {
            tokio::time::sleep(BLOB_LIFETIME).await;
            // Bound, so the file is deleted after the lock is released.
            let _expired = store.blobs.lock().remove(&id);
        });
    }

    fn reserve_space(&self, bytes: usize) -> anyhow::Result<OwnedSemaphorePermit, UploadError> {
        let permits = u32::try_from(bytes).expect("a body chunk is far below 4 GiB");
        Arc::clone(&self.free_space)
            .try_acquire_many_owned(permits)
            .map_err(|_| UploadError::StorageFull)
    }
}
