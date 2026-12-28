pub mod action_rows;
mod agent_projects;
mod agent_rows;
mod choice;
mod content;
mod filter;
mod footer;
mod key_labels;
mod list;
mod opening_order;
mod palette_only_rows;
mod pane_rows;
mod preview;
mod project_commands;
pub mod ranking;
mod row_view;
mod rows;
mod sections;
mod task_name;
mod vacancy;
mod view;

use gpui::{
    AnyElement, AppContext as _, Context, Entity, FocusHandle, Focusable as _, IntoElement as _,
    Keystroke, Modifiers, ScrollHandle, Styled as _, Subscription, Window, point, px,
};
use gpui_component::input::InputState;
use gpui_component::live_region::LiveRegion;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::ProjectCommand;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::pressed_action;
use crate::application::command_palette::PaletteOnlyAction;
use crate::application::open_list::OpenList;
use crate::application::project_commands::WantedProjectLaunch;
use crate::application::state::Application;
use crate::window::held_enter::{ignore_enter_that_is_held, ignore_this_enter_until_released};
use crate::window::in_window::InWindow;
use crate::window::search_popup::Movement;

use choice::Choice;
use list::PaletteList;
use project_commands::command_availability;
use rows::RowContent;
use view::{PaletteStyle, SEARCH_LABEL};

pub use filter::PaletteFilter;

pub struct CommandPalette {
    application: Entity<Application>,
    list: Option<PaletteList>,
    search: Entity<InputState>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    reveals_selection: bool,
    announcement: Announcement,
    _subscriptions: [Subscription; 2],
}

#[derive(Default)]
struct Announcement {
    number: u64,
    text: String,
}

impl Announcement {
    fn say(&mut self, text: String) {
        if text != self.text {
            self.number += 1;
            self.text = text;
        }
    }

    fn drawn(&self) -> AnyElement {
        LiveRegion::new(
            ("command-palette-selection", self.number),
            self.text.clone(),
        )
        .absolute()
        .size_0()
        .overflow_hidden()
        .into_any_element()
    }
}

