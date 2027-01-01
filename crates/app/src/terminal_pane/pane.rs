use std::sync::Arc;

use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, px,
};
use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::shells::CommandLineKind;
use omegaterm_engine::contract::snapshot::{
    GridPoint, PaneSize, PaneSnapshot, SnapshotRow, TextArea,
};

use crate::app_zoom::AppZoom;

use super::completion_list;
use super::composition::Composition;
use super::cursor::cursor_place;
use super::element::TerminalElement;
use super::find_bar::FindBar;
use super::grid::{RowSpan, TextGrid};
use super::keys;
use super::links::LinkSearch;
use super::messages::{PaneLook, PaneMessage, PaneSetup, RequestSender};
use super::pointing::PointerState;
use super::row_cache::RowCache;
use super::scroll_to_bottom::ScrollToBottomState;
use super::scrollbar::ScrollbarState;
use super::typing::TypingState;
use super::wheel::Wheel;

const FULL_PERCENTAGE: f32 = 100.0;

#[derive(Default)]
pub struct DrawingState {
    pub pane_bounds: Bounds<Pixels>,
    pub grid: Option<TextGrid>,
    pub rows: RowCache,
    told_size: Option<PaneSize>,
}

pub struct TerminalPane {
    pub(super) look: PaneLook,
    pub(super) command_line: CommandLineKind,
    pub(super) snapshot: Arc<PaneSnapshot>,
    pub(super) activity: PaneActivity,
    pub(super) typing: TypingState,
    pub(super) drawing: DrawingState,
    pub(super) pointer: PointerState,
    pub(super) wheel: Wheel,
    pub(super) scrollbar: ScrollbarState,
    pub(super) scroll_to_bottom: ScrollToBottomState,
    pub(super) links: LinkSearch,
    pub(super) find_bar: Option<FindBar>,
    pub(super) completion_scroll: UniformListScrollHandle,
    pub(super) tips: Vec<SharedString>,
    pub(super) is_picking_colours: bool,
    focus: FocusHandle,
    is_told_focused: bool,
    send_request: RequestSender,
    _focus_changes: [Subscription; 3],
}

impl EventEmitter<PaneMessage> for TerminalPane {}

impl Focusable for TerminalPane {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TerminalPane {
    pub fn new(setup: PaneSetup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        keys::give_back_keys_that_gpui_kit_takes(cx);
        let focus = cx.focus_handle();
        let focus_changes = [
            cx.on_focus(&focus, window, Self::tell_focus),
            cx.on_blur(&focus, window, Self::tell_focus),
            cx.observe_window_activation(window, Self::tell_focus),
        ];
        let pane = Self {
            look: setup.look,
            command_line: setup.command_line,
            snapshot: Arc::default(),
            activity: PaneActivity::default(),
            typing: TypingState::default(),
            drawing: DrawingState::default(),
            pointer: PointerState::default(),
            wheel: Wheel::default(),
            scrollbar: ScrollbarState::default(),
            scroll_to_bottom: ScrollToBottomState::default(),
            links: LinkSearch::default(),
            find_bar: None,
            completion_scroll: UniformListScrollHandle::new(),
            tips: Vec::new(),
            is_picking_colours: false,
            focus,
            is_told_focused: false,
            send_request: setup.send_request,
            _focus_changes: focus_changes,
        };
        pane.tell_colours();
        pane
    }

    pub fn receive(&mut self, event: PaneEvent, cx: &mut Context<Self>) {
        match event {
            PaneEvent::ScreenChanged(snapshot) => self.show(snapshot, cx),
            PaneEvent::ActivityChanged(activity) => self.note_activity(activity, cx),
            PaneEvent::SelectionCopied(text) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            }
            PaneEvent::LinkFound(link) => self.take_found_link(link, cx),
            PaneEvent::CommandLineChanged(command_line) => self.command_line = command_line,
            _ => {}
        }
    }

    fn show(&mut self, snapshot: Arc<PaneSnapshot>, cx: &mut Context<Self>) {
        self.snapshot = snapshot;
        completion_list::show_chosen_entry(&self.snapshot, &self.completion_scroll);
        self.look_for_link_again();
        cx.notify();
    }

    fn note_activity(&mut self, activity: PaneActivity, cx: &mut Context<Self>) {
        self.activity = activity;
        if self.activity.is_running() && !self.tips.is_empty() {
            self.tips.clear();
            cx.notify();
        }
    }

