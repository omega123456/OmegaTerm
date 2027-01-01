use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, InteractiveElement as _, IntoElement,
    Keystroke, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};
use gpui_component::Sizable as _;
use gpui_component::input::{Input, InputEvent, InputState};
use omegaterm_engine::contract::input::{Key, Modifiers, NamedKey};
use omegaterm_engine::contract::settings::{
    SettingChange, SettingName, SettingsRequest, ShortcutChange, ShortcutKeys,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::settings::shortcut_details::ShortcutGroup;
use omegaterm_engine::settings::shortcuts::{KeysVerdict, Shortcuts};

use crate::actions::{RecordedKeys, recorded_keys};
use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{
    CheckboxName, FocusOutline as _, SMALL_TEXT_SIZE, checkbox, text_button,
};

use crate::window::revealing::ScrollsIntoView as _;

use super::controls::{heading, hint, question_frame};
use super::resetting::{ResetLook, Resetting, go_to_control_before, reset_button, space_for_reset};
use super::setting_texts::{NO_KEYS, default_keys_text};

const SEARCH_LABEL: &str = "Find an action or keys";
const RECORDING_HINT: &str = "Esc cancels. Backspace removes the shortcut.";
const UNKNOWN_KEY: &str = "This key can't be part of a shortcut. Choose another one.";
const FULL_SCREEN_LABEL: &str = "Full-screen programs get function keys";
const FULL_SCREEN_HINT: &str = "For programs such as htop and vim, also with Shift, but not for agents. Other shortcuts stay with omegaTerm.";
const ROW_HEIGHT: f32 = 32.0;
const KEYS_HEIGHT: f32 = 28.0;
const SEARCH_HEIGHT: f32 = 32.0;
const GAP: f32 = 4.0;
const PADDING: f32 = 8.0;
const CORNER: f32 = 6.0;

pub(super) struct KeysPage {
    application: Entity<Application>,
    search: Entity<InputState>,
    editing: Option<Editing>,
    known_shortcuts: Shortcuts,
    _subscriptions: [Subscription; 2],
}

#[derive(Clone)]
struct Editing {
    action: ShortcutAction,
    step: EditingStep,
}

#[derive(Clone)]
enum EditingStep {
    WaitingForKeys { problem: Option<String> },
    Asking(Proposal),
}

#[derive(Clone)]
struct Proposal {
    keys: KeyCombination,
    reason: String,
}

struct PressedKeys {
    action: ShortcutAction,
    recorded: RecordedKeys,
}

#[derive(Clone, Copy)]
struct NewKeys {
    action: ShortcutAction,
    keys: ShortcutKeys,
}

struct Drawing<'drawing, 'app> {
    page: &'drawing KeysPage,
    colours: WindowColours,
    cx: &'drawing Context<'app, KeysPage>,
}

impl PressedKeys {
    fn are_only(&self, wanted: NamedKey) -> bool {
        self.recorded.keys == KeyCombination::new(Modifiers::default(), Key::Named(wanted))
    }
}

impl Editing {
    const fn waiting(action: ShortcutAction) -> Self {
        Self {
            action,
            step: EditingStep::WaitingForKeys { problem: None },
        }
    }

    fn refusing(action: ShortcutAction, problem: impl Into<String>) -> Self {
        Self {
            action,
            step: EditingStep::WaitingForKeys {
                problem: Some(problem.into()),
            },
        }
    }
}

impl KeysPage {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_LABEL));
        let subscriptions = [
            cx.observe(application, |page, _, cx| page.follow_application(cx)),
            cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        Self {
            application: application.clone(),
            search,
            editing: None,
            known_shortcuts: application.read(cx).shortcuts().clone(),
            _subscriptions: subscriptions,
        }
    }

    fn follow_application(&mut self, cx: &mut Context<Self>) {
        let shortcuts = self.application.read(cx).shortcuts();
        if *shortcuts != self.known_shortcuts {
            self.known_shortcuts = shortcuts.clone();
            self.editing = None;
        }
        cx.notify();
    }

    pub fn is_recording(&self) -> bool {
        self.editing
            .as_ref()
            .is_some_and(|editing| matches!(editing.step, EditingStep::WaitingForKeys { .. }))
    }

    pub fn record(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        let Some(action) = self.editing.as_ref().map(|editing| editing.action) else {
            return;
        };
        let platform = self.application.read(cx).platform();
        let next = recorded_keys(keystroke, platform).map_or_else(
            || Some(Editing::refusing(action, UNKNOWN_KEY)),
            |recorded| self.after_keys(PressedKeys { action, recorded }, cx),
        );
        self.editing = next;
        cx.notify();
    }

    fn after_keys(&self, pressed: PressedKeys, cx: &Context<Self>) -> Option<Editing> {
        if pressed.are_only(NamedKey::Escape) {
            return None;
        }
        let removes_keys =
            pressed.are_only(NamedKey::Backspace) || pressed.are_only(NamedKey::Delete);
        if removes_keys {
            let new_keys = NewKeys {
                action: pressed.action,
                keys: ShortcutKeys::Removed,
            };
            self.use_keys(new_keys, cx);
            return None;
        }
        self.after_judging(pressed, cx)
    }

    fn after_judging(&self, pressed: PressedKeys, cx: &Context<Self>) -> Option<Editing> {
        let PressedKeys { action, recorded } = pressed;
        let keys = recorded.keys;
        let application = self.application.read(cx);
        let platform = application.platform();
        let verdict = application.shortcuts().judge(action, keys);
        let keys_text = keys.text(platform);
        if verdict == KeysVerdict::NeededForTyping {
            return Some(needed_for_typing(action, &keys_text, platform));
        }
        let typed_text = recorded.typed_text(platform);
        if recorded.is_needed_for_typing {
            let refusal = format!("{} Choose other keys.", typed_text.unwrap_or_default());
            return Some(Editing::refusing(action, refusal));
        }
        let lost_character = typed_text.map(|typed| format!("{typed} It won't any more."));
        let reasons: Vec<String> = [verdict.explanation(&keys_text), lost_character]
            .into_iter()
            .flatten()
            .collect();
        if reasons.is_empty() {
            let keys = ShortcutKeys::Changed(keys);
            self.use_keys(NewKeys { action, keys }, cx);
            return None;
        }
        let reason = reasons.join(" ");
        Some(Editing {
            action,
            step: EditingStep::Asking(Proposal { keys, reason }),
        })
    }

    fn use_keys(&self, new_keys: NewKeys, cx: &Context<Self>) {
        let NewKeys { action, keys } = new_keys;
        let application = self.application.read(cx);
        let change = SettingChange::Shortcut(ShortcutChange {
            platform: application.platform(),
            action,
            keys,
        });
        self.change(change, cx);
    }

    fn change(&self, change: SettingChange, cx: &App) {
        self.application
            .read(cx)
            .change_settings(SettingsRequest::Change(change));
    }

    fn finish_with(&mut self, new_keys: NewKeys, cx: &mut Context<Self>) {
        self.use_keys(new_keys, cx);
        self.stop_editing(cx);
    }

    fn start_recording(&mut self, action: ShortcutAction, cx: &mut Context<Self>) {
        self.editing = Some(Editing::waiting(action));
        cx.notify();
    }

    fn stop_editing(&mut self, cx: &mut Context<Self>) {
        self.editing = None;
        cx.notify();
    }

    fn matches_search(&self, action: ShortcutAction, cx: &Context<Self>) -> bool {
        let wanted = self.search.read(cx).value().to_lowercase();
        let keys = self.application.read(cx).keys_text(action);
        let searchable = format!(
            "{} {} {}",
            action.label(),
            action.group().label(),
            keys.unwrap_or_default()
        );
        searchable.to_lowercase().contains(&wanted)
    }

    fn is_recording_for(&self, action: ShortcutAction) -> bool {
        self.is_recording()
            && self
                .editing
                .as_ref()
                .is_some_and(|editing| editing.action == action)
    }
}

