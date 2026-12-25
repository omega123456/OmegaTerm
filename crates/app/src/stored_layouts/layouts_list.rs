use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Render, ScrollHandle, Stateful, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};
use gpui_component::Sizable as _;
use gpui_component::input::{Input, InputState};
use omegaterm_engine::contract::stored_layouts::{SavedLayout, StoredLayoutId};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::bringing_layouts::WantedLayout;
use crate::application::naming_layouts::LayoutSource;
use crate::application::open_list::OpenList;
use crate::application::state::Application;
use crate::application::stored_layouts::LayoutUse;
use crate::settings_panel::controls::{UnderlinedName, underlined_button};
use crate::window::controls::{main_button, text_button};
use crate::window::floating_list::{ListFrame, ListSide, scrolling_rows};
use crate::window::in_window::InWindow;

use super::clicking::when_clicked;
use super::entry_row::{
    EntryLook, EntryTabs, SIDE_PADDING, actions_line, counts_text, entry_button, entry_frame,
    nothing_yet, same_as_now, tab_lines,
};
use super::open_entry::{EntryToOpen, OpenEntry, ShowsEntries};
use super::renaming::RenamedLayout;

const FEWEST_LAYOUTS_WITH_A_FILTER: usize = 9;
const FILTER_HEIGHT: f32 = 28.0;
const TEXT_SIZE: f32 = 13.0;
const CORNER: f32 = 6.0;
const NO_LAYOUTS: &str = "No layouts yet. Arrange your tabs and splits, then choose Save layout. It stays until you delete it.";
const NOTHING_FOUND: &str = "No layout has this name.";

pub struct LayoutsList {
    pub(super) application: Entity<Application>,
    pub(super) renamed: Option<RenamedLayout>,
    pub(super) focus: FocusHandle,
    open: Option<OpenEntry>,
    filter: Entity<InputState>,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 2],
}

