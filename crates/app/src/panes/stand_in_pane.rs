use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    Bounds, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, canvas, div,
    px, rgb,
};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::{KeyAction, KeyPress, Modifiers, Paste, PasteStyle};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::snapshot::{CellWidth, PaneSize, PaneSnapshot, SnapshotRow};

use crate::actions::key_called;

use super::room::{CellSize, terminal_font};

const FULL_OPACITY: f32 = 100.0;

#[derive(Clone, Debug, PartialEq)]
pub struct PaneLook {
    pub settings: Arc<Settings>,
    pub palette: Arc<ColourPalette>,
}

pub struct PaneSetup {
    pub look: PaneLook,
    pub send_request: Rc<dyn Fn(PaneRequest)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaneMessage {
    AsksToPaste { text: String },
    AsksForMenu { position: Point<Pixels> },
}

pub struct StandInPane {
    look: PaneLook,
    send_request: Rc<dyn Fn(PaneRequest)>,
    snapshot: Arc<PaneSnapshot>,
    size: Option<PaneSize>,
    focus: FocusHandle,
    _focus_changes: [Subscription; 2],
}

impl EventEmitter<PaneMessage> for StandInPane {}

impl Focusable for StandInPane {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl StandInPane {
    pub fn new(setup: PaneSetup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let focus_changes = [
            cx.on_focus(&focus, window, |pane, _, _| pane.report_focus(true)),
            cx.on_blur(&focus, window, |pane, _, _| pane.report_focus(false)),
        ];
        Self {
            look: setup.look,
            send_request: setup.send_request,
            snapshot: Arc::default(),
            size: None,
            focus,
            _focus_changes: focus_changes,
        }
    }

    pub fn receive(&mut self, event: &PaneEvent, cx: &mut Context<Self>) {
        if let PaneEvent::ScreenChanged(snapshot) = event {
            self.snapshot = Arc::clone(snapshot);
            cx.notify();
        }
    }

    pub fn use_look(&mut self, look: PaneLook, cx: &mut Context<Self>) {
        if self.look != look {
            self.look = look;
            cx.notify();
        }
    }

    pub fn copy(&self) {
        self.send(PaneRequest::CopySelection);
    }

    pub fn paste_from_clipboard(&self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        if text.lines().count() > 1 {
            cx.emit(PaneMessage::AsksToPaste { text });
            return;
        }
        self.send(PaneRequest::Paste(Paste {
            text,
            style: PasteStyle::KeepLines,
        }));
    }

    fn send(&self, request: PaneRequest) {
        (self.send_request)(request);
    }

    fn report_focus(&self, is_focused: bool) {
        self.send(PaneRequest::ChangeFocus { is_focused });
    }

    fn press_key(&self, event: &KeyDownEvent) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.platform {
            return;
        }
        let Some(key) = key_called(&keystroke.key) else {
            return;
        };
        self.send(PaneRequest::PressKey(KeyPress {
            key,
            modifiers: Modifiers {
                control: keystroke.modifiers.control,
                alt: keystroke.modifiers.alt,
                shift: keystroke.modifiers.shift,
                command: false,
            },
            produced_text: keystroke.key_char.clone(),
            action: KeyAction::Press,
        }));
    }

    fn fit_into(&mut self, bounds: Bounds<Pixels>, window: &Window) {
        let cell = CellSize::measure(&self.look.settings.look, window);
        let size = cell.pane_size(bounds.size);
        if self.size != Some(size) {
            self.size = Some(size);
            self.send(PaneRequest::Resize(size));
        }
    }

    fn lines(&self) -> impl Iterator<Item = SharedString> {
        let command_line = self.snapshot.command_line.as_ref();
        let command_rows = command_line.map(|line| line.rows.as_slice());
        self.snapshot
            .output_rows
            .iter()
            .chain(command_rows.unwrap_or_default())
            .map(|row| text_of(row).into())
    }
}

fn text_of(row: &SnapshotRow) -> String {
    let text: String = row
        .cells
        .iter()
        .filter(|cell| cell.width != CellWidth::CoveredByPrevious)
        .map(|cell| cell.character)
        .collect();
    text.trim_end().into()
}

impl Render for StandInPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look.settings.look;
        let colour = |role| rgb(self.look.palette.colour(role).to_hex());
        let opacity = f32::from(look.opacity) / FULL_OPACITY;
        let line_height = Pixels::from(look.font_size * look.line_height);
        let pane = cx.weak_entity();
        let measure = canvas(
            move |bounds, window, cx| {
                let _ = pane.update(cx, |pane, _| pane.fit_into(bounds, window));
            },
            |_, (), _, _| {},
        );
        let rows = self
            .lines()
            .map(|line| div().h(line_height).whitespace_nowrap().child(line));
        div()
            .id("terminal")
            .role(Role::Terminal)
            .aria_label("Terminal")
            .track_focus(&self.focus)
            .size_full()
            .overflow_hidden()
            .p(px(f32::from(look.pane_padding)))
            .bg(gpui::Hsla::from(colour(ColourRole::Background)).opacity(opacity))
            .text_color(colour(ColourRole::Foreground))
            .font(terminal_font(look))
            .text_size(Pixels::from(look.font_size))
            .line_height(line_height)
            .on_key_down(cx.listener(|pane, event, _, _| pane.press_key(event)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|pane, _, window, cx| window.focus(&pane.focus, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|_, event: &MouseDownEvent, _, cx| {
                    cx.emit(PaneMessage::AsksForMenu {
                        position: event.position,
                    });
                }),
            )
            .child(
                div()
                    .relative()
                    .size_full()
                    .child(measure.absolute().size_full())
                    .children(rows),
            )
    }
}