impl CommandPalette {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_LABEL));
        let subscriptions = [
            cx.observe_in(application, window, |palette, _, window, cx| {
                palette.follow(InWindow { window, cx });
            }),
            cx.observe(&search, |palette, _, cx| palette.refresh(cx)),
        ];
        Self {
            application: application.clone(),
            list: None,
            search,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            reveals_selection: false,
            announcement: Announcement::default(),
            _subscriptions: subscriptions,
        }
    }

    pub fn take_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.list.is_none() {
            ignore_enter_that_is_held(cx);
            self.clear_search(InWindow { window, cx });
            self.scroll.set_offset(point(px(0.0), px(0.0)));
            self.list = Some(PaletteList::opened(self.application.read(cx)));
        }
        self.refresh(cx);
        self.type_in_the_search(InWindow { window, cx });
    }

    fn clear_search(&self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
    }

    fn type_in_the_search(&self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let search = self.search.read(cx).focus_handle(cx);
        if !search.is_focused(window) {
            window.focus(&search, cx);
        }
    }

    fn follow(&mut self, place: InWindow<'_, '_, Self>) {
        if self.application.read(place.cx).open_list() != Some(OpenList::CommandPalette) {
            self.list = None;
            return;
        }
        self.refresh(place.cx);
        self.type_in_the_search(place);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(list) = &self.list else {
            return;
        };
        let typed_text = self.search.read(cx).value();
        let next = list.updated(self.application.read(cx), &typed_text);
        let has_moved = list.selected_index() != next.selected_index();
        self.reveals_selection |= has_moved || next.shows_other_rows_than(list);
        self.list = Some(next);
        self.announce(cx);
        cx.notify();
    }

    fn announce(&mut self, cx: &Context<Self>) {
        if let Some(text) = self.text_to_announce(cx) {
            self.announcement.say(text);
        }
    }

    fn text_to_announce(&self, cx: &Context<Self>) -> Option<String> {
        let list = self.list.as_ref()?;
        let filter = list.filter().label();
        if let Some(vacancy) = list.vacancy() {
            return Some(format!("{filter}, {}", vacancy.title()));
        }
        let style = PaletteStyle::of(self.application.read(cx));
        let row = list.selected_row()?;
        let name = self.drawing(&style, cx).accessible_name(&row.content);
        let position = list.selected_index() + 1;
        let count = list.rows().count();
        Some(format!("{filter}, {name}, {position} of {count}"))
    }

    pub fn press_key(&mut self, keys: &Keystroke, place: InWindow<'_, '_, Self>) -> bool {
        let InWindow { window, cx } = place;
        if keys.key == "tab" && steps_through_filters(keys.modifiers) {
            self.step_filter(keys.modifiers.shift, cx);
            return true;
        }
        if let Some(action) = self.shortcut_for_the_palette(keys, cx) {
            self.use_shortcut(action, cx);
            return true;
        }
        if keys.key == "enter" {
            self.press_enter(keys, InWindow { window, cx });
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

    fn shortcut_for_the_palette(
        &self,
        keys: &Keystroke,
        cx: &Context<Self>,
    ) -> Option<ShortcutAction> {
        let application = self.application.read(cx);
        let action = pressed_action(keys, application.shortcuts(), application.platform())?;
        let is_for_the_palette = matches!(
            action,
            ShortcutAction::SplitRight
                | ShortcutAction::SplitDown
                | ShortcutAction::ProjectCommands
                | ShortcutAction::AgentOverview
                | ShortcutAction::CommandPalette
        );
        is_for_the_palette.then_some(action)
    }

    fn use_shortcut(&self, action: ShortcutAction, cx: &mut Context<Self>) {
        if let Some(choice) = Choice::of_shortcut(action) {
            self.choose_command(choice, cx);
            return;
        }
        self.application.update(cx, |application, cx| match action {
            ShortcutAction::ProjectCommands => application.switch_project_commands(cx),
            ShortcutAction::AgentOverview => application.switch_agent_overview(cx),
            _ => application.switch_command_palette(cx),
        });
    }

    fn press_enter(&self, keys: &Keystroke, place: InWindow<'_, '_, Self>) {
        ignore_this_enter_until_released(place.cx);
        let platform = self.application.read(place.cx).platform();
        if let Some(choice) = Choice::of_enter(keys, platform) {
            self.choose(choice, place);
        }
    }

    fn press_escape(&self, place: InWindow<'_, '_, Self>) {
        let has_text = !self.search.read(place.cx).value().is_empty();
        if has_text {
            self.clear_search(place);
            return;
        }
        self.application.update(place.cx, Application::close_list);
    }

    fn step_filter(&self, backwards: bool, cx: &mut Context<Self>) {
        let Some(list) = &self.list else {
            return;
        };
        let next = match backwards {
            true => list.filter().previous(),
            false => list.filter().next(),
        };
        self.choose_filter(next, cx);
    }

    fn choose_filter(&self, filter: PaletteFilter, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.choose_palette_filter(filter, cx);
        });
    }

    fn move_selection(&mut self, movement: Movement, cx: &mut Context<Self>) {
        if let Some(list) = &mut self.list {
            list.move_selection(movement);
        }
        self.reveals_selection = true;
        self.announce(cx);
        cx.notify();
    }

    fn click_row(&mut self, index: usize, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if let Some(list) = &mut self.list {
            list.select(index);
        }
        self.announce(cx);
        cx.notify();
        self.type_in_the_search(InWindow { window, cx });
        let only_selects = matches!(self.selected_content(), Some(RowContent::ProjectCommand(_)));
        if !only_selects {
            self.choose(Choice::Usual, InWindow { window, cx });
        }
    }

    fn selected_content(&self) -> Option<&RowContent> {
        let row = self.list.as_ref()?.selected_row()?;
        Some(&row.content)
    }

    fn choose(&self, choice: Choice, place: InWindow<'_, '_, Self>) {
        let Some(content) = self.selected_content() else {
            return;
        };
        let is_for_a_new_pane = choice != Choice::Usual;
        match content {
            RowContent::ProjectCommand(_) => self.choose_command(choice, place.cx),
            _ if is_for_a_new_pane => {}
            RowContent::Agent(row) => self.go_to_pane(row.pane, place.cx),
            RowContent::Pane(row) => self.go_to_pane(row.pane, place.cx),
            RowContent::Action(row) => self.choose_action(row.action, place),
            RowContent::PaletteOnly(row) => self.run_palette_only_action(&row.action, place.cx),
        }
    }

    fn go_to_pane(&self, pane: PaneId, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.go_to_palette_pane(pane, cx);
        });
    }

    fn choose_action(&self, action: ShortcutAction, place: InWindow<'_, '_, Self>) {
        if let Some(filter) = PaletteFilter::shown_by(action) {
            self.browse(filter, place);
            return;
        }
        self.run_action(action, place.cx);
    }

    fn run_action(&self, action: ShortcutAction, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.run_palette_action(action, cx);
        });
    }

    fn run_palette_only_action(&self, action: &PaletteOnlyAction, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.run_palette_only_action(action, cx);
        });
    }

    fn browse(&self, filter: PaletteFilter, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        self.clear_search(InWindow { window, cx });
        self.choose_filter(filter, cx);
    }

    fn choose_command(&self, choice: Choice, cx: &mut Context<Self>) {
        let has_closed = self
            .application
            .update(cx, Application::closes_without_its_pane);
        if has_closed {
            return;
        }
        let Some(RowContent::ProjectCommand(command)) = self.selected_content() else {
            return;
        };
        let chosen = ChosenCommand { command, choice };
        if !self.allows(&chosen, cx) {
            return;
        }
        self.application
            .update(cx, |application, cx| use_command(application, &chosen, cx));
    }

    fn allows(&self, chosen: &ChosenCommand<'_>, cx: &Context<Self>) -> bool {
        let application = self.application.read(cx);
        let availability = application
            .pane_below_the_palette()
            .map(|pane| command_availability(application, pane, chosen.command));
        availability.is_some_and(|availability| availability.allows(chosen.choice))
    }
}

fn steps_through_filters(held: Modifiers) -> bool {
    let without_shift = Modifiers {
        shift: false,
        ..held
    };
    !without_shift.modified()
}

struct ChosenCommand<'chosen> {
    command: &'chosen ProjectCommand,
    choice: Choice,
}

fn use_command(
    application: &mut Application,
    chosen: &ChosenCommand<'_>,
    cx: &mut Context<Application>,
) {
    let command = chosen.command;
    let Some(spot) = chosen.choice.spot_of_a_new_pane() else {
        application.insert_project_command(command, cx);
        return;
    };
    application.launch_project_command(WantedProjectLaunch { command, spot }, cx);
}
