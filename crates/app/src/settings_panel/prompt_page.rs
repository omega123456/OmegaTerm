mod part_colours;
mod part_rows;
mod preview;
mod symbol_field;
mod time_field;

use std::collections::HashMap;

use gpui::{
    App, ClickEvent, Context, Div, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div,
};
use gpui_component::checkbox::Checkbox;
use omegaterm_engine::contract::prompt::{FolderStyle, PromptLines, PromptPart, PromptSettings};
use omegaterm_engine::contract::settings::{SettingChange, SettingName, SettingsRequest};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::window::controls::{CheckboxName, checkbox, switched_off_checkbox};
use crate::window::in_window::InWindow;

use super::controls::{
    SWITCHED_OFF_OPACITY, SegmentedLook, choices_of, heading, hint, segmented,
    switched_off_segments,
};
use super::resetting::{Resetting, SettingTitle};
use super::select_row::{SelectContent, SelectItem, SelectRow};
use super::setting_texts::{folder_style_text, prompt_lines_text};
use super::typed_field::TypedField;
use part_rows::PartRows;
use preview::preview;
use symbol_field::{SymbolText, symbol_in_use, symbol_row};
use time_field::{TimeFrom, time_from_in_use, time_from_row};

const PAGE_TOP: f32 = 4.0;
const FOLDER_LABEL: &str = "Folder";
const ALWAYS_SHOWN_HINT: &str = "root, other users and servers are always shown.";
const SHELL_PROMPT: CheckboxName = CheckboxName {
    id: "shell-prompt",
    label: "Show my shell's own prompt",
};
const EMPTY_LINE: CheckboxName = CheckboxName {
    id: "prompt-empty-line",
    label: "Empty line between commands",
};

struct PartFocus {
    grip: FocusHandle,
    colour: FocusHandle,
}

pub(super) struct PromptPage {
    application: Entity<Application>,
    part_focus: HashMap<PromptPart, PartFocus>,
    open_colours: Option<PromptPart>,
    symbol: Entity<TypedField<SymbolText>>,
    time_from: Entity<TypedField<TimeFrom>>,
    folder: SelectRow<FolderStyle>,
    _application_changed: Subscription,
}

