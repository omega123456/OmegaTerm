use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, AppContext as _, CursorStyle, Entity, Focusable as _, KeyDownEvent, Keystroke, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext, point, px, size,
};
use gpui_component::Root;
use omegaterm_app::app_zoom::AppZoom;
use omegaterm_app::application;
use omegaterm_app::terminal_pane::cell_metrics::CellMetrics;
use omegaterm_app::terminal_pane::messages::{MatchKeys, PaneLook, PaneMessage, PaneSetup};
use omegaterm_app::terminal_pane::pane::TerminalPane;
use omegaterm_engine::contract::activity::{PaneActivity, RunningCommand};
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{CommandLineKind, Platform};
use omegaterm_engine::contract::snapshot::{GridPoint, PaneSnapshot, TextArea};

use crate::support::pointer_style::shown_pointer_style;

pub const ONE_USUAL_NOTCH: f32 = match Platform::current() {
    Platform::Mac => 1.0,
    Platform::Windows => 3.0,
};
const WINDOW_WIDTH: Pixels = px(900.0);
const WINDOW_HEIGHT: Pixels = px(500.0);
const HALF: f32 = 0.5;

pub struct PaneTester {
    pub cx: VisualTestContext,
    pub pane: Entity<TerminalPane>,
    requests: Rc<RefCell<Vec<PaneRequest>>>,
    messages: Rc<RefCell<Vec<PaneMessage>>>,
    settings: Settings,
}

impl PaneTester {
    pub fn open(cx: &mut TestAppContext) -> Self {
        Self::open_with(Settings::default(), cx)
    }

    pub fn open_with(settings: Settings, cx: &mut TestAppContext) -> Self {
        cx.update(application::prepare);
        let requests = Rc::new(RefCell::new(Vec::new()));
        let received = Rc::clone(&requests);
        let setup = PaneSetup {
            look: look_of(&settings),
            command_line: CommandLineKind::HiddenFish,
            send_request: Rc::new(move |request| received.borrow_mut().push(request)),
        };
        let opened: Rc<RefCell<Option<Entity<TerminalPane>>>> = Rc::default();
        let opens = Rc::clone(&opened);
        let window_size = size(WINDOW_WIDTH, WINDOW_HEIGHT);
        let window = cx.open_window(window_size, move |window, cx| {
            let pane = cx.new(|cx| TerminalPane::new(setup, window, cx));
            pane.focus_handle(cx).focus(window, cx);
            opens.replace(Some(pane.clone()));
            Root::new(pane, window, cx)
        });
        let pane = opened.take().unwrap();
        let messages = Rc::new(RefCell::new(Vec::new()));
        let told = Rc::clone(&messages);
        let note = move |_, message: &PaneMessage, _: &mut App| {
            told.borrow_mut().push(message.clone());
        };
        cx.update(|cx| cx.subscribe(&pane, note).detach());
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, _cx| window.activate_window());
        cx.run_until_parked();
        Self {
            cx,
            pane,
            requests,
            messages,
            settings,
        }
    }

    pub fn update<Answer>(
        &mut self,
        change: impl FnOnce(&mut TerminalPane, &mut gpui::Context<TerminalPane>) -> Answer,
    ) -> Answer {
        let answer = self.pane.update(&mut self.cx, change);
        self.cx.run_until_parked();
        answer
    }

    pub fn receive(&mut self, event: PaneEvent) {
        self.update(|pane, cx| pane.receive(event, cx));
    }

    pub fn show(&mut self, snapshot: PaneSnapshot) {
        self.receive(PaneEvent::ScreenChanged(Arc::new(snapshot)));
    }

    pub fn start_program(&mut self) {
        self.receive(PaneEvent::ActivityChanged(PaneActivity::Running(
            RunningCommand {
                text: None,
                started: Instant::now(),
            },
        )));
    }

    pub fn wait_for_command(&mut self) {
        self.receive(PaneEvent::ActivityChanged(PaneActivity::WaitingForCommand));
    }

    pub fn take_requests(&self) -> Vec<PaneRequest> {
        self.requests.take()
    }

    pub fn take_latest_rows(&self) -> Option<u16> {
        let requests = self.take_requests().into_iter();
        let mut sizes = requests.filter_map(|request| match request {
            PaneRequest::Resize(size) => Some(size.rows),
            _ => None,
        });
        sizes.next_back()
    }

    pub fn take_messages(&self) -> Vec<PaneMessage> {
        self.messages.take()
    }

    pub fn cell(&mut self, row: u16, column: u16) -> Point<Pixels> {
        let look = self.settings.look.clone();
        let metrics = self
            .cx
            .update(|window, _cx| CellMetrics::measure(&look, window));
        let padding = AppZoom::of(&look).enlarge(px(f32::from(look.pane_padding)));
        let middle = |cells: u16| f32::from(cells) + HALF;
        point(
            padding + metrics.width * middle(column),
            padding + metrics.height * middle(row),
        )
    }

    pub fn press_mouse(&mut self, press: MouseDownEvent) {
        self.cx.simulate_event(press);
        self.cx.run_until_parked();
    }

    pub fn release_mouse(&mut self, button: MouseButton, position: Point<Pixels>) {
        self.cx.simulate_event(MouseUpEvent {
            button,
            position,
            click_count: 1,
            ..MouseUpEvent::default()
        });
        self.cx.run_until_parked();
    }

    pub fn move_mouse(&mut self, position: Point<Pixels>, modifiers: Modifiers) {
        self.cx.simulate_mouse_move(position, None, modifiers);
        self.cx.run_until_parked();
    }

    pub fn pointer_style(&self) -> CursorStyle {
        shown_pointer_style(&self.cx)
    }

    pub fn turn_wheel(&mut self, lines: f32, modifiers: Modifiers) {
        self.scroll(ScrollDelta::Lines(point(0.0, lines)), modifiers);
    }

    pub fn swipe_by_lines(&mut self, lines: f32, modifiers: Modifiers) {
        let line_height = self.cell(1, 0).y - self.cell(0, 0).y;
        let distance = point(px(0.0), line_height * lines);
        self.scroll(ScrollDelta::Pixels(distance), modifiers);
    }

    fn scroll(&mut self, delta: ScrollDelta, modifiers: Modifiers) {
        let position = self.cell(0, 0);
        self.cx.simulate_event(ScrollEvent {
            position,
            modifiers,
            delta,
            ..ScrollEvent::default()
        });
        self.cx.run_until_parked();
    }

    pub fn press_key(&mut self, keystroke: Keystroke) {
        self.cx.simulate_event(KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        });
        self.cx.run_until_parked();
    }

    pub fn use_settings(&mut self, settings: &Settings) {
        self.settings = settings.clone();
        self.update(|pane, cx| pane.use_look(look_of(settings), cx));
    }
}

fn look_of(settings: &Settings) -> PaneLook {
    PaneLook {
        settings: Arc::new(settings.clone()),
        palette: Arc::new(ColourPalette::default()),
        match_keys: MatchKeys::default(),
        scroll_to_bottom_keys: None,
    }
}

pub fn pressed(button: MouseButton, position: Point<Pixels>) -> MouseDownEvent {
    MouseDownEvent {
        button,
        position,
        click_count: 1,
        ..MouseDownEvent::default()
    }
}

pub const fn output_point(visible_row: usize, column: usize) -> GridPoint {
    GridPoint {
        area: TextArea::Output,
        visible_row,
        column,
    }
}