impl Drawing<'_, '_> {
    fn full_screen_choice(&self) -> Div {
        let application = &self.page.application;
        let settings = application.read(self.cx).settings();
        let name = CheckboxName {
            id: "full-screen-function-keys",
            label: FULL_SCREEN_LABEL,
        };
        let is_on = settings.terminal.full_screen_function_keys;
        let choice = checkbox(name, is_on, &self.colours).on_click(self.cx.listener(
            |page, is_on: &bool, _, cx| {
                let change = SettingChange::FullScreenFunctionKeys(*is_on);
                page.change(change, cx);
            },
        ));
        let resetting = Resetting {
            application,
            is_usable: true,
            cx: self.cx,
        };
        div()
            .child(resetting.beside(SettingName::FullScreenFunctionKeys, choice))
            .child(hint(FULL_SCREEN_HINT, &self.colours).mb(sized(PADDING)))
    }

    fn groups(&self) -> Vec<AnyElement> {
        let groups: Vec<AnyElement> = ShortcutGroup::ALL
            .into_iter()
            .filter_map(|group| self.group(group))
            .collect();
        if groups.is_empty() {
            return vec![
                hint("No shortcut matches.", &self.colours)
                    .p(sized(PADDING))
                    .into_any_element(),
            ];
        }
        groups
    }

    fn group(&self, group: ShortcutGroup) -> Option<AnyElement> {
        let rows: Vec<AnyElement> = group
            .actions()
            .into_iter()
            .filter(|action| self.page.matches_search(*action, self.cx))
            .map(|action| self.row(action))
            .collect();
        let has_rows = !rows.is_empty();
        has_rows.then(|| {
            div()
                .child(heading(group.label()))
                .children(rows)
                .into_any_element()
        })
    }

    fn row(&self, action: ShortcutAction) -> AnyElement {
        let editing = self
            .page
            .editing
            .as_ref()
            .filter(|editing| editing.action == action);
        let message = editing.map(|editing| self.message(editing));
        let line = div()
            .flex()
            .items_center()
            .gap(sized(GAP))
            .min_h(sized(ROW_HEIGHT))
            .child(div().flex_1().min_w_0().child(action.label()))
            .child(self.keys_button(action))
            .child(space_for_reset(self.reset_button_of(action)));
        div().child(line).children(message).into_any_element()
    }

