use std::sync::Arc;

use gpui::{CursorStyle, Modifiers, TestAppContext, point, px};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::ColourOwner;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::settings::{
    ColourChange, SettingChange, Settings, SettingsRequest,
};
use omegaterm_engine::contract::snapshot::{
    Cell, CellColour, CellStyle, PaneSnapshot, SnapshotRow,
};

use crate::support::pointer_style::shown_pointer_style;

use super::panel_tester::PanelTester;

const NEW_COLOUR: Colour = Colour::from_hex(0xf87171);
const FIRST_LETTER: gpui::Point<gpui::Pixels> = point(px(16.0), px(18.0));

fn colour_change(role: ColourRole, colour: Option<Colour>) -> SettingChange {
    SettingChange::Colour(ColourChange { role, colour })
}

fn with_colours(colors: ColourChanges) -> Settings {
    Settings {
        colors,
        ..Settings::default()
    }
}

fn screen_with_a_command(pane: PaneId) -> Event {
    let cell = Cell {
        character: 'g',
        style: CellStyle {
            foreground: CellColour::Role(ColourRole::FishColorKeyword),
            ..CellStyle::default()
        },
        ..Cell::default()
    };
    let row = SnapshotRow {
        cells: vec![cell; 8],
        continues_on_next_row: false,
    };
    Event::Pane {
        pane,
        event: PaneEvent::ScreenChanged(Arc::new(PaneSnapshot {
            output_rows: vec![Arc::new(row)],
            ..PaneSnapshot::default()
        })),
    }
}

#[gpui::test]
fn a_chosen_colour_changes_everything(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);

    window.click("choose-fish_color_command");
    window.click("swatch-#f87171");

    window.assert_changed(&colour_change(
        ColourRole::FishColorCommand,
        Some(NEW_COLOUR),
    ));
}

#[gpui::test]
fn a_colour_for_one_tab_changes_only_its_panes_and_can_be_undone(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let tab = window.shown_tab().id;
    let owner = ColourOwner::Tab(tab);
    let before = window.workspace().own_colours(owner).unwrap();

    window.click("Where the colour changes: This tab");
    window.click("choose-fish_color_command");
    window.click("swatch-#f87171");

    let own = window.workspace().own_colours(owner).unwrap();
    assert_eq!(
        own.colours.get(&ColourRole::FishColorCommand),
        Some(&NEW_COLOUR)
    );
    assert!(window.has_requested(&SettingsRequest::RememberOwnColours(before)));
    let is_recoloured = window.has_sent(|request| {
        matches!(
            request,
            Request::Pane { request: PaneRequest::UseColours(palette), .. }
                if palette.colour(ColourRole::FishColorCommand) == NEW_COLOUR
        )
    });
    assert!(is_recoloured);

    window.press("escape");
    window.click("reset-fish_color_command");
    let own = window.workspace().own_colours(owner).unwrap();
    assert!(own.colours.is_empty());
}

#[gpui::test]
fn hard_to_read_colours_are_fixed_with_one_click(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let role = ColourRole::FishColorCommand;
    let unreadable = Colour::from_hex(0x202030);
    window.use_settings(with_colours(ColourChanges::from([(role, unreadable)])));

    window.click("fix-fish_color_command");

    let is_fixed = window.has_sent(|request| {
        let Request::Settings(SettingsRequest::Change(SettingChange::Colour(change))) = request
        else {
            return false;
        };
        change.role == role && change.colour.is_some_and(|colour| colour != unreadable)
    });
    assert!(is_fixed);
}

#[gpui::test]
fn a_changed_colour_goes_back_to_the_theme(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let role = ColourRole::FishColorQuote;
    assert!(!window.is_on_screen("reset-fish_color_quote"));
    window.use_settings(with_colours(ColourChanges::from([(role, NEW_COLOUR)])));

    window.use_control("Reset Quote to the theme's colour, #e0af68", "enter");

    window.assert_changed_in_one_step(&[colour_change(role, None)]);
}

#[gpui::test]
fn every_section_can_show_all_its_colours(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    assert!(!window.is_on_screen("colour-fish_pager_color_prefix"));

    window.use_control("Show all 37", "enter");
    assert!(window.is_on_screen("colour-fish_pager_color_prefix"));

    window.click("Colours of: Terminal");
    assert!(window.is_on_screen("colour-bright_white"));
    window.click("Colours of: Tab bar");
    assert!(window.is_on_screen("colour-accent"));
    assert!(!window.is_on_screen("show-all-colours"));
}

#[gpui::test]
fn a_click_on_a_word_in_the_terminal_shows_its_colour(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let pane = window.focused_pane();
    window.receive(screen_with_a_command(pane));
    window.click("Colours of: Tab bar");

    let word = window.place_of(&format!("pane-{pane}")).origin + FIRST_LETTER;
    window.cx.simulate_click(word, Modifiers::default());
    window.cx.run_until_parked();

    assert!(window.is_on_screen("colour-fish_color_keyword"));
    let fish = window.accessible("RadioButton", "Fish").unwrap();
    assert_eq!(fish.state("selected"), true);
}

#[gpui::test]
fn the_pointer_over_a_word_is_a_hand_only_on_the_look_page(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let pane = window.focused_pane();
    window.receive(screen_with_a_command(pane));
    let word = window.place_of(&format!("pane-{pane}")).origin + FIRST_LETTER;

    window.move_pointer_to(word);
    assert_eq!(shown_pointer_style(window.cx), CursorStyle::PointingHand);

    window.change(|application, cx| application.open_settings(SettingsPage::General, cx));
    assert_eq!(shown_pointer_style(window.cx), CursorStyle::IBeam);

    window.change(|application, cx| application.open_settings(SettingsPage::Look, cx));
    assert_eq!(shown_pointer_style(window.cx), CursorStyle::PointingHand);

    window.change(|application, cx| application.close_settings(cx));
    assert_eq!(shown_pointer_style(window.cx), CursorStyle::IBeam);
}
