use crate::contract::input::KeyboardLayout;
use crate::contract::settings::OptionKey;

const LAYOUT_PREFIX: &str = "com.apple.keylayout.";
const LAYOUTS_WITHOUT_NEEDED_OPTION_CHARACTERS: [&str; 10] = [
    "US",
    "ABC",
    "USExtended",
    "USInternational-PC",
    "Australian",
    "Colemak",
    "Dvorak",
    "Dvorak-Left",
    "Dvorak-Right",
    "DVORAK-QWERTYCMD",
];

pub fn acts_as_alt(setting: OptionKey, layout: Option<&KeyboardLayout>) -> bool {
    match setting {
        OptionKey::Alt => true,
        OptionKey::Characters => false,
        OptionKey::Automatic => layout.is_some_and(is_us_style),
    }
}

fn is_us_style(layout: &KeyboardLayout) -> bool {
    let name = layout
        .system_name
        .strip_prefix(LAYOUT_PREFIX)
        .unwrap_or(&layout.system_name);
    LAYOUTS_WITHOUT_NEEDED_OPTION_CHARACTERS.contains(&name)
}
