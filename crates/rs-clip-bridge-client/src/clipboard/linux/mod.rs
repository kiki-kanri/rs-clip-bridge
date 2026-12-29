use arboard::{
    Set,
    SetExtLinux,
};
use wl_clipboard_rs::{
    paste::Seat,
    watch::{
        ClipboardType,
        Watcher,
    },
};

mod wayland;
mod x11;

use super::{
    Clipboard,
    ClipboardItem,
};

// Constants/Statics

/// Offered by password managers on every desktop, not only on KDE. Its value cannot be relied on, since GNOME passes on
/// an empty one to Xwayland.
const SECRET_HINT_MIME_TYPE: &str = "x-kde-passwordManagerHint";

const URI_LIST_MIME_TYPE: &str = "text/uri-list";

// Functions
pub(super) fn mark_secret(set: Set<'_>) -> Set<'_> {
    set.exclude_from_history()
}

/// Uses X11 when the compositor lacks the data control protocol, as `arboard` does. GNOME passes on changes to Xwayland.
pub(super) fn watch(_: &Clipboard, on_change: impl FnMut(anyhow::Result<Option<ClipboardItem>>)) -> anyhow::Result<()> {
    match Watcher::new(ClipboardType::Regular, Seat::Unspecified) {
        Ok(watcher) => wayland::watch(watcher, on_change),
        Err(error) => {
            tracing::info!(component = "clipboard", %error, "using X11");
            x11::watch(on_change)
        },
    }
}
