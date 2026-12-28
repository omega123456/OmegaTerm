mod agent_hooks;
mod alerts_page;
pub mod controls;
pub mod fonts;
mod general_page;
mod keys_page;
mod look_page;
mod mouse_page;
mod page_reset;
mod page_view;
mod prompt_page;
mod resetting;
mod saved_lines_field;
mod seconds_field;
mod select_row;
mod setting_texts;
mod typed_field;
mod typed_row;
mod undo_text;
mod worktree_folder_field;

use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, ParentElement as _, Pixels,
    Render, Role, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, prelude::FluentBuilder as _, px, relative,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tooltip::Tooltip;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::SettingsRequest;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::icons::ControlIcon;
use crate::window::controls::{ToolLook, tool_button};
use crate::window::in_window::InWindow;
use crate::window::revealing::RevealFocusedControl;

use controls::{
    SegmentedLook, UnderlinedName, choices_of, segmented, switched_off_button, underlined_button,
};
use page_view::{PageParts, PageView};
use undo_text::undo_text;

const PANEL_WIDTH: Pixels = px(320.0);
const SHARE_OF_A_NARROW_WINDOW: f32 = 0.62;
const HEADER_HEIGHT: f32 = 40.0;
const PADDING: f32 = 12.0;
const PAGES_TOP: f32 = 8.0;
const BODY_BOTTOM: f32 = 16.0;
const GAP: f32 = 4.0;
const NOTHING_TO_UNDO: &str = "Nothing to undo";

pub fn width_lost_to_settings(application: &Application) -> Pixels {
    let is_beside_the_panes =
        application.settings_page().is_some() && !application.is_window_narrow();
    let takes_room = is_beside_the_panes && !application.are_settings_arriving();
    if takes_room {
        return application.app_zoom().enlarge(PANEL_WIDTH);
    }
    px(0.0)
}

pub fn width_covered_by_settings(application: &Application, cx: &App) -> Pixels {
    if application.is_window_narrow() {
        return px(0.0);
    }
    let whole_width = application.app_zoom().enlarge(PANEL_WIDTH);
    whole_width * application.share_of_settings_arrived(cx)
}

pub(crate) const fn label_of(page: SettingsPage) -> &'static str {
    match page {
        SettingsPage::General => "General",
        SettingsPage::Look => "Look",
        SettingsPage::Prompt => "Prompt",
        SettingsPage::Keys => "Keys",
        SettingsPage::Mouse => "Mouse",
        SettingsPage::Alerts => "Alerts",
    }
}

pub struct SettingsPanel {
    application: Entity<Application>,
    shown: PageView,
    scroll: ScrollHandle,
    focus: FocusHandle,
    _application_changed: Subscription,
}

