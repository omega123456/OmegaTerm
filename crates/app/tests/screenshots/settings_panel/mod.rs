use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use omegaterm_app::settings_panel::fonts::{has_letters_and_digits, monospace_fonts};
use omegaterm_app::window::update_stage::UpdateStage;
use omegaterm_engine::contract::agent_hooks::{AgentHook, HookState};
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::prompt::{
    FolderStyle, PromptColour, PromptLines, PromptOrder, PromptPart, PromptSettings, PromptSymbol,
};
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{
    CursorShape, GeneralSettings, LookSettings, MouseSettings, RightClick, Settings, ThemeName,
    UndoStep,
};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted, bring_to_the_front, press_in_window};

const FONTS_OF_PICTURES: [&str; 4] = ["Wingdings", "Wingdings 2", "Wingdings 3", "Webdings"];
const CONTROLS_UP_TO_THE_SAVED_LINES: usize = 13;
const CONTROLS_UP_TO_THE_UPDATE_BUTTON: usize = 19;
const CONTROLS_UP_TO_THE_COMMAND_COLOUR: usize = 25;
const CONTROLS_UP_TO_THE_IMPORT_OF_FISH_COLOURS: usize = 46;
const CONTROLS_UP_TO_THE_COLOUR_OF_THE_FOLDER: usize = 15;
const CONTROLS_UP_TO_THE_SECONDS: usize = 36;
const PART_OF_THE_ARRIVAL: Duration = Duration::from_millis(25);

fn assert_page_matches(name: &str, page: SettingsPage, settings: Settings) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| application.open_settings(page, cx));
    });

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn the_general_page_looks_as_accepted() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::General, cx);
            application.show_update(UpdateStage::UpToDate, cx);
            application.receive(
                Event::SettingsProblemsChanged(vec![SettingsProblem {
                    line: Some(3),
                    message: "There is no setting called \"fontsize\". Did you mean \"font_size\"?"
                        .into(),
                }]),
                cx,
            );
        });
    });

    assert_matches_accepted("settings_general", &screenshot);
}

fn agent_hook(name: &str, state: HookState) -> AgentHook {
    AgentHook {
        agent: AgentId(name.to_lowercase()),
        name: name.into(),
        state,
        asks_for_approval: name == "Codex",
        has_run: name == "Codex",
        problem: None,
    }
}

fn agent_hooks() -> Vec<AgentHook> {
    let damaged = "~/.gemini/settings.json has a mistake in it, so it was left as it is";
    vec![
        agent_hook("Claude Code", HookState::NotNeeded),
        agent_hook("Codex", HookState::NotAnswered),
        AgentHook {
            problem: Some(damaged.into()),
            ..agent_hook("Gemini", HookState::Declined)
        },
        agent_hook("Pi", HookState::Added),
    ]
}

fn assert_agent_hooks_match(name: &str, theme: ThemeName) {
    let look = LookSettings {
        theme,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::General, cx);
            application.receive(Event::AgentHooksChanged(agent_hooks()), cx);
        });
        cx.windows()[0]
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        for _ in 0..CONTROLS_UP_TO_THE_UPDATE_BUTTON {
            press_in_window("tab", cx);
        }
    });

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn the_hooks_of_agents_and_the_question_about_one_look_as_accepted() {
    assert_agent_hooks_match("settings_agent_hooks", ThemeName::TokyoNight);
    assert_agent_hooks_match("settings_agent_hooks_light", ThemeName::Paper);
}

fn assert_refused_number_matches(name: &str, app_zoom: u16) {
    let look = LookSettings {
        app_zoom,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::General, cx);
        });
        cx.windows()[0]
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        for _ in 0..CONTROLS_UP_TO_THE_SAVED_LINES {
            press_in_window("tab", cx);
        }
        press_in_window("cmd-a 5 0 0 enter", cx);
    });

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn a_refused_number_of_saved_lines_is_explained() {
    assert_refused_number_matches("settings_refused_number", 100);
}

#[test]
fn the_row_of_the_saved_lines_is_whole_at_200_percent() {
    assert_refused_number_matches("settings_refused_number_at_200", 200);
}

#[test]
fn the_look_page_looks_as_accepted() {
    assert_page_matches("settings_look", SettingsPage::Look, Settings::default());
}

