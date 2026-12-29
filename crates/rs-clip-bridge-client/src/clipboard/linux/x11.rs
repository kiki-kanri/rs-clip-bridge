use std::time::Duration;

use anyhow::{
    Context,
    ensure,
};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xfixes::{
            ConnectionExt as _,
            SelectionEventMask,
        },
        xproto::{
            Atom,
            AtomEnum,
            ConnectionExt as _,
            CreateWindowAux,
            WindowClass,
        },
    },
    wrapper::ConnectionExt as _,
};

use super::{
    SECRET_HINT_MIME_TYPE,
    URI_LIST_MIME_TYPE,
};
use crate::{
    clipboard,
    clipboard::ClipboardItem,
};

// Structs

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        TARGETS,
        PNG: b"image/png",
        SECRET_HINT: SECRET_HINT_MIME_TYPE.as_bytes(),
        URI_LIST: URI_LIST_MIME_TYPE.as_bytes(),
        // The text formats that `arboard` reads.
        STRING,
        TEXT,
        TEXT_PLAIN: b"text/plain",
        TEXT_PLAIN_UTF8_LOWER: b"text/plain;charset=utf-8",
        TEXT_PLAIN_UTF8_UPPER: b"text/plain;charset=UTF-8",
        UTF8_STRING,
    }
}

// Functions
pub(super) fn watch(mut on_change: impl FnMut(anyhow::Result<Option<ClipboardItem>>)) -> anyhow::Result<()> {
    let mut clipboard = arboard::Clipboard::new()?;
    let (connection, screen) = x11rb::connect(None)?;
    let atoms = Atoms::new(&connection)?.reply()?;
    connection.xfixes_query_version(5, 0)?.reply()?;
    connection
        .xfixes_select_selection_input(
            connection.setup().roots[screen].root,
            atoms.CLIPBOARD,
            SelectionEventMask::SET_SELECTION_OWNER,
        )?
        .check()?;

    let mut event = connection.wait_for_event()?;
    loop {
        if let Event::XfixesSelectionNotify(notification) = event
            && notification.owner != x11rb::NONE
        {
            let item = read_item(&mut clipboard, &atoms);
            // Every event from before the reply has arrived once this returns.
            connection.sync()?;
            if let Some(newer_event @ Event::XfixesSelectionNotify(_)) = connection.poll_for_event()? {
                // The content and its formats may come from different owners.
                event = newer_event;
                continue;
            }

            on_change(item);
        }

        event = connection.wait_for_event()?;
    }
}

fn read_item(clipboard: &mut arboard::Clipboard, atoms: &Atoms) -> anyhow::Result<Option<ClipboardItem>> {
    let formats = read_formats(atoms)?;
    let has_text = [
        atoms.STRING,
        atoms.TEXT,
        atoms.TEXT_PLAIN,
        atoms.TEXT_PLAIN_UTF8_LOWER,
        atoms.TEXT_PLAIN_UTF8_UPPER,
        atoms.UTF8_STRING,
    ]
    .iter()
    .any(|format| formats.contains(format));

    // Some owners, such as xclip, answer any request with whatever they have, which `arboard` treats as an error.
    let mut read = || clipboard::read_content(clipboard, formats.contains(&atoms.URI_LIST), has_text);
    let content = if formats.contains(&atoms.PNG) {
        // `arboard` finds no content when the owner pauses for 10 ms between two parts of a large image.
        let content = (0..3)
            .find_map(|_| read().transpose())
            .context("the application that owns the clipboard did not send the image")??;

        Some(content)
    } else {
        read()?
    };

    Ok(content.map(|content| ClipboardItem {
        content,
        is_secret: formats.contains(&atoms.SECRET_HINT),
    }))
}

/// Requests the formats on offer, which `arboard` cannot list.
fn read_formats(atoms: &Atoms) -> anyhow::Result<Vec<Atom>> {
    // A new connection cannot receive the late reply to an earlier request.
    let (connection, screen) = x11rb::connect(None)?;
    let window = connection.generate_id()?;
    let screen = &connection.setup().roots[screen];
    connection.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        window,
        screen.root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        x11rb::COPY_FROM_PARENT,
        &CreateWindowAux::new(),
    )?;

    connection.convert_selection(
        window,
        atoms.CLIPBOARD,
        atoms.TARGETS,
        atoms.TARGETS,
        x11rb::CURRENT_TIME,
    )?;

    connection.flush()?;
    // The application that owns the clipboard may hang. As long as `arboard` waits for the content.
    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    let property = loop {
        match connection.poll_for_event()? {
            Some(Event::SelectionNotify(notification)) => break notification.property,
            Some(_) => {},
            None => {
                ensure!(
                    std::time::Instant::now() < deadline,
                    "the application that owns the clipboard does not respond"
                );

                std::thread::sleep(Duration::from_millis(1));
            },
        }
    };

    if property == x11rb::NONE {
        return Ok(Vec::new());
    }

    let reply = connection
        .get_property(false, window, property, AtomEnum::ANY, 0, u32::MAX)?
        .reply()?;

    Ok(reply.value32().into_iter().flatten().collect())
}
