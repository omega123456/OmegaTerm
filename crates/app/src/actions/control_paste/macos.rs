use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypeString};
use objc2_foundation::{NSArray, ns_string};

use super::ClipboardFormats;

pub(super) fn change_count() -> Option<u64> {
    u64::try_from(NSPasteboard::generalPasteboard().changeCount()).ok()
}

pub(super) fn formats() -> Option<ClipboardFormats> {
    let pasteboard = NSPasteboard::generalPasteboard();
    let types = pasteboard.types()?;
    let image_types = NSArray::from_slice(&[ns_string!("public.image")]);
    let file_types = [
        unsafe { NSPasteboardTypeFileURL },
        ns_string!("NSFilenamesPboardType"),
        ns_string!("com.apple.pasteboard.promised-file-url"),
        ns_string!("com.apple.pasteboard.promised-file-content-type"),
    ];
    Some(ClipboardFormats {
        has_plain_text: types.containsObject(unsafe { NSPasteboardTypeString }),
        has_image: pasteboard.canReadItemWithDataConformingToTypes(&image_types),
        has_files: file_types
            .iter()
            .any(|file_type| types.containsObject(file_type)),
    })
}