impl Focusable for SettingsPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SettingsPanel {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let scroll = ScrollHandle::new();
        let page = application.read(cx).settings_page().unwrap_or_default();
        let parts = PageParts {
            application: application.clone(),
            scroll: scroll.clone(),
        };
        Self {
            application: application.clone(),
            shown: PageView::new(page, &parts, &mut InWindow { window, cx }),
            scroll,
            focus: cx.focus_handle(),
            _application_changed: cx.observe_in(application, window, |panel, _, window, cx| {
                panel.follow_application(window, cx);
            }),
        }
    }

    fn follow_application(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.application.read(cx).settings_page();
        if let Some(page) = wanted.filter(|page| *page != self.shown.page) {
            let parts = PageParts {
                application: self.application.clone(),
                scroll: self.scroll.clone(),
            };
            self.scroll.set_offset(gpui::Point::default());
            self.shown = PageView::new(page, &parts, &mut InWindow { window, cx });
        }
        cx.notify();
    }

    pub fn is_recording_keys(&self, cx: &App) -> bool {
        self.shown
            .keys_page
            .as_ref()
            .is_some_and(|page| page.read(cx).is_recording())
    }

    pub fn record_keys(&self, keystroke: &Keystroke, cx: &mut App) {
        if let Some(page) = &self.shown.keys_page {
            page.update(cx, |page, cx| page.record(keystroke, cx));
        }
    }

    fn leave_on_escape(&self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            cx.stop_propagation();
            self.application
                .update(cx, |application, cx| application.give_keyboard_to_pane(cx));
        }
    }

    fn open_page(&self, page: SettingsPage, cx: &mut Context<Self>) {
        self.application
            .update(cx, |application, cx| application.open_settings(page, cx));
    }

    fn undo_button(&self, colours: &WindowColours, cx: &App) -> AnyElement {
        let name = UnderlinedName {
            id: "undo-settings",
            label: "Undo",
        };
        let Some(text) = undo_text(self.application.read(cx)) else {
            return switched_off_button(name, NOTHING_TO_UNDO, colours).into_any_element();
        };
        let application = self.application.clone();
        underlined_button(name, colours)
            .aria_label(text.clone())
            .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
            .on_click(move |_, _, cx| {
                application.read(cx).change_settings(SettingsRequest::Undo);
            })
            .into_any_element()
    }

    fn header(&self, colours: &WindowColours, cx: &App) -> Div {
        let close = ToolLook {
            id: "close-settings".into(),
            icon: ControlIcon::Close,
            label: "Close settings".into(),
        };
        let closing = self.application.clone();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(GAP))
            .h(sized(HEADER_HEIGHT))
            .px(sized(PADDING))
            .border_b_1()
            .border_color(colours.line)
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Settings"),
            )
            .child(self.undo_button(colours, cx))
            .child(tool_button(close, colours).on_click(move |_, _, cx| {
                closing.update(cx, Application::close_settings);
            }))
    }

    fn page_choice(&self, colours: &WindowColours, cx: &Context<Self>) -> Div {
        let choices = choices_of(SettingsPage::ALL, self.shown.page, label_of);
        let look = SegmentedLook {
            name: "Settings page",
            colours,
        };
        let pages = segmented(&look, choices, |page| {
            cx.listener(move |panel, _, _, cx| panel.open_page(page, cx))
        });
        div()
            .flex_none()
            .px(sized(PADDING))
            .pt(sized(PAGES_TOP))
            .child(pages)
    }

    fn body(&self) -> AnyElement {
        let scroll = self.scroll.clone();
        div()
            .on_action(move |request: &RevealFocusedControl, window, _| {
                request.scroll(&scroll, window);
            })
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("settings-body")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(sized(PADDING))
                    .pb(sized(BODY_BOTTOM))
                    .child(self.shown.view.clone())
                    .child(self.shown.reset.clone()),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }
}

impl Render for SettingsPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let is_narrow = application.is_window_narrow();
        let share_still_to_come = 1.0 - application.share_of_settings_arrived(cx);
        let whole_width = application.app_zoom().enlarge(PANEL_WIDTH);
        let covered_width = width_covered_by_settings(application, cx);
        let background = match is_narrow {
            true => colours.tab_bar,
            false => colours.see_through.tab_bar,
        };
        let content = div()
            .debug_selector(|| "settings-panel".into())
            .relative()
            .flex()
            .flex_col()
            .h_full()
            .bg(background)
            .border_color(colours.line)
            .when(is_narrow, |content| {
                content
                    .w_full()
                    .top(relative(share_still_to_come))
                    .border_t_1()
            })
            .when(!is_narrow, |content| content.w(whole_width).border_l_1())
            .child(self.header(&colours, cx))
            .child(self.page_choice(&colours, cx))
            .child(self.body());
        div()
            .id("settings")
            .role(Role::Complementary)
            .aria_label("Settings")
            .track_focus(&self.focus)
            .overflow_hidden()
            .occlude()
            .on_key_down(cx.listener(|panel, event, _, cx| panel.leave_on_escape(event, cx)))
            .when(!is_narrow, |frame| {
                frame.flex_none().h_full().w(covered_width)
            })
            .when(is_narrow, |frame| {
                frame
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(relative(SHARE_OF_A_NARROW_WINDOW))
            })
            .child(content)
    }
}
