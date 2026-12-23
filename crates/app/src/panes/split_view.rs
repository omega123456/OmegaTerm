use gpui::{
    AnyElement, AppContext as _, Context, Div, DragMoveEvent, ElementId, Entity,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, Role, Size,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px, relative,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{Split, SplitDirection, SplitTree, Tab};
use omegaterm_engine::workspace::areas::Area;
use omegaterm_engine::workspace::panes::Divider;
use omegaterm_engine::workspace::split_tree::{Neighbour, Side};

use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::tab_bar::dragging::DraggedPane;

use super::divider::{DraggedDivider, PlacedDivider};
use super::pane_header::HeaderPlace;
use super::pane_host::{PANE_CONTEXT, PaneHost};
use super::room::{space_for_panes, tab_room};

const FOCUS_OUTLINE_WIDTH: f32 = 2.0;
const PROBLEM_PADDING: f32 = 16.0;

pub struct SplitView {
    pub(super) application: Entity<Application>,
    pub(super) drop_place: Option<Neighbour>,
    host: Entity<PaneHost>,
    _application_changed: Subscription,
}

struct ShownTab {
    tab: Tab,
    colours: WindowColours,
}

impl SplitView {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            application: application.clone(),
            drop_place: None,
            host: cx.new(|cx| PaneHost::new(application, window, cx)),
            _application_changed: cx.observe(application, |_, _, cx| cx.notify()),
        }
    }

    pub const fn host(&self) -> &Entity<PaneHost> {
        &self.host
    }

    fn shown_tab(&self, cx: &Context<Self>) -> Option<ShownTab> {
        let application = self.application.read(cx);
        let tab = application.workspace().active_tab()?;
        let palette = application.palette_of_tab(tab.id);
        Some(ShownTab {
            tab: tab.clone(),
            colours: application.appearance().colours_for(&palette),
        })
    }

    fn note_room(&self, window: &Window, cx: &mut Context<Self>) {
        self.application.update(cx, |application, _| {
            let space = space_for_panes(window, application);
            let room = tab_room(space, &application.settings().look, window);
            application.note_room(room);
        });
    }

    fn panes_of(&self, shown: &ShownTab, view: &mut Drawing<'_, '_>) -> AnyElement {
        if let Some(zoomed) = shown.tab.zoomed_pane {
            return self.pane(zoomed, shown, view);
        }
        self.tree(&PlacedTree::whole(&shown.tab), shown, view)
    }

    fn tree(
        &self,
        placed: &PlacedTree<'_>,
        shown: &ShownTab,
        view: &mut Drawing<'_, '_>,
    ) -> AnyElement {
        match placed.tree {
            SplitTree::Pane(pane) => self.pane(pane.id, shown, view),
            SplitTree::Split(split) => self.split(&placed.of_split(split), shown, view),
        }
    }

    fn split(
        &self,
        placed: &PlacedSplit<'_>,
        shown: &ShownTab,
        view: &mut Drawing<'_, '_>,
    ) -> AnyElement {
        let split = placed.split;
        let divider = PlacedDivider {
            divider: Divider {
                tab: shown.tab.id,
                path: placed.path.clone(),
            },
            direction: split.direction,
            first_share: split.first_share,
        };
        let first = self.tree(&placed.side(Side::First), shown, view);
        let second = self.tree(&placed.side(Side::Second), shown, view);
        let line = self.divider(&divider, &shown.colours, view.cx);
        div()
            .flex()
            .size_full()
            .when(
                split.direction == SplitDirection::Stacked,
                gpui::Styled::flex_col,
            )
            .on_drag_move(view.cx.listener(
                move |split_view, event: &DragMoveEvent<DraggedDivider>, _, cx| {
                    split_view.drag_divider(&divider, event, cx);
                },
            ))
            .child(first_side(split, first))
            .child(line)
            .child(div().flex_1().min_w_0().min_h_0().child(second))
            .into_any_element()
    }

    fn pane(&self, pane: PaneId, shown: &ShownTab, view: &mut Drawing<'_, '_>) -> AnyElement {
        let has_several = shown.tab.splits.has_several_panes();
        let is_marked = has_several && shown.tab.focused_pane == pane;
        let header = has_several
            .then(|| header_place(pane, shown, view))
            .and_then(|place| self.header(&place, &shown.colours, view.cx));
        let drop_area = self.drop_area(pane, &shown.colours, view.cx);
        let name = self.application.read(view.cx).pane_title(pane);
        div()
            .id(ElementId::NamedInteger("pane".into(), pane.number()))
            .debug_selector(move || format!("pane-{}", pane.number()))
            .role(Role::Region)
            .aria_label(name)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .on_drag_move(view.cx.listener(
                move |split_view, event: &DragMoveEvent<DraggedPane>, _, cx| {
                    split_view.note_drop_place(pane, event, cx);
                },
            ))
            .on_drop(
                view.cx
                    .listener(|split_view, dragged: &DraggedPane, _, cx| {
                        split_view.drop_pane(*dragged, cx);
                    }),
            )
            .children(header)
            .child(self.body(pane, &shown.colours, view.cx))
            .children(drop_area)
            .when(is_marked, |frame| {
                frame.child(focus_outline(&shown.colours))
            })
            .into_any_element()
    }

    fn body(&self, pane: PaneId, colours: &WindowColours, cx: &Context<Self>) -> Div {
        let body = div().key_context(PANE_CONTEXT).flex_1().min_h_0().w_full();
        let problem = self
            .application
            .read(cx)
            .pane(pane)
            .and_then(|state| state.start_problem.clone());
        if let Some(problem) = problem {
            return body
                .p(px(PROBLEM_PADDING))
                .bg(colours.see_through.pane)
                .text_color(colours.statuses.failed)
                .child(format!("The shell didn't start: {problem}"));
        }
        body.children(self.host.read(cx).view(pane))
    }
}

