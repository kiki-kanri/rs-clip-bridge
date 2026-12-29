use std::{
    hash::BuildHasher,
    time::Duration,
};

use anyhow::{
    bail,
    ensure,
};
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
        ensure!(
            cfg!(not(target_os = "linux"))
                || ["DISPLAY", "WAYLAND_DISPLAY"]
                    .into_iter()
                    .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty())),
            "no display found; run this in the desktop session, or set DISPLAY, such as DISPLAY=:0"
        );

        Ok(Self {
            hasher: foldhash::quality::RandomState::default(),
            state: parking_lot::Mutex::new(State {
                clipboard: arboard::Clipboard::new()?,
                current_hash: None,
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
            let read_failed = item.is_err();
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
            state.current_hash = hash;
            if hash.is_some() && hash == state.ignored_hash {
                return;
            }

            let is_secret = item.as_ref().is_some_and(|item| item.is_secret);
            // Kept after a failed read, because a clipboard manager may be offering the same content again.
            if !read_failed {
                state.ignored_hash = hash.filter(|_| is_secret);
            }

            if is_secret && !self.sync_secrets {
                tracing::info!(component = "clipboard", "not sent, because it is marked as secret");
            }

            on_change(item.filter(|_| self.sync_secrets || !is_secret));
        };

        platform::watch(self, on_item)
    }

    /// Does nothing when the token is cancelled.
    pub(crate) fn write(&self, mut item: ClipboardItem, token: &CancellationToken) -> anyhow::Result<()> {
        if cfg!(target_os = "windows")
            && let Content::Text(text) = &mut item.content
        {
            // Other systems send CRLF as it is, which `write_to` would turn into CR CR LF.
            *text = text.replace("\r\n", "\n");
        }

        let hash = self.hasher.hash_one(&item.content);
        let mut state = self.state.lock();
        if token.is_cancelled() {
            return Ok(());
        }

        // Otherwise two clients that see the same clipboard, such as through a remote desktop, would send each other
        // the same content forever. Only skipped once, because the clipboard may have been cleared unnoticed.
        if state.current_hash.take() == Some(hash) {
            return Ok(());
        }

        retry_while_occupied(|| item.write_to(&mut state.clipboard))?;
        state.current_hash = Some(hash);
        state.ignored_hash = Some(hash);
        Ok(())
    }
}

pub(crate) struct ClipboardItem {
    pub(crate) content: Content,
    /// Marked by a password manager.
    pub(crate) is_secret: bool,
}

impl ClipboardItem {
    fn write_to(&self, clipboard: &mut arboard::Clipboard) -> anyhow::Result<()> {
        if cfg!(target_os = "windows") && matches!(self.content, Content::Files(_)) {
            // Otherwise `arboard` leaves an earlier image on the clipboard.
            clipboard.clear()?;
        }

        let set = clipboard.set();
        let set = if self.is_secret {
            platform::mark_secret(set)
        } else {
            set
        };

        match &self.content {
            // `arboard` leaves out the marker there, so the clipboard history and the cloud would get the image.
            Content::Image(_) if self.is_secret && cfg!(target_os = "windows") => {
                bail!("secret images are not supported on Windows")
            },
            Content::Files(paths) => set.file_list(paths),
            Content::Image(image) => set.image(ImageData {
                width: image.width() as usize,
                height: image.height() as usize,
                bytes: image.as_raw().into(),
            }),
            Content::Text(text) if cfg!(target_os = "windows") => set.text(text.replace('\n', "\r\n")),
            Content::Text(text) => set.text(text),
        }?;

        Ok(())
    }
}

struct State {
    clipboard: arboard::Clipboard,
    /// Of the content that was last read or written, unless a write was skipped since.
    current_hash: Option<u64>,
    /// Of the last content that could be read, when it was written here or is a secret. GNOME offers a secret again
    /// without its marker once the application that owns it exits.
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
        return Ok(Some(Content::Text(if cfg!(target_os = "windows") {
            text.replace("\r\n", "\n")
        } else {
            text
        })));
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

/// Other programs that react to the same change, such as the clipboard history of Windows, may hold the clipboard for
/// longer than the 25 ms that `arboard` waits.
fn retry_while_occupied<T>(mut access: impl FnMut() -> anyhow::Result<T>) -> anyhow::Result<T> {
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    loop {
        match access() {
            Err(error)
                if matches!(error.downcast_ref(), Some(arboard::Error::ClipboardOccupied))
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(10));
            },
            result => return result,
        }
    }
}
