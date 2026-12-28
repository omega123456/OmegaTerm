use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Rems, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Svg, Transformation, Window, div,
    percentage,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{Sizable as _, Size};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::requests::{PaneRequest, SearchRequest};

use super::cell_colours::role_colour;
use super::messages::MatchKeys;
use super::pane::TerminalPane;
use super::tool_button::{ButtonColours, ButtonText, ToolButton};
use crate::app_zoom::sized;
use crate::icons::{ControlIcon, control_icon};

const LABEL: &str = "Find in this pane";
const NO_MATCHES: &str = "No matches";
const CLOSING_KEY: &str = "escape";
const BAR_HEIGHT: Rems = sized(32.0);
const INPUT_HEIGHT: Rems = sized(24.0);
const TEXT_SIZE: Rems = sized(12.0);
const CORNER: Rems = sized(4.0);
const LINE_OPACITY: f32 = 0.16;
const QUARTER_TURN: f32 = 0.25;
const THREE_QUARTER_TURN: f32 = 0.75;

pub struct FindBar {
    input: Entity<InputState>,
    wanted: SharedString,
    _changes: Subscription,
}

impl TerminalPane {
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find_bar.is_none() {
            self.find_bar = Some(open_bar(window, cx));
        }
        if let Some(bar) = &self.find_bar {
            bar.input.update(cx, |input, cx| input.focus(window, cx));
            bar.input
                .update(cx, |input, cx| input.select_all(window, cx));
        }
        cx.notify();
    }

    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find_bar.take().is_some() {
            self.send(PaneRequest::Search(SearchRequest::Stop));
            self.focus_handle(cx).focus(window, cx);
            cx.notify();
        }
    }

    pub const fn is_finding(&self) -> bool {
        self.find_bar.is_some()
    }

    fn take_find_event(&mut self, event: &InputEvent, cx: &Context<Self>) {
        match event {
            InputEvent::Change => self.search_for_typed_text(cx),
            InputEvent::PressEnter { shift: false, .. } => self.find_next(),
            InputEvent::PressEnter { shift: true, .. } => self.find_previous(),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn search_for_typed_text(&mut self, cx: &Context<Self>) {
        let Some(bar) = &mut self.find_bar else {
            return;
        };
        let typed = bar.input.read(cx).value();
        if bar.wanted == typed {
            return;
        }
        bar.wanted = typed.clone();
        let request = match typed.as_ref() {
            "" => SearchRequest::Stop,
            wanted => SearchRequest::Start(wanted.into()),
        };
        self.send(PaneRequest::Search(request));
    }

    pub fn find_next(&self) {
        self.send(PaneRequest::Search(SearchRequest::GoToNext));
    }

    pub fn find_previous(&self) {
        self.send(PaneRequest::Search(SearchRequest::GoToPrevious));
    }

    fn match_count(&self) -> SharedString {
        match &self.snapshot.search {
            None => SharedString::default(),
            Some(search) if search.total == 0 => NO_MATCHES.into(),
            Some(search) => format!("{} of {}", search.current_number, search.total).into(),
        }
    }

    fn find_field(&self, input: &Entity<InputState>) -> impl IntoElement {
        let ink = role_colour(&self.look.palette, ColourRole::Foreground);
        let input = Input::new(input)
            .appearance(false)
            .aria_label(LABEL)
            .with_size(Size::Small)
            .text_size(TEXT_SIZE)
            .text_color(ink);
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .h(INPUT_HEIGHT)
            .rounded(CORNER)
            .border_1()
            .border_color(ink.opacity(LINE_OPACITY))
            .child(input)
    }

    pub(super) fn find_bar(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let bar = self.find_bar.as_ref()?;
        let palette = &self.look.palette;
        let ink = role_colour(palette, ColourRole::Foreground);
        let quiet = role_colour(palette, ColourRole::QuietText);
        let line = ink.opacity(LINE_OPACITY);
        let button_colours = ButtonColours::new(ColourRole::Foreground, palette);
        let count = div()
            .flex_none()
            .px_1()
            .text_color(quiet)
            .child(self.match_count());
        let bar = div()
            .id("find-bar")
            .debug_selector(|| "find-bar".into())
            .role(Role::Search)
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .h(BAR_HEIGHT)
            .pl_2()
            .pr_1()
            .border_b_1()
            .border_color(line)
            .bg(role_colour(palette, ColourRole::TabBar).opacity(self.background_opacity()))
            .text_size(TEXT_SIZE)
            .text_color(ink)
            .on_key_down(close_on_escape(cx))
            .child(self.find_field(&bar.input))
            .child(count)
            .child(
                ToolButton::new(
                    chevron(THREE_QUARTER_TURN),
                    previous_text(&self.look.match_keys),
                    button_colours,
                )
                .on_click(cx.listener(|pane, _, _window, _cx| pane.find_previous())),
            )
            .child(
                ToolButton::new(
                    chevron(QUARTER_TURN),
                    next_text(&self.look.match_keys),
                    button_colours,
                )
                .on_click(cx.listener(|pane, _, _window, _cx| pane.find_next())),
            )
            .child(
                ToolButton::new(
                    control_icon(ControlIcon::Close),
                    close_text(),
                    button_colours,
                )
                .on_click(cx.listener(|pane, _, window, cx| pane.close_find(window, cx))),
            );
        Some(bar.into_any_element())
    }
}

fn close_on_escape(
    cx: &Context<TerminalPane>,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    cx.listener(|pane, event: &KeyDownEvent, window, cx| {
        if event.keystroke.key == CLOSING_KEY {
            cx.stop_propagation();
            pane.close_find(window, cx);
        }
    })
}

fn open_bar(window: &mut Window, cx: &mut Context<TerminalPane>) -> FindBar {
    let input = cx.new(|cx| InputState::new(window, cx).placeholder(LABEL));
    let changes = cx.subscribe(&input, |pane, _input, event, cx| {
        pane.take_find_event(event, cx);
    });
    FindBar {
        input,
        wanted: SharedString::default(),
        _changes: changes,
    }
}

fn chevron(turn: f32) -> Svg {
    control_icon(ControlIcon::Chevron).with_transformation(Transformation::rotate(percentage(turn)))
}

fn previous_text(match_keys: &MatchKeys) -> ButtonText {
    let keys = keys_with_shortcut("Shift+Enter", match_keys.previous.as_deref());
    ButtonText {
        name: "Previous match".into(),
        hint: format!("Previous match ({keys})").into(),
    }
}

fn next_text(match_keys: &MatchKeys) -> ButtonText {
    let keys = keys_with_shortcut("Enter", match_keys.next.as_deref());
    ButtonText {
        name: "Next match".into(),
        hint: format!("Next match ({keys})").into(),
    }
}

fn keys_with_shortcut(fixed_keys: &str, shortcut: Option<&str>) -> String {
    shortcut.map_or_else(
        || fixed_keys.to_owned(),
        |shortcut| format!("{fixed_keys} or {shortcut}"),
    )
}

fn close_text() -> ButtonText {
    ButtonText {
        name: "Close find".into(),
        hint: "Close (Esc)".into(),
    }
}
