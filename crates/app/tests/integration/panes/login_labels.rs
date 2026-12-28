use std::sync::Arc;
use std::time::Duration;

use gpui::{Pixels, TestAppContext, px, size};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::remote::{LoginNotice, ServerName, ShownFolder};
use omegaterm_engine::contract::settings::{LookSettings, Settings};
use omegaterm_engine::contract::shells::{CommandLineKind, Platform, ShellId};

use crate::support::events_elsewhere::{command_line_event, login_notice_event};
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{project_event, running_event, server_event, waiting_event};
use crate::support::window_tester::WindowTester;

const LONG_SERVER: &str = "build-machine-7.internal.example.com";
const CONNECTING: &str = "connecting";
const PROBLEM: &str = "login-problem";
const NO_COMMAND_LINE: &str = "no-command-line";
const HEIGHT: f32 = 760.0;
const WIDE_WINDOW: u16 = 1600;
const NARROW_WINDOW: u16 = 560;
const NARROWEST_WINDOW: u16 = 420;
const STEP_BETWEEN_WIDTHS: usize = 80;
const WIDEST_CONNECTING_TEXT: f32 = 180.0;
const LONGER_THAN_A_TOOLTIP_WAITS: Duration = Duration::from_secs(2);

#[derive(Debug, PartialEq)]
struct ShownProblem {
    label: &'static str,
    explanation: String,
}

struct NotedPane<'test> {
    window: WindowTester<'test>,
    pane: PaneId,
}

impl<'test> NotedPane<'test> {
    fn alone(cx: &'test mut TestAppContext) -> Self {
        let mut window = WindowTester::open(SampleSetup::default(), cx);
        window.cx.update(|_, cx| cx.set_reduce_motion(true));
        let pane = window.focused_pane();
        window.receive(waiting_event(pane));
        Self { window, pane }
    }

    fn beside_another_pane(cx: &'test mut TestAppContext) -> Self {
        let mut tester = Self::alone(cx);
        tester.window.split_to_the_right();
        tester
    }

    fn note(&mut self, notice: LoginNotice) {
        self.window
            .receive(login_notice_event(self.pane, Some(notice)));
    }

    fn problem(&self) -> ShownProblem {
        self.window
            .application
            .read_with(&*self.window.cx, |application, _| {
                let problem = application.pane(self.pane).unwrap().login_problem();
                let problem = problem.unwrap();
                ShownProblem {
                    label: problem.label,
                    explanation: problem.explanation,
                }
            })
    }

    fn use_window_width(&mut self, width: Pixels) {
        self.window.cx.simulate_resize(size(width, px(HEIGHT)));
        self.window.cx.run_until_parked();
    }

    fn use_zoom(&mut self, app_zoom: u16) {
        let settings = Settings {
            look: LookSettings {
                app_zoom,
                ..LookSettings::default()
            },
            ..Settings::default()
        };
        self.window
            .receive(Event::SettingsChanged(Arc::new(settings)));
    }

    fn assert_the_note_stays_between_title_and_button(&mut self) {
        let pane = self.pane;
        let title = self.window.place_of(&format!("header-title-{pane}"));
        let note = self.window.place_of(CONNECTING);
        let more = self.window.place_of(&format!("pane-more-{pane}"));
        let header = self.window.place_of(&format!("pane-header-{pane}"));
        assert!(title.right() <= note.left(), "{title:?} {note:?}");
        assert!(note.right() <= more.left(), "{note:?} {more:?}");
        assert!(more.right() <= header.right(), "{more:?} {header:?}");
    }
}

fn web1() -> ServerName {
    ServerName::new("web1")
}

fn missing_folder() -> LoginNotice {
    LoginNotice::FolderNotFound {
        server: web1(),
        folder: ShownFolder::new("~/srv/api"),
    }
}

fn problem(label: &'static str, explanation: &str) -> ShownProblem {
    ShownProblem {
        label,
        explanation: explanation.into(),
    }
}

#[gpui::test]
fn each_problem_is_named_and_explained(cx: &mut TestAppContext) {
    let mut tester = NotedPane::beside_another_pane(cx);
    let failed = "Could not log in to web1. This pane is on this computer.";
    let lost = "The connection to web1 ended. This pane is on this computer.";
    let folder =
        "The folder ~/srv/api could not be opened on web1. This pane is in the home folder.";

    for (notice, expected) in [
        (LoginNotice::Failed(web1()), problem("Login failed", failed)),
        (LoginNotice::Lost(web1()), problem("Connection lost", lost)),
        (missing_folder(), problem("Folder not found", folder)),
    ] {
        tester.note(notice);
        assert!(tester.window.is_on_screen(PROBLEM));
        assert_eq!(tester.problem(), expected);
    }

    tester.window.receive(login_notice_event(tester.pane, None));
    assert!(!tester.window.is_on_screen(PROBLEM));
}

