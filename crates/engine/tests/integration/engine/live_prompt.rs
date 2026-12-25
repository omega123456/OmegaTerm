use std::fs;
use std::path::Path;

use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::prompt::{
    PromptColour, PromptLines, PromptOrder, PromptPart, PromptSymbol,
};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::snapshot::{PaneSize, PaneSnapshot};

use crate::real_repository::{change_first_file, create_repository};

use super::pane_tester::{PaneTester, Plan, default_shell, rows_text, usual_settings};

const DEEP_FOLDER: &str = "Projects/shop/engine";
const NARROW: PaneSize = PaneSize {
    columns: 14,
    rows: 30,
};

fn waiting_with(settings: Settings) -> PaneTester {
    let tester = PaneTester::start(Plan {
        settings,
        ..Plan::for_shell(default_shell())
    });
    tester.wait_for_command_line();
    tester
}

fn wait_for_prompt(tester: &PaneTester, prompt: &str) {
    tester.wait_until(&format!("the prompt is {prompt:?}"), |tester| {
        tester.command_line().starts_with(prompt)
    });
}

fn use_settings(tester: &PaneTester, change: impl FnOnce(&mut Settings)) {
    let mut settings = usual_settings();
    change(&mut settings);
    tester.engine.use_settings(settings);
}

fn pictures_after(tester: &PaneTester, first: usize) -> Vec<PaneSnapshot> {
    let events = tester.pane_events().into_iter().skip(first);
    events
        .filter_map(|event| match event {
            PaneEvent::ScreenChanged(snapshot) => Some((*snapshot).clone()),
            _ => None,
        })
        .collect()
}

fn expect_typed_text_in_every_picture(tester: &PaneTester, first: usize) {
    for picture in pictures_after(tester, first) {
        let command_line = picture.command_line.unwrap();
        let text = rows_text(&command_line.rows);
        assert!(text.contains("typed"), "{text}");
    }
}

#[test]
fn the_username_is_shown_from_the_start() {
    let tester = waiting_with(Settings::default());
    let shown = tester.command_line();
    let first_line = shown.lines().next().unwrap();
    let username = first_line.strip_suffix(" ~").unwrap();
    assert!(!username.is_empty());
    assert!(
        tester.has_command_line_colour(username, "quiet_text")
            || tester.has_command_line_colour(username, "red")
    );

    use_settings(&tester, |_| {});
    wait_for_prompt(&tester, "~\n❯");
}

#[test]
fn a_changed_setting_shows_at_once_in_a_waiting_prompt() {
    let tester = waiting_with(usual_settings());
    tester.ask_text("echo typed");
    tester.wait_for_typed("echo typed");
    let first = tester.pane_events().len();

    use_settings(&tester, |settings| {
        settings.prompt.lines = PromptLines::One;
        settings.prompt.symbol = PromptSymbol::try_from("$".to_owned()).unwrap();
        let colours = &mut settings.prompt.colors;
        colours.insert(PromptPart::Folder, PromptColour::Blue);
    });
    wait_for_prompt(&tester, "~ $ echo typed");
    assert!(tester.has_command_line_colour("~", "blue"));
    use_settings(&tester, |_| {});
    wait_for_prompt(&tester, "~\n❯ echo typed");

    expect_typed_text_in_every_picture(&tester, first);
}

#[test]
fn a_new_width_refits_the_prompt_without_an_empty_picture() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home: &Path| fs::create_dir_all(home.join(DEEP_FOLDER)).unwrap(),
        ..Plan::for_shell(default_shell())
    });
    tester.run(&format!("cd {DEEP_FOLDER}"));
    let whole = tester.command_line();
    assert!(whole.contains("Projects") && whole.contains("engine"));
    tester.ask_text("typed");
    tester.wait_for_typed("typed");
    let first = tester.pane_events().len();

    tester.ask(PaneRequest::Resize(NARROW));
    tester.wait_until("the folder is short", |tester| {
        let command_line = tester.command_line();
        command_line.contains("engine") && !command_line.contains("Projects")
    });
    tester.ask(PaneRequest::Resize(PaneSize {
        columns: 100,
        ..NARROW
    }));
    tester.wait_for_typed("Projects");

    expect_typed_text_in_every_picture(&tester, first);
}

