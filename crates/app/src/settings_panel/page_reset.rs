use gpui::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div,
};
use omegaterm_engine::contract::prompt::PromptPart;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{
    SettingChange, SettingName, SettingsRequest, ShortcutChange, ShortcutKeys,
};
use omegaterm_engine::contract::shells::Platform;

use crate::app_zoom::sized;
use crate::application::state::Application;
use crate::window::controls::text_button;

use super::controls::{question_frame, wide_button};
use super::keys_page::name_of_system;
use super::page_view::PageParts;
use super::resetting::{go_to_control_before, with_new_value};
use super::setting_texts::{default_keys_text, part_with_new_values};
use super::undo_text::shortcuts_on;

const GAP: f32 = 8.0;
const QUESTION: &str = "Reset this page?";
const COLOURS_STAY: &str = "The colours of groups and tabs stay as they are.";
const UNDO_HINT: &str = "Undo brings everything back.";

const fn settings_on(page: SettingsPage) -> &'static [SettingName] {
    match page {
        SettingsPage::General => &[
            SettingName::DefaultShell,
            SettingName::SshCommandLine,
            SettingName::SudoCommandLine,
            SettingName::ScrollbackLines,
            SettingName::WorktreeFolder,
            SettingName::ResumeAgents,
            SettingName::NewAgents,
            SettingName::AskBeforeStopping,
            SettingName::UpdateChecks,
        ],
        SettingsPage::Look => &[
            SettingName::AppZoom,
            SettingName::Theme,
            SettingName::FollowSystem,
            SettingName::FontFamily,
            SettingName::Ligatures,
            SettingName::FontSize,
            SettingName::LineHeight,
            SettingName::PanePadding,
            SettingName::Opacity,
            SettingName::Blur,
            SettingName::Cursor,
            SettingName::TabRows,
        ],
        SettingsPage::Prompt => &[
            SettingName::ShellPrompt,
            SettingName::PromptParts,
            SettingName::PromptLines,
            SettingName::PromptEmptyLine,
            SettingName::PromptSymbol,
            SettingName::PromptFolder,
            SettingName::PromptTimeFrom,
        ],
        SettingsPage::Keys => &[SettingName::FullScreenFunctionKeys],
        SettingsPage::Mouse => &[
            SettingName::CopyOnSelect,
            SettingName::RightClick,
            SettingName::WarnBeforePasting,
            SettingName::CtrlCCopies,
        ],
        SettingsPage::Alerts => &[
            SettingName::CommandAlerts,
            SettingName::CommandAlertsFrom,
            SettingName::Sound,
        ],
    }
}

struct SettingReset {
    text: String,
    changes: Vec<SettingChange>,
}

impl SettingReset {
    fn of(setting: SettingName, application: &Application) -> Option<Self> {
        let default = application
            .settings()
            .change_to_default(setting, application.platform())?;
        Some(Self {
            text: with_new_value(setting, &default),
            changes: vec![default],
        })
    }

    fn of_part(part: PromptPart, application: &Application) -> Option<Self> {
        let changes = application.settings().changes_to_default_part(part);
        (!changes.is_empty()).then(|| Self {
            text: part_with_new_values(part, &changes),
            changes,
        })
    }

    fn of_theme_colours(application: &Application) -> Option<Self> {
        let changes = application.settings().changes_to_theme_colours();
        Some(Self {
            text: text_of_colours(changes.len())?,
            changes,
        })
    }

    fn all_on(page: SettingsPage, application: &Application) -> Vec<Self> {
        let settings = settings_on(page).iter();
        let resets = settings.filter_map(|setting| Self::of(*setting, application));
        match page {
            SettingsPage::Look => resets.chain(Self::of_theme_colours(application)).collect(),
            SettingsPage::Prompt => {
                let parts = PromptPart::ALL.iter();
                let parts = parts.filter_map(|part| Self::of_part(*part, application));
                resets.chain(parts).collect()
            }
            _ => resets.collect(),
        }
    }
}

struct WayBack {
    texts: Vec<String>,
    what_stays: Option<String>,
    request: SettingsRequest,
}

impl WayBack {
    fn of_page(page: SettingsPage, application: &Application) -> Self {
        match page {
            SettingsPage::Keys => Self::of_shortcuts(application),
            SettingsPage::General
            | SettingsPage::Look
            | SettingsPage::Prompt
            | SettingsPage::Mouse
            | SettingsPage::Alerts => Self::of_settings(page, application),
        }
    }

