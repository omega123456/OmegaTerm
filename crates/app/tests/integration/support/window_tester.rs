use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AppContext as _, Bounds, Context, Entity, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, OperatingSystem, Pixels, Point, TestAppContext,
    VisualTestContext, point, px, size,
};
use gpui_component::Root;
use omegaterm_app::application;
use omegaterm_app::application::events::{ApplicationEvent, MenuKind, WantedMenu};
use omegaterm_app::application::state::Application;
use omegaterm_app::main_window::MainWindow;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::Key;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{SettingChange, SettingsRequest};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::workspace::state::Workspace;
use serde_json::Value;

use super::sample_application::{SampleApplication, SampleSetup, SentRequests};
use super::scripted_system::ScriptedSystem;

const WINDOW_WIDTH: f32 = 1200.0;
const WINDOW_HEIGHT: f32 = 760.0;
const HALF: f32 = 0.5;
const HAND_MOVEMENT: f32 = 4.0;
const LONGEST_WAIT: Duration = Duration::from_secs(8);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(5);
const MOST_KEY_PRESSES: usize = 80;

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

#[derive(Clone, Copy, Debug)]
pub enum Hand {
    Still,
    Moving,
}

impl Hand {
    pub const ALL: [Self; 2] = [Self::Still, Self::Moving];

    const fn movement(self) -> Point<Pixels> {
        match self {
            Self::Still => point(px(0.0), px(0.0)),
            Self::Moving => point(px(HAND_MOVEMENT), px(0.0)),
        }
    }
}

pub struct Awaited<'text> {
    pub what: &'text str,
    pub describe: fn(&mut WindowTester<'_>) -> String,
}

pub struct WindowTester<'test> {
    pub application: Entity<Application>,
    pub requests: SentRequests,
    pub system: ScriptedSystem,
    pub cx: &'test mut VisualTestContext,
    events: Rc<RefCell<Vec<ApplicationEvent>>>,
}

impl<'test> WindowTester<'test> {
    pub fn open(setup: SampleSetup, cx: &'test mut TestAppContext) -> Self {
        cx.update(application::prepare);
        let sample = cx.update(|cx| setup.open(cx));
        Self::show(sample, cx)
    }

