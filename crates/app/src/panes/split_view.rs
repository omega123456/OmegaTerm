use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Role, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _,
};
use omegaterm_engine::contract::identifiers::PaneId;

use crate::application::changing::PaneMove;
use crate::application::state::Application;
use crate::window::in_window::InWindow;

use super::dropping::area_for_agents;
use super::focus_mark::FocusMark;
use super::pane_host::PaneHost;
use super::room::{space_for_panes, tab_room};
use super::shown_tab::ShownTab;

pub struct SplitView {
    pub(super) application: Entity<Application>,
    pub(super) host: Entity<PaneHost>,
    pub(super) wanted_move: Option<PaneMove>,
    _application_changed: Subscription,
}

impl SplitView {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            application: application.clone(),
            host: cx.new(|cx| PaneHost::new(application, window, cx)),
            wanted_move: None,
            _application_changed: cx.observe(application, |_, _, cx| cx.notify()),
        }
    }

    pub const fn host(&self) -> &Entity<PaneHost> {
        &self.host
    }

    pub(super) fn note_focused_pane(&self, pane: PaneId, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.note_focused_pane(pane, cx);
        });
    }

    fn note_room(&self, window: &Window, cx: &mut Context<Self>) {
        self.application.update(cx, |application, _| {
            let space = space_for_panes(window, application);
            let room = tab_room(space, &application.settings().look, window);
            application.note_room(room);
        });
    }
}

impl Render for SplitView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.note_room(window, cx);
        let application = self.application.read(cx);
        let space = space_for_panes(window, application);
        let keeps_its_width = application.are_settings_arriving();
        let shown_tab = ShownTab::new(application, space, FocusMark::of(window));
        let colours = *application.appearance().colours();
        let agents = application.agent_drop_area();
        let agents = agents.map(|agents| area_for_agents(&agents, &colours));
        let panes = shown_tab.map(|shown| shown.drawn_in(self, InWindow { window, cx }));
        div()
            .id("panes")
            .debug_selector(|| "panes".into())
            .role(Role::Main)
            .aria_label("Panes")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(
                div()
                    .size_full()
                    .when(keeps_its_width, |tab| tab.w(space.width))
                    .children(panes),
            )
            .children(agents)
    }
}
