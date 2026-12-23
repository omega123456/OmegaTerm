use std::fs;
use std::path::PathBuf;

use gpui::TestAppContext;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use tempfile::TempDir;

use crate::support::window_tester::WindowTester;

use super::live_app::full_path;
use super::live_window::{close, open_window_in, wait_for_the_command_line};

const ASKING_SCREEN: &str =
    include_str!("../../../../../engine/tests/integration/agents/screens/claude-asking.txt");
const PRETEND_CLAUDE: &str = "cat screen.txt\nread answer\nexit 3\n";
const START_AS_CLAUDE: &str = "(exec -a claude /bin/sh pretend-claude)";

struct Stage {
    home: PathBuf,
    _files: TempDir,
}

impl Stage {
    fn new() -> Self {
        let files = TempDir::new().unwrap();
        let home = full_path(files.path());
        fs::write(home.join("screen.txt"), ASKING_SCREEN).unwrap();
        fs::write(home.join("pretend-claude"), PRETEND_CLAUDE).unwrap();
        Self {
            home,
            _files: files,
        }
    }
}

fn type_command(window: &mut WindowTester<'_>, command: &str) {
    let text = command.to_owned();
    window.change(|application, _| {
        let pane = application.workspace().focused_pane().unwrap().id;
        let typing = omegaterm_engine::contract::requests::PaneRequest::TypeText(text);
        application.request_from_pane(pane, typing);
    });
    window.press("enter");
}

fn wait_for_status(window: &mut WindowTester<'_>, pane: PaneId, status: AgentStatus) {
    window.wait_until(status.label(), |window| {
        window.change(|application, _| application.status_of(pane)) == Some(status)
    });
}

#[gpui::test]
fn an_agent_in_another_tab_calls_the_person_and_asks_before_it_is_closed(cx: &mut TestAppContext) {
    let stage = Stage::new();
    let mut window = open_window_in(&stage.home, cx);
    wait_for_the_command_line(&mut window);
    let agent = window.focused_pane();
    type_command(&mut window, START_AS_CLAUDE);
    window.press_shortcut(ShortcutAction::NewTerminal);

    window.wait_until("the pop-up shows", |window| {
        window.is_on_screen(&format!("popup-{agent}"))
    });
    assert_eq!(window.system.unread_count(), 1);
    assert!(window.is_on_screen("notice-strip"));

    window.press_shortcut(ShortcutAction::NextWaiting);
    assert_eq!(window.focused_pane(), agent);
    window.wait_until("the notice is read", |window| {
        window.system.unread_count() == 0
    });
    assert!(!window.is_on_screen(&format!("popup-{agent}")));

    window.press_shortcut(ShortcutAction::ClosePane);
    let question = window.change(|application, _| application.question().is_some());
    assert!(question);
    window.press("escape");

    window.press("enter");
    wait_for_status(&mut window, agent, AgentStatus::Failed);
    window.press_shortcut(ShortcutAction::ClosePane);
    let question = window.change(|application, _| application.question().is_some());
    assert!(!question);
    close(window);
}
