use std::sync::Arc;
use std::time::Duration;

use gpui::{ClipboardItem, Pixels, TestAppContext, px, size};
use omegaterm_app::application::events::PaneCommand;
use omegaterm_app::application::questions::StoppedProgram;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{LookSettings, Settings};
use omegaterm_engine::contract::shells::{CommandLineKind, Platform, ShellId};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::events_elsewhere::{command_line_event, events_in_a_project_on};
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{
    project_event, running_event, server_event, shown_folder_event, waiting_event,
};
use crate::support::window_tester::WindowTester;

const LONG_SERVER: &str = "build-machine-7.internal.example.com";
const NO_COMMAND_LINE: &str = "no-command-line";
const PASTE_QUESTION: &str = "Paste 2 lines into Ubuntu (WSL)?";
const HEIGHT: f32 = 760.0;
const WIDE_WINDOW: u16 = 1600;
const NARROW_WINDOW: u16 = 560;
const NARROWEST_WINDOW: u16 = 420;
const STEP_BETWEEN_WIDTHS: usize = 20;
const LONGER_THAN_A_TOOLTIP_WAITS: Duration = Duration::from_secs(2);
const HALF_A_PIXEL: Pixels = px(0.5);

struct ServerPane<'test> {
    window: WindowTester<'test>,
    pane: PaneId,
}

impl<'test> ServerPane<'test> {
    fn open(server: &str, cx: &'test mut TestAppContext) -> Self {
        let mut window = WindowTester::open(SampleSetup::default(), cx);
        window.cx.update(|_, cx| cx.set_reduce_motion(true));
        let pane = window.focused_pane();
        for event in events_in_a_project_on(server, pane) {
            window.receive(event);
        }
        window.receive(waiting_event(pane));
        Self { window, pane }
    }

    fn beside_another_pane(server: &str, cx: &'test mut TestAppContext) -> Self {
        let mut tester = Self::open(server, cx);
        tester.window.split_to_the_right();
        tester
    }

    fn title(&self) -> String {
        let pane = self.pane;
        self.window
            .application
            .read_with(self.window.cx, |application, _| {
                application.pane_title(pane)
            })
    }

    fn use_window_width(&mut self, width: u16) {
        let width = px(f32::from(width));
        self.window.cx.simulate_resize(size(width, px(HEIGHT)));
        self.window.cx.run_until_parked();
    }

    fn part(&self, name: &str) -> String {
        format!("{name}-{}", self.pane)
    }

    fn title_width(&mut self) -> Pixels {
        let title = self.part("header-title");
        self.window.place_of(&title).size.width
    }

    fn shows_project(&mut self) -> bool {
        let title = self.part("header-title");
        let project = self.part("header-quiet");
        self.window.place_of(&project).top() < self.window.place_of(&title).bottom()
    }

    fn tells_the_whole_name(&mut self) -> bool {
        self.window
            .is_on_screen(&format!("whole name: {LONG_SERVER}"))
    }
}

struct LinuxPane<'test> {
    window: WindowTester<'test>,
    pane: PaneId,
}

impl<'test> LinuxPane<'test> {
    fn open(cx: &'test mut TestAppContext) -> Self {
        let setup = SampleSetup {
            platform: Platform::Windows,
            ..SampleSetup::default()
        };
        let mut window = WindowTester::open(setup, cx);
        let shell = ShellId::Wsl("Ubuntu".into());
        window.change(|application, cx| application.open_tab(&shell, cx));
        let pane = window.focused_pane();
        window.receive(waiting_event(pane));
        Self { window, pane }
    }

    fn use_command_line(&mut self, command_line: CommandLineKind) {
        self.window
            .receive(command_line_event(self.pane, command_line));
    }

    fn paste_two_lines(&mut self) {
        let lines = ClipboardItem::new_string("first\nsecond".into());
        self.window.cx.write_to_clipboard(lines);
        self.window.change(|application, cx| {
            application.send_pane_command(PaneCommand::Paste, cx);
        });
    }

    fn asks_before_pasting(&mut self) -> bool {
        self.window
            .accessible("AlertDialog", PASTE_QUESTION)
            .is_some()
    }
}

#[gpui::test]
fn a_title_names_the_server_and_then_its_command(cx: &mut TestAppContext) {
    let mut tester = ServerPane::open("web1", cx);
    let pane = tester.pane;
    assert_eq!(tester.title(), "web1");

    tester.window.receive(running_event(pane, "make\ntest"));
    assert_eq!(tester.title(), "web1: make");

    tester.window.receive(server_event(pane, None));
    assert_eq!(tester.title(), "make");
    tester.window.receive(waiting_event(pane));
    assert_eq!(tester.title(), "zsh");
}

#[gpui::test]
fn a_login_that_is_not_finished_keeps_the_typed_command(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();

    window.receive(running_event(pane, "ssh web1"));

    let title = window
        .application
        .read_with(window.cx, |application, _| application.pane_title(pane));
    assert_eq!(title, "ssh web1");
}

#[gpui::test]
fn the_project_goes_before_the_name_of_the_server_is_cut(cx: &mut TestAppContext) {
    let mut tester = ServerPane::beside_another_pane(LONG_SERVER, cx);
    let tab = tester.window.shown_tab().id;
    tester.window.click(&format!("tab-{tab}"));
    tester.use_window_width(WIDE_WINDOW);
    let whole_title = tester.title_width();
    assert!(tester.shows_project());
    let mut was_cut = false;

    let widths = (NARROW_WINDOW..=WIDE_WINDOW)
        .rev()
        .step_by(STEP_BETWEEN_WIDTHS);
    for width in widths {
        tester.use_window_width(width);
        let is_cut = tester.title_width() < whole_title - HALF_A_PIXEL;
        assert!(!is_cut || !tester.shows_project(), "at {width}");
        assert_eq!(tester.tells_the_whole_name(), is_cut, "at {width}");
        was_cut |= is_cut;
    }

    assert!(was_cut);
}