impl PromptPage {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let place = &mut InWindow { window, cx };
        let folder_styles = folder_styles_to_choose(application.read(place.cx));
        let folder = SelectRow::new(folder_styles, place, |page, style, cx| {
            page.change(SettingChange::PromptFolder(style), cx);
        });
        let symbol = symbol_in_use(application.read(place.cx));
        let symbol = TypedField::new(symbol, application, place);
        let time_from = time_from_in_use(application.read(place.cx));
        let time_from = TypedField::new(time_from, application, place);
        let mut page = Self {
            application: application.clone(),
            part_focus: new_part_focus(cx),
            open_colours: None,
            symbol,
            time_from,
            folder,
            _application_changed: cx.observe_in(application, window, |page, _, window, cx| {
                page.follow_application(InWindow { window, cx });
            }),
        };
        page.follow_application(InWindow { window, cx });
        page
    }

    fn follow_application(&mut self, mut place: InWindow<'_, '_, Self>) {
        let application = self.application.read(place.cx);
        let folder_styles = folder_styles_to_choose(application);
        let symbol = symbol_in_use(application);
        let time_from = time_from_in_use(application);
        let is_usable = !application.settings().general.shell_prompt;
        self.folder.show(folder_styles, &mut place);
        TypedField::follow(&self.symbol, symbol, &mut place);
        TypedField::follow(&self.time_from, time_from, &mut place);
        TypedField::switch(&self.symbol, is_usable, place.cx);
        TypedField::switch(&self.time_from, is_usable, place.cx);
        place.cx.notify();
    }

    fn change(&self, change: SettingChange, cx: &App) {
        self.request(SettingsRequest::Change(change), cx);
    }

    fn request(&self, request: SettingsRequest, cx: &App) {
        self.application.read(cx).change_settings(request);
    }

    fn prompt<'app>(&self, cx: &'app App) -> &'app PromptSettings {
        &self.application.read(cx).settings().prompt
    }

    fn toggle(
        change: fn(bool) -> SettingChange,
        cx: &Context<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        cx.listener(move |page, is_on: &bool, _, cx| page.change(change(*is_on), cx))
    }

    fn choose_lines(
        lines: PromptLines,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |page, _, _, cx| page.change(SettingChange::PromptLines(lines), cx))
    }

    fn parts(&self, resetting: &Resetting<'_>, cx: &Context<Self>) -> Div {
        let title = SettingTitle::heading(SettingName::PromptParts, "Parts");
        let rows = PartRows {
            page: self,
            colours: *resetting.colours(),
            is_usable: resetting.is_usable,
            cx,
        };
        div()
            .child(resetting.title(title))
            .child(rows.drawn())
            .child(hint(ALWAYS_SHOWN_HINT, resetting.colours()))
    }

    fn layout(&self, resetting: &Resetting<'_>, cx: &Context<Self>) -> Div {
        let colours = resetting.colours();
        let look = SegmentedLook {
            name: "Layout",
            colours,
        };
        let title = SettingTitle::heading(SettingName::PromptLines, look.name);
        let lines = choices_of(PromptLines::ALL, self.prompt(cx).lines, prompt_lines_text);
        let lines = match resetting.is_usable {
            true => segmented(&look, lines, |lines| Self::choose_lines(lines, cx)),
            false => switched_off_segments(&look, lines),
        };
        div()
            .child(resetting.title(title))
            .child(lines)
            .child(resetting.beside(SettingName::PromptEmptyLine, self.empty_line(resetting, cx)))
            .child(symbol_row(&self.symbol, resetting))
    }

    fn empty_line(&self, resetting: &Resetting<'_>, cx: &Context<Self>) -> Checkbox {
        let is_on = self.prompt(cx).empty_line;
        if !resetting.is_usable {
            return switched_off_checkbox(EMPTY_LINE, is_on);
        }
        checkbox(EMPTY_LINE, is_on, resetting.colours())
            .on_click(Self::toggle(SettingChange::PromptEmptyLine, cx))
    }

    fn folder(&self, resetting: &Resetting<'_>) -> Div {
        let title = SettingTitle::heading(SettingName::PromptFolder, FOLDER_LABEL);
        let field = match resetting.is_usable {
            true => self.folder.drawn(),
            false => self.folder.switched_off(),
        };
        div().child(resetting.title(title)).child(field)
    }

    fn own_prompt(&self, is_usable: bool, cx: &Context<Self>) -> Div {
        let resetting = Resetting {
            application: &self.application,
            is_usable,
            cx,
        };
        div()
            .child(heading("Preview"))
            .child(preview(self.application.read(cx)))
            .child(self.parts(&resetting, cx))
            .child(self.layout(&resetting, cx))
            .child(self.folder(&resetting))
            .child(time_from_row(&self.time_from, &resetting))
    }

    fn shell_prompt(&self, colours: &WindowColours, cx: &Context<Self>) -> Div {
        let is_shown = self.application.read(cx).settings().general.shell_prompt;
        let shell_prompt = checkbox(SHELL_PROMPT, is_shown, colours)
            .on_click(Self::toggle(SettingChange::ShellPrompt, cx));
        let resetting = Resetting {
            application: &self.application,
            is_usable: true,
            cx,
        };
        resetting.beside(SettingName::ShellPrompt, shell_prompt)
    }
}

fn new_part_focus(cx: &App) -> HashMap<PromptPart, PartFocus> {
    let focus_of = |part: &PromptPart| {
        let focus = PartFocus {
            grip: cx.focus_handle().tab_stop(true),
            colour: cx.focus_handle().tab_stop(true),
        };
        (*part, focus)
    };
    PromptPart::ALL.iter().map(focus_of).collect()
}

fn folder_styles_to_choose(application: &Application) -> SelectContent<FolderStyle> {
    let items = FolderStyle::ALL.iter().map(|style| SelectItem {
        value: *style,
        title: folder_style_text(*style).into(),
    });
    SelectContent {
        offers_search: false,
        label: FOLDER_LABEL,
        items: items.collect(),
        chosen: application.settings().prompt.folder,
    }
}

fn dimmed(content: Div) -> Div {
    let shield = div().absolute().inset_0().block_mouse_except_scroll();
    content
        .relative()
        .opacity(SWITCHED_OFF_OPACITY)
        .child(shield)
}

impl Render for PromptPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let is_replaced_by_shell = application.settings().general.shell_prompt;
        let own_prompt = self.own_prompt(!is_replaced_by_shell, cx);
        let own_prompt = match is_replaced_by_shell {
            true => dimmed(own_prompt),
            false => own_prompt,
        };
        div()
            .pt(sized(PAGE_TOP))
            .child(self.shell_prompt(&colours, cx))
            .child(own_prompt.debug_selector(|| "own-prompt".into()))
    }
}
