use arboard::{
    Set,
    SetExtWindows,
};
use clipboard_win::{
    formats::RawData,
    get_clipboard,
    is_format_avail,
    raw::seq_num,
    register_format,
};

pub(super) use super::master::watch;

// Constants/Statics

/// The presence of these formats asks other programs to ignore the clipboard.
const PRESENCE_MARKERS: [&str; 2] = [
    "Clipboard Viewer Ignore",
    "ExcludeClipboardContentFromMonitorProcessing",
];

/// A zero in these formats forbids what they are named after.
const PERMISSION_MARKERS: [&str; 2] = ["CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"];

// Functions
pub(super) fn change_count() -> u64 {
    // Zero without access to the clipboard, which reading it then reports.
    seq_num().map_or(0, |number| u64::from(number.get()))
}

pub(super) fn is_secret() -> bool {
    let available_format = |name: &str| {
        register_format(name)
            .map(u32::from)
            .filter(|&format| is_format_avail(format))
    };

    PRESENCE_MARKERS
        .into_iter()
        .any(|name| available_format(name).is_some())
        || PERMISSION_MARKERS
            .into_iter()
            .filter_map(available_format)
            // A marker that cannot be read counts as a zero.
            .any(|format| !get_clipboard::<Vec<u8>, _>(RawData(format)).is_ok_and(|value| !value.starts_with(&[0; 4])))
}

pub(super) fn mark_secret(set: Set<'_>) -> Set<'_> {
    set.exclude_from_monitoring()
}
