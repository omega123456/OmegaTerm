mod model;
mod view;

use std::rc::Rc;

use gpui::{
    AnyElement, AppContext as _, ClickEvent, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, Keystroke, ParentElement as _, Render, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use gpui_component::input::InputState;
use gpui_component::live_region::LiveRegion;
use gpui_component::scroll::ScrollableElement as _;
use omegaterm_engine::contract::project_commands::{ProjectCommand, SourceNotice};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::split_tree::Edge;

use crate::actions::pressed_action;
use crate::app_zoom::sized;
use crate::application::open_list::OpenList;
use crate::application::project_commands::{ProjectCommandSpot, WantedProjectLaunch};
use crate::application::state::Application;
use crate::window::in_window::InWindow;
use crate::window::revealing::RevealFocusedControl;

use model::{
    ActionAvailability, CommandList, ListedRow, Movement, PaletteBody, Section,
    action_availability, preview_for,
};
use view::{
    CloseAction, FooterActions, LIST_MAX_HEIGHT, PaletteAction, PaletteFrame, PaletteStyle,
    ROWS_PADDING, SEARCH_LABEL, SearchBar, command_row, empty_message, footer_bar, group_header,
    is_short_window, notice_line, preview_box, search_bar,
};

pub struct ProjectCommandsPalette {
    application: Entity<Application>,
    list: Option<CommandList>,
    filter: Entity<InputState>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    reveal_selection: bool,
    announcement_number: u64,
    last_announcement: String,
    _subscriptions: [Subscription; 2],
}

struct RenderedRow<'row> {
    row: &'row ListedRow,
    style: &'row PaletteStyle,
}

struct RenderedSection<'section> {
    section: &'section Section,
    style: &'section PaletteStyle,
}