#[gpui::test]
fn a_header_on_a_server_overlaps_nothing_at_every_zoom_step(cx: &mut TestAppContext) {
    let mut tester = ServerPane::beside_another_pane(LONG_SERVER, cx);
    let pane = tester.pane;
    tester.window.receive(running_event(pane, "make"));

    for app_zoom in LookSettings::APP_ZOOM_STEPS {
        let settings = Settings {
            look: LookSettings {
                app_zoom,
                ..LookSettings::default()
            },
            ..Settings::default()
        };
        tester
            .window
            .receive(Event::SettingsChanged(Arc::new(settings)));
        for width in [WIDE_WINDOW, NARROW_WINDOW * 2] {
            tester.use_window_width(width);
            assert_title_stays_before_the_button(&mut tester);
        }
    }
}

fn assert_title_stays_before_the_button(tester: &mut ServerPane<'_>) {
    let title = tester.part("header-title");
    let more = tester.part("pane-more");
    let header = tester.part("pane-header");
    let title = tester.window.place_of(&title);
    let more = tester.window.place_of(&more);
    let header = tester.window.place_of(&header);
    assert!(title.right() <= more.left());
    assert!(more.right() <= header.right());
    assert!(title.top() >= header.top());
    assert!(title.bottom() <= header.bottom());
}

#[gpui::test]
fn pointing_at_a_cut_name_shows_the_whole_one(cx: &mut TestAppContext) {
    let mut tester = ServerPane::beside_another_pane(LONG_SERVER, cx);
    tester.use_window_width(NARROW_WINDOW);
    let title = tester.part("header-title");
    let middle = tester.window.place_of(&title).center();

    tester.window.move_pointer_to(middle);
    tester.window.let_time_pass(LONGER_THAN_A_TOOLTIP_WAITS);

    let elements = tester.window.accessible_elements();
    let tooltip = elements.iter().find(|element| element.role() == "Tooltip");
    assert!(tooltip.is_some());
}

#[gpui::test]
fn the_title_of_the_window_tells_a_cut_name_whole(cx: &mut TestAppContext) {
    let mut tester = ServerPane::open(LONG_SERVER, cx);
    let whole_name = format!("whole name: {LONG_SERVER} · api");
    tester.window.change(Application::switch_tab_bar);
    assert!(!tester.window.is_on_screen(&whole_name));

    tester.use_window_width(NARROWEST_WINDOW);

    assert!(tester.window.is_on_screen(&whole_name));
    let last_button = tester.window.place_of("settings");
    assert!(last_button.right() <= px(f32::from(NARROWEST_WINDOW)));
}

#[gpui::test]
fn the_label_follows_the_real_command_line_of_an_open_pane(cx: &mut TestAppContext) {
    let mut tester = LinuxPane::open(cx);

    tester.use_command_line(CommandLineKind::HiddenFish);
    assert!(!tester.window.is_on_screen(NO_COMMAND_LINE));

    tester.use_command_line(CommandLineKind::Plain);
    assert!(tester.window.is_on_screen(NO_COMMAND_LINE));
}

#[gpui::test]
fn the_question_before_pasting_follows_the_real_command_line(cx: &mut TestAppContext) {
    let mut tester = LinuxPane::open(cx);

    tester.use_command_line(CommandLineKind::HiddenFish);
    tester.paste_two_lines();
    assert!(!tester.asks_before_pasting());

    tester.use_command_line(CommandLineKind::Plain);
    tester.paste_two_lines();
    assert!(tester.asks_before_pasting());
}

#[gpui::test]
fn stopping_a_command_on_a_server_names_the_folder_there(cx: &mut TestAppContext) {
    let mut tester = ServerPane::open("web1", cx);
    tester.window.receive(running_event(tester.pane, "make"));

    tester.window.press_shortcut(ShortcutAction::ClosePane);

    let question = "Close \"web1: make\" and stop 1 command?";
    assert!(tester.window.accessible("AlertDialog", question).is_some());
    let stopped: StoppedProgram = tester
        .window
        .application
        .read_with(tester.window.cx, |application, _| {
            application.question().unwrap().stopped[0].clone()
        });
    assert_eq!(stopped.name, "web1: make");
    assert_eq!(stopped.place, "web1 · api · ~/api");
}

#[gpui::test]
fn a_pane_that_waits_on_a_server_closes_without_a_question(cx: &mut TestAppContext) {
    let mut tester = ServerPane::open("web1", cx);
    let pane = tester.pane;

    tester.window.press_shortcut(ShortcutAction::ClosePane);

    assert!(
        tester
            .window
            .has_sent(|request| *request == Request::ClosePane(pane))
    );
}

#[gpui::test]
fn a_linux_pane_shows_its_folder_without_a_server(cx: &mut TestAppContext) {
    let mut tester = LinuxPane::open(cx);
    let pane = tester.pane;
    tester.window.receive(project_event(pane, "api"));
    tester
        .window
        .receive(shown_folder_event(pane, Some("~/api")));

    let title_and_folder =
        tester
            .window
            .application
            .read_with(tester.window.cx, |application, _| {
                let state = application.pane(pane).unwrap();
                [state.title(), application.short_folder_of(state)]
            });

    assert_eq!(title_and_folder, ["Ubuntu (WSL)", "~/api"]);
}
