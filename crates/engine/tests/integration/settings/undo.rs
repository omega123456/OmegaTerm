use std::fs;

use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::{GroupId, TabId};
use omegaterm_engine::contract::layout::{ColourOwner, OwnColours};
use omegaterm_engine::contract::settings::{
    ColourChange, CursorShape, SettingChange, SettingsRequest, ThemeName, UndoStep,
};

use super::support::{Home, OpenStore, has_same_number, read};

fn undo(open: &OpenStore) {
    open.store.request(SettingsRequest::Undo);
}

fn own_colours(owner: ColourOwner, hex: u32) -> OwnColours {
    OwnColours {
        owner,
        colours: ColourChanges::from([(ColourRole::Red, Colour::from_hex(hex))]),
    }
}

#[test]
fn undo_steps_back_through_the_changes_and_saves_each_step() {
    let home = Home::with_settings("# Mine\ntheme = \"Nord\"\n");
    let open = home.open_store();

    open.change(SettingChange::Theme(ThemeName::Paper));
    open.change(SettingChange::Cursor(CursorShape::Hollow));
    undo(&open);
    open.wait_for_settings(|settings| {
        settings.look.cursor == CursorShape::Bar && settings.look.theme == ThemeName::Paper
    });
    undo(&open);
    open.wait_for_settings(|settings| settings.look.theme == ThemeName::Nord);
    drop(open);

    assert!(
        home.settings_text()
            .starts_with("# Mine\ntheme = \"Nord\"\n")
    );
    assert_eq!(
        read(&home.settings_text()).settings.look.cursor,
        CursorShape::Bar
    );
}

#[test]
fn dragging_a_slider_is_one_step() {
    let home = Home::new();
    let open = home.open_store();

    for size in [14.0, 15.0, 16.0, 17.0] {
        open.change(SettingChange::FontSize(size));
    }
    undo(&open);

    open.wait_for_settings(|settings| has_same_number(settings.look.font_size, 17.0));
    open.wait_for_settings(|settings| has_same_number(settings.look.font_size, 13.0));
}

#[test]
fn moving_from_one_slider_to_another_is_two_steps() {
    let home = Home::new();
    let open = home.open_store();
    let red = |hex| {
        SettingChange::Colour(ColourChange {
            role: ColourRole::Red,
            colour: Some(Colour::from_hex(hex)),
        })
    };

    open.change(SettingChange::LineHeight(1.8));
    open.change(SettingChange::Opacity(50));
    open.change(SettingChange::PanePadding(3));
    open.change(red(1));
    open.change(red(2));
    undo(&open);
    open.wait_for_settings(|settings| {
        settings.colors.is_empty() && settings.look.pane_padding == 3
    });
    open.wait_for_settings(|settings| settings.colors.is_empty());
    undo(&open);
    open.wait_for_settings(|settings| settings.look.pane_padding == 12);
    undo(&open);
    open.wait_for_settings(|settings| settings.look.opacity == 100);
}

#[test]
fn colours_of_groups_and_tabs_share_the_same_undo_order() {
    let home = Home::new();
    let open = home.open_store();
    let group = own_colours(ColourOwner::Group(GroupId::from_number(1)), 0x000001);
    let tab = own_colours(ColourOwner::Tab(TabId::from_number(2)), 0x000002);

    open.store
        .request(SettingsRequest::RememberOwnColours(group.clone()));
    open.change(SettingChange::Ligatures(false));
    open.store
        .request(SettingsRequest::RememberOwnColours(tab.clone()));
    undo(&open);
    undo(&open);
    undo(&open);

    let restored: Vec<Event> = open
        .wait_for(|event| *event == Event::OwnColoursRestored(group.clone()))
        .into_iter()
        .filter(|event| !matches!(event, Event::NextUndoChanged(_)))
        .skip(1)
        .collect();
    assert_eq!(restored[0], Event::OwnColoursRestored(tab));
    assert!(matches!(&restored[1], Event::SettingsChanged(settings) if settings.look.ligatures));
}

#[test]
fn undo_with_nothing_to_undo_changes_nothing() {
    let home = Home::with_settings("theme = \"Mocha\"\n");
    let open = home.open_store();

    undo(&open);
    open.change(SettingChange::Theme(ThemeName::Mocha));
    open.change(SettingChange::Blur(false));

    let events = open.wait_for_settings(|settings| !settings.look.blur);
    assert_eq!(events.len(), 1);
}

