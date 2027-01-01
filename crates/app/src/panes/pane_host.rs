use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, AppContext as _, Context, Entity, Focusable as _, Subscription, Window};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::{Key, KeyAction, KeyPress, Modifiers};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::shells::{CommandLineKind, Platform};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::{ControlPaste, read_control_paste};
use crate::application::events::{
    ApplicationEvent, MenuKind, PaneCommand, ReceivedPaneEvent, WantedMenu, WantedPaneCommand,
};
use crate::application::pane_state::PaneState;
use crate::application::questions::PastedLines;
use crate::application::state::Application;
use crate::terminal_pane::messages::{MatchKeys, PaneLook, PaneMessage, PaneSetup};
use crate::terminal_pane::pane::TerminalPane;
use crate::window::in_window::InWindow;

pub struct PaneHost {
    application: Entity<Application>,
    panes: HashMap<PaneId, HostedPane>,
    _subscriptions: [Subscription; 2],
}

struct HostedPane {
    view: Entity<TerminalPane>,
    _subscriptions: [Subscription; 2],
}

struct SentMessage {
    pane: PaneId,
    message: PaneMessage,
}

impl PaneHost {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.observe_in(application, window, |host, _, window, cx| {
                host.follow_application(InWindow { window, cx });
            }),
            cx.subscribe_in(application, window, |host, _, event, window, cx| {
                host.receive(event, InWindow { window, cx });
            }),
        ];
        let mut host = Self {
            application: application.clone(),
            panes: HashMap::new(),
            _subscriptions: subscriptions,
        };
        host.follow_application(InWindow { window, cx });
        host
    }

    pub fn view(&self, pane: PaneId) -> Option<Entity<TerminalPane>> {
        self.panes.get(&pane).map(|hosted| hosted.view.clone())
    }

    fn follow_application(&mut self, mut place: InWindow<'_, '_, Self>) {
        let application = self.application.read(place.cx);
        let open_panes = application.workspace().all_panes();
        self.panes.retain(|pane, _| open_panes.contains(pane));
        for pane in open_panes {
            self.show_current_look(pane, &mut place);
        }
        self.show_first_start_tips(place.cx);
        self.pick_colours_when_wanted(place.cx);
    }

    fn pick_colours_when_wanted(&mut self, cx: &mut Context<Self>) {
        let is_picking = self.application.read(cx).is_picking_colours();
        for hosted in self.panes.values() {
            hosted
                .view
                .update(cx, |view, cx| view.pick_colours(is_picking, cx));
        }
    }

    fn show_current_look(&mut self, pane: PaneId, place: &mut InWindow<'_, '_, Self>) {
        let look = self.look_of(pane, place.cx);
        let Some(hosted) = self.panes.get(&pane) else {
            let hosted = self.host(pane, place);
            self.panes.insert(pane, hosted);
            return;
        };
        hosted
            .view
            .update(place.cx, |view, cx| view.use_look(look, cx));
    }

    fn show_first_start_tips(&self, cx: &mut Context<Self>) {
        let tips = self
            .application
            .update(cx, |application, _| application.take_first_start_tips());
        let Some(tips) = tips else {
            return;
        };
        if let Some(view) = self.view(tips.pane) {
            view.update(cx, |view, cx| view.show_tips(&tips.facts, cx));
        }
    }

    pub(crate) fn is_finding_in_focused_pane(&self, cx: &App) -> bool {
        let focused_pane = self.application.read(cx).workspace().focused_pane();
        focused_pane
            .and_then(|pane| self.view(pane.id))
            .is_some_and(|view| view.read(cx).is_finding())
    }

    pub(crate) fn full_screen_program_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        let fills_the_screen = self
            .focused_terminal(window, cx)
            .is_some_and(|view| view.read(cx).shows_full_screen_program());
        fills_the_screen && !self.focused_pane_has_agent(cx)
    }

    fn focused_pane_has_agent(&self, cx: &App) -> bool {
        let application = self.application.read(cx);
        application
            .workspace()
            .focused_pane()
            .and_then(|pane| application.pane(pane.id))
            .is_some_and(PaneState::has_agent)
    }

    fn look_of(&self, pane: PaneId, cx: &App) -> PaneLook {
        let application = self.application.read(cx);
        PaneLook {
            settings: Arc::clone(application.settings()),
            palette: Arc::new(application.palette_of_pane(pane)),
            match_keys: match_keys_of(application),
            scroll_to_bottom_keys: application.keys_text_that_acts(ShortcutAction::ScrollToBottom),
        }
    }

    fn host(&self, pane: PaneId, place: &mut InWindow<'_, '_, Self>) -> HostedPane {
        let InWindow { window, cx } = place;
        let setup = PaneSetup {
            look: self.look_of(pane, cx),
            command_line: self.command_line_of(pane, cx),
            send_request: Rc::new(self.application.read(cx).sender_to(pane)),
        };
        let view = cx.new(|cx| TerminalPane::new(setup, window, cx));
        for event in self.events_so_far(pane, cx) {
            view.update(*cx, |view, cx| view.receive(event, cx));
        }
        let focus = view.focus_handle(cx);
        let subscriptions = [
            cx.subscribe(&view, move |host, _, message, cx| {
                let message = message.clone();
                host.receive_message(SentMessage { pane, message }, cx);
            }),
            cx.on_focus_in(&focus, window, move |host, _, cx| {
                host.note_focused_pane(pane, cx);
            }),
        ];
        HostedPane {
            view,
            _subscriptions: subscriptions,
        }
    }

    fn command_line_of(&self, pane: PaneId, cx: &App) -> CommandLineKind {
        self.application
            .read(cx)
            .pane(pane)
            .map_or(CommandLineKind::Plain, |state| state.command_line)
    }

    fn events_so_far(&self, pane: PaneId, cx: &App) -> Vec<PaneEvent> {
        self.application
            .read(cx)
            .pane(pane)
            .map(PaneState::events_for_a_new_view)
            .unwrap_or_default()
    }

    fn note_focused_pane(&self, pane: PaneId, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.note_focused_pane(pane, cx)
        });
    }

    fn receive(&self, event: &ApplicationEvent, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        match event {
            ApplicationEvent::PaneChanged(received) => self.forward(received, cx),
            ApplicationEvent::PaneCommandWanted(wanted) => {
                self.carry_out(*wanted, InWindow { window, cx })
            }
            ApplicationEvent::KeyboardWantedInPane => self.focus_shown_pane(window, cx),
            _ => {}
        }
    }

    fn forward(&self, received: &ReceivedPaneEvent, cx: &mut Context<Self>) {
        if let Some(view) = self.view(received.pane) {
            view.update(cx, |view, cx| view.receive(received.event.clone(), cx));
        }
    }

    fn carry_out(&self, wanted: WantedPaneCommand, place: InWindow<'_, '_, Self>) {
        let Some(view) = self.view(wanted.pane) else {
            return;
        };
        let InWindow { window, cx } = place;
        view.update(cx, |view, cx| match wanted.command {
            PaneCommand::Copy => view.copy(),
            PaneCommand::Paste => view.paste_from_clipboard(cx),
            PaneCommand::Find => view.find(window, cx),
            PaneCommand::FindNext => view.find_next(),
            PaneCommand::FindPrevious => view.find_previous(),
            PaneCommand::ScrollToBottom => view.scroll_to_bottom(),
        });
    }

    pub(crate) fn paste_in_focused_pane(&self, window: &Window, cx: &mut App) -> bool {
        let Some(view) = self.focused_terminal(window, cx) else {
            return false;
        };
        match read_control_paste(cx) {
            Some(ControlPaste::Text(text)) => view.update(cx, |view, cx| view.paste_text(text, cx)),
            Some(ControlPaste::Image) => self.paste_image_with_alt_v(cx),
            None => false,
        }
    }

    fn paste_image_with_alt_v(&self, cx: &App) -> bool {
        let application = self.application.read(cx);
        let Some(pane) = application.workspace().focused_pane() else {
            return false;
        };
        let agent_wants_alt_v = application
            .pane(pane.id)
            .is_some_and(PaneState::pastes_images_with_alt_v_on_windows);
        let needs_alt_v = agent_wants_alt_v && application.platform() == Platform::Windows;
        if needs_alt_v {
            application.request_from_pane(pane.id, PaneRequest::PressKey(alt_v()));
        }
        needs_alt_v
    }

    fn focused_terminal(&self, window: &Window, cx: &App) -> Option<Entity<TerminalPane>> {
        let pane = self.application.read(cx).workspace().focused_pane()?;
        let view = self.view(pane.id)?;
        view.read(cx).has_keyboard(window).then_some(view)
    }

    pub fn focus_shown_pane(&self, window: &mut Window, cx: &mut Context<Self>) {
        let application = self.application.read(cx);
        if application.question().is_some() {
            return;
        }
        let focused_pane = application.workspace().focused_pane();
        if let Some(view) = focused_pane.and_then(|pane| self.view(pane.id)) {
            window.focus(&view.focus_handle(cx), cx);
        }
    }

    fn receive_message(&self, sent: SentMessage, cx: &mut Context<Self>) {
        let SentMessage { pane, message } = sent;
        self.application
            .update(cx, |application, cx| match message {
                PaneMessage::AsksToPaste { text } => {
                    application.ask_before_pasting(PastedLines { pane, text }, cx);
                }
                PaneMessage::AsksForMenu { position } => {
                    let kind = MenuKind::Pane(pane);
                    cx.emit(ApplicationEvent::MenuWanted(WantedMenu { kind, position }));
                }
                PaneMessage::ColourRoleChosen(role) => application.pick_colour_role(role, cx),
                PaneMessage::LinkChosen(target) => application.open_link(&target, cx),
                PaneMessage::PersonTyped => application.note_typing(cx),
            });
    }
}

fn match_keys_of(application: &Application) -> MatchKeys {
    MatchKeys {
        next: application.keys_text_that_acts(ShortcutAction::FindNext),
        previous: application.keys_text_that_acts(ShortcutAction::FindPrevious),
    }
}

fn alt_v() -> KeyPress {
    KeyPress {
        key: Key::Character('v'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
        produced_text: None,
        action: KeyAction::Press,
    }
}