impl Focusable for LayoutsList {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ShowsEntries for LayoutsList {
    fn open_entry(&mut self) -> &mut Option<OpenEntry> {
        &mut self.open
    }
}

impl LayoutsList {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter layouts"));
        let subscriptions = [
            cx.observe(application, Self::follow),
            cx.observe(&filter, |_, _, cx| cx.notify()),
        ];
        Self {
            application: application.clone(),
            renamed: None,
            focus: cx.focus_handle(),
            open: None,
            filter,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    fn follow(&mut self, application: Entity<Application>, cx: &mut Context<Self>) {
        if application.read(cx).open_list() != Some(OpenList::Layouts) {
            self.renamed = None;
            self.close_entry();
        }
        cx.notify();
    }

    pub(super) fn colours(&self, cx: &App) -> WindowColours {
        *self.application.read(cx).appearance().colours()
    }

    fn frame(&self) -> ListFrame {
        let application = self.application.clone();
        ListFrame {
            id: "layouts-list",
            name: "Layouts",
            side: ListSide::Left,
            focus: self.focus.clone(),
            close: Rc::new(move |cx| application.update(cx, Application::close_list)),
        }
    }

    fn save_button(&self, colours: &WindowColours) -> Stateful<Div> {
        let name = UnderlinedName {
            id: "save-layout",
            label: "Save layout",
        };
        let save = when_clicked(&self.application, |application, cx| {
            application.ask_for_layout_name(LayoutSource::OpenTabs, cx);
        });
        underlined_button(name, colours).on_click(save)
    }

    fn filter_field(&self, colours: &WindowColours, cx: &App) -> Option<AnyElement> {
        let count = self.application.read(cx).stored_layouts().layouts().len();
        let field = div()
            .mx(sized(SIDE_PADDING))
            .mt(sized(SIDE_PADDING))
            .h(sized(FILTER_HEIGHT))
            .flex_none()
            .rounded(sized(CORNER))
            .border_1()
            .border_color(colours.line)
            .child(
                Input::new(&self.filter)
                    .aria_label("Filter layouts")
                    .appearance(false)
                    .h_full()
                    .px(sized(SIDE_PADDING))
                    .small()
                    .text_size(sized(TEXT_SIZE)),
            );
        (count >= FEWEST_LAYOUTS_WITH_A_FILTER).then(|| field.into_any_element())
    }

    fn shown_layouts(&self, cx: &App) -> Vec<SavedLayout> {
        let layouts = self.application.read(cx).stored_layouts().layouts();
        if layouts.len() < FEWEST_LAYOUTS_WITH_A_FILTER {
            return layouts.to_vec();
        }
        let wanted = self.filter.read(cx).value().trim().to_lowercase();
        layouts
            .iter()
            .filter(|layout| layout.name.to_lowercase().contains(&wanted))
            .cloned()
            .collect()
    }

    fn rows(&self, colours: &WindowColours, cx: &Context<Self>) -> Vec<AnyElement> {
        let layouts = self.shown_layouts(cx);
        if !layouts.is_empty() {
            return layouts.iter().map(|layout| self.row(layout, cx)).collect();
        }
        let has_layouts = !self
            .application
            .read(cx)
            .stored_layouts()
            .layouts()
            .is_empty();
        let text = match has_layouts {
            true => NOTHING_FOUND,
            false => NO_LAYOUTS,
        };
        vec![nothing_yet(text, colours)]
    }

    fn row(&self, layout: &SavedLayout, cx: &Context<Self>) -> AnyElement {
        if let Some(renaming) = self.renaming_row(layout, cx) {
            return renaming;
        }
        let colours = self.colours(cx);
        let open = self.open.as_ref().filter(|open| open.id == layout.id);
        let look = EntryLook {
            id: &layout.id,
            name: layout.name.clone().into(),
            note: note_of(layout, self.application.read(cx)).into(),
            layout: &layout.layout,
            is_open: open.is_some(),
        };
        let opened = EntryToOpen {
            id: layout.id.clone(),
            layout: layout.layout.clone(),
        };
        let button = entry_button(&look, &colours).on_click(cx.listener(move |list, _, _, cx| {
            list.switch_entry(&opened, cx);
        }));
        entry_frame(open.is_some(), &colours)
            .child(button)
            .when_some(open, |frame, open| {
                let tabs = EntryTabs {
                    layout: &layout.layout,
                    open,
                    home: self.application.read(cx).home(),
                };
                frame
                    .children(tab_lines(&tabs, &colours))
                    .child(actions_line(self.actions(layout, cx)))
            })
            .into_any_element()
    }

    fn actions(&self, layout: &SavedLayout, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut actions = self.actions_to_bring(layout, cx);
        actions.push(self.name_actions(layout, cx));
        actions
    }

    fn actions_to_bring(&self, layout: &SavedLayout, cx: &App) -> Vec<AnyElement> {
        let colours = self.colours(cx);
        let application = self.application.read(cx);
        if application.is_same_as_now(&layout.layout) {
            return vec![same_as_now(&colours)];
        }
        match application.use_of_layout(layout) {
            LayoutUse::NotInUse => self.actions_to_load(layout, &colours),
            LayoutUse::InUse | LayoutUse::InUseAndChanged => {
                self.actions_while_in_use(layout, &colours)
            }
        }
    }

    fn actions_to_load(&self, layout: &SavedLayout, colours: &WindowColours) -> Vec<AnyElement> {
        let load = main_button("load-layout", "Load", colours)
            .aria_label(format!("Load {}", layout.name))
            .on_click(self.on_click(layout, bring));
        let add = text_button("add-layout-tabs", "Add tabs", colours)
            .aria_label(format!("Add tabs of {}", layout.name))
            .on_click(self.on_click(layout, Application::add_tabs_of_layout));
        vec![load.into_any_element(), add.into_any_element()]
    }

    fn actions_while_in_use(
        &self,
        layout: &SavedLayout,
        colours: &WindowColours,
    ) -> Vec<AnyElement> {
        let save = main_button("save-layout-changes", "Save changes", colours)
            .aria_label(format!("Save changes to {}", layout.name))
            .on_click(self.on_click(layout, Application::save_changes_to_layout));
        let reload = text_button("reload-layout", "Reload", colours)
            .aria_label(format!("Reload {}", layout.name))
            .on_click(self.on_click(layout, bring));
        vec![save.into_any_element(), reload.into_any_element()]
    }

    fn name_actions(&self, layout: &SavedLayout, cx: &Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let rename = UnderlinedName {
            id: "rename-layout",
            label: "Rename",
        };
        let delete = UnderlinedName {
            id: "delete-layout",
            label: "Delete",
        };
        let renamed = layout.clone();
        div()
            .flex()
            .ml_auto()
            .child(
                underlined_button(rename, &colours)
                    .aria_label(format!("Rename {}", layout.name))
                    .on_click(cx.listener(move |list, _, window, cx| {
                        list.start_renaming(&renamed, InWindow { window, cx });
                    })),
            )
            .child(
                underlined_button(delete, &colours)
                    .aria_label(format!("Delete {}", layout.name))
                    .on_click(self.on_click(layout, Application::delete_layout_when_agreed)),
            )
            .into_any_element()
    }

    fn on_click(
        &self,
        layout: &SavedLayout,
        action: fn(&mut Application, &StoredLayoutId, &mut Context<Application>),
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let id = layout.id.clone();
        when_clicked(&self.application, move |application, cx| {
            action(application, &id, cx);
        })
    }
}

fn bring(application: &mut Application, id: &StoredLayoutId, cx: &mut Context<Application>) {
    application.bring_layout_when_agreed(WantedLayout::Saved(id.clone()), cx);
}

fn note_of(layout: &SavedLayout, application: &Application) -> String {
    let counts = counts_text(&layout.layout);
    match application.use_of_layout(layout) {
        LayoutUse::NotInUse => counts,
        LayoutUse::InUse => format!("{counts} · In use"),
        LayoutUse::InUseAndChanged => format!("{counts} · In use, changed"),
    }
}

impl Render for LayoutsList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = self.colours(cx);
        let frame = self.frame();
        let rows = scrolling_rows("saved-layouts", &self.scroll)
            .px(sized(SIDE_PADDING))
            .pt(sized(SIDE_PADDING))
            .children(self.rows(&colours, cx));
        let parts = [frame.header(self.save_button(&colours), &colours)]
            .into_iter()
            .chain(self.filter_field(&colours, cx))
            .chain([rows.into_any_element()])
            .collect();
        frame.around(parts, &colours)
    }
}