#[test]
fn earlier_commands_keep_the_prompt_of_their_time() {
    let tester = waiting_with(usual_settings());
    tester.run("echo first");
    use_settings(&tester, |settings| {
        settings.prompt.symbol = PromptSymbol::try_from("$".to_owned()).unwrap();
    });
    wait_for_prompt(&tester, "~\n$");
    tester.run("echo second");
    let output = tester.output();
    assert!(output.contains("❯ echo first\n"), "{output}");
    assert!(output.contains("$ echo second\n"), "{output}");
}

#[test]
fn the_empty_line_separates_commands_and_leaves_the_top_alone() {
    let mut settings = usual_settings();
    settings.prompt.empty_line = true;
    let tester = waiting_with(settings);
    tester.press_control('l');
    wait_for_prompt(&tester, "~\n❯");
    tester.run("echo shown");
    wait_for_prompt(&tester, "\n~\n❯");
    tester.press_control('l');
    wait_for_prompt(&tester, "~\n❯");
}

#[test]
fn the_time_of_a_command_disappears_after_an_empty_enter() {
    let mut settings = usual_settings();
    settings.prompt.time_from_seconds = 0;
    let tester = waiting_with(settings);
    assert!(!tester.command_line().contains("took"));
    tester.run("echo quick");
    assert!(tester.command_line().contains("took "));
    tester.press_enter_and_wait_for_the_next_prompt();
    wait_for_prompt(&tester, "~\n❯");
}

#[test]
fn the_clock_shows_hours_and_minutes() {
    let mut settings = usual_settings();
    settings.prompt.hidden = [PromptPart::Username].into();
    settings.prompt.parts = PromptOrder::default().with_part_at(PromptPart::Clock, 0);
    let tester = waiting_with(settings);
    let time = regex::Regex::new(r"^\d\d:\d\d ~\n❯").unwrap();
    assert!(time.is_match(&tester.command_line()));
}

fn prepare_two_repositories(home: &Path) {
    create_repository(&home.join("shop"));
    create_repository(&home.join("tidy"));
    change_first_file(&home.join("shop"));
}

fn waiting_beside_two_repositories(settings: Settings) -> PaneTester {
    let tester = PaneTester::start(Plan {
        settings,
        prepare_home: prepare_two_repositories,
        ..Plan::for_shell(default_shell())
    });
    tester.wait_for_command_line();
    tester
}

#[test]
fn the_changes_of_a_repository_follow_the_commands() {
    let tester = waiting_beside_two_repositories(usual_settings());
    tester.run("cd shop");
    wait_for_prompt(&tester, "~/shop main*\n❯");
    assert!(tester.has_command_line_colour("*", "yellow"));
    tester.run("git checkout --quiet first-file");
    wait_for_prompt(&tester, "~/shop main\n❯");
    tester.run("touch new-file");
    wait_for_prompt(&tester, "~/shop main*\n❯");
}

#[test]
fn the_changes_of_one_repository_never_show_in_another() {
    let tester = waiting_beside_two_repositories(usual_settings());
    tester.run("cd shop");
    wait_for_prompt(&tester, "~/shop main*\n❯");
    let first = tester.pane_events().len();
    tester.run("cd ../tidy");
    tester.run("true");
    for picture in pictures_after(&tester, first) {
        let command_line = picture.command_line.map(|shown| rows_text(&shown.rows));
        let text = command_line.unwrap_or_default();
        assert!(!text.contains("tidy main*"), "{text}");
    }
}

#[test]
fn changes_are_read_as_soon_as_they_are_wanted() {
    let mut settings = usual_settings();
    settings.prompt.hidden.insert(PromptPart::Changes);
    let tester = waiting_beside_two_repositories(settings);
    tester.run("cd shop");
    wait_for_prompt(&tester, "~/shop main\n❯");
    use_settings(&tester, |_| {});
    wait_for_prompt(&tester, "~/shop main*\n❯");
}
