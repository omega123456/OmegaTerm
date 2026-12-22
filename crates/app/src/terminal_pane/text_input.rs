use std::ops::Range;

use gpui::{App, Bounds, Entity, InputHandler, Pixels, Point, UTF16Selection, Window};

use super::composition::Composition;
use super::pane::TerminalPane;

pub struct PaneTextInput {
    pub pane: Entity<TerminalPane>,
}

impl PaneTextInput {
    fn composition<'app>(&self, cx: &'app App) -> Option<&'app Composition> {
        self.pane.read(cx).composition()
    }
}

impl InputHandler for PaneTextInput {
    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<UTF16Selection> {
        let composition = self.composition(cx);
        Some(UTF16Selection {
            range: composition.map_or(0..0, |composition| composition.selected.clone()),
            reversed: false,
        })
    }

    fn marked_text_range(&mut self, _window: &mut Window, cx: &mut App) -> Option<Range<usize>> {
        self.composition(cx)
            .map(|composition| 0..composition.length())
    }

    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<String> {
        self.composition(cx)?.text_in(range)
    }

    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut App,
    ) {
        self.pane.update(cx, |pane, cx| match text {
            "" => pane.compose(None, cx),
            _ => pane.type_text(text, cx),
        });
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        new_text: &str,
        selected: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut App,
    ) {
        let composition = Composition::new(new_text, selected);
        self.pane
            .update(cx, |pane, cx| pane.compose(composition, cx));
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut App) {
        self.pane.update(cx, |pane, cx| pane.compose(None, cx));
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<Bounds<Pixels>> {
        self.pane.read(cx).bounds_of_composition(&range)
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<usize> {
        None
    }

    fn apple_press_and_hold_enabled(&mut self) -> bool {
        false
    }
}
