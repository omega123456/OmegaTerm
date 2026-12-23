use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext as _, Bounds, Context, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, VisualTestContext, px, size,
};
use gpui_component::Root;
use omegaterm_app::application;
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_app::application::state::Application;
use omegaterm_app::main_window::MainWindow;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::Key;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::workspace::state::Workspace;
use serde_json::Value;

use super::sample_application::{SampleApplication, SampleSetup, SentRequests};

const WINDOW_WIDTH: f32 = 1200.0;
const WINDOW_HEIGHT: f32 = 760.0;
const HALF: f32 = 0.5;

fn record_events(
    application: &Entity<Application>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<ApplicationEvent>>> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&events);
    cx.update(|_, cx| {
        cx.subscribe(application, move |_, event: &ApplicationEvent, _| {
            recorded.borrow_mut().push(event.clone());
        })
        .detach();
    });
    events
}

pub struct WindowTester<'test> {
    pub application: Entity<Application>,
    pub requests: SentRequests,
    pub cx: &'test mut VisualTestContext,
    events: Rc<RefCell<Vec<ApplicationEvent>>>,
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
            events: record_events(&application, cx),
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

    pub fn accessible_elements(&mut self) -> Vec<AccessibleElement> {
        self.cx.refresh().unwrap();
        self.cx.run_until_parked();
        let tree = self
            .cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap();
        AccessibleElement::all_in(&serde_json::from_str(&tree).unwrap())
    }

    pub fn accessible(&mut self, role: &str, label: &str) -> Option<AccessibleElement> {
        self.accessible_elements()
            .into_iter()
            .find(|element| element.role() == role && element.label() == label)
    }

    pub fn press_shortcut(&mut self, action: ShortcutAction) {
        let keys = self.application.read_with(self.cx, |application, _| {
            application.shortcuts().keys_for(action).unwrap()
        });
        self.press(&keystroke_text(keys));
    }

    pub fn events(&self) -> Vec<ApplicationEvent> {
        self.events.borrow().clone()
    }

    pub fn has_sent(&self, is_wanted: impl Fn(&Request) -> bool) -> bool {
        self.requests.all().iter().any(is_wanted)
    }

    pub fn split_to_the_right(&mut self) {
        self.press_shortcut(ShortcutAction::SplitRight);
    }
}

#[derive(Clone, Debug)]
pub struct AccessibleElement {
    details: Value,
}

impl AccessibleElement {
    fn all_in(value: &Value) -> Vec<Self> {
        let Value::Object(fields) = value else {
            return Vec::new();
        };
        let own = fields.get("aria").map(|details| Self {
            details: details.clone(),
        });
        own.into_iter()
            .chain(fields.values().flat_map(Self::all_in))
            .collect()
    }

    pub fn role(&self) -> &str {
        self.details["role"].as_str().unwrap_or_default()
    }

    pub fn label(&self) -> &str {
        self.details["label"].as_str().unwrap_or_default()
    }

    pub fn state(&self, name: &str) -> &Value {
        &self.details[name]
    }
}

fn keystroke_text(keys: KeyCombination) -> String {
    let modifiers = [
        (keys.modifiers.control, "ctrl-"),
        (keys.modifiers.alt, "alt-"),
        (keys.modifiers.shift, "shift-"),
        (keys.modifiers.command, "cmd-"),
    ];
    let held: String = modifiers
        .into_iter()
        .filter_map(|(is_held, name)| is_held.then_some(name))
        .collect();
    let key = match keys.key {
        Key::Character(character) => character.to_lowercase().to_string(),
        Key::Named(named) => named.name().to_lowercase(),
        Key::Function(number) => format!("f{number}"),
    };
    format!("{held}{key}")
}