#[test]
fn the_fish_colours_can_be_exported_and_imported() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::Look, cx);
        });
        cx.windows()[0]
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        for _ in 0..CONTROLS_UP_TO_THE_IMPORT_OF_FISH_COLOURS {
            press_in_window("tab", cx);
        }
    });

    assert_matches_accepted("settings_fish_theme", &screenshot);
}

fn changed_look() -> Settings {
    Settings {
        look: LookSettings {
            font_family: "Menlo".into(),
            font_size: 14.5,
            opacity: 80,
            blur: false,
            cursor: CursorShape::Block,
            app_zoom: 90,
            ..LookSettings::default()
        },
        colors: ColourChanges::from([(ColourRole::FishColorCommand, Colour::from_hex(0xc0caf5))]),
        ..Settings::default()
    }
}

#[test]
fn a_changed_look_page_shows_the_defaults_and_the_ways_back() {
    assert_page_matches("settings_look_changed", SettingsPage::Look, changed_look());
}

struct ChangedPage {
    page: SettingsPage,
    settings: Settings,
    controls_up_to_the_reset: usize,
}

fn assert_page_reset_question_matches(name: &str, changed: ChangedPage) {
    let ChangedPage {
        page,
        settings,
        controls_up_to_the_reset,
    } = changed;
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(page, cx);
            let before = Arc::new(Settings::default());
            application.receive(Event::NextUndoChanged(Some(UndoStep::Settings(before))), cx);
        });
        cx.windows()[0]
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        for _ in 0..controls_up_to_the_reset {
            press_in_window("tab", cx);
        }
        press_in_window("enter", cx);
    });

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn resetting_the_look_page_asks_first() {
    assert_page_reset_question_matches(
        "settings_look_reset_question",
        ChangedPage {
            page: SettingsPage::Look,
            settings: changed_look(),
            controls_up_to_the_reset: 67,
        },
    );
}

#[test]
fn resetting_the_mouse_page_asks_first() {
    let mouse = MouseSettings {
        copy_on_select: false,
        right_click: RightClick::Menu,
        ..MouseSettings::default()
    };
    let settings = Settings {
        mouse,
        ..Settings::default()
    };
    assert_page_reset_question_matches(
        "settings_mouse_reset_question",
        ChangedPage {
            page: SettingsPage::Mouse,
            settings,
            controls_up_to_the_reset: 16,
        },
    );
}

fn assert_open_picker_matches(name: &str, keys: &'static str) {
    let command = ColourRole::FishColorCommand;
    let look = LookSettings {
        theme: ThemeName::Nord,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    let changed = Settings {
        colors: ColourChanges::from([(command, Colour::from_hex(0x22d3ee))]),
        ..settings.clone()
    };
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::Look, cx);
        });
        cx.windows()[0]
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        for _ in 0..CONTROLS_UP_TO_THE_COMMAND_COLOUR {
            press_in_window("tab", cx);
        }
        press_in_window("enter", cx);
        application.update(cx, |application, cx| {
            application.receive(Event::SettingsChanged(Arc::new(changed)), cx);
        });
        press_in_window(keys, cx);
    });

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn the_open_colour_picker_shows_the_colour_in_use_and_the_one_before() {
    assert_open_picker_matches("settings_colour_picker", "tab");
}

#[test]
fn a_refused_hex_value_is_explained_beside_the_sliders() {
    assert_open_picker_matches(
        "settings_colour_sliders",
        "tab tab tab enter shift-tab shift-tab shift-tab cmd-a b l u e enter",
    );
}

#[test]
fn the_panes_show_right_up_to_the_arriving_panel_of_a_see_through_window() {
    let look = LookSettings {
        opacity: 80,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));
    screen.update(|cx| cx.set_reduce_motion(false));
    screen.wait_before_picture(PART_OF_THE_ARRIVAL);

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::Look, cx);
        });
    });

    assert_matches_accepted("settings_arriving", &screenshot);
}

