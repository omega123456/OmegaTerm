use gpui::{ClipboardItem, TestAppContext, point, px};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{ColourChange, SettingChange, SettingsRequest};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::snapshot::{CellColour, PaneSnapshot, SnapshotRow};
use tempfile::TempDir;

use crate::support::window_tester::{Awaited, WindowTester};

use super::live_app::full_path;
use super::live_window::{close, open_window_in, wait_for_the_command_line};

const NEW_COLOUR: Colour = Colour::from_hex(0x10b981);

fn text_of(row: &SnapshotRow) -> String {
    let text: String = row.cells.iter().map(|cell| cell.character).collect();
    text.trim_end().into()
}

fn read_screen<Answer>(
    window: &mut WindowTester<'_>,
    read: impl FnOnce(&PaneSnapshot) -> Answer,
) -> Answer {
    let pane = window.focused_pane();
    window.change(|application, _| read(application.pane(pane).unwrap().screen().unwrap()))
}

fn output_lines(window: &mut WindowTester<'_>) -> Vec<String> {
    read_screen(window, |screen| {
        screen.output_rows.iter().map(|row| text_of(row)).collect()
    })
}

fn command_line_ends_with(window: &mut WindowTester<'_>, text: &str) -> bool {
    read_screen(window, |screen| {
        let rows = screen.command_line.iter().flat_map(|line| &line.rows);
        rows.map(|row| text_of(row)).any(|row| row.ends_with(text))
    })
}

fn described_command_line(window: &mut WindowTester<'_>) -> String {
    let pane = window.focused_pane();
    let activity = window.change(|application, _| {
        let state = application.pane(pane).unwrap();
        format!("{:?}", state.activity)
    });
    let command_line = read_screen(window, |screen| {
        let line = screen.command_line.as_ref();
        line.map(|line| line.rows.iter().map(|row| described_row(row)).collect())
    });
    let rows: Vec<String> = command_line.unwrap_or_else(|| vec!["no command line".into()]);
    format!("activity: {activity}\n{}", rows.join("\n"))
}

fn described_row(row: &SnapshotRow) -> String {
    let words = row
        .cells
        .chunk_by(|cell, next| cell.style.foreground == next.style.foreground);
    let described = words.map(|cells| {
        let text: String = cells.iter().map(|cell| cell.character).collect();
        format!("{text:?} in {:?}", cells[0].style.foreground)
    });
    described.collect::<Vec<_>>().join(", ")
}

#[gpui::test]
fn typing_finding_copying_and_pasting_work_in_a_live_pane(cx: &mut TestAppContext) {
    let files = TempDir::new().unwrap();
    let mut window = open_window_in(&full_path(files.path()), cx);
    wait_for_the_command_line(&mut window);

    window.press("e c h o space h e l l o enter");
    window.wait_until("the output shows", |window| {
        output_lines(window).contains(&"hello".into())
    });

    window.press_shortcut(ShortcutAction::Find);
    window.press("h e l l o");
    window.wait_until("both matches are found", |window| {
        read_screen(window, |screen| {
            screen
                .search
                .as_ref()
                .is_some_and(|search| search.total == 2)
        })
    });
    window.press("escape");

    let line = output_lines(&mut window)
        .iter()
        .position(|line| line == "hello")
        .unwrap();
    double_click_on_line(&mut window, line);
    window.wait_until("the word is copied", |window| {
        let copied = window.cx.read_from_clipboard();
        copied.and_then(|item| item.text()).as_deref() == Some("hello")
    });

    window
        .cx
        .write_to_clipboard(ClipboardItem::new_string("echo pasted".into()));
    window.press_shortcut(ShortcutAction::Paste);
    window.wait_until("the pasted text shows", |window| {
        command_line_ends_with(window, "echo pasted")
    });
    close(window);
}

fn double_click_on_line(window: &mut WindowTester<'_>, line: usize) {
    const PADDING: f32 = 12.0;
    const LINE_HEIGHT: f32 = 19.5;
    let below_the_tips = window.place_of("terminal").origin;
    let middle_of_line = LINE_HEIGHT * (f32::from(u8::try_from(line).unwrap()) + 0.5);
    let word = below_the_tips + point(px(PADDING + 3.0), px(PADDING + middle_of_line));
    window.double_click_at(word);
}

#[gpui::test]
fn a_changed_colour_recolours_the_command_while_it_is_typed(cx: &mut TestAppContext) {
    let files = TempDir::new().unwrap();
    let mut window = open_window_in(&full_path(files.path()), cx);
    wait_for_the_command_line(&mut window);
    let role = ColourRole::FishColorCommand;
    window.change(|application, cx| {
        application.open_settings(SettingsPage::Look, cx);
        application.give_keyboard_to_pane(cx);
    });
    window.press("e c h o");

    let change = ColourChange {
        role,
        colour: Some(NEW_COLOUR),
    };
    window.change(|application, _| {
        application.change_settings(SettingsRequest::Change(SettingChange::Colour(change)));
    });

    window.wait_until("the pane has the new colour", |window| {
        let pane = window.focused_pane();
        window.change(|application, _| application.palette_of_pane(pane).colour(role)) == NEW_COLOUR
    });
    let awaited = Awaited {
        what: "the command is drawn in its colour",
        describe: described_command_line,
    };
    window.wait_for(&awaited, |window| {
        read_screen(window, |screen| {
            let rows = screen.command_line.iter().flat_map(|line| &line.rows);
            let mut cells = rows.flat_map(|row| &row.cells);
            cells.any(|cell| cell.style.foreground == CellColour::Role(role))
        })
    });
    close(window);
}