#[gpui::test]
fn an_explanation_names_the_place_where_the_pane_really_is(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform: Platform::Windows,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    let shell = ShellId::Wsl("Ubuntu".into());
    window.change(|application, cx| application.open_tab(&shell, cx));
    let pane = window.focused_pane();
    let mut tester = NotedPane { window, pane };

    tester.note(LoginNotice::Failed(web1()));
    let in_linux = "Could not log in to web1. This pane is on Ubuntu (WSL).";
    assert_eq!(tester.problem().explanation, in_linux);

    tester.window.receive(server_event(pane, Some("jump")));
    tester.note(LoginNotice::Lost(web1()));
    let on_a_server = "The connection to web1 ended. This pane is on jump.";
    assert_eq!(tester.problem().explanation, on_a_server);
}

#[gpui::test]
fn pointing_at_a_problem_explains_it(cx: &mut TestAppContext) {
    let mut tester = NotedPane::beside_another_pane(cx);
    tester.note(LoginNotice::Failed(web1()));

    let label = tester.window.place_of(PROBLEM).center();
    tester.window.move_pointer_to(label);
    tester.window.let_time_pass(LONGER_THAN_A_TOOLTIP_WAITS);

    let elements = tester.window.accessible_elements();
    assert!(elements.iter().any(|element| element.role() == "Tooltip"));
}

#[gpui::test]
fn a_problem_comes_before_the_missing_command_line(cx: &mut TestAppContext) {
    let mut tester = NotedPane::beside_another_pane(cx);
    let pane = tester.pane;
    tester
        .window
        .receive(command_line_event(pane, CommandLineKind::Plain));
    assert!(tester.window.is_on_screen(NO_COMMAND_LINE));

    tester.note(LoginNotice::Lost(web1()));
    assert!(tester.window.is_on_screen(PROBLEM));
    assert!(!tester.window.is_on_screen(NO_COMMAND_LINE));

    tester.window.receive(login_notice_event(pane, None));
    assert!(tester.window.is_on_screen(NO_COMMAND_LINE));
}

#[gpui::test]
fn a_login_shows_its_server_and_keeps_the_typed_command_as_title(cx: &mut TestAppContext) {
    let mut tester = NotedPane::beside_another_pane(cx);
    let pane = tester.pane;
    tester.window.receive(running_event(pane, "ssh web1"));
    tester.note(LoginNotice::Connecting(web1()));

    let texts = tester
        .window
        .application
        .read_with(&*tester.window.cx, |application, _| {
            let state = application.pane(pane).unwrap();
            [state.connecting_text(), Some(state.title())]
        });

    assert_eq!(
        texts,
        [
            Some("Connecting to web1".to_owned()),
            Some("ssh web1".to_owned())
        ]
    );
    assert!(tester.window.is_on_screen(CONNECTING));
    assert!(!tester.window.is_on_screen(PROBLEM));
    let cut = "whole name: Connecting to web1";
    assert!(!tester.window.is_on_screen(cut));
}

#[gpui::test]
fn a_long_server_name_is_cut_and_pushes_nothing_out_of_the_header(cx: &mut TestAppContext) {
    let mut tester = NotedPane::beside_another_pane(cx);
    let pane = tester.pane;
    let server = ServerName::new(LONG_SERVER);
    tester.window.receive(project_event(pane, "api"));
    tester.window.receive(running_event(pane, "ssh work"));
    tester.note(LoginNotice::Connecting(server));
    let whole_text = format!("whole name: Connecting to {LONG_SERVER}");

    for app_zoom in LookSettings::APP_ZOOM_STEPS {
        tester.use_zoom(app_zoom);
        let share = f32::from(app_zoom) / 100.0;
        let widest_text = px(WIDEST_CONNECTING_TEXT * share + 1.0);
        let widths = (NARROW_WINDOW..=WIDE_WINDOW).step_by(STEP_BETWEEN_WIDTHS);
        for width in widths {
            tester.use_window_width(px(f32::from(width) * share));
            tester.assert_the_note_stays_between_title_and_button();
            assert!(tester.window.place_of(CONNECTING).size.width <= widest_text);
            assert!(tester.window.is_on_screen(&whole_text), "at {width}");
        }
        assert!(tester.window.is_on_screen(&format!("split_right-{pane}")));
    }
}

#[gpui::test]
fn a_long_server_name_pushes_no_button_out_of_the_title_bar(cx: &mut TestAppContext) {
    let mut tester = NotedPane::alone(cx);
    let server = ServerName::new(LONG_SERVER);
    tester.note(LoginNotice::Connecting(server));

    for width in [WIDE_WINDOW, NARROW_WINDOW, NARROWEST_WINDOW] {
        let width = px(f32::from(width));
        tester.use_window_width(width);
        let note = tester.window.place_of(CONNECTING);
        let first_button = tester.window.place_of("split_right");
        let last_button = tester.window.place_of("settings");
        assert!(note.right() <= first_button.left(), "at {width}: {note:?}");
        assert!(last_button.right() <= width, "at {width}");
    }
}
