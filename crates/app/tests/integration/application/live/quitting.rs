use std::fs;
use std::process::Command;

use gpui::TestAppContext;
use omegaterm_app::application::questions::Answer;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use tempfile::TempDir;

use crate::support::sample_events::agent_event;

use super::live_app::{LiveApp, full_path};

const CONFIRM: Answer = Answer::Confirm {
    is_choice_ticked: false,
};

fn is_alive(process: &str) -> bool {
    Command::new("kill")
        .args(["-0", process])
        .output()
        .unwrap()
        .status
        .success()
}

#[gpui::test]
fn quitting_names_everything_that_runs_and_leaves_nothing_behind(cx: &mut TestAppContext) {
    let files = TempDir::new().unwrap();
    let home = full_path(files.path());
    let number_file = home.join("number");
    let mut app = LiveApp::start_in(&home, cx);
    let command_pane = app.focused_pane();
    app.change(Application::open_default_tab);
    let working_pane = app.focused_pane();
    app.change(Application::open_default_tab);
    let idle_pane = app.focused_pane();
    app.change(|application, cx| {
        application.receive(agent_event(working_pane, AgentStatus::Working), cx);
        application.receive(agent_event(idle_pane, AgentStatus::Idle), cx);
        application.focus_pane(command_pane, cx);
    });
    app.wait_for_every_shell();
    app.enter("sh -c 'echo $$ > number.new; mv number.new number; exec sleep 600'");
    app.wait_until("the program runs", |application| {
        let is_running = application
            .pane(command_pane)
            .unwrap()
            .activity
            .is_running();
        is_running && number_file.exists()
    });
    let process = fs::read_to_string(&number_file).unwrap().trim().to_owned();

    app.change(Application::quit_when_agreed);
    let question = app
        .change(|application, _| application.question().cloned())
        .unwrap();
    assert_eq!(
        question.title,
        "Quit omegaTerm and stop 2 agents and 1 command?"
    );
    assert_eq!(question.stopped.len(), 3);

    let before = app.workspace();
    app.change(|application, cx| application.answer(Answer::Cancel, cx));
    assert_eq!(app.workspace(), before);
    assert!(is_alive(&process));

    app.change(Application::quit_when_agreed);
    app.change(|application, cx| application.answer(CONFIRM, cx));
    app.wait_until("the program has ended", |_| !is_alive(&process));
    app.end();
}
