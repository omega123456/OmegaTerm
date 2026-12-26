use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, AppContext as _, AsyncApp, Context, Entity,
    FocusHandle, HoverListenerMode, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Render, StatefulInteractiveElement as _, Styled as _, Subscription, SystemNotification,
    SystemNotificationResponse, Task, WeakEntity, Window, div, ease_out_quint, px,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::NoticeEvent;
use omegaterm_engine::contract::settings::AlertSound;

use crate::app_zoom::sized;
use crate::application::agent_offers::AgentAnnouncement;
use crate::application::events::ApplicationEvent;
use crate::application::state::Application;
use crate::application::system_link::{PermissionAnswer, SystemLink};
use crate::background_agents::card::AgentCard;
use crate::settings_panel::width_covered_by_settings;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::floating::FloatsOverWindow as _;
use crate::window::in_window::InWindow;
use crate::window::staying::{ReasonsToStay, TouchOfMessage};

use super::notice_row::notice_button;
use super::shown_notice::ShownNotice;
use super::sound::Tune;

const MOST_POPUPS: usize = 2;
const TIME_SHOWN: Duration = Duration::from_secs(7);
const TIME_TO_ARRIVE: Duration = Duration::from_millis(220);
const ARRIVING_DISTANCE: f32 = 12.0;
const WIDTH: f32 = 288.0;
const EDGE_DISTANCE: Pixels = px(12.0);
const GAP: f32 = 8.0;
const PADDING: f32 = 12.0;
const CORNER: f32 = 8.0;

pub struct AlertCentre {
    application: Entity<Application>,
    system: Rc<dyn SystemLink>,
    newest_first: Vec<Popup>,
    agent_card: Entity<AgentCard>,
    _subscriptions: [Subscription; 2],
}

struct Popup {
    notice: ShownNotice,
    focus: FocusHandle,
    reasons_to_stay: ReasonsToStay,
    _hiding: Option<Task<()>>,
    _keyboard: [Subscription; 2],
}

struct TouchedPopup {
    pane: PaneId,
    touch: TouchOfMessage,
}

impl TouchedPopup {
    const fn by_keyboard(pane: PaneId, has_keyboard: bool) -> Self {
        Self {
            pane,
            touch: TouchOfMessage::Keyboard(has_keyboard),
        }
    }

    const fn by_pointer(pane: PaneId, is_pointed_at: bool) -> Self {
        Self {
            pane,
            touch: TouchOfMessage::Pointer(is_pointed_at),
        }
    }
}

impl Popup {
    fn new(notice: ShownNotice, place: InWindow<'_, '_, AlertCentre>) -> Self {
        let InWindow { window, cx } = place;
        let pane = notice.pane;
        let focus = cx.focus_handle().tab_stop(true);
        let keyboard = [
            cx.on_focus(&focus, window, move |alerts, _, cx| {
                alerts.note(TouchedPopup::by_keyboard(pane, true), cx);
            }),
            cx.on_blur(&focus, window, move |alerts, _, cx| {
                alerts.note(TouchedPopup::by_keyboard(pane, false), cx);
            }),
        ];
        Self {
            notice,
            focus,
            reasons_to_stay: ReasonsToStay::default(),
            _hiding: Some(hide_later(pane, cx)),
            _keyboard: keyboard,
        }
    }
}

