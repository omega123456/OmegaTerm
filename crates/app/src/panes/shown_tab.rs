use gpui::{
    AnyElement, Context, Div, DragMoveEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Pixels, Role, Size, StatefulInteractiveElement as _, Styled as _, Window,
    div, prelude::FluentBuilder as _, relative,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{Split, SplitDirection, SplitTree, Tab};
use omegaterm_engine::workspace::areas::Area;
use omegaterm_engine::workspace::panes::Divider;
use omegaterm_engine::workspace::split_tree::Side;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::tab_bar::dragging::DraggedPane;
use crate::window::in_window::InWindow;

use super::divider::{DraggedDivider, PlacedDivider};
use super::dropping::{drop_area, move_under_pointer};
use super::focus_mark::FocusMark;
use super::split_view::SplitView;

const PROBLEM_PADDING: f32 = 16.0;
const ACTIVE_PANE_DESCRIPTION: &str = "Active pane";

pub struct ShownTab {
    tab: Tab,
    colours: WindowColours,
    space: Size<Pixels>,
    focus_mark: FocusMark,
}

pub struct Drawing<'drawing, 'app> {
    pub view: &'drawing SplitView,
    pub shown: &'drawing ShownTab,
    pub window: &'drawing Window,
    pub cx: &'drawing mut Context<'app, SplitView>,
}

struct PlacedTree<'tab> {
    tree: &'tab SplitTree,
    path: Vec<Side>,
}

struct PlacedSplit<'tab> {
    split: &'tab Split,
    path: Vec<Side>,
}

impl ShownTab {
    pub fn new(
        application: &Application,
        space: Size<Pixels>,
        focus_mark: FocusMark,
    ) -> Option<Self> {
        let tab = application.workspace().active_tab()?;
        let palette = application.palette_of_tab(tab.id);
        Some(Self {
            tab: tab.clone(),
            colours: application.appearance().colours_for(&palette),
            space,
            focus_mark,
        })
    }

    pub fn drawn_in(&self, view: &SplitView, place: InWindow<'_, '_, SplitView>) -> AnyElement {
        let mut drawing = Drawing {
            view,
            shown: self,
            window: place.window,
            cx: place.cx,
        };
        if let Some(zoomed) = self.tab.zoomed_pane {
            return drawing.pane(zoomed);
        }
        drawing.tree(&PlacedTree {
            tree: &self.tab.splits,
            path: Vec::new(),
        })
    }

    pub fn is_zoomed(&self, pane: PaneId) -> bool {
        self.tab.zoomed_pane == Some(pane)
    }

    pub fn focus_mark(&self, pane: PaneId) -> Option<FocusMark> {
        let is_marked = self.tab.splits.has_several_panes() && self.tab.focused_pane == pane;
        is_marked.then_some(self.focus_mark)
    }

    pub fn width_of(&self, pane: PaneId) -> Pixels {
        let area = self
            .tab
            .splits
            .area_of(pane)
            .filter(|_| !self.is_zoomed(pane))
            .unwrap_or(Area::WHOLE_TAB);
        self.space.width * Pixels::from(area.width).as_f32()
    }
}

impl<'tab> PlacedSplit<'tab> {
    fn side(&self, side: Side) -> PlacedTree<'tab> {
        PlacedTree {
            tree: self.split.side(side),
            path: [self.path.as_slice(), &[side]].concat(),
        }
    }
}

impl Drawing<'_, '_> {
    pub const fn colours(&self) -> WindowColours {
        self.shown.colours
    }

    fn tree(&mut self, placed: &PlacedTree<'_>) -> AnyElement {
        match placed.tree {
            SplitTree::Pane(pane) => self.pane(pane.id),
            SplitTree::Split(split) => self.split(&PlacedSplit {
                split,
                path: placed.path.clone(),
            }),
        }
    }

    fn split(&mut self, placed: &PlacedSplit<'_>) -> AnyElement {
        let split = placed.split;
        let divider = PlacedDivider {
            divider: Divider {
                tab: self.shown.tab.id,
                path: placed.path.clone(),
            },
            direction: split.direction,
            first_share: split.first_share,
        };
        let first = self.tree(&placed.side(Side::First));
        let second = self.tree(&placed.side(Side::Second));
        let line = self.divider_line(split.direction);
        let handle_over_panes = self.divider_handle(&divider);
        div()
            .relative()
            .flex()
            .size_full()
            .when(split.direction == SplitDirection::Stacked, |split| {
                split.flex_col()
            })
            .on_drag_move(self.cx.listener(
                move |view, event: &DragMoveEvent<DraggedDivider>, _, cx| {
                    divider
                        .move_to_pointer(event, cx)
                        .into_iter()
                        .for_each(|wanted| view.move_divider(&wanted, cx));
                },
            ))
            .child(first_side(split.first_share).child(first))
            .child(line)
            .child(div().flex_1().min_w_0().min_h_0().child(second))
            .child(handle_over_panes)
            .into_any_element()
    }

    fn pane(&mut self, pane: PaneId) -> AnyElement {
        let has_several = self.shown.tab.splits.has_several_panes();
        let is_marked = self.shown.focus_mark(pane).is_some();
        let colours = self.colours();
        let header = has_several.then(|| self.header(pane)).flatten();
        let drop_edge = self.view.drop_edge(pane, self.cx);
        let name = self.view.application.read(self.cx).pane_title(pane);
        div()
            .id(ElementId::NamedInteger("pane".into(), pane.number()))
            .debug_selector(move || format!("pane-{}", pane.number()))
            .role(Role::Region)
            .aria_label(name)
            .when(is_marked, |frame| {
                frame.aria_description(ACTIVE_PANE_DESCRIPTION)
            })
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .on_drag_move(self.cx.listener(
                move |view, event: &DragMoveEvent<DraggedPane>, _, cx| {
                    move_under_pointer(pane, event, cx)
                        .into_iter()
                        .for_each(|wanted| view.note_wanted_move(wanted, cx));
                },
            ))
            .on_drop(
                self.cx
                    .listener(|view, _: &DraggedPane, _, cx| view.drop_pane(cx)),
            )
            .children(header)
            .child(self.body(pane))
            .children(drop_edge.map(|edge| drop_area(edge, &colours)))
            .into_any_element()
    }

    fn body(&self, pane: PaneId) -> Div {
        let colours = self.colours();
        let application = self.view.application.read(self.cx);
        let problem = application
            .pane(pane)
            .and_then(|state| state.start_problem.clone());
        let body = div().flex_1().min_h_0().w_full().capture_any_mouse_down(
            self.cx
                .listener(move |view, _, _, cx| view.note_focused_pane(pane, cx)),
        );
        if let Some(problem) = problem {
            return body
                .p(sized(PROBLEM_PADDING))
                .bg(colours.see_through.pane)
                .text_color(colours.statuses.failed)
                .child(format!("The shell didn't start: {problem}"));
        }
        body.children(self.view.host.read(self.cx).view(pane))
    }
}

pub fn first_side(share: f64) -> Div {
    div()
        .flex_basis(relative(Pixels::from(share).as_f32()))
        .flex_grow(0.0)
        .flex_shrink(1.0)
        .min_w_0()
        .min_h_0()
}
