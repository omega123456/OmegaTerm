use gpui::Hsla;
use omegaterm_app::appearance::{Appearance, SystemLook, WindowColours};
use omegaterm_engine::contract::settings::{LookSettings, Settings, ThemeName};

pub struct PlaceOfButtons {
    pub name: &'static str,
    pub colour: Hsla,
}

pub fn colours_of(theme: ThemeName) -> WindowColours {
    let settings = Settings {
        look: LookSettings {
            theme,
            follow_system: false,
            opacity: 100,
            ..LookSettings::default()
        },
        ..Settings::default()
    };
    *Appearance::new(&settings, SystemLook { is_dark: true }).colours()
}

pub fn places_of_buttons(colours: &WindowColours) -> [PlaceOfButtons; 7] {
    [
        ("terminal", colours.terminal),
        ("tab bar", colours.tab_bar),
        ("header of the active pane", colours.see_through.raised),
        ("pop-up", colours.raised),
        ("notice strip", colours.strip),
        ("segmented choice", colours.tab_bar.blend(colours.hover)),
        (
            "segmented choice in a pop-up",
            colours.raised.blend(colours.hover),
        ),
    ]
    .map(|(name, colour)| PlaceOfButtons { name, colour })
}
