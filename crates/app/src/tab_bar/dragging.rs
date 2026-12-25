use gpui::{
    App, AppContext as _, BoxShadow, Context, Entity, IntoElement, ParentElement as _, Pixels,
    Point, Render, SharedString, StyleRefinement, Styled as _, Window, div, point, px,
};
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::prompt::PromptPart;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;

const DROP_LINE_HEIGHT: f32 = 2.0;
const PREVIEW_CORNER: f32 = 6.0;
const PREVIEW_SIDE_PADDING: f32 = 10.0;
const PREVIEW_PADDING: f32 = 6.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DraggedTab(pub TabId);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DraggedGroup(pub GroupId);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DraggedPane(pub PaneId);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DraggedPart(pub PromptPart);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DraggedTabBarEdge;

pub struct DragPreview {
    name: SharedString,
    colours: WindowColours,
}

impl Render for DragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(sized(PREVIEW_SIDE_PADDING))
            .py(sized(PREVIEW_PADDING))
            .rounded(sized(PREVIEW_CORNER))
            .border_1()
            .border_color(self.colours.accent)
            .bg(self.colours.raised)
            .text_color(self.colours.ink)
            .child(self.name.clone())
    }
}

pub fn preview_named<Dragged>(
    name: String,
    colours: WindowColours,
) -> impl Fn(&Dragged, Point<Pixels>, &mut Window, &mut App) -> Entity<DragPreview> {
    let name = SharedString::from(name);
    move |_, _, _, cx| {
        let name = name.clone();
        cx.new(|_| DragPreview { name, colours })
    }
}

pub struct NothingToShow;

impl Render for NothingToShow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DropEdge {
    Top,
    Bottom,
}

pub fn marked_as_drop_place(style: StyleRefinement, colours: &WindowColours) -> StyleRefinement {
    marked_on_edge(DropEdge::Top, style, colours)
}

pub fn marked_on_edge(
    edge: DropEdge,
    style: StyleRefinement,
    colours: &WindowColours,
) -> StyleRefinement {
    let line_offset = match edge {
        DropEdge::Top => DROP_LINE_HEIGHT,
        DropEdge::Bottom => -DROP_LINE_HEIGHT,
    };
    style.shadow(vec![BoxShadow {
        color: colours.accent,
        offset: point(px(0.0), px(line_offset)),
        blur_radius: px(0.0),
        spread_radius: px(0.0),
        inset: true,
    }])
}
