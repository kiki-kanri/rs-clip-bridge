use std::{
    io::Read,
    time::Duration,
};

use anyhow::Context;
use pathkit::{
    Path,
    sync_fs_ops::SyncFsOps,
};
use walkdir::WalkDir;

use super::archive;

// Constants/Statics
const MAX_AGE: Duration = Duration::from_hours(24);
const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

// Structs

/// The directory that keeps received files for pasting, with a subdirectory for each time files were received.
pub(crate) struct ReceivedFiles {
    directory: Path,
}

impl ReceivedFiles {
    pub(crate) fn open() -> anyhow::Result<Self> {
        let cache = dirs::cache_dir().context("failed to find the cache directory")?;
        let directory = Path::from(cache).join("rs-clip-bridge").join("received");
        #[cfg(unix)]
        directory.create_dir_all_with_mode_sync(0o700)?;
        #[cfg(not(unix))]
        directory.create_dir_all_sync()?;

        let received_files = Self {
            directory: directory.canonicalize_sync()?,
        };

        received_files.clean_up();
        Ok(received_files)
    }

    /// Whether these are files that this client put on the clipboard. Their hash cannot tell, because the clipboard may
    /// return another spelling of the same path.
    pub(crate) fn contains(&self, paths: &[Path]) -> bool {
        paths.iter().all(|path| {
            path.canonicalize_sync()
                .is_ok_and(|path| path.starts_with(&self.directory))
        })
    }

    /// Returns the paths to put on the clipboard. Keeps nothing after an error.
    pub(crate) fn unpack(&self, archive: impl Read, max_bytes: u64) -> anyhow::Result<Vec<Path>> {
        let directory = tempfile::tempdir_in(&self.directory)?;
        let paths = archive::unpack(archive, &Path::new(directory.path()), max_bytes)?;
        let _ = directory.keep();
        self.clean_up();
        Ok(paths)
    }

    // Private methods

    /// Removes old files, but never the latest ones, which may still be on the clipboard.
    fn clean_up(&self) {
        if let Err(error) = self.remove_old_directories() {
            tracing::warn!(component = "files", %error, "failed to clean up received files");
        }
    }

    fn remove_old_directories(&self) -> std::io::Result<()> {
        let mut directories = Vec::new();
        for directory in self.directory.read_dir_paths_sync()? {
            directories.push((directory.metadata_sync()?.modified()?, directory));
        }

        directories.sort_unstable();
        let Some((_, latest)) = directories.pop() else {
            return Ok(());
        };

        let mut total = size(&latest);
        for (modified, directory) in directories.into_iter().rev() {
            total += size(&directory);
            if total > MAX_TOTAL_BYTES || modified.elapsed().is_ok_and(|age| age > MAX_AGE) {
                directory.remove_dir_all_sync()?;
            }
        }

        Ok(())
    }
}

// Functions
fn size(directory: &Path) -> u64 {
    WalkDir::new(directory)
        .into_iter()
        .filter_map(|entry| Some(entry.ok()?.metadata().ok()?.len()))
        .sum()
}
