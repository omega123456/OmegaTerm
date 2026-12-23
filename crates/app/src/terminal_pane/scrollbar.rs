use std::time::Duration;

use gpui::{Bounds, Context, Hsla, Pixels, Point, Task, Window, fill, point, px, size};
use omegaterm_engine::contract::requests::{PaneRequest, ScrollMove};
use omegaterm_engine::contract::snapshot::PaneSnapshot;

use crate::app_zoom::AppZoom;

use super::pane::TerminalPane;

const TRACK_WIDTH: Pixels = px(12.0);
const THUMB_WIDTH: Pixels = px(6.0);
const SHORTEST_THUMB: Pixels = px(24.0);
const RESTING_THUMB_OPACITY: f32 = 0.26;
const POINTED_AT_THUMB_OPACITY: f32 = 0.5;
const HELD_THUMB_OPACITY: f32 = 0.7;
const HALF: f32 = 0.5;
const TIME_SHOWN_AFTER_SCROLLING: Duration = Duration::from_millis(1200);

#[derive(Default)]
pub struct ScrollbarState {
    pub is_pointed_at: bool,
    shown_after_scrolling: Option<Task<()>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scrollbar {
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    lines_out_of_sight: usize,
    thumb_look: ThumbLook,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ThumbLook {
    Resting,
    PointedAt,
    Held,
}

impl ThumbLook {
    const fn opacity(self) -> f32 {
        match self {
            Self::Resting => RESTING_THUMB_OPACITY,
            Self::PointedAt => POINTED_AT_THUMB_OPACITY,
            Self::Held => HELD_THUMB_OPACITY,
        }
    }
}

impl Scrollbar {
    pub fn new(pane: Bounds<Pixels>, snapshot: &PaneSnapshot, zoom: AppZoom) -> Option<Self> {
        let scroll = snapshot.scroll;
        let visible_rows = usize::from(snapshot.size.rows);
        let lines_out_of_sight = scroll.total_lines.checked_sub(visible_rows)?;
        if lines_out_of_sight == 0 {
            return None;
        }
        let track_width = zoom.enlarge(TRACK_WIDTH);
        let thumb_width = zoom.enlarge(THUMB_WIDTH);
        let track = Bounds::new(
            point(pane.right() - track_width, pane.top()),
            size(track_width, pane.size.height),
        );
        let visible_share = share(visible_rows, scroll.total_lines);
        let length = (track.size.height * visible_share)
            .max(zoom.enlarge(SHORTEST_THUMB))
            .min(track.size.height);
        let share_below = share(scroll.lines_below, lines_out_of_sight);
        let top = track.bottom() - length - (track.size.height - length) * share_below;
        let left = track.left() + (track_width - thumb_width) * HALF;
        Some(Self {
            track,
            thumb: Bounds::new(point(left, top), size(thumb_width, length)),
            lines_out_of_sight,
            thumb_look: ThumbLook::Resting,
        })
    }

    pub const fn thumb(&self) -> Bounds<Pixels> {
        self.thumb
    }

    pub fn covers(&self, position: Point<Pixels>) -> bool {
        self.track.contains(&position)
    }

    pub fn lines_below_with_thumb_at(&self, top: Pixels) -> usize {
        let room = self.track.size.height - self.thumb.size.height;
        let below = (self.track.bottom() - self.thumb.size.height - top).clamp(px(0.0), room);
        let lines = Pixels::from(self.lines_out_of_sight) * (below / room.max(px(1.0)));
        usize::from(lines.round())
    }

    fn grab(&self, position: Point<Pixels>) -> Option<Pixels> {
        if !self.covers(position) {
            return None;
        }
        let is_on_thumb = (self.thumb.top()..=self.thumb.bottom()).contains(&position.y);
        if is_on_thumb {
            return Some(position.y - self.thumb.top());
        }
        Some(self.thumb.size.height * HALF)
    }

    pub fn paint(&self, text_colour: Hsla, window: &mut Window) {
        let thumb = fill(self.thumb, text_colour.opacity(self.thumb_look.opacity()));
        window.paint_quad(thumb.corner_radii(self.thumb.size.width * HALF));
    }
}

fn share(part: usize, whole: usize) -> f32 {
    Pixels::from(part) / Pixels::from(whole)
}

impl TerminalPane {
    pub(super) fn shown_scrollbar(&self) -> Option<Scrollbar> {
        let is_scrolling = self.scrollbar.shown_after_scrolling.is_some();
        let is_shown =
            is_scrolling || self.scrollbar.is_pointed_at || self.pointer.is_moving_scrollbar();
        self.scrollbar().filter(|_| is_shown)
    }

    pub(super) fn drawn_scrollbar(&self) -> Option<Scrollbar> {
        let scrollbar = self.shown_scrollbar()?;
        Some(Scrollbar {
            thumb_look: self.thumb_look(),
            ..scrollbar
        })
    }

    fn thumb_look(&self) -> ThumbLook {
        if self.pointer.is_moving_scrollbar() {
            return ThumbLook::Held;
        }
        if self.is_on_scrollbar() {
            return ThumbLook::PointedAt;
        }
        ThumbLook::Resting
    }

    fn scrollbar(&self) -> Option<Scrollbar> {
        Scrollbar::new(self.drawing.pane_bounds, &self.snapshot, self.zoom())
    }

    pub(super) fn grab_scrollbar(&self, position: Point<Pixels>) -> Option<Pixels> {
        let grabbed_at = self.shown_scrollbar()?.grab(position)?;
        self.move_scrollbar(position.y - grabbed_at);
        Some(grabbed_at)
    }

    pub(super) fn move_scrollbar(&self, thumb_top: Pixels) {
        if let Some(scrollbar) = self.scrollbar() {
            let lines = scrollbar.lines_below_with_thumb_at(thumb_top);
            self.send(PaneRequest::Scroll(ScrollMove::ToLinesBelow(lines)));
        }
    }

    pub(super) fn show_scrollbar_for_a_moment(&mut self, cx: &mut Context<Self>) {
        self.scrollbar.shown_after_scrolling = Some(hide_scrollbar_later(cx));
        cx.notify();
    }

    fn hide_scrollbar(&mut self, cx: &mut Context<Self>) {
        self.scrollbar.shown_after_scrolling = None;
        cx.notify();
    }

    pub(super) fn note_pointer(&mut self, is_over_pane: bool, cx: &mut Context<Self>) {
        if self.scrollbar.is_pointed_at != is_over_pane {
            self.scrollbar.is_pointed_at = is_over_pane;
            cx.notify();
        }
    }
}

fn hide_scrollbar_later(cx: &Context<TerminalPane>) -> Task<()> {
    cx.spawn(async move |pane, cx| {
        cx.background_executor()
            .timer(TIME_SHOWN_AFTER_SCROLLING)
            .await;
        let _ = pane.update(cx, TerminalPane::hide_scrollbar);
    })
}
