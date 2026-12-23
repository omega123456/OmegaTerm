use gpui::{
    AppContext as _, Bounds, Context, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, VisualTestContext, px, size,
};
use gpui_component::Root;
use omegaterm_app::application;
use omegaterm_app::application::state::Application;
use omegaterm_app::main_window::MainWindow;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::workspace::state::Workspace;

use super::sample_application::{SampleApplication, SampleSetup, SentRequests};

const WINDOW_WIDTH: f32 = 1200.0;
const WINDOW_HEIGHT: f32 = 760.0;
const HALF: f32 = 0.5;

pub struct WindowTester<'test> {
    pub application: Entity<Application>,
    pub requests: SentRequests,
    pub cx: &'test mut VisualTestContext,
}

impl<'test> WindowTester<'test> {
    pub fn open(setup: SampleSetup, cx: &'test mut TestAppContext) -> Self {
        cx.update(application::prepare);
        let SampleApplication {
            application,
            requests,
        } = cx.update(|cx| setup.open(cx));
        let shown = application.clone();
        let window_size = size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT));
        let window = cx.open_window(window_size, |window, cx| {
            let main_window = cx.new(|cx| MainWindow::new(&shown, window, cx));
            Root::new(main_window, window, cx)
        });
        let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
        cx.simulate_accessibility_activation();
        cx.run_until_parked();
        Self {
            application,
            requests,
            cx,
        }
    }

    pub fn change<Answer>(
        &mut self,
        change: impl FnOnce(&mut Application, &mut Context<Application>) -> Answer,
    ) -> Answer {
        let answer = self.application.update(self.cx, change);
        self.cx.run_until_parked();
        answer
    }

    pub fn receive(&mut self, event: Event) {
        self.change(|application, cx| application.receive(event, cx));
    }

    pub fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    pub fn workspace(&self) -> Workspace {
        self.application
            .read_with(self.cx, |application, _| application.workspace().clone())
    }

    pub fn shown_tab(&self) -> Tab {
        self.workspace().active_tab().unwrap().clone()
    }

    pub fn focused_pane(&self) -> PaneId {
        self.shown_tab().focused_pane
    }

    pub fn tab_names(&self) -> Vec<String> {
        self.workspace()
            .tabs_in_shown_order()
            .into_iter()
            .map(|tab| tab.name.clone())
            .collect()
    }

    pub fn place_of(&mut self, selector: &str) -> Bounds<Pixels> {
        let selector: &'static str = selector.to_owned().leak();
        self.cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is not on the screen"))
    }

    pub fn is_on_screen(&mut self, selector: &str) -> bool {
        let selector: &'static str = selector.to_owned().leak();
        self.cx.debug_bounds(selector).is_some()
    }

    pub fn click(&mut self, selector: &str) {
        let position = self.place_of(selector).center();
        self.cx.simulate_click(position, Modifiers::default());
        self.cx.run_until_parked();
    }

    pub fn double_click(&mut self, selector: &str) {
        let position = self.place_of(selector).center();
        for click_count in 1..=2 {
            self.cx.simulate_event(MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count,
                first_mouse: false,
            });
            self.cx.simulate_event(MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count,
            });
            self.cx.run_until_parked();
        }
    }

    pub fn drag(&mut self, selector: &str, target: Point<Pixels>) {
        self.drag_without_letting_go(selector, target);
        self.cx
            .simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    pub fn drag_without_letting_go(&mut self, selector: &str, target: Point<Pixels>) {
        let start = self.place_of(selector).center();
        self.cx
            .simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        let on_the_way = start + (target - start) * HALF;
        for position in [on_the_way, target, target] {
            self.cx
                .simulate_mouse_move(position, MouseButton::Left, Modifiers::default());
            self.cx.run_until_parked();
        }
    }

    pub fn accessible_elements(&mut self) -> String {
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap()
    }
}