    pub fn show(sample: SampleApplication, cx: &'test mut TestAppContext) -> Self {
        let SampleApplication {
            application,
            requests,
            system,
        } = sample;
        let shown = application.clone();
        let window_size = size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT));
        let window = cx.open_window(window_size, |window, cx| {
            let main_window = cx.new(|cx| MainWindow::new(&shown, window, cx));
            Root::new(main_window, window, cx)
        });
        let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
        cx.update(|window, _| window.activate_window());
        cx.simulate_accessibility_activation();
        cx.run_until_parked();
        Self {
            events: record_events(&application, cx),
            application,
            requests,
            system,
            cx,
        }
    }

    pub fn wait_until(&mut self, what: &str, is_true: impl Fn(&mut Self) -> bool) {
        let awaited = Awaited {
            what,
            describe: |_| String::new(),
        };
        self.wait_for(&awaited, is_true);
    }

    pub fn wait_for(&mut self, awaited: &Awaited<'_>, is_true: impl Fn(&mut Self) -> bool) {
        let give_up = Instant::now() + LONGEST_WAIT;
        while !is_true(self) {
            assert!(
                Instant::now() < give_up,
                "waited in vain until {}\n{}",
                awaited.what,
                (awaited.describe)(self)
            );
            std::thread::sleep(TIME_BETWEEN_LOOKS);
            self.cx.run_until_parked();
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
        for key in keys.split(' ') {
            self.cx.simulate_keystrokes(key);
            self.let_go_of(key);
        }
        self.cx.run_until_parked();
    }

    pub fn press_editing_shortcut(&mut self, key: char) {
        let modifier = match Platform::current() {
            Platform::Mac => "cmd",
            Platform::Windows => "ctrl",
        };
        self.press(&format!("{modifier}-{key}"));
    }

    pub fn type_instead(&mut self, text: &str) {
        self.press_editing_shortcut('a');
        self.press("backspace");
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn let_go_of(&mut self, key: &str) {
        let keystroke = Keystroke::parse_with_os(key, OperatingSystem::Mac).unwrap();
        self.cx.simulate_event(KeyUpEvent { keystroke });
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
        self.click_with(Hand::Still, selector);
    }

    pub fn click_with(&mut self, hand: Hand, selector: &str) {
        let pressed_at = self.point_at(selector);
        let let_go_at = pressed_at + hand.movement();
        self.cx
            .simulate_mouse_down(pressed_at, MouseButton::Left, Modifiers::default());
        self.cx
            .simulate_mouse_move(let_go_at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
        self.let_go_at(let_go_at);
    }

    fn point_at(&mut self, selector: &str) -> Point<Pixels> {
        let place_before_pointing = self.place_of(selector).center();
        self.move_pointer_to(place_before_pointing);
        let place = self.place_of(selector).center();
        self.move_pointer_to(place);
        place
    }

    pub fn move_pointer_to(&mut self, position: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(position, None, Modifiers::default());
        self.cx.run_until_parked();
    }

    pub fn open_menu(&mut self, kind: MenuKind) {
        let position = point(px(0.0), px(0.0));
        self.change(|_, cx| {
            cx.emit(ApplicationEvent::MenuWanted(WantedMenu { kind, position }));
        });
    }

    pub fn is_menu_open(&mut self, name: &str) -> bool {
        self.accessible("Menu", name).is_some()
    }

    pub fn double_click(&mut self, selector: &str) {
        let position = self.place_of(selector).center();
        self.double_click_at(position);
    }

    pub fn double_click_at(&mut self, position: Point<Pixels>) {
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
        self.let_go_at(target);
    }

    pub fn let_go_at(&mut self, target: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    pub fn drag_without_letting_go(&mut self, selector: &str, target: Point<Pixels>) {
        let start = self.place_of(selector).center();
        self.press_and_drag(start, target);
    }

    pub fn press_and_drag(&mut self, start: Point<Pixels>, target: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        let on_the_way = start + (target - start) * HALF;
        for position in [on_the_way, target, target] {
            self.cx
                .simulate_mouse_move(position, MouseButton::Left, Modifiers::default());
            self.cx.run_until_parked();
        }
    }

    fn accessibility_tree(&mut self) -> Value {
        accessibility_tree(self.cx)
    }

    pub fn accessible_elements(&mut self) -> Vec<AccessibleElement> {
        AccessibleElement::all_in(&self.accessibility_tree())
    }

    pub fn element_with_keyboard(&mut self) -> Option<AccessibleElement> {
        let tree = self.accessibility_tree();
        let focused = tree["gpui_focus"].as_str()?;
        AccessibleElement::from_node(&tree["nodes"][focused])
    }

    pub fn has_keyboard_on(&mut self, label: &str) -> bool {
        self.element_with_keyboard()
            .is_some_and(|element| element.label() == label)
    }

    pub fn go_to_with_tab_key_from_tab_bar(&mut self, label: &str) {
        self.press("cmd-f6");
        self.go_to_with_tab_key(label);
    }

    pub fn go_to_with_tab_key(&mut self, label: &str) {
        let mut presses = 0;
        while !self.has_keyboard_on(label) {
            assert!(
                presses < MOST_KEY_PRESSES,
                "the Tab key never reaches {label}"
            );
            self.press("tab");
            presses += 1;
        }
    }

    pub fn choose_in_menu(&mut self, label: &str) {
        let mut presses = 0;
        while !self.is_chosen_in_menu(label) {
            assert!(presses < MOST_KEY_PRESSES, "the menu has no {label}");
            self.press("down");
            presses += 1;
        }
        self.press("enter");
    }

    fn is_chosen_in_menu(&mut self, label: &str) -> bool {
        self.accessible("MenuItem", label)
            .is_some_and(|item| *item.state("selected") == Value::Bool(true))
    }

    pub fn right_click(&mut self, selector: &str) {
        let position = self.place_of(selector).center();
        self.cx
            .simulate_mouse_down(position, MouseButton::Right, Modifiers::default());
        self.cx
            .simulate_mouse_up(position, MouseButton::Right, Modifiers::default());
        self.cx.run_until_parked();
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

    pub fn go_to_the_background(&mut self) {
        self.cx.deactivate_window();
        self.cx.run_until_parked();
    }

    pub fn come_to_the_front(&mut self) {
        self.cx.update(|window, _| window.activate_window());
        self.cx.run_until_parked();
    }

    pub fn let_time_pass(&mut self, time: Duration) {
        self.cx.executor().advance_clock(time);
        self.cx.run_until_parked();
    }

    pub fn has_changed_setting(&self, change: &SettingChange) -> bool {
        let wanted = Request::Settings(SettingsRequest::Change(change.clone()));
        self.has_sent(|request| *request == wanted)
    }

    pub fn split_to_the_right(&mut self) {
        self.press_shortcut(ShortcutAction::SplitRight);
    }
}

fn accessibility_tree(cx: &mut VisualTestContext) -> Value {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let tree = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap();
    serde_json::from_str(&tree).unwrap()
}

#[derive(Clone, Debug)]
pub struct AccessibleElement {
    details: Value,
    element_id: String,
}

impl AccessibleElement {
    pub fn all_in_window(cx: &mut VisualTestContext) -> Vec<Self> {
        Self::all_in(&accessibility_tree(cx))
    }

    fn all_in(value: &Value) -> Vec<Self> {
        let Value::Object(fields) = value else {
            return Vec::new();
        };
        Self::from_node(value)
            .into_iter()
            .chain(fields.values().flat_map(Self::all_in))
            .collect()
    }

    fn from_node(node: &Value) -> Option<Self> {
        node.get("aria").map(|details| Self {
            details: details.clone(),
            element_id: node["element_id"].as_str().unwrap_or_default().to_owned(),
        })
    }

    pub fn role(&self) -> &str {
        self.details["role"].as_str().unwrap_or_default()
    }

    pub fn label(&self) -> &str {
        self.details["label"].as_str().unwrap_or_default()
    }

    pub fn id(&self) -> &str {
        &self.element_id
    }

    pub fn can_be_clicked(&self) -> bool {
        self.details["on_action"]
            .as_array()
            .is_some_and(|actions| actions.contains(&"Click".into()))
    }

    pub fn can_be_used(&self) -> bool {
        self.details["on_action"]
            .as_array()
            .is_some_and(|actions| !actions.is_empty())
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