impl AlertCentre {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.subscribe_in(application, window, |alerts, _, event, window, cx| {
                alerts.receive(event, InWindow { window, cx });
            }),
            cx.observe_window_activation(window, |alerts, window, cx| {
                alerts.look_up_permission_in_front(window, cx);
            }),
        ];
        let alerts = Self {
            application: application.clone(),
            system: application.read(cx).system(),
            newest_first: Vec::new(),
            agent_card: cx.new(|cx| AgentCard::new(application, window, cx)),
            _subscriptions: subscriptions,
        };
        alerts.take_permission(alerts.system.look_up_permission(), cx);
        open_panes_from_notifications(application, window, cx);
        alerts
    }

    fn look_up_permission_in_front(&self, window: &Window, cx: &Context<Self>) {
        if window.is_window_active() {
            self.take_permission(self.system.look_up_permission(), cx);
        }
    }

    fn take_permission(&self, answer: PermissionAnswer, cx: &Context<Self>) {
        let application = self.application.downgrade();
        cx.spawn(async move |_, cx| pass_on(answer, application, cx).await)
            .detach();
    }

    fn receive(&mut self, event: &ApplicationEvent, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        match event {
            ApplicationEvent::NoticeReceived(event) => {
                self.receive_notice(event, InWindow { window, cx });
                self.show_unread_count(window, cx);
            }
            ApplicationEvent::NotificationsAccepted => {
                self.take_permission(self.system.ask_for_permission(), cx);
            }
            ApplicationEvent::AgentsAnnounced(announcement) => {
                self.announce_agents(announcement, cx);
            }
            ApplicationEvent::AgentsNoLongerAsked => {
                self.system.dismiss_notification(&tag_of_agents(), cx);
            }
            _ => {}
        }
    }

    fn receive_notice(&mut self, event: &NoticeEvent, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        match event {
            NoticeEvent::Created(notice) => {
                self.announce(&notice.into(), InWindow { window, cx });
            }
            NoticeEvent::CommandEnded(notice) => {
                self.announce(&notice.into(), InWindow { window, cx });
            }
            NoticeEvent::Read(pane) | NoticeEvent::Removed(pane) => self.take_back(*pane, cx),
            NoticeEvent::AllRead => self.take_all_back(cx),
        }
    }

    fn announce(&mut self, notice: &ShownNotice, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let is_spoken_already = notice.is_about_command();
        if !is_spoken_already {
            self.application
                .update(cx, |application, cx| application.say(notice.headline(), cx));
        }
        if !notice.kind.asks_for_attention() {
            return;
        }
        self.play_tune_for(notice, cx);
        let application = self.application.read(cx);
        if application.is_in_front() {
            self.show_popup(notice.clone(), InWindow { window, cx });
            return;
        }
        let permission = application.notification_permission();
        if permission.lets_notifications_through() {
            self.system
                .show_notification(notification_about(notice), cx);
        }
    }

    fn announce_agents(&self, announcement: &AgentAnnouncement, cx: &App) {
        let application = self.application.read(cx);
        if application.settings().alerts.sound == AlertSound::All {
            self.system.play(Tune::Done);
        }
        let permission = application.notification_permission();
        let is_told_by_the_system =
            !application.is_in_front() && permission.lets_notifications_through();
        if is_told_by_the_system {
            let notification = SystemNotification {
                tag: tag_of_agents().into(),
                title: announcement.headline.clone().into(),
                body: announcement.invitation.into(),
                actions: Vec::new(),
            };
            self.system.show_notification(notification, cx);
        }
    }

    fn play_tune_for(&self, notice: &ShownNotice, cx: &App) {
        let wanted = self.application.read(cx).settings().alerts.sound;
        if let Some(tune) = Tune::for_notice(notice.kind, wanted) {
            self.system.play(tune);
        }
    }

    fn show_popup(&mut self, notice: ShownNotice, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let pane = notice.pane;
        self.newest_first.retain(|popup| popup.notice.pane != pane);
        let popup = Popup::new(notice, InWindow { window, cx });
        self.newest_first.insert(0, popup);
        self.newest_first.truncate(MOST_POPUPS);
        cx.notify();
    }

    fn take_back(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.hide(pane, cx);
        self.system.dismiss_notification(&tag_of(pane), cx);
    }

    fn take_all_back(&mut self, cx: &mut Context<Self>) {
        for pane in self.application.read(cx).workspace().all_panes() {
            self.take_back(pane, cx);
        }
    }

    fn hide(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.newest_first.retain(|popup| popup.notice.pane != pane);
        cx.notify();
    }

    fn show_unread_count(&self, window: &Window, cx: &App) {
        let count = self.application.read(cx).notices().unread_count();
        self.system.show_unread_count(count, window);
    }

    fn note(&mut self, touched: TouchedPopup, cx: &Context<Self>) {
        let TouchedPopup { pane, touch } = touched;
        let popup = self
            .newest_first
            .iter_mut()
            .find(|popup| popup.notice.pane == pane);
        if let Some(popup) = popup {
            popup.reasons_to_stay = popup.reasons_to_stay.after(touch);
            let may_leave = !popup.reasons_to_stay.must_stay();
            popup._hiding = may_leave.then(|| hide_later(pane, cx));
        }
    }

    fn drawn(&self, popup: &Popup, cx: &Context<Self>) -> AnyElement {
        let colours = *self.application.read(cx).appearance().colours();
        let pane = popup.notice.pane;
        let button = notice_button("popup", &popup.notice, &colours)
            .track_focus(&popup.focus)
            .w(sized(WIDTH))
            .p(sized(PADDING))
            .rounded(sized(CORNER))
            .floats_over_window(&colours)
            .occlude()
            .reacts_to_clicks(ClickLook::floating_row(&colours))
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(move |alerts, is_pointed_at: &bool, _, cx| {
                alerts.note(TouchedPopup::by_pointer(pane, *is_pointed_at), cx);
            }))
            .on_click(cx.listener(move |alerts, _, _, cx| alerts.open(pane, cx)));
        if cx.reduce_motion() {
            return button.into_any_element();
        }
        let arrival = Animation::new(TIME_TO_ARRIVE).with_easing(ease_out_quint());
        button
            .relative()
            .with_animation(
                ("popup-arrives", pane.number()),
                arrival,
                |button, arrived| {
                    button
                        .top(sized((1.0 - arrived) * ARRIVING_DISTANCE))
                        .opacity(arrived)
                },
            )
            .into_any_element()
    }

    fn open(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.hide(pane, cx);
        self.application
            .update(cx, |application, cx| application.open_notice(pane, cx));
    }
}

