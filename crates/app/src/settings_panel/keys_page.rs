use gpui::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, Keystroke,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _,
};
use gpui_component::Sizable as _;
use gpui_component::input::{Input, InputEvent, InputState};
use omegaterm_engine::contract::input::{Key, Modifiers, NamedKey};
use omegaterm_engine::contract::settings::{
    SettingChange, SettingsRequest, ShortcutChange, ShortcutKeys,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::settings::shortcut_details::ShortcutGroup;
use omegaterm_engine::settings::shortcuts::KeysVerdict;

use crate::actions::{RecordedKeys, recorded_keys};
use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::icons::ControlIcon;
use crate::window::controls::{
    FocusOutline as _, SMALL_TEXT_SIZE, ToolLook, text_button, tool_button,
};

use crate::window::revealing::ScrollsIntoView as _;

use super::controls::{heading, hint, wide_button};

const SEARCH_LABEL: &str = "Find an action or keys";
const RECORDING_HINT: &str = "Esc cancels. Backspace removes the shortcut.";
const UNKNOWN_KEY: &str = "This key can't be part of a shortcut. Choose another one.";
const ROW_HEIGHT: f32 = 32.0;
const KEYS_HEIGHT: f32 = 28.0;
const SEARCH_HEIGHT: f32 = 32.0;
const SPACE_FOR_RESTORE: f32 = 28.0;
const GAP: f32 = 4.0;
const PADDING: f32 = 8.0;
const CORNER: f32 = 6.0;

pub(super) struct KeysPage {
    application: Entity<Application>,
    search: Entity<InputState>,
    editing: Option<Editing>,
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
            cx.observe(application, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        Self {
            application: application.clone(),
            search,
            editing: None,
            _subscriptions: subscriptions,
        }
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
        application.change_settings(SettingsRequest::Change(change));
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
            .child(
                div()
                    .flex_none()
                    .w(sized(SPACE_FOR_RESTORE))
                    .children(self.restore_button(action)),
            );
        div().child(line).children(message).into_any_element()
    }

    fn keys_button(&self, action: ShortcutAction) -> AnyElement {
        let colours = &self.colours;
        let is_listening = self.page.is_recording_for(action);
        let keys = self.page.application.read(self.cx).keys_text(action);
        let shown = match is_listening {
            true => "Press new keys".into(),
            false => keys.unwrap_or_else(|| "None".into()),
        };
        let accent = colours.accent;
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
            .cursor_pointer()
            .hover(move |style| style.border_color(accent))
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

    fn restore_button(&self, action: ShortcutAction) -> Option<AnyElement> {
        let application = self.page.application.read(self.cx);
        if !application.shortcuts().is_changed(action) {
            return None;
        }
        let default_keys = action.default_keys_text(application.platform());
        let look = ToolLook {
            id: SharedString::from(format!("restore-{action}")).into(),
            icon: ControlIcon::Close,
            label: format!("Restore {} to {default_keys}", action.label()).into(),
        };
        let default = NewKeys {
            action,
            keys: ShortcutKeys::Default,
        };
        let button = tool_button(look, &self.colours).on_click(
            self.cx
                .listener(move |page, _, _, cx| page.finish_with(default, cx)),
        );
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
        question_frame(reason, colours)
            .child(div().flex().gap(sized(PADDING)).child(accept).child(refuse))
            .into_any_element()
    }
}

fn question_frame(reason: &str, colours: &WindowColours) -> gpui::Stateful<gpui::Div> {
    div()
        .id("keys-question")
        .role(Role::Alert)
        .aria_label(reason.to_owned())
        .flex()
        .flex_col()
        .gap(sized(PADDING))
        .mb(sized(PADDING))
        .p(sized(PADDING))
        .rounded(sized(CORNER))
        .border_1()
        .border_color(colours.statuses.needs_you)
        .text_size(sized(SMALL_TEXT_SIZE))
        .child(reason.to_owned())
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

const fn name_of(platform: Platform) -> &'static str {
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
        let system = name_of(platform);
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
        let restore_all = wide_button(
            "restore-all-shortcuts",
            format!("Restore all for {system}"),
            &colours,
        )
        .on_click(cx.listener(move |page, _, _, cx| {
            page.application
                .read(cx)
                .change_settings(SettingsRequest::RestoreShortcuts(platform));
            page.stop_editing(cx);
        }));
        let drawing = Drawing {
            page: self,
            colours,
            cx,
        };
        let groups = drawing.groups();
        div()
            .child(hint(introduction, &colours).mt(sized(PADDING)))
            .child(search)
            .children(groups)
            .child(restore_all)
    }
}