impl ProjectCommandsPalette {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_LABEL));
        let subscriptions = [
            cx.observe_in(application, window, |palette, _, window, cx| {
                palette.follow(InWindow { window, cx });
            }),
            cx.observe(&filter, |palette, _, cx| palette.refresh(cx)),
        ];
        Self {
            application: application.clone(),
            list: None,
            filter,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            reveal_selection: false,
            announcement_number: 0,
            last_announcement: String::new(),
            _subscriptions: subscriptions,
        }
    }

    pub fn take_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.list.is_none() {
            self.filter
                .update(cx, |input, cx| input.set_value("", window, cx));
            self.scroll.set_offset(gpui::point(px(0.0), px(0.0)));
            self.list = Some(CommandList::default());
        }
        self.refresh(cx);
        let search = self.filter.read(cx).focus_handle(cx);
        window.focus(&search, cx);
    }

    fn follow(&mut self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if self.application.read(cx).open_list() != Some(OpenList::ProjectCommands) {
            self.list = None;
            return;
        }
        self.refresh(cx);
        let search = self.filter.read(cx).focus_handle(cx);
        if !search.is_focused(window) {
            window.focus(&search, cx);
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(list) = &self.list else {
            return;
        };
        let query = self.filter.read(cx).value();
        let next = list.updated(self.application.read(cx), &query);
        self.reveal_selection |= list.selected_index() != next.selected_index();
        self.update_announcement(next.announcement());
        self.list = Some(next);
        cx.notify();
    }

    fn update_announcement(&mut self, next: String) {
        if next != self.last_announcement {
            self.announcement_number += 1;
            self.last_announcement = next;
        }
    }

    pub fn press_key(&mut self, keys: &Keystroke, place: InWindow<'_, '_, Self>) -> bool {
        let InWindow { window, cx } = place;
        if let Some(action) = self.split_or_toggle_action(keys, cx) {
            return self.handle_shortcut(action, cx);
        }
        if keys.key == "enter" {
            self.press_enter(keys, cx);
            return true;
        }
        if keys.modifiers.modified() {
            return false;
        }
        match keys.key.as_str() {
            "escape" => self.press_escape(InWindow { window, cx }),
            "up" => self.move_selection(Movement::Up, cx),
            "down" => self.move_selection(Movement::Down, cx),
            "home" => self.move_selection(Movement::First, cx),
            "end" => self.move_selection(Movement::Last, cx),
            _ => return false,
        }
        true
    }

    fn split_or_toggle_action(
        &self,
        keys: &Keystroke,
        cx: &Context<Self>,
    ) -> Option<ShortcutAction> {
        let application = self.application.read(cx);
        let action = pressed_action(keys, application.shortcuts(), application.platform())?;
        let is_handled = matches!(
            action,
            ShortcutAction::SplitRight
                | ShortcutAction::SplitDown
                | ShortcutAction::ProjectCommands
        );
        is_handled.then_some(action)
    }

    fn handle_shortcut(&mut self, action: ShortcutAction, cx: &mut Context<Self>) -> bool {
        match action {
            ShortcutAction::ProjectCommands => {
                self.application.update(cx, Application::close_list);
            }
            ShortcutAction::SplitRight => {
                self.launch_selected(ProjectCommandSpot::Split(Edge::Right), cx);
            }
            ShortcutAction::SplitDown => {
                self.launch_selected(ProjectCommandSpot::Split(Edge::Bottom), cx);
            }
            _ => return false,
        }
        true
    }

    fn press_enter(&mut self, keys: &Keystroke, cx: &mut Context<Self>) {
        let platform = self.application.read(cx).platform();
        if is_new_tab_enter(keys, platform) {
            self.launch_selected(ProjectCommandSpot::NewTab, cx);
            return;
        }
        if !keys.modifiers.modified() {
            self.insert_selected(cx);
        }
    }

    fn press_escape(&mut self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if !self.filter.read(cx).value().is_empty() {
            self.filter
                .update(cx, |input, cx| input.set_value("", window, cx));
            let search = self.filter.read(cx).focus_handle(cx);
            window.focus(&search, cx);
            self.refresh(cx);
            return;
        }
        self.application.update(cx, Application::close_list);
    }

    fn move_selection(&mut self, movement: Movement, cx: &mut Context<Self>) {
        let Some(announcement) = self.apply_selection_move(movement) else {
            return;
        };
        self.reveal_selection = true;
        self.update_announcement(announcement);
        cx.notify();
    }

    fn apply_selection_move(&mut self, movement: Movement) -> Option<String> {
        let list = self.list.as_mut()?;
        list.selected = list.moved_to(movement);
        Some(list.announcement())
    }

    fn select_row(&mut self, index: usize, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if let Some(next) = self.apply_row_selection(index) {
            self.update_announcement(next);
        }
        let search = self.filter.read(cx).focus_handle(cx);
        window.focus(&search, cx);
        cx.notify();
    }

    fn apply_row_selection(&mut self, index: usize) -> Option<String> {
        let list = self.list.as_mut()?;
        if index >= list.rows.len() {
            return None;
        }
        list.selected = Some(index);
        Some(list.announcement())
    }

    fn selected_command_and_availability(
        &self,
        cx: &Context<Self>,
    ) -> Option<(ProjectCommand, ActionAvailability)> {
        let row = self.list.as_ref()?.selected_row()?;
        let application = self.application.read(cx);
        let pane_id = application.project_commands().active()?.pane;
        let availability = action_availability(application, pane_id, &row.command);
        Some((row.command.clone(), availability))
    }

    fn insert_selected(&self, cx: &mut Context<Self>) {
        let Some((command, availability)) = self.selected_command_and_availability(cx) else {
            return;
        };
        if !availability.can_insert {
            return;
        }
        self.application.update(cx, |application, cx| {
            application.insert_project_command(&command, cx);
        });
    }

    fn launch_selected(&self, spot: ProjectCommandSpot, cx: &mut Context<Self>) {
        let Some((command, availability)) = self.selected_command_and_availability(cx) else {
            return;
        };
        let allowed = match spot {
            ProjectCommandSpot::NewTab => availability.can_new_tab,
            ProjectCommandSpot::Split(Edge::Right) => availability.can_split_right,
            ProjectCommandSpot::Split(Edge::Bottom) => availability.can_split_down,
            ProjectCommandSpot::Split(Edge::Left | Edge::Top) => false,
        };
        if !allowed {
            return;
        }
        self.application.update(cx, |application, cx| {
            application.launch_project_command(
                WantedProjectLaunch {
                    command: &command,
                    spot,
                },
                cx,
            );
        });
    }

    fn close_action(&self) -> CloseAction {
        let application = self.application.clone();
        Rc::new(move |cx| application.update(cx, Application::close_list))
    }

    fn content(&self, place: InWindow<'_, '_, Self>) -> Vec<AnyElement> {
        let InWindow { window, cx } = place;
        let style = PaletteStyle::of(self.application.read(cx));
        let Some(list) = &self.list else {
            return Vec::new();
        };
        let header = search_bar(
            SearchBar {
                input: &self.filter,
                close: self.close_action(),
            },
            &style.colours,
        );
        let body = self.body_area(&style, cx);
        let preview = self.preview_element(&style, cx);
        let footer = (!is_short_window(window))
            .then(|| self.footer_element(list, cx))
            .flatten();
        let announcement = LiveRegion::new(
            ("project-commands-selection", self.announcement_number),
            self.last_announcement.clone(),
        )
        .absolute()
        .size_0()
        .overflow_hidden()
        .into_any_element();
        [header, body]
            .into_iter()
            .chain(preview)
            .chain(footer)
            .chain([announcement])
            .collect()
    }

    fn body_area(&self, style: &PaletteStyle, cx: &Context<Self>) -> AnyElement {
        let children = self.body_children(style, cx);
        let area = self.scroll.clone();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .max_h(sized(LIST_MAX_HEIGHT))
            .on_action(move |request: &RevealFocusedControl, window, _| {
                request.scroll(&area, window);
            })
            .child(
                div()
                    .id("project-commands-rows")
                    .debug_selector(|| "project-commands-rows".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(sized(ROWS_PADDING))
                    .children(children),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn body_children(&self, style: &PaletteStyle, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(list) = &self.list else {
            return Vec::new();
        };
        let colours = &style.colours;
        match &list.body {
            PaletteBody::Loading => vec![empty_message(
                "Reading project commands…",
                "Checking package.json, Makefile, justfile and .cargo/config.toml.",
                colours,
            )],
            PaletteBody::Unavailable => vec![empty_message(
                "Not available in this pane",
                "Project commands work only for folders on this computer.",
                colours,
            )],
            PaletteBody::EmptyProject => vec![empty_message(
                "No commands in this project",
                "omegaTerm looks in package.json, Makefile, justfile and .cargo/config.toml.",
                colours,
            )],
            PaletteBody::NoMatches => vec![empty_message(
                "No command matches",
                "Try a part of the name or of the script.",
                colours,
            )],
            PaletteBody::Sections { sections, notices } => self.render_sections(
                SectionElements {
                    sections,
                    notices,
                    style,
                },
                cx,
            ),
            PaletteBody::FlatMatches { rows, notices } => self.render_flat(
                FlatElements {
                    rows,
                    notices,
                    style,
                },
                cx,
            ),
        }
    }

    fn render_sections(&self, input: SectionElements<'_>, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut elements: Vec<AnyElement> = input
            .notices
            .iter()
            .map(|notice| notice_line(notice, &input.style.colours))
            .collect();
        for section in input.sections {
            elements.extend(self.render_section(
                RenderedSection {
                    section,
                    style: input.style,
                },
                cx,
            ));
        }
        elements
    }

    fn render_section(&self, input: RenderedSection<'_>, cx: &Context<Self>) -> Vec<AnyElement> {
        let header = group_header(
            input.section.title.clone(),
            input.section.detail.clone(),
            &input.style.colours,
        );
        let notices = input
            .section
            .notices
            .iter()
            .map(|notice| notice_line(notice, &input.style.colours));
        let rows = input.section.rows.iter().map(|row| {
            self.clickable_row(
                RenderedRow {
                    row,
                    style: input.style,
                },
                cx,
            )
        });
        std::iter::once(header).chain(notices).chain(rows).collect()
    }

    fn render_flat(&self, input: FlatElements<'_>, cx: &Context<Self>) -> Vec<AnyElement> {
        input
            .notices
            .iter()
            .map(|notice| notice_line(notice, &input.style.colours))
            .chain(input.rows.iter().map(|row| {
                self.clickable_row(
                    RenderedRow {
                        row,
                        style: input.style,
                    },
                    cx,
                )
            }))
            .collect()
    }

    fn clickable_row(&self, input: RenderedRow<'_>, cx: &Context<Self>) -> AnyElement {
        let selected =
            self.list.as_ref().and_then(CommandList::selected_index) == Some(input.row.index);
        let index = input.row.index;
        let choose = cx.listener(move |palette, _: &ClickEvent, window, cx| {
            palette.select_row(index, InWindow { window, cx });
        });
        command_row(input.row, selected, input.style)
            .on_click(choose)
            .into_any_element()
    }

    fn preview_element(&self, style: &PaletteStyle, cx: &Context<Self>) -> Option<AnyElement> {
        let row = self.list.as_ref()?.selected_row()?;
        let preview = preview_for(&row.command, self.application.read(cx))?;
        Some(preview_box(&preview, style))
    }

    fn footer_element(&self, list: &CommandList, cx: &Context<Self>) -> Option<AnyElement> {
        let row = list.selected_row()?;
        let application = self.application.read(cx);
        let pane_id = application.project_commands().active()?.pane;
        let availability = action_availability(application, pane_id, &row.command);
        let actions = FooterActions {
            insert: self.insert_action(row.command.clone()),
            new_tab: self.launch_action(row.command.clone(), ProjectCommandSpot::NewTab),
            split_right: self
                .launch_action(row.command.clone(), ProjectCommandSpot::Split(Edge::Right)),
            split_down: self
                .launch_action(row.command.clone(), ProjectCommandSpot::Split(Edge::Bottom)),
        };
        Some(footer_bar(application, &availability, actions))
    }

    fn insert_action(&self, command: ProjectCommand) -> PaletteAction {
        let application = self.application.clone();
        Rc::new(move |cx| {
            application.update(cx, |app, cx| app.insert_project_command(&command, cx));
        })
    }

    fn launch_action(&self, command: ProjectCommand, spot: ProjectCommandSpot) -> PaletteAction {
        let application = self.application.clone();
        Rc::new(move |cx| {
            launch_in_application(
                &application,
                WantedProjectLaunch {
                    command: &command,
                    spot,
                },
                cx,
            );
        })
    }

    fn reveal_selected_row(&mut self) {
        if !std::mem::take(&mut self.reveal_selection) {
            return;
        }
        let Some(position) = self
            .list
            .as_ref()
            .and_then(CommandList::selected_scroll_position)
        else {
            return;
        };
        if position == 0 {
            self.scroll.set_offset(gpui::point(px(0.0), px(0.0)));
            return;
        }
        self.scroll.scroll_to_item(position);
    }
}

struct SectionElements<'section> {
    sections: &'section [Section],
    notices: &'section [SourceNotice],
    style: &'section PaletteStyle,
}

struct FlatElements<'flat> {
    rows: &'flat [ListedRow],
    notices: &'flat [SourceNotice],
    style: &'flat PaletteStyle,
}

impl Render for ProjectCommandsPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.reveal_selected_row();
        let colours = *self.application.read(cx).appearance().colours();
        let frame = PaletteFrame {
            focus: self.focus.clone(),
            close: self.close_action(),
            colours,
        };
        let parts = self.content(InWindow { window, cx });
        frame.around(parts, window)
    }
}

fn launch_in_application(
    application: &Entity<Application>,
    wanted: WantedProjectLaunch<'_>,
    cx: &mut gpui::App,
) {
    application.update(cx, |app, cx| app.launch_project_command(wanted, cx));
}

fn is_new_tab_enter(keys: &Keystroke, platform: Platform) -> bool {
    let modifiers = keys.modifiers;
    let has_extra = modifiers.shift || modifiers.alt || modifiers.function;
    if has_extra {
        return false;
    }
    match platform {
        Platform::Mac => modifiers.platform && !modifiers.control,
        Platform::Windows => modifiers.control && !modifiers.platform,
    }
}
