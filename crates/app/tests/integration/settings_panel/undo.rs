use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::TabId;
use omegaterm_engine::contract::layout::{ColourOwner, OwnColours};
use omegaterm_engine::contract::prompt::{
    PromptColour, PromptOrder, PromptPart, PromptSettings, PromptSymbol,
};
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{
    LookSettings, Settings, SettingsRequest, ShortcutChange, ShortcutKeys, ThemeName, UndoStep,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::settings::shortcuts::with_shortcut;

use crate::support::window_tester::AccessibleElement;

use super::panel_tester::PanelTester;

const COMMAND: ColourRole = ColourRole::FishColorCommand;
const RED: Colour = Colour::from_hex(0xff0000);
const UNKNOWN_TAB: u64 = 999;

fn can_be_clicked(button: &AccessibleElement) -> bool {
    let actions = button.state("on_action").as_array();
    actions.is_some_and(|actions| actions.iter().any(|action| action == "Click"))
}

fn takes_back(next_undo: UndoStep, text: &str, window: &mut PanelTester<'_>) {
    window.receive(Event::NextUndoChanged(Some(next_undo)));
    let button = window.accessible("Button", &format!("Undo: {text}"));
    let buttons = window.accessible_elements();
    let undo = buttons
        .iter()
        .find(|element| element.label().starts_with("Undo"));
    assert!(
        button.as_ref().is_some_and(can_be_clicked),
        "{text} is not {:?}",
        undo.map(|button| button.label())
    );
}

fn back_to_the_defaults() -> UndoStep {
    UndoStep::Settings(Arc::new(Settings::default()))
}

fn with_look(look: LookSettings) -> Settings {
    Settings {
        look,
        ..Settings::default()
    }
}

fn with_prompt(prompt: PromptSettings) -> Settings {
    Settings {
        prompt,
        ..Settings::default()
    }
}

#[gpui::test]
fn undo_is_switched_off_when_there_is_nothing_to_undo(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Mouse, cx);

    let undo = window.accessible("Button", "Undo").unwrap();
    assert!(!can_be_clicked(&undo));
    window.click("undo-settings");
    assert!(!window.has_requested(&SettingsRequest::Undo));

    window.receive(Event::NextUndoChanged(Some(back_to_the_defaults())));
    window.receive(Event::NextUndoChanged(None));
    let undo = window.accessible("Button", "Undo").unwrap();
    assert!(!can_be_clicked(&undo));
}

#[gpui::test]
fn undo_steps_back(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Mouse, cx);
    window.receive(Event::NextUndoChanged(Some(back_to_the_defaults())));

    window.click("undo-settings");

    assert!(window.has_requested(&SettingsRequest::Undo));
}

#[gpui::test]
fn undo_names_the_setting_it_takes_back(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let mut look = LookSettings {
        font_size: 14.5,
        ..LookSettings::default()
    };
    window.use_settings(with_look(look.clone()));
    takes_back(back_to_the_defaults(), "font size 14.5", &mut window);

    look.theme = ThemeName::Nord;
    window.use_settings(with_look(look.clone()));
    let text = "theme Nord and font size 14.5";
    takes_back(back_to_the_defaults(), text, &mut window);

    look.blur = false;
    window.use_settings(with_look(look));
    takes_back(back_to_the_defaults(), "theme Nord and 2 more", &mut window);
}

#[gpui::test]
fn undo_names_colours_and_shortcuts(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let red_command = Settings {
        colors: ColourChanges::from([(COMMAND, RED)]),
        ..Settings::default()
    };
    window.use_settings(red_command.clone());
    let text = "colour \"Command\" #ff0000";
    takes_back(back_to_the_defaults(), text, &mut window);

    window.use_settings(Settings::default());
    let text = "colour \"Command\" the theme's colour";
    takes_back(UndoStep::Settings(Arc::new(red_command)), text, &mut window);

    let removed = ShortcutChange {
        platform: Platform::Mac,
        action: ShortcutAction::Zoom,
        keys: ShortcutKeys::Removed,
    };
    window.use_settings(Settings {
        shortcuts: with_shortcut(Settings::default().shortcuts, removed),
        ..Settings::default()
    });
    let text = "shortcut \"Zoom pane, and back\" None";
    takes_back(back_to_the_defaults(), text, &mut window);

    window.use_settings(Settings {
        colors: ColourChanges::from([(COMMAND, RED), (ColourRole::Red, RED)]),
        ..Settings::default()
    });
    takes_back(back_to_the_defaults(), "2 colours", &mut window);
}

#[gpui::test]
fn undo_names_the_parts_of_the_prompt(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);
    let mut prompt = PromptSettings {
        hidden: [PromptPart::Username, PromptPart::Clock].into(),
        ..PromptSettings::default()
    };
    window.use_settings(with_prompt(prompt.clone()));
    takes_back(back_to_the_defaults(), "Username off", &mut window);

    prompt = PromptSettings {
        colors: [(PromptPart::Folder, PromptColour::Blue)].into(),
        ..PromptSettings::default()
    };
    let blue_folder = UndoStep::Settings(Arc::new(with_prompt(prompt.clone())));
    window.use_settings(with_prompt(prompt));
    takes_back(back_to_the_defaults(), "Folder blue", &mut window);
    window.use_settings(Settings::default());
    takes_back(blue_folder, "Folder its own colour", &mut window);

    window.use_settings(with_prompt(PromptSettings {
        parts: PromptOrder::default().with_part_at(PromptPart::Clock, 0),
        ..PromptSettings::default()
    }));
    let text = "the order of the parts changed";
    takes_back(back_to_the_defaults(), text, &mut window);

    window.use_settings(with_prompt(PromptSettings {
        symbol: PromptSymbol::try_from(String::new()).unwrap(),
        ..PromptSettings::default()
    }));
    takes_back(back_to_the_defaults(), "the symbol none", &mut window);
}

#[gpui::test]
fn undo_names_the_colours_of_a_tab_even_when_it_is_gone(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let owner = ColourOwner::Tab(window.shown_tab().id);
    let own = |owner, colours| OwnColours { owner, colours };
    let red = ColourChanges::from([(COMMAND, RED)]);
    window.receive(Event::OwnColoursRestored(own(owner, red)));

    let nothing_before = UndoStep::OwnColours(own(owner, ColourChanges::new()));
    let text = "colour \"Command\" #ff0000 in one tab";
    takes_back(nothing_before, text, &mut window);

    let closed_tab = ColourOwner::Tab(TabId::from_number(UNKNOWN_TAB));
    let of_closed_tab = UndoStep::OwnColours(own(closed_tab, ColourChanges::new()));
    takes_back(of_closed_tab, "the colours of one tab", &mut window);
}

#[gpui::test]
fn undo_works_without_a_visible_difference(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);

    takes_back(back_to_the_defaults(), "the last change", &mut window);
}