    fn of_settings(page: SettingsPage, application: &Application) -> Self {
        let resets = SettingReset::all_on(page, application);
        let has_colours = page == SettingsPage::Look;
        Self {
            texts: resets.iter().map(|reset| reset.text.clone()).collect(),
            what_stays: has_colours.then(|| COLOURS_STAY.into()),
            request: SettingsRequest::ChangeInOneStep(
                resets.into_iter().flat_map(|reset| reset.changes).collect(),
            ),
        }
    }

    fn of_shortcuts(application: &Application) -> Self {
        let platform = application.platform();
        let changed = shortcuts_on(platform, application.settings())
            .into_iter()
            .filter(|shortcut| shortcut.keys != ShortcutKeys::Default);
        let settings = SettingReset::all_on(SettingsPage::Keys, application).into_iter();
        let setting_texts = settings.map(|reset| reset.text);
        let other_system = name_of_system(other_than(platform));
        Self {
            texts: setting_texts.chain(changed.map(text_of_shortcut)).collect(),
            what_stays: Some(format!(
                "The shortcuts for {other_system} stay as they are."
            )),
            request: SettingsRequest::RestoreShortcuts(platform),
        }
    }

    fn spoken(&self) -> String {
        let changes = format!("{}.", self.texts.join(", "));
        let what_stays = self.what_stays.as_deref();
        let sentences = [Some(QUESTION), Some(&changes), what_stays, Some(UNDO_HINT)];
        sentences
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn text_of_colours(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 colour to the theme's".into()),
        _ => Some(format!("{count} colours to the theme's")),
    }
}

fn text_of_shortcut(shortcut: ShortcutChange) -> String {
    let default_keys = default_keys_text(shortcut.action, shortcut.platform);
    format!("{} to {default_keys}", shortcut.action.label())
}

const fn other_than(platform: Platform) -> Platform {
    match platform {
        Platform::Mac => Platform::Windows,
        Platform::Windows => Platform::Mac,
    }
}

pub(super) struct PageReset {
    application: Entity<Application>,
    page: SettingsPage,
    scroll: ScrollHandle,
    is_asking: bool,
    _application_changed: Subscription,
}

impl PageReset {
    pub fn new(page: SettingsPage, parts: &PageParts, cx: &mut Context<Self>) -> Self {
        Self {
            application: parts.application.clone(),
            page,
            scroll: parts.scroll.clone(),
            is_asking: false,
            _application_changed: cx.observe(&parts.application, |_, _, cx| cx.notify()),
        }
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        self.is_asking = true;
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn stop_asking(&mut self, cx: &mut Context<Self>) {
        self.is_asking = false;
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        let application = self.application.read(cx);
        let way_back = WayBack::of_page(self.page, application);
        application.change_settings(way_back.request);
        self.stop_asking(cx);
    }

    fn stop_asking_on_escape(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let is_answer = self.is_asking && event.keystroke.key == "escape";
        if is_answer {
            cx.stop_propagation();
            self.stop_asking(cx);
        }
    }

    fn question(&self, way_back: &WayBack, cx: &Context<Self>) -> AnyElement {
        let colours = self.application.read(cx).appearance().colours();
        let reset = text_button("accept-page-reset", "Reset", colours).on_click(cx.listener(
            |page, event, window, cx| {
                page.reset(cx);
                go_to_control_before(event, window, cx);
            },
        ));
        let keep = text_button("refuse-page-reset", "Keep as it is", colours).on_click(
            cx.listener(|page, event, window, cx| {
                page.stop_asking(cx);
                go_to_control_before(event, window, cx);
            }),
        );
        let lines = way_back.texts.iter().map(|text| format!("•  {text}"));
        question_frame("page-reset-question", way_back.spoken(), colours)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(QUESTION))
            .child(div().children(lines))
            .children(way_back.what_stays.clone())
            .child(UNDO_HINT)
            .child(div().flex().gap(sized(GAP)).child(reset).child(keep))
            .into_any_element()
    }
}

impl Render for PageReset {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let way_back = WayBack::of_page(self.page, application);
        if way_back.texts.is_empty() {
            self.is_asking = false;
            return div();
        }
        let button = wide_button("reset-page", "Reset this page", &colours)
            .on_click(cx.listener(|page, _, _, cx| page.ask(cx)));
        let question = self.is_asking.then(|| self.question(&way_back, cx));
        div()
            .pt(sized(GAP))
            .on_key_down(cx.listener(|page, event, _, cx| page.stop_asking_on_escape(event, cx)))
            .child(button)
            .children(question)
    }
}
