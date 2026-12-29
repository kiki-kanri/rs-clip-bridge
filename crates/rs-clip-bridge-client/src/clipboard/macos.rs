use arboard::{
    Set,
    SetExtApple,
};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::ns_string;

pub(super) use super::master::watch;

// Functions
pub(super) fn change_count() -> u64 {
    NSPasteboard::generalPasteboard().changeCount() as u64
}

pub(super) fn is_secret() -> bool {
    NSPasteboard::generalPasteboard()
        .types()
        .is_some_and(|types| types.containsObject(ns_string!("org.nspasteboard.ConcealedType")))
}

pub(super) fn mark_secret(set: Set<'_>) -> Set<'_> {
    set.exclude_from_history()
}
