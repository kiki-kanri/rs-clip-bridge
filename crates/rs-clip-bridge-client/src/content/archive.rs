//! Packs copied files and directories into one stream, and unpacks what other devices send.

use std::{
    ffi::OsStr,
    io::{
        self,
        Read,
        Write,
    },
    path::{
        Component,
        PathBuf,
    },
};

use anyhow::{
    Context,
    bail,
    ensure,
};
use pathkit::{
    Path,
    sync_fs_ops::SyncFsOps,
};
use tar::{
    Archive,
    Builder,
    EntryType,
    Header,
};
use walkdir::{
    DirEntry,
    WalkDir,
};

use super::ZSTD_LEVEL;

// Constants/Statics

/// Of files and directories together.
const MAX_ENTRIES: usize = 10_000;

// Functions
pub(super) fn pack(paths: &[Path], writer: impl Write) -> anyhow::Result<()> {
    let mut builder = Builder::new(zstd::Encoder::new(writer, ZSTD_LEVEL)?);
    for entry in walk(paths) {
        let (entry, name) = entry?;
        if entry.file_type().is_dir() {
            builder.append_dir(&name, entry.path())?;
            continue;
        }

        let context = || format!("failed to read {}", entry.path().display());
        let file = entry.path().open_sync().with_context(context)?;
        let metadata = file.metadata()?;
        let mut header = Header::new_gnu();
        header.set_metadata(&metadata);

        // The header already states the size, even if the file changes now.
        let mut contents = file.take(metadata.len());
        builder
            .append_data(&mut header, &name, &mut contents)
            .with_context(context)?;

        ensure!(
            contents.limit() == 0,
            "{} was changed meanwhile",
            entry.path().display()
        );
    }

    builder.into_inner()?.finish()?;
    Ok(())
}

/// The size of the files, without any overhead.
pub(super) fn size(paths: &[Path]) -> anyhow::Result<u64> {
    let mut entries = 0;
    let mut size = 0;
    for entry in walk(paths) {
        let (entry, _) = entry?;
        entries += 1;
        ensure!(entries <= MAX_ENTRIES, "more than {MAX_ENTRIES} files and directories");
        if entry.file_type().is_file() {
            size += entry.metadata()?.len();
        }
    }

    ensure!(entries > 0, "nothing but symbolic links or special files");
    Ok(size)
}

/// Returns the paths of the files and directories that were copied. After an error, `directory` is left incomplete.
pub(super) fn unpack(reader: impl Read, directory: &Path, max_bytes: u64) -> anyhow::Result<Vec<Path>> {
    let mut archive = Archive::new(zstd::Decoder::new(reader)?);
    // Names can collide here, on case-insensitive file systems or after `local_component`.
    archive.set_overwrite(false);

    let mut paths = Vec::new();
    let mut size: u64 = 0;
    for (index, entry) in archive.entries()?.enumerate() {
        let mut entry = entry?;
        ensure!(index < MAX_ENTRIES, "more than {MAX_ENTRIES} files and directories");
        size = size.saturating_add(entry.size());
        ensure!(size <= max_bytes, "the files are too large");

        let name = local_name(&entry.path()?)?;
        let path = directory.join(&name);
        // One of the copied items, in its numbered directory.
        if name.components().count() == 2 {
            path.create_parent_dir_all_sync()?;
            paths.push(path.clone());
        }

        match entry.header().entry_type() {
            // `Entry::unpack` would apply the mode, and nothing could be added to a read-only directory.
            EntryType::Directory => path.create_dir_sync()?,
            EntryType::Regular => {
                entry.unpack(&path)?;
            },
            other => bail!("unexpected entry of type {other:?}"),
        }
    }

    // A stream that was cut off is only noticed at its end.
    io::copy(&mut archive.into_inner(), &mut io::sink())?;
    Ok(paths)
}

/// Keeps the name below the directory it is joined to.
fn local_name(name: &std::path::Path) -> anyhow::Result<PathBuf> {
    name.components()
        .map(|component| match component {
            Component::Normal(name) => Ok(local_component(name)),
            _ => bail!("unexpected path {}", name.display()),
        })
        .collect()
}

#[cfg(not(target_os = "windows"))]
fn local_component(name: &OsStr) -> &OsStr {
    name
}

/// Replaces what Windows does not allow, such as the colons in the names of screenshots.
#[cfg(target_os = "windows")]
fn local_component(name: &OsStr) -> String {
    sanitize_filename::sanitize_with_options(
        name.to_string_lossy(),
        sanitize_filename::Options {
            replacement: "_",
            truncate: false,
            windows: true,
        },
    )
}

/// Yields the files and directories with their names in the archive, parents first. Does not follow symbolic links.
///
/// The copied items get a numbered directory each, because those from different places can have the same name.
fn walk(paths: &[Path]) -> impl Iterator<Item = anyhow::Result<(DirEntry, Path)>> {
    paths.iter().enumerate().flat_map(|(index, path)| {
        // Without a trailing slash, which would follow a link.
        WalkDir::new(path.components().as_path())
            .follow_root_links(false)
            .into_iter()
            .filter_entry(|entry| entry.file_type().is_dir() || entry.file_type().is_file())
            .map(move |entry| {
                let entry = entry?;
                let parent = path.parent().context("cannot copy a whole drive")?;
                let name = Path::new(index.to_string()).join(entry.path().strip_prefix(parent)?);
                Ok((entry, name))
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the names as they are, which `Builder::append_data` refuses to do.
    fn archive(entries: &[(&str, EntryType)]) -> Vec<u8> {
        let mut builder = Builder::new(zstd::Encoder::new(Vec::new(), ZSTD_LEVEL).unwrap());
        for (name, entry_type) in entries {
            let mut header = Header::new_gnu();
            header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            header.set_entry_type(*entry_type);
            header.set_mode(0o644);
            header.set_link_name("/etc").unwrap();
            let contents = if entry_type.is_file() { "data" } else { "" };
            header.set_size(contents.len() as u64);
            header.set_cksum();
            builder.append(&header, contents.as_bytes()).unwrap();
        }

        builder.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn rejects_entries_that_could_change_other_files() {
        for (entries, expected) in [
            (&[("../file", EntryType::Regular)][..], "unexpected path ../file"),
            (&[("a/../../file", EntryType::Regular)], "unexpected path a/../../file"),
            (&[("/file", EntryType::Regular)], "unexpected path /file"),
            (&[("link", EntryType::Symlink)], "unexpected entry of type Symlink"),
            (&[("link", EntryType::Link)], "unexpected entry of type Link"),
            (&[("fifo", EntryType::Fifo)], "unexpected entry of type Fifo"),
            (
                &[("same", EntryType::Regular), ("same", EntryType::Regular)],
                "failed to unpack `same`",
            ),
            (
                &[
                    ("a", EntryType::Regular),
                    ("b", EntryType::Regular),
                    ("c", EntryType::Regular),
                ],
                "the files are too large",
            ),
        ] {
            let parent = tempfile::tempdir().unwrap();
            let directory = Path::new(parent.path().join("received"));
            directory.create_dir_sync().unwrap();
            let error = unpack(&archive(entries)[..], &directory, 10).unwrap_err();
            assert!(error.to_string().starts_with(expected), "{error}");
            assert_eq!(Path::new(parent.path()).read_dir_paths_sync().unwrap(), [directory]);
        }
    }
}