    pub fn use_look(&mut self, look: PaneLook, cx: &mut Context<Self>) {
        if self.look == look {
            return;
        }
        let has_new_colours = self.look.palette != look.palette;
        self.look = look;
        if has_new_colours {
            self.tell_colours();
        }
        cx.notify();
    }

    fn tell_colours(&self) {
        self.send(PaneRequest::UseColours(Arc::clone(&self.look.palette)));
    }

    pub fn pick_colours(&mut self, is_picking: bool, cx: &mut Context<Self>) {
        if self.is_picking_colours != is_picking {
            self.is_picking_colours = is_picking;
            cx.notify();
        }
    }

    pub const fn snapshot(&self) -> &Arc<PaneSnapshot> {
        &self.snapshot
    }

    pub(super) fn send(&self, request: PaneRequest) {
        (self.send_request)(request);
    }

    fn tell_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_focused = self.has_keyboard(window);
        if !is_focused {
            self.typing.composition = None;
        }
        if self.is_told_focused != is_focused {
            self.is_told_focused = is_focused;
            self.send(PaneRequest::ChangeFocus { is_focused });
        }
        cx.notify();
    }

    pub(crate) fn has_keyboard(&self, window: &Window) -> bool {
        self.focus.is_focused(window) && window.is_window_active()
    }

    pub(crate) fn shows_full_screen_program(&self) -> bool {
        let fills_the_screen = self.snapshot.modes.has_alternate_screen;
        let has_ended = matches!(self.activity, PaneActivity::Ended(_));
        fills_the_screen && !has_ended && !self.is_at_command_line()
    }

    pub(super) fn padding(&self) -> Pixels {
        self.zoom()
            .enlarge(px(f32::from(self.look.settings.look.pane_padding)))
    }

    pub(super) fn zoom(&self) -> AppZoom {
        AppZoom::of(&self.look.settings.look)
    }

    pub(super) fn background_opacity(&self) -> f32 {
        f32::from(self.look.settings.look.opacity) / FULL_PERCENTAGE
    }

    pub(super) fn use_grid(&mut self, grid: TextGrid) {
        self.drawing.grid = Some(grid);
        if self.drawing.told_size != Some(grid.size) {
            self.drawing.told_size = Some(grid.size);
            self.send(PaneRequest::Resize(grid.size));
        }
    }

    pub(super) fn composition(&self) -> Option<&Composition> {
        self.typing.composition.as_ref()
    }

    pub(super) fn bounds_of_composition(
        &self,
        range: &std::ops::Range<usize>,
    ) -> Option<Bounds<Pixels>> {
        let grid = self.drawing.grid.as_ref()?;
        let place = cursor_place(&self.snapshot, grid)?;
        let column_of = |position: usize| {
            let columns = self
                .composition()
                .map_or(0, |composition| composition.columns_before(position));
            place.cursor.column + columns
        };
        let start = column_of(range.start);
        Some(grid.cells(&RowSpan {
            row: place.row,
            columns: start..column_of(range.end).max(start + 1),
        }))
    }

    pub(super) fn snapshot_row(&self, place: GridPoint) -> Option<&Arc<SnapshotRow>> {
        let rows = match place.area {
            TextArea::Output => &self.snapshot.output_rows,
            TextArea::CommandLine => &self.snapshot.command_line.as_ref()?.rows,
        };
        rows.get(place.visible_row)
    }
}

impl Render for TerminalPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let terminal = div()
            .id("terminal")
            .debug_selector(|| "terminal".into())
            .role(Role::Terminal)
            .aria_label("Terminal")
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .key_context(keys::KEY_CONTEXT)
            .on_key_down(cx.listener(|pane, event, _window, cx| pane.press_key(event, cx)))
            .on_key_up(cx.listener(|pane, event, _window, _cx| pane.release_key(event)))
            .on_modifiers_changed(cx.listener(
                |pane, event: &gpui::ModifiersChangedEvent, _window, cx| {
                    pane.look_for_link(event.modifiers, cx);
                },
            ))
            .child(TerminalElement { pane: cx.entity() })
            .children(self.completion_list(cx));
        let text = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .child(terminal)
            .children(self.scroll_to_bottom_button(cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(self.find_bar(cx))
            .children(self.tip_list(cx))
            .child(text)
    }
}
