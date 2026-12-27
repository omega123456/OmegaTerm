use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, Bounds, Entity, Pixels, point, px, size};
use omegaterm_app::application::state::Application;
use omegaterm_app::settings_panel::fonts::{has_letters_and_digits, monospace_fonts};
use omegaterm_engine::contract::agent_hooks::{AgentHook, HookState};
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::prompt::{
    FolderStyle, PromptColour, PromptLines, PromptOrder, PromptPart, PromptSettings, PromptSymbol,
};
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{CursorShape, LookSettings, Settings, ThemeName};

use crate::scene::Scene;
use crate::support::{Screen, bring_to_the_front, press_in_window};

const FONTS_OF_PICTURES: [&str; 4] = ["Wingdings", "Wingdings 2", "Wingdings 3", "Webdings"];
const CONTROLS_UP_TO_THE_UPDATE_BUTTON: usize = 21;
const CONTROLS_UP_TO_THE_COMMAND_COLOUR: usize = 25;
const REFUSED_HEX_VALUE: &str =
    "tab tab tab enter shift-tab shift-tab shift-tab cmd-a b l u e enter";
const PANEL: Bounds<Pixels> = Bounds {
    origin: point(px(778.0), px(40.0)),
    size: size(px(322.0), px(620.0)),
};

fn scene_with(name: &'static str, settings: Settings) -> Scene {
    Scene {
        settings,
        ..Scene::of(name, PANEL)
    }
}

fn open_page(page: SettingsPage, application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| application.open_settings(page, cx));
}

fn press_tab_key(times: usize, cx: &mut App) {
    bring_to_the_front(cx);
    for _ in 0..times {
        press_in_window("tab", cx);
    }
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
        agent_hook("Claude Code", HookState::NotAnswered),
        agent_hook("Codex", HookState::NotAnswered),
        AgentHook {
            problem: Some(damaged.into()),
            ..agent_hook("Gemini", HookState::Declined)
        },
        agent_hook("Pi", HookState::Added),
    ]
}

#[test]
fn the_general_page_looks_as_accepted_with_the_hooks_of_agents() {
    let scene = Scene::of("settings_general", PANEL);
    scene.assert_matches(|application, cx| {
        open_page(SettingsPage::General, application, cx);
        application.update(cx, |application, cx| {
            application.receive(Event::AgentHooksChanged(agent_hooks()), cx);
        });
        press_tab_key(CONTROLS_UP_TO_THE_UPDATE_BUTTON, cx);
    });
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
fn a_changed_look_page_looks_as_accepted() {
    let scene = scene_with("settings_look", changed_look());
    scene.assert_matches_in_both_themes(|application, cx| {
        open_page(SettingsPage::Look, application, cx);
    });
}

#[test]
fn the_colour_picker_looks_as_accepted_with_a_refused_hex_value() {
    let settings = Settings::default().with_chosen_theme(ThemeName::Nord);
    let command = ColourRole::FishColorCommand;
    let changed = Settings {
        colors: ColourChanges::from([(command, Colour::from_hex(0x22d3ee))]),
        ..settings.clone()
    };
    let scene = scene_with("settings_colour_picker", settings);
    scene.assert_matches(|application, cx| {
        open_page(SettingsPage::Look, application, cx);
        press_tab_key(CONTROLS_UP_TO_THE_COMMAND_COLOUR, cx);
        press_in_window("enter", cx);
        application.update(cx, |application, cx| {
            application.receive(Event::SettingsChanged(Arc::new(changed)), cx);
        });
        press_in_window(REFUSED_HEX_VALUE, cx);
    });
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
fn a_changed_prompt_page_looks_as_accepted() {
    let settings = Settings {
        prompt: changed_prompt(),
        ..Settings::default()
    };
    scene_with("settings_prompt", settings).assert_matches(|application, cx| {
        open_page(SettingsPage::Prompt, application, cx);
    });
}

#[test]
fn the_keys_page_looks_as_accepted() {
    Scene::of("settings_keys", PANEL).assert_matches(|application, cx| {
        open_page(SettingsPage::Keys, application, cx);
    });
}

#[test]
fn the_mouse_page_looks_as_accepted() {
    Scene::of("settings_mouse", PANEL).assert_matches(|application, cx| {
        open_page(SettingsPage::Mouse, application, cx);
    });
}

#[test]
fn the_alerts_page_looks_as_accepted() {
    Scene::of("settings_alerts", PANEL).assert_matches(|application, cx| {
        open_page(SettingsPage::Alerts, application, cx);
    });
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