struct Drawing<'drawing, 'context> {
    space: Size<Pixels>,
    cx: &'drawing mut Context<'context, SplitView>,
}

struct PlacedTree<'tab> {
    tree: &'tab SplitTree,
    path: Vec<Side>,
}

struct PlacedSplit<'tab> {
    split: &'tab Split,
    path: Vec<Side>,
}

impl<'tab> PlacedTree<'tab> {
    const fn whole(tab: &'tab Tab) -> Self {
        Self {
            tree: &tab.splits,
            path: Vec::new(),
        }
    }

    fn of_split(&self, split: &'tab Split) -> PlacedSplit<'tab> {
        PlacedSplit {
            split,
            path: self.path.clone(),
        }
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

fn first_side(split: &Split, content: AnyElement) -> Div {
    let share = relative(Pixels::from(split.first_share).as_f32());
    div()
        .flex_basis(share)
        .flex_grow(0.0)
        .flex_shrink(1.0)
        .min_w_0()
        .min_h_0()
        .child(content)
}

fn header_place(pane: PaneId, shown: &ShownTab, view: &Drawing<'_, '_>) -> HeaderPlace {
    let is_zoomed = shown.tab.zoomed_pane == Some(pane);
    let area = shown
        .tab
        .splits
        .area_of(pane)
        .filter(|_| !is_zoomed)
        .unwrap_or(Area::WHOLE_TAB);
    HeaderPlace {
        pane,
        width: view.space.width * Pixels::from(area.width).as_f32(),
        is_zoomed,
    }
}

fn focus_outline(colours: &WindowColours) -> Div {
    div()
        .absolute()
        .inset_0()
        .border(px(FOCUS_OUTLINE_WIDTH))
        .border_color(colours.accent)
}

impl Render for SplitView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.note_room(window, cx);
        let space = space_for_panes(window, self.application.read(cx));
        let shown = self.shown_tab(cx);
        let panes = shown.map(|shown| self.panes_of(&shown, &mut Drawing { space, cx }));
        div()
            .id("panes")
            .role(Role::Main)
            .aria_label("Panes")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .children(panes)
    }
}