async fn pass_on(
    answer: PermissionAnswer,
    application: WeakEntity<Application>,
    cx: &mut AsyncApp,
) {
    let Ok(permission) = answer.await else {
        return;
    };
    let _ = application.update(cx, |application, cx| {
        application.use_notification_permission(permission, cx);
    });
}

fn hide_later(pane: PaneId, cx: &Context<AlertCentre>) -> Task<()> {
    let time_shown = cx.background_executor().timer(TIME_SHOWN);
    cx.spawn(async move |alerts, cx| {
        time_shown.await;
        let _ = alerts.update(cx, |alerts, cx| alerts.hide(pane, cx));
    })
}

pub fn tag_of(pane: PaneId) -> String {
    let this_run = std::process::id();
    format!("{this_run}-{}", pane.number())
}

pub fn tag_of_agents() -> String {
    let this_run = std::process::id();
    format!("{this_run}-background-agents")
}

fn notification_about(notice: &ShownNotice) -> SystemNotification {
    SystemNotification {
        tag: tag_of(notice.pane).into(),
        title: notice.headline().into(),
        body: notice.place_text().into(),
        actions: Vec::new(),
    }
}

fn open_panes_from_notifications(application: &Entity<Application>, window: &Window, cx: &App) {
    let application = application.downgrade();
    let this_window = window.window_handle();
    cx.on_system_notification_response(move |response: SystemNotificationResponse, cx| {
        let _ = this_window.update(cx, |_, window, cx| {
            cx.activate(true);
            window.activate_window();
        });
        let _ = application.update(cx, |application, cx| {
            open_tagged_pane(application, &response.tag, cx);
        });
    });
}

pub fn open_tagged_pane(application: &mut Application, tag: &str, cx: &mut Context<Application>) {
    if tag == tag_of_agents() {
        application.go_to_agent_card(cx);
        return;
    }
    let panes = application.workspace().all_panes();
    if let Some(pane) = panes.into_iter().find(|pane| tag_of(*pane) == tag) {
        application.open_notice(pane, cx);
    }
}

impl Render for AlertCentre {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zoom = self.application.read(cx).app_zoom();
        let edge_distance = zoom.enlarge(EDGE_DISTANCE);
        let covered_by_settings = width_covered_by_settings(self.application.read(cx), cx);
        let is_asking = self.application.read(cx).agent_card().is_some();
        let agent_card = is_asking.then(|| self.agent_card.clone());
        let popups = self.newest_first.iter().map(|popup| self.drawn(popup, cx));
        div()
            .absolute()
            .bottom(edge_distance)
            .right(covered_by_settings + edge_distance)
            .flex()
            .flex_col()
            .gap(sized(GAP))
            .items_end()
            .children(popups.collect::<Vec<_>>())
            .children(agent_card)
    }
}