#[test]
fn the_look_page_in_a_light_theme_looks_as_accepted() {
    let look = LookSettings {
        theme: ThemeName::Paper,
        opacity: 80,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    assert_page_matches("settings_look_light", SettingsPage::Look, settings);
}

#[test]
fn the_prompt_page_looks_as_accepted() {
    assert_page_matches("settings_prompt", SettingsPage::Prompt, Settings::default());
}

fn changed_prompt() -> PromptSettings {
    PromptSettings {
        parts: PromptOrder::default().with_part_at(PromptPart::Clock, 0),
        hidden: [PromptPart::Username].into(),
        lines: PromptLines::One,
        symbol: PromptSymbol::try_from("$".to_owned()).unwrap(),
        empty_line: true,
        folder: FolderStyle::Name,
        time_from_seconds: 10,
        colors: [(PromptPart::Folder, PromptColour::Magenta)].into(),
    }
}

#[test]
fn a_changed_prompt_page_shows_the_ways_back() {
    let settings = Settings {
        prompt: changed_prompt(),
        ..Settings::default()
    };
    assert_page_matches("settings_prompt_changed", SettingsPage::Prompt, settings);
}

#[test]
fn the_prompt_page_in_a_light_theme_looks_as_accepted() {
    let settings = Settings {
        look: LookSettings {
            theme: ThemeName::Paper,
            ..LookSettings::default()
        },
        ..Settings::default()
    };
    assert_page_matches("settings_prompt_light", SettingsPage::Prompt, settings);
}

#[test]
fn the_prompt_page_is_dimmed_while_the_shell_shows_its_own_prompt() {
    let settings = Settings {
        general: GeneralSettings {
            shell_prompt: true,
            ..GeneralSettings::default()
        },
        prompt: changed_prompt(),
        ..Settings::default()
    };
    assert_page_matches("settings_prompt_dimmed", SettingsPage::Prompt, settings);
}

#[test]
fn the_prompt_page_fits_at_200_percent() {
    let settings = Settings {
        look: LookSettings {
            app_zoom: 200,
            ..LookSettings::default()
        },
        ..Settings::default()
    };
    assert_page_matches("settings_prompt_at_200", SettingsPage::Prompt, settings);
}

#[test]
fn the_colours_of_a_part_open_below_it() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::Prompt, cx);
        });
        bring_to_the_front(cx);
        for _ in 0..CONTROLS_UP_TO_THE_COLOUR_OF_THE_FOLDER {
            press_in_window("tab", cx);
        }
        press_in_window("enter", cx);
    });

    assert_matches_accepted("settings_prompt_colours", &screenshot);
}

#[test]
fn a_refused_number_of_seconds_is_explained_at_the_end_of_the_prompt_page() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::Prompt, cx);
        });
        bring_to_the_front(cx);
        for _ in 0..CONTROLS_UP_TO_THE_SECONDS {
            press_in_window("tab", cx);
        }
        press_in_window("cmd-a 9 9 9 9 enter", cx);
    });

    assert_matches_accepted("settings_prompt_refused_number", &screenshot);
}

#[test]
fn the_keys_page_looks_as_accepted() {
    assert_page_matches("settings_keys", SettingsPage::Keys, Settings::default());
}

#[test]
fn the_mouse_page_looks_as_accepted() {
    assert_page_matches("settings_mouse", SettingsPage::Mouse, Settings::default());
}

#[test]
fn the_alerts_page_looks_as_accepted() {
    assert_page_matches("settings_alerts", SettingsPage::Alerts, Settings::default());
}

#[test]
fn only_monospace_fonts_can_be_chosen() {
    let mut screen = Screen::new();
    let found: Rc<OnceCell<Arc<[String]>>> = Rc::default();
    let keep_found = Rc::clone(&found);
    screen.update(|cx| {
        let search = monospace_fonts(cx);
        cx.spawn(async move |_| keep_found.set(search.await).unwrap())
            .detach();
    });
    screen.finish_waiting_work();

    let fonts = found.get().unwrap();
    assert!(fonts.contains(&"JetBrains Mono".into()));
    assert!(fonts.contains(&"Hack".into()));
    assert!(fonts.contains(&"Menlo".into()));
    assert!(!fonts.contains(&"Helvetica".into()));
    assert!(!fonts.contains(&"Wingdings 2".into()));
}

#[test]
fn a_font_of_pictures_has_no_letters_and_digits() {
    let screen = Screen::new();
    let text_system = screen.text_system();

    for name in FONTS_OF_PICTURES {
        assert!(!has_letters_and_digits(name, text_system), "{name}");
    }
    for name in ["Menlo", "Monaco", "Courier New", "Helvetica"] {
        assert!(has_letters_and_digits(name, text_system), "{name}");
    }
}
