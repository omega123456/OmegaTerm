use std::fs;
use std::time::{Duration, Instant};

use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::settings::{CursorShape, SettingChange, Settings, ThemeName};

use super::support::{Home, read, wait_until};

const SHORTEST_PAUSE: Duration = Duration::from_millis(400);

fn settings_events(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::SettingsChanged(_)))
        .count()
}

#[test]
fn a_missing_file_is_created_with_every_default() {
    let home = Home::new();
    let open = home.open_store();

    wait_until(|| home.settings_file().exists());

    let created = read(&home.settings_text());
    assert_eq!(created.settings, Settings::default());
    assert!(created.problems.is_empty());
    assert!(home.settings_text().contains("[terminal]\n"));
    assert_eq!(*open.store.settings(), Settings::default());
}

#[test]
fn settings_and_problems_are_known_as_soon_as_the_store_opens() {
    let home = Home::with_settings("theme = \"Nord\"\nblur = 5\n");

    let open = home.open_store();

    assert_eq!(open.store.settings().look.theme, ThemeName::Nord);
    assert_eq!(open.store.problems()[0].line, Some(2));
}

#[test]
fn an_edit_applies_about_half_a_second_after_saving() {
    let home = Home::with_settings("theme = \"Nord\"\n");
    let open = home.open_store();
    let saved = Instant::now();

    fs::write(home.settings_file(), "theme = \"Paper\"\n").unwrap();
    open.wait_for_settings(|settings| settings.look.theme == ThemeName::Paper);

    assert!(saved.elapsed() >= SHORTEST_PAUSE);
    assert_eq!(open.store.settings().look.theme, ThemeName::Paper);
}

#[test]
fn a_mistake_is_announced_and_goes_away_when_corrected() {
    let home = Home::with_settings("theme = \"Nord\"\n");
    let open = home.open_store();

    fs::write(home.settings_file(), "theme = \"North\"\n").unwrap();
    open.wait_for(
        |event| matches!(event, Event::SettingsProblemsChanged(problems) if problems.len() == 1),
    );
    assert_eq!(open.store.settings().look.theme, ThemeName::Nord);

    fs::write(home.settings_file(), "theme = \"Nord\"\n").unwrap();
    let events = open.wait_for(
        |event| matches!(event, Event::SettingsProblemsChanged(problems) if problems.is_empty()),
    );
    assert_eq!(settings_events(&events), 0);
}

#[test]
fn a_file_replaced_by_an_editor_is_still_watched() {
    let home = Home::with_settings("theme = \"Nord\"\n");
    let open = home.open_store();
    let new_file = home.folders.root().join("settings.toml.swp");

    fs::write(&new_file, "theme = \"Paper\"\n").unwrap();
    fs::rename(&new_file, home.settings_file()).unwrap();
    open.wait_for_settings(|settings| settings.look.theme == ThemeName::Paper);

    fs::write(home.settings_file(), "theme = \"Gruvbox\"\n").unwrap();
    open.wait_for_settings(|settings| settings.look.theme == ThemeName::Gruvbox);
}

#[test]
fn a_file_that_is_briefly_missing_keeps_the_settings() {
    let home = Home::with_settings("theme = \"Nord\"\n");
    let open = home.open_store();

    fs::remove_file(home.settings_file()).unwrap();
    wait_until(|| !home.settings_file().exists());
    fs::write(home.settings_file(), "theme = \"Nord\"\nblur = false\n").unwrap();

    let events = open.wait_for_settings(|settings| !settings.look.blur);
    assert_eq!(events.len(), 1);
    assert_eq!(open.store.settings().look.theme, ThemeName::Nord);
}

#[test]
fn our_own_changes_are_not_read_back_as_edits() {
    let home = Home::with_settings("theme = \"Nord\"\n");
    let open = home.open_store();

    open.change(SettingChange::Cursor(CursorShape::Block));
    wait_until(|| home.settings_text().contains("block"));
    let edited = home.settings_text().replace("Nord", "Paper");
    fs::write(home.settings_file(), edited).unwrap();

    let events = open.wait_for_settings(|settings| settings.look.theme == ThemeName::Paper);
    assert_eq!(settings_events(&events), 2);
    assert!(matches!(events[1], Event::NextUndoChanged(Some(_))));
    assert_eq!(events.len(), 3);
}

#[test]
fn a_change_in_the_panel_keeps_an_edit_made_at_the_same_time() {
    let home = Home::with_settings("theme = \"Nord\"\n");
    let open = home.open_store();

    fs::write(home.settings_file(), "theme = \"Paper\" # brighter\n").unwrap();
    open.change(SettingChange::Cursor(CursorShape::Block));
    open.wait_for_settings(|settings| {
        settings.look.theme == ThemeName::Paper && settings.look.cursor == CursorShape::Block
    });
    drop(open);

    assert_eq!(
        home.settings_text(),
        "theme = \"Paper\" # brighter\ncursor = \"block\"\n"
    );
}

#[test]
fn a_deleted_file_comes_back_with_the_next_change() {
    let home = Home::with_settings("# Mine\ntheme = \"Nord\"\n");
    let open = home.open_store();

    fs::remove_file(home.settings_file()).unwrap();
    open.change(SettingChange::Blur(false));
    drop(open);

    assert_eq!(
        home.settings_text(),
        "# Mine\ntheme = \"Nord\"\nblur = false\n"
    );
}

#[test]
fn a_file_that_is_no_text_is_reported_and_left_alone() {
    const NOT_TEXT: &[u8] = b"theme = \"Nord\"\ncursor = \"\xff\"\n";
    let home = Home::new();
    fs::write(home.settings_file(), NOT_TEXT).unwrap();

    let open = home.open_store();
    assert_eq!(open.store.problems()[0].line, Some(2));
    open.change(SettingChange::Blur(false));
    open.wait_for(|event| matches!(event, Event::ProblemFound(Problem::SettingsNotSaved { .. })));
    drop(open);

    assert_eq!(fs::read(home.settings_file()).unwrap(), NOT_TEXT);
}

#[cfg(unix)]
#[test]
fn a_linked_settings_file_is_watched_where_it_really_is() {
    use std::os::unix::fs::symlink;

    let home = Home::new();
    let dotfiles = tempfile::TempDir::new().unwrap();
    let real_file = dotfiles.path().join("omegaterm.toml");
    fs::write(&real_file, "theme = \"Nord\"\n").unwrap();
    symlink(&real_file, home.settings_file()).unwrap();
    let open = home.open_store();

    fs::write(&real_file, "theme = \"Paper\"\n").unwrap();

    open.wait_for_settings(|settings| settings.look.theme == ThemeName::Paper);
}

#[test]
fn settings_still_work_when_their_folder_is_missing() {
    let home = Home::new();
    fs::remove_dir_all(home.folders.root()).unwrap();
    let open = home.open_store();

    open.wait_for(|event| matches!(event, Event::ProblemFound(Problem::SettingsNotSaved { .. })));
    open.change(SettingChange::Blur(false));

    open.wait_for_settings(|settings| !settings.look.blur);
}