#[test]
fn an_edit_of_the_file_can_be_undone_from_the_panel() {
    let home = Home::with_settings("theme = \"Mocha\"\n");
    let open = home.open_store();

    fs::write(home.settings_file(), "theme = \"Paper\"\n").unwrap();
    open.wait_for_settings(|settings| settings.look.theme == ThemeName::Paper);
    undo(&open);

    open.wait_for_settings(|settings| settings.look.theme == ThemeName::Mocha);
    drop(open);
    assert_eq!(home.settings_text(), "theme = \"Mocha\"\n");
}

#[test]
fn only_the_latest_hundred_steps_are_kept() {
    let home = Home::new();
    let open = home.open_store();

    for change in 0..120 {
        open.change(SettingChange::ScrollbackLines(change));
    }
    open.wait_for_settings(|settings| settings.terminal.scrollback_lines == 119);
    for _ in 0..120 {
        undo(&open);
    }
    open.change(SettingChange::Blur(false));

    open.wait_for_settings(|settings| {
        !settings.look.blur && settings.terminal.scrollback_lines == 19
    });
}

#[test]
fn a_reset_right_after_dragging_is_a_step_of_its_own() {
    let home = Home::new();
    let open = home.open_store();

    open.change(SettingChange::FontSize(16.0));
    open.change(SettingChange::FontSize(17.0));
    open.store.request(SettingsRequest::ChangeInOneStep(vec![
        SettingChange::FontSize(13.0),
    ]));
    open.change(SettingChange::FontSize(18.0));
    undo(&open);
    undo(&open);
    undo(&open);

    for size in [18.0, 13.0, 17.0, 13.0] {
        open.wait_for_settings(|settings| has_same_number(settings.look.font_size, size));
    }
}

#[test]
fn several_changes_in_one_step_are_taken_back_together() {
    let home = Home::with_settings("theme = \"Nord\"\nopacity = 60\n");
    let open = home.open_store();

    open.store.request(SettingsRequest::ChangeInOneStep(vec![
        SettingChange::Theme(ThemeName::TokyoNight),
        SettingChange::Opacity(100),
    ]));
    undo(&open);

    open.wait_for_settings(|settings| {
        settings.look.theme == ThemeName::TokyoNight && settings.look.opacity == 100
    });
    open.wait_for_settings(|settings| {
        settings.look.theme == ThemeName::Nord && settings.look.opacity == 60
    });
}

#[test]
fn a_reset_of_a_tab_right_after_choosing_is_a_step_of_its_own() {
    let home = Home::new();
    let open = home.open_store();
    let owner = ColourOwner::Tab(TabId::from_number(2));
    let before_choosing = own_colours(owner, 0x000001);
    let before_reset = own_colours(owner, 0x000002);

    open.store
        .request(SettingsRequest::RememberOwnColours(before_choosing.clone()));
    open.store
        .request(SettingsRequest::RememberOwnColoursInOneStep(
            before_reset.clone(),
        ));
    undo(&open);
    undo(&open);

    open.wait_for(|event| *event == Event::OwnColoursRestored(before_reset.clone()));
    open.wait_for(|event| *event == Event::OwnColoursRestored(before_choosing.clone()));
}

#[test]
fn what_the_next_undo_brings_back_is_always_known() {
    let home = Home::with_settings("theme = \"Nord\"\n");
    let open = home.open_store();
    let next_undo_is = |theme: Option<ThemeName>| {
        open.wait_for(|event| match event {
            Event::NextUndoChanged(None) => theme.is_none(),
            Event::NextUndoChanged(Some(UndoStep::Settings(before))) => {
                theme == Some(before.look.theme)
            }
            _ => false,
        });
    };

    open.change(SettingChange::Theme(ThemeName::Paper));
    next_undo_is(Some(ThemeName::Nord));
    open.change(SettingChange::Theme(ThemeName::Mocha));
    next_undo_is(Some(ThemeName::Paper));
    undo(&open);
    next_undo_is(Some(ThemeName::Nord));
    undo(&open);
    next_undo_is(None);
}

#[test]
fn dragging_back_to_the_start_leaves_nothing_to_undo() {
    let home = Home::new();
    let open = home.open_store();

    open.change(SettingChange::FontSize(14.0));
    open.change(SettingChange::FontSize(13.0));

    open.wait_for(|event| matches!(event, Event::NextUndoChanged(Some(_))));
    open.wait_for(|event| *event == Event::NextUndoChanged(None));
}
