use std::{
    os::fd::OwnedFd,
    time::Duration,
};

use anyhow::Context;
use image::ImageFormat;
use pathkit::Path;
use tokio::{
    io::AsyncReadExt,
    net::unix::pipe,
    runtime::Handle,
};
use url::Url;
use wl_clipboard_rs::watch::{
    ClipboardEvent,
    Offer,
    Watcher,
};

use super::{
    SECRET_HINT_MIME_TYPE,
    URI_LIST_MIME_TYPE,
};
use crate::{
    clipboard::ClipboardItem,
    content::Content,
};

// Constants/Statics
const IMAGE_MIME_TYPE: &str = "image/png";

/// The application that owns the clipboard may hang.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

/// In order of preference.
const TEXT_MIME_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

// Functions
pub(super) fn watch(
    mut watcher: Watcher,
    mut on_change: impl FnMut(anyhow::Result<Option<ClipboardItem>>),
) -> anyhow::Result<()> {
    // The first event is the selection from before the start.
    watcher.next_event()?;
    while let Some(event) = watcher.next_event()? {
        if let ClipboardEvent::Changed {
            mime_types, mut offer, ..
        } = event
        {
            on_change(read_item(&mime_types, &mut offer));
        }
    }

    Ok(())
}

fn read_item(mime_types: &[String], offer: &mut Offer<'_>) -> anyhow::Result<Option<ClipboardItem>> {
    let find = |wanted: &str| {
        mime_types
            .iter()
            .find(|mime_type| mime_type.eq_ignore_ascii_case(wanted))
    };

    let mut content = None;
    if let Some(mime_type) = find(URI_LIST_MIME_TYPE) {
        content = Some(parse_uri_list(&String::from_utf8(read(offer, mime_type)?)?))
            .filter(|paths| !paths.is_empty())
            .map(Content::Files);
    }

    if content.is_none()
        && let Some(mime_type) = TEXT_MIME_TYPES.into_iter().find_map(find)
    {
        content = Some(String::from_utf8(read(offer, mime_type)?)?)
            .filter(|text| !text.is_empty())
            .map(Content::Text);
    }

    if content.is_none()
        && let Some(mime_type) = find(IMAGE_MIME_TYPE)
    {
        let image = image::load_from_memory_with_format(&read(offer, mime_type)?, ImageFormat::Png)?;
        content = Some(Content::Image(image.into_rgba8()));
    }

    Ok(content.map(|content| ClipboardItem {
        content,
        is_secret: find(SECRET_HINT_MIME_TYPE).is_some(),
    }))
}

/// Leaves out links to websites, which browsers offer in this format too.
fn parse_uri_list(uri_list: &str) -> Vec<Path> {
    uri_list
        .lines()
        .filter_map(|line| Url::parse(line).ok())
        // `to_file_path` would also take the path of a link to localhost.
        .filter(|url| url.scheme() == "file")
        .filter_map(|url| Some(url.to_file_path().ok()?.into()))
        .collect()
}

fn read(offer: &mut Offer<'_>, mime_type: &str) -> anyhow::Result<Vec<u8>> {
    let pipe = OwnedFd::from(offer.receive(mime_type)?);
    Handle::current().block_on(async {
        let mut bytes = Vec::new();
        let mut reader = pipe::Receiver::from_owned_fd(pipe)?;
        tokio::time::timeout(READ_TIMEOUT, reader.read_to_end(&mut bytes))
            .await
            .context("the application that owns the clipboard does not respond")??;

        Ok(bytes)
    })
}
