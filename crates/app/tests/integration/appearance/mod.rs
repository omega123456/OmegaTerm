#[cfg(target_os = "macos")]
mod letter_weight;
mod readable_window;
mod theme_colours;
mod visible_clicks;

use std::sync::Arc;

use gpui::{TestAppContext, WindowBackgroundAppearance};
use omegaterm_app::appearance::{Appearance, SystemLook, theme_in_use};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges, ColourPalette};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::layout::{ColourOwner, OwnColours};
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::settings::{LookSettings, Settings, ThemeName};
use omegaterm_engine::settings::themes::palette_with_changes;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const DARK: SystemLook = SystemLook { is_dark: true };
const LIGHT: SystemLook = SystemLook { is_dark: false };
const OWN_COLOUR: Colour = Colour::from_hex(0x10_20_30);

fn settings_with(look: LookSettings) -> Settings {
    Settings {
        look,
        ..Settings::default()
    }
}

fn following_the_system() -> Settings {
    settings_with(LookSettings {
        follow_system: true,
        ..LookSettings::default()
    })
}

fn palette_of(theme: ThemeName) -> ColourPalette {
    palette_with_changes(theme, [])
}

fn last_colours_sent(window: &WindowTester<'_>) -> Arc<ColourPalette> {
    window
        .requests
        .all()
        .into_iter()
        .rev()
        .find_map(|request| match request {
            Request::Pane {
                request: PaneRequest::UseColours(palette),
                ..
            } => Some(palette),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_theme_follows_the_system_only_when_asked() {
    let following = following_the_system();

    assert_eq!(theme_in_use(&following, DARK), ThemeName::DARK_SYSTEM);
    assert_eq!(theme_in_use(&following, LIGHT), ThemeName::LIGHT_SYSTEM);
    let chosen = Settings::default();
    assert_eq!(theme_in_use(&chosen, LIGHT), chosen.look.theme);
}

#[test]
fn blur_needs_a_see_through_window() {
    let background_with = |opacity, blur| {
        let look = LookSettings {
            opacity,
            blur,
            ..LookSettings::default()
        };
        Appearance::new(&settings_with(look), DARK).window_background()
    };

    assert_eq!(
        background_with(100, true),
        WindowBackgroundAppearance::Opaque
    );
    assert_eq!(
        background_with(80, true),
        WindowBackgroundAppearance::Blurred
    );
    assert_eq!(
        background_with(80, false),
        WindowBackgroundAppearance::Transparent
    );
}

#[test]
fn the_lifted_header_is_as_see_through_as_the_other_headers() {
    for opacity in [60, 80, 100] {
        let look = LookSettings {
            opacity,
            ..LookSettings::default()
        };
        let appearance = Appearance::new(&settings_with(look), DARK);
        let surfaces = appearance.colours().see_through;

        assert_eq!(surfaces.raised.a.to_bits(), surfaces.tab_bar.a.to_bits());
    }
}

#[gpui::test]
fn open_panes_change_colours_with_the_system(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        settings: following_the_system(),
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);

    window.change(|application, cx| application.use_system_look(DARK, cx));
    assert_eq!(
        *last_colours_sent(&window),
        palette_of(ThemeName::DARK_SYSTEM)
    );

    window.change(|application, cx| application.use_system_look(LIGHT, cx));
    assert_eq!(
        *last_colours_sent(&window),
        palette_of(ThemeName::LIGHT_SYSTEM)
    );
}

#[gpui::test]
fn the_colours_of_a_tab_change_its_panes_and_not_the_tab_bar(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tab = window.shown_tab().id;
    let colours = ColourChanges::from([
        (ColourRole::Background, OWN_COLOUR),
        (ColourRole::TabBar, OWN_COLOUR),
    ]);
    window.receive(Event::OwnColoursRestored(OwnColours {
        owner: ColourOwner::Tab(tab),
        colours,
    }));

    let sent = last_colours_sent(&window);

    let usual = ColourPalette::default();
    assert_eq!(sent.colour(ColourRole::Background), OWN_COLOUR);
    assert_eq!(
        sent.colour(ColourRole::TabBar),
        usual.colour(ColourRole::TabBar)
    );
}
