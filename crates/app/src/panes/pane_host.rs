use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, KeyBinding, NoAction, Subscription,
    Window,
};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::identifiers::PaneId;

use crate::application::events::{
    ApplicationEvent, MenuKind, PaneCommand, WantedMenu, WantedPaneCommand,
};
use crate::application::questions::PastedLines;
use crate::application::state::Application;

use super::stand_in_pane::{PaneLook, PaneMessage, PaneSetup, StandInPane};

pub const PANE_CONTEXT: &str = "ShellPane";

pub fn leave_tab_key_to_panes(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NoAction {}, Some(PANE_CONTEXT)),
        KeyBinding::new("shift-tab", NoAction {}, Some(PANE_CONTEXT)),
    ]);
}

pub struct PaneHost {
    application: Entity<Application>,
    panes: HashMap<PaneId, HostedPane>,
    _subscriptions: [Subscription; 2],
}

struct HostedPane {
    view: Entity<StandInPane>,
    _subscriptions: [Subscription; 2],
}

impl PaneHost {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.observe_in(application, window, |host, _, window, cx| {
                host.follow_application(window, cx);
            }),
            cx.subscribe_in(application, window, |host, _, event, window, cx| {
                host.receive(event, window, cx);
            }),
        ];
        let mut host = Self {
            application: application.clone(),
            panes: HashMap::new(),
            _subscriptions: subscriptions,
        };
        host.follow_application(window, cx);
        host
    }

    pub fn view(&self, pane: PaneId) -> Option<Entity<StandInPane>> {
        self.panes.get(&pane).map(|hosted| hosted.view.clone())
    }

    pub fn focus(&self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.view(pane) {
            window.focus(&view.focus_handle(cx), cx);
        }
    }

    fn follow_application(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let application = self.application.read(cx);
        let open_panes = application.workspace().all_panes();
        self.panes.retain(|pane, _| open_panes.contains(pane));
        for pane in open_panes {
            self.show_current_look(pane, window, cx);
        }
    }

    fn show_current_look(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let look = self.look_of(pane, cx);
        let Some(hosted) = self.panes.get(&pane) else {
            let hosted = self.host(pane, window, cx);
            self.panes.insert(pane, hosted);
            return;
        };
        hosted.view.update(cx, |view, cx| view.use_look(look, cx));
    }

    fn look_of(&self, pane: PaneId, cx: &App) -> PaneLook {
        let application = self.application.read(cx);
        PaneLook {
            settings: Arc::clone(application.settings()),
            palette: Arc::new(application.palette_of_pane(pane)),
        }
    }

    fn host(&self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> HostedPane {
        let setup = PaneSetup {
            look: self.look_of(pane, cx),
            send_request: Rc::new(self.application.read(cx).sender_to(pane)),
        };
        let view = cx.new(|cx| StandInPane::new(setup, window, cx));
        let focus = view.focus_handle(cx);
        let subscriptions = [
            cx.subscribe(&view, move |host, _, message, cx| {
                host.receive_message(pane, message, cx);
            }),
            cx.on_focus_in(&focus, window, move |host, _, cx| {
                host.application.update(cx, |application, cx| {
                    application.note_focused_pane(pane, cx)
                });
            }),
        ];
        HostedPane {
            view,
            _subscriptions: subscriptions,
        }
    }

    fn receive(&self, event: &ApplicationEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ApplicationEvent::PaneChanged { pane, event } => self.forward(*pane, event, cx),
            ApplicationEvent::PaneCommandWanted(wanted) => self.carry_out(*wanted, cx),
            ApplicationEvent::KeyboardWantedInPane => self.focus_shown_pane(window, cx),
            _ => {}
        }
    }

    fn forward(&self, pane: PaneId, event: &PaneEvent, cx: &mut Context<Self>) {
        if let Some(view) = self.view(pane) {
            view.update(cx, |view, cx| view.receive(event, cx));
        }
    }

    fn carry_out(&self, wanted: WantedPaneCommand, cx: &mut Context<Self>) {
        let Some(view) = self.view(wanted.pane) else {
            return;
        };
        view.update(cx, |view, cx| match wanted.command {
            PaneCommand::Copy => view.copy(),
            PaneCommand::Paste => view.paste_from_clipboard(cx),
            PaneCommand::Find => {}
        });
    }

    pub fn focus_shown_pane(&self, window: &mut Window, cx: &mut Context<Self>) {
        let application = self.application.read(cx);
        if application.question().is_some() {
            return;
        }
        let focused_pane = application.workspace().focused_pane();
        if let Some(pane) = focused_pane.map(|pane| pane.id) {
            self.focus(pane, window, cx);
        }
    }

    fn receive_message(&self, pane: PaneId, message: &PaneMessage, cx: &mut Context<Self>) {
        let message = message.clone();
        self.application
            .update(cx, |application, cx| match message {
                PaneMessage::AsksToPaste { text } => {
                    application.ask_before_pasting(PastedLines { pane, text }, cx);
                }
                PaneMessage::AsksForMenu { position } => {
                    cx.emit(ApplicationEvent::MenuWanted(WantedMenu {
                        kind: MenuKind::Pane(pane),
                        position,
                    }));
                }
            });
    }
}
