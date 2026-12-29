use std::hash::BuildHasher;

use anyhow::bail;
use arboard::ImageData;
use image::RgbaImage;
use pathkit::Path;
use tokio_util::sync::CancellationToken;

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod master;
#[cfg_attr(target_os = "linux", path = "linux/mod.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(target_os = "windows", path = "windows.rs")]
mod platform;

use crate::content::Content;

// Structs
pub(crate) struct Clipboard {
    hasher: foldhash::quality::RandomState,
    state: parking_lot::Mutex<State>,
    sync_secrets: bool,
}

impl Clipboard {
    pub(crate) fn new(sync_secrets: bool) -> anyhow::Result<Self> {
        Ok(Self {
            hasher: foldhash::quality::RandomState::default(),
            state: parking_lot::Mutex::new(State {
                clipboard: arboard::Clipboard::new()?,
                ignored_hash: None,
            }),
            sync_secrets,
        })
    }

    /// Blocks for as long as the clipboard can be watched. Reports `None` for a change that is not synced.
    ///
    /// `on_change` runs under the same lock as [`Self::write`], so a write it cancels cannot replace the change.
    pub(crate) fn watch(&self, on_change: impl Fn(Option<ClipboardItem>)) -> anyhow::Result<()> {
        let on_item = |item: anyhow::Result<Option<ClipboardItem>>| {
            let item = item.unwrap_or_else(|error| {
                tracing::warn!(
                    component = "clipboard",
                    error = format_args!("{error:#}"),
                    "failed to read the clipboard"
                );

                None
            });

            let hash = item.as_ref().map(|item| self.hasher.hash_one(&item.content));
            let mut state = self.state.lock();
            if hash.is_some() && hash == state.ignored_hash {
                return;
            }

            let is_secret = item.as_ref().is_some_and(|item| item.is_secret);
            state.ignored_hash = if is_secret { hash } else { None };
            on_change(item.filter(|_| self.sync_secrets || !is_secret));
        };

        platform::watch(self, on_item)
    }

    /// Does nothing when the token is cancelled.
    pub(crate) fn write(&self, item: ClipboardItem, token: &CancellationToken) -> anyhow::Result<()> {
        let hash = self.hasher.hash_one(&item.content);
        let mut state = self.state.lock();
        if token.is_cancelled() {
            return Ok(());
        }

        if cfg!(target_os = "windows") && matches!(item.content, Content::Files(_)) {
            // Otherwise `arboard` leaves an earlier image on the clipboard.
            state.clipboard.clear()?;
        }

        let set = state.clipboard.set();
        let set = if item.is_secret {
            platform::mark_secret(set)
        } else {
            set
        };

        match item.content {
            // `arboard` leaves out the marker there, so the clipboard history and the cloud would get the image.
            Content::Image(_) if item.is_secret && cfg!(target_os = "windows") => {
                bail!("secret images are not supported on Windows")
            },
            Content::Files(paths) => set.file_list(&paths),
            Content::Image(image) => set.image(ImageData {
                width: image.width() as usize,
                height: image.height() as usize,
                bytes: image.into_raw().into(),
            }),
            Content::Text(text) => set.text(text),
        }?;

        state.ignored_hash = Some(hash);
        Ok(())
    }
}

pub(crate) struct ClipboardItem {
    pub(crate) content: Content,
    /// Marked by a password manager.
    pub(crate) is_secret: bool,
}

struct State {
    clipboard: arboard::Clipboard,
    /// Of the last content when it was written here or is a secret. GNOME offers a secret again without its marker once
    /// the application that owns it exits.
    ignored_hash: Option<u64>,
}

// Functions

/// Prefers files, because file managers attach their paths as text, and text to images, because spreadsheets attach an
/// image to copied cells.
fn read_content(
    clipboard: &mut arboard::Clipboard,
    may_have_files: bool,
    may_have_text: bool,
) -> anyhow::Result<Option<Content>> {
    if may_have_files
        && let Some(paths) = if_available(clipboard.get().file_list())?
        && !paths.is_empty()
    {
        return Ok(Some(Content::Files(paths.into_iter().map(Path::from).collect())));
    }

    if may_have_text
        && let Some(text) = if_available(clipboard.get_text())?
        && !text.is_empty()
    {
        return Ok(Some(Content::Text(text)));
    }

    Ok(if_available(clipboard.get_image())?.and_then(|image| {
        RgbaImage::from_raw(
            image.width.try_into().ok()?,
            image.height.try_into().ok()?,
            image.bytes.into_owned(),
        )
        .map(Content::Image)
    }))
}

fn if_available<T>(result: anyhow::Result<T, arboard::Error>) -> anyhow::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(arboard::Error::ContentNotAvailable) => Ok(None),
        Err(error) => Err(error.into()),
    }
}
