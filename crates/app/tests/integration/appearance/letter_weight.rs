use gpui::{PlatformTextSystem as _, white};
use gpui_platform_apple::AppleTextSystem;
use objc2_foundation::{
    NSArgumentDomain, NSDictionary, NSNumber, NSString, NSUserDefaults, ns_string,
};
use omegaterm_app::appearance::keep_letters_as_thin_as_designed;

const MEDIUM_THICKENING: i32 = 2;
const MOST_THICKENING: u8 = 4;

fn choose_in_the_system(thickening: i32) {
    let number = NSNumber::new_i32(thickening);
    let choice = NSDictionary::<NSString>::from_slices(
        &[ns_string!("AppleFontSmoothing")],
        &[number.as_ref()],
    );
    let domain = unsafe { NSArgumentDomain };
    unsafe { NSUserDefaults::standardUserDefaults().setVolatileDomain_forName(&choice, domain) };
}

fn thickening_of_white_letters() -> u8 {
    AppleTextSystem::new().glyph_dilation_for_color(white())
}

#[test]
fn light_letters_are_not_thickened() {
    keep_letters_as_thin_as_designed();

    assert_eq!(thickening_of_white_letters(), 0);
}

#[test]
fn a_person_who_wants_thicker_letters_gets_them() {
    choose_in_the_system(MEDIUM_THICKENING);

    keep_letters_as_thin_as_designed();

    assert_eq!(thickening_of_white_letters(), MOST_THICKENING);
}
