use windows::Win32::System::DataExchange::{
    GetClipboardSequenceNumber, IsClipboardFormatAvailable, RegisterClipboardFormatW,
};
use windows::Win32::System::Ole::{
    CF_BITMAP, CF_DIB, CF_DIBV5, CF_ENHMETAFILE, CF_HDROP, CF_METAFILEPICT, CF_TIFF, CF_UNICODETEXT,
};
use windows::Win32::UI::Shell::{
    CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORA, CFSTR_FILEDESCRIPTORW, CFSTR_FILENAMEA,
    CFSTR_FILENAMEW, CFSTR_SHELLIDLIST,
};
use windows::core::{PCWSTR, w};

use super::ClipboardFormats;

const IMAGE_FORMATS: [PCWSTR; 8] = [
    w!("PNG"),
    w!("GIF"),
    w!("JFIF"),
    w!("image/svg+xml"),
    w!("image/png"),
    w!("image/gif"),
    w!("image/jpeg"),
    w!("image/webp"),
];
const FILE_FORMATS: [PCWSTR; 6] = [
    CFSTR_FILECONTENTS,
    CFSTR_FILEDESCRIPTORA,
    CFSTR_FILEDESCRIPTORW,
    CFSTR_FILENAMEA,
    CFSTR_FILENAMEW,
    CFSTR_SHELLIDLIST,
];

pub(super) fn change_count() -> Option<u64> {
    let count = unsafe { GetClipboardSequenceNumber() };
    (count != 0).then_some(u64::from(count))
}

pub(super) fn formats() -> Option<ClipboardFormats> {
    let has_plain_text = offers_format(u32::from(CF_UNICODETEXT.0));
    if !has_plain_text {
        return Some(ClipboardFormats::default());
    }
    let images = [
        CF_BITMAP,
        CF_DIB,
        CF_DIBV5,
        CF_ENHMETAFILE,
        CF_METAFILEPICT,
        CF_TIFF,
    ];
    let has_standard_image = images
        .iter()
        .any(|format| offers_format(u32::from(format.0)));
    let has_image = has_standard_image || offers_registered_format(&IMAGE_FORMATS)?;
    let has_files =
        offers_format(u32::from(CF_HDROP.0)) || offers_registered_format(&FILE_FORMATS)?;
    Some(ClipboardFormats {
        has_plain_text,
        has_image,
        has_files,
    })
}

fn offers_format(format: u32) -> bool {
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

fn offers_registered_format(formats: &[PCWSTR]) -> Option<bool> {
    for name in formats {
        let format = unsafe { RegisterClipboardFormatW(*name) };
        if format == 0 {
            return None;
        }
        if offers_format(format) {
            return Some(true);
        }
    }
    Some(false)
}
