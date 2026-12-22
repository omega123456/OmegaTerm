use std::sync::Arc;

use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges, ColourPalette};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::input::{Modifiers, MouseAction, MouseButton, MouseInput};
use omegaterm_engine::contract::requests::{PaneRequest, Request, VisiblePanes};
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::snapshot::{GridPoint, MouseReporting, TextArea};

use super::pane_tester::{PaneTester, Plan};

#[cfg(unix)]
fn waiting_zsh() -> PaneTester {
    let tester = PaneTester::start(Plan::for_shell(ShellId::Zsh));
    tester.wait_for_command_line();
    tester
}

#[test]
fn the_shells_of_this_computer_are_found() {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell.clone()));
    tester.engine.request(Request::FindShells);
    tester.wait_until("the shells are found", |tester| {
        tester.events().iter().any(|event| {
            matches!(event, Event::ShellsFound(shells) if shells.iter().any(|found| found.id == shell))
        })
    });
}

#[test]
fn requests_for_later_parts_of_the_engine_are_harmless() {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell));
    tester
        .engine
        .request(Request::ReportVisiblePanes(VisiblePanes::default()));
    tester.run("echo fine");
    assert!(tester.output().contains("\nfine\n"));
}

#[cfg(unix)]
#[test]
fn titles_progress_and_bells_are_reported_and_cleared() {
    let tester = waiting_zsh();
    tester.enter("printf '\\e]2;building\\a\\e]9;4;1;42\\a\\a'; sleep 0.2");
    tester.wait_until("the title and progress are known", |tester| {
        let screen = tester.facts().screen;
        screen.title == "building" && screen.progress_code == "4;1;42"
    });
    let progress = tester.facts().screen.progress.unwrap();
    assert_eq!(progress.percentage.unwrap().value(), 42);
    assert!(tester.facts().command.running_since.is_some());
    tester.wait_for_command_line();
    assert!(tester.pane_events().contains(&PaneEvent::BellRang));

    tester.run("true");
    let screen = tester.facts().screen;
    assert_eq!(screen.title, "");
    assert_eq!(screen.progress_code, "");
    assert_eq!(screen.progress, None);
    assert!(screen.last_output.is_some());
    assert!(screen.live_bottom.lines.iter().any(|line| line == "true"));
}

#[cfg(unix)]
#[test]
fn programs_get_the_mouse_when_they_ask_for_it() {
    let tester = waiting_zsh();
    let ask_for_mouse = "printf '\\e[?1000h\\e[?1006h'; stty raw -echo; \
                         dd bs=1 count=9 2>/dev/null | od -c; stty sane; printf '\\e[?1000l'";
    tester.enter(ask_for_mouse);
    tester.wait_until("the program wants clicks", |tester| {
        tester.snapshot().modes.mouse == MouseReporting::Clicks
    });
    tester.ask(PaneRequest::UseMouse(MouseInput {
        action: MouseAction::Press(MouseButton::Left),
        point: GridPoint {
            area: TextArea::Output,
            visible_row: 1,
            column: 2,
        },
        modifiers: Modifiers::default(),
    }));
    tester.wait_for_output("033   [   <   0   ;   3   ;   2   M");
}

#[cfg(unix)]
#[test]
fn a_program_learns_the_colours_of_its_pane() {
    let tester = waiting_zsh();
    let light = Colour::from_hex(0x00fa_fafa);
    let changes = ColourChanges::from([(ColourRole::Background, light)]);
    let palette = Arc::new(ColourPalette::default().with_changes(&changes));
    tester.ask(PaneRequest::UseColours(palette));
    tester.run(
        "stty raw -echo; printf '\\e]11;?\\a'; IFS= read -rk 24 answer; stty sane; \
         print -r -- ${(q)answer}",
    );
    assert!(
        tester.output().contains("rgb:fafa/fafa/fafa"),
        "{}",
        tester.output()
    );
}

#[cfg(unix)]
#[test]
fn a_colour_change_recolours_waiting_text_without_a_new_prompt() {
    let tester = waiting_zsh();
    tester.ask_text("echo");
    tester.wait_until("the command has its colour", |tester| {
        tester.has_command_line_colour("echo", "fish_color_command")
    });
    let orange = Colour::from_hex(0x00ff_8800);
    let changes = ColourChanges::from([(ColourRole::FishColorCommand, orange)]);
    let palette = ColourPalette::default().with_changes(&changes);
    tester.ask(PaneRequest::UseColours(Arc::new(palette.clone())));
    tester.wait_until_quiet();
    assert!(tester.has_command_line_colour("echo", "fish_color_command"));
    assert_eq!(palette.colour(ColourRole::FishColorCommand), orange);
    assert!(tester.finished_commands().is_empty());
}
