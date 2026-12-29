//! Watches the clipboard of the systems that count its changes.

use std::time::Duration;

use clipboard_master::{
    CallbackResult,
    ClipboardHandler,
    Master,
};

use super::{
    Clipboard,
    ClipboardItem,
    platform,
};

// Structs
struct Handler<'a, F> {
    clipboard: &'a Clipboard,
    last_count: Option<u64>,
    on_change: F,
}

impl<F> Handler<'_, F> {
    fn read_item(&self) -> anyhow::Result<Option<ClipboardItem>> {
        // Windows does not keep two threads of one process from opening the clipboard at the same time, which breaks a
        // write in progress.
        let mut state = self.clipboard.state.lock();
        let content = super::retry_while_occupied(|| super::read_content(&mut state.clipboard, true, true))?;
        Ok(content.map(|content| ClipboardItem {
            content,
            is_secret: platform::is_secret(),
        }))
    }
}

impl<F: FnMut(anyhow::Result<Option<ClipboardItem>>)> ClipboardHandler for Handler<'_, F> {
    fn on_clipboard_change(&mut self) -> CallbackResult {
        if cfg!(target_os = "windows") {
            // Some programs open the clipboard again right after a copy, and would fail if this client had it open.
            std::thread::sleep(Duration::from_millis(50));
        }

        // One copy can cause several notifications, which may arrive while the content is being read.
        loop {
            let count = platform::change_count();
            if self.last_count == Some(count) {
                return CallbackResult::Next;
            }

            self.last_count = Some(count);
            let item = self.read_item();
            // Otherwise the content and its secret marker may come from different changes.
            if platform::change_count() == count {
                (self.on_change)(item);
            }
        }
    }
}

// Functions
pub(super) fn watch(
    clipboard: &Clipboard,
    on_change: impl FnMut(anyhow::Result<Option<ClipboardItem>>),
) -> anyhow::Result<()> {
    let mut master = Master::new(Handler {
        clipboard,
        last_count: None,
        on_change,
    })?;

    Ok(master.run()?)
}