    fn keys_button(&self, action: ShortcutAction) -> AnyElement {
        let colours = &self.colours;
        let is_listening = self.page.is_recording_for(action);
        let keys = self.page.application.read(self.cx).keys_text(action);
        let shown = match is_listening {
            true => "Press new keys".into(),
            false => keys.unwrap_or_else(|| NO_KEYS.into()),
        };
        let look = match is_listening {
            true => ClickLook::filled_button(&colours.controls.main),
            false => ClickLook::button(colours),
        };
        div()
            .id(SharedString::from(format!("keys-{action}")))
            .debug_selector(move || format!("keys-{action}"))
            .focusable()
            .tab_stop(true)
            .role(Role::Button)
            .aria_label(format!("{}: {shown}. Change", action.label()))
            .flex()
            .flex_none()
            .items_center()
            .min_h(sized(KEYS_HEIGHT))
            .px(sized(PADDING))
            .rounded(sized(CORNER))
            .border_1()
            .border_color(colours.line)
            .bg(colours.raised)
            .text_size(sized(SMALL_TEXT_SIZE))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .reacts_to_clicks(look)
            .when(is_listening, |button| {
                button.bg(colours.accent).text_color(colours.terminal)
            })
            .focus_outline(colours)
            .on_click(
                self.cx
                    .listener(move |page, _, _, cx| page.start_recording(action, cx)),
            )
            .scrolls_into_view()
            .child(shown)
            .into_any_element()
    }

    fn reset_button_of(&self, action: ShortcutAction) -> Option<AnyElement> {
        let application = self.page.application.read(self.cx);
        if !application.shortcuts().is_changed(action) {
            return None;
        }
        let default_keys = default_keys_text(action, application.platform());
        let look = ResetLook {
            id: format!("reset-{action}"),
            label: format!("Reset {} to {default_keys}", action.label()),
        };
        let default = NewKeys {
            action,
            keys: ShortcutKeys::Default,
        };
        let button = reset_button(look, &self.colours).on_click(self.cx.listener(
            move |page, event, window, cx| {
                page.finish_with(default, cx);
                go_to_control_before(event, window, cx);
            },
        ));
        Some(button.into_any_element())
    }

    fn message(&self, editing: &Editing) -> AnyElement {
        match &editing.step {
            EditingStep::WaitingForKeys { problem } => self.recording_hint(problem.as_deref()),
            EditingStep::Asking(proposal) => self.question(
                NewKeys {
                    action: editing.action,
                    keys: ShortcutKeys::Changed(proposal.keys),
                },
                &proposal.reason,
            ),
        }
    }

    fn recording_hint(&self, problem: Option<&str>) -> AnyElement {
        let text = problem.unwrap_or(RECORDING_HINT).to_owned();
        hint(text.clone(), &self.colours)
            .id("recording-hint")
            .role(Role::Status)
            .aria_label(text)
            .into_any_element()
    }

    fn question(&self, wanted: NewKeys, reason: &str) -> AnyElement {
        let colours = &self.colours;
        let accept = text_button("use-keys", "Use it here", colours).on_click(
            self.cx
                .listener(move |page, _, _, cx| page.finish_with(wanted, cx)),
        );
        let refuse = text_button("keep-keys", "Keep as it was", colours)
            .on_click(self.cx.listener(|page, _, _, cx| page.stop_editing(cx)));
        question_frame("keys-question", reason.to_owned(), colours)
            .child(reason.to_owned())
            .child(div().flex().gap(sized(PADDING)).child(accept).child(refuse))
            .into_any_element()
    }
}

fn needed_for_typing(action: ShortcutAction, keys: &str, platform: Platform) -> Editing {
    let modifiers = match platform {
        Platform::Mac => "Cmd, Ctrl or Option",
        Platform::Windows => "Ctrl or Alt",
    };
    let explanation = KeysVerdict::NeededForTyping
        .explanation(keys)
        .unwrap_or_default();
    Editing::refusing(action, format!("{explanation} Add {modifiers}."))
}

pub(super) const fn name_of_system(platform: Platform) -> &'static str {
    match platform {
        Platform::Mac => "Mac",
        Platform::Windows => "Windows",
    }
}

impl Render for KeysPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let platform = application.platform();
        let system = name_of_system(platform);
        let introduction = format!(
            "Click any keys, then press the new ones. These are for {system}; each system keeps its own set."
        );
        let search = div()
            .h(sized(SEARCH_HEIGHT))
            .rounded(sized(CORNER))
            .border_1()
            .border_color(colours.line)
            .child(
                Input::new(&self.search)
                    .aria_label(SEARCH_LABEL)
                    .appearance(false)
                    .h_full()
                    .px(sized(PADDING))
                    .small(),
            );
        let drawing = Drawing {
            page: self,
            colours,
            cx,
        };
        let full_screen_choice = drawing.full_screen_choice();
        let groups = drawing.groups();
        div()
            .child(hint(introduction, &colours).mt(sized(PADDING)))
            .child(full_screen_choice)
            .child(search)
            .children(groups)
    }
}
