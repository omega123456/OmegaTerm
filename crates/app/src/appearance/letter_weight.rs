#[cfg(target_os = "macos")]
pub fn keep_letters_as_thin_as_designed() {
    use objc2_foundation::{NSDictionary, NSNumber, NSUserDefaults, ns_string};

    let never_thicken = NSNumber::new_i32(0);
    let defaults = NSDictionary::from_slices(
        &[ns_string!("AppleFontSmoothing")],
        &[never_thicken.as_ref()],
    );
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&defaults) };
}

#[cfg(windows)]
pub const fn keep_letters_as_thin_as_designed() {}
