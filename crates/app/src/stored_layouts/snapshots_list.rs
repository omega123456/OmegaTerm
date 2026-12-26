use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    ParentElement as _, Render, ScrollHandle, Stateful, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};
use omegaterm_engine::contract::stored_layouts::{
    MOST_DAILY_SNAPSHOTS, MOST_MANUAL_SNAPSHOTS, Snapshot, WayBack,
};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::bringing_layouts::WantedLayout;
use crate::application::naming_layouts::LayoutSource;
use crate::application::open_list::OpenList;
use crate::application::state::Application;
use crate::settings_panel::controls::{UnderlinedName, underlined_button};
use crate::window::controls::{main_button, text_button};
use crate::window::floating_list::{LIST_WIDTH, ListFrame, ListSide, scrolling_rows};

use super::clicking::when_clicked;
use super::entry_row::{
    EntryLook, EntryTabs, SIDE_PADDING, actions_line, counts_text, entry_button, entry_frame,
    nothing_yet, quiet_line, same_as_now, tab_lines,
};
use super::moment_texts::way_back_text;
use super::open_entry::{EntryToOpen, OpenEntry, ShowsEntries};

const HEADING_TOP: f32 = 12.0;
const SMALL_PADDING: f32 = 4.0;
const CORNER: f32 = 6.0;
const NO_MANUAL_SNAPSHOTS: &str =
    "Choose Take snapshot before you try something. omegaTerm keeps the last 5.";
const NO_DAILY_SNAPSHOTS: &str =
    "None yet. omegaTerm takes one each day you change something, and keeps the last 10.";

struct Section<'list> {
    title: &'static str,
    most: usize,
    snapshots: &'list [Snapshot],
    when_empty: &'static str,
}

pub struct SnapshotsList {
    application: Entity<Application>,
    open: Option<OpenEntry>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _application_changed: Subscription,
}

impl Focusable for SnapshotsList {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ShowsEntries for SnapshotsList {
    fn open_entry(&mut self) -> &mut Option<OpenEntry> {
        &mut self.open
    }
}

impl SnapshotsList {
    pub fn new(application: &Entity<Application>, cx: &mut Context<Self>) -> Self {
        Self {
            application: application.clone(),
            open: None,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _application_changed: cx.observe(application, Self::follow),
        }
    }

    fn follow(&mut self, application: Entity<Application>, cx: &mut Context<Self>) {
        if application.read(cx).open_list() != Some(OpenList::Snapshots) {
            self.close_entry();
        }
        cx.notify();
    }

    fn frame(&self) -> ListFrame {
        let application = self.application.clone();
        ListFrame {
            id: "snapshots-list",
            name: "Snapshots",
            side: ListSide::Right,
            width: LIST_WIDTH,
            focus: self.focus.clone(),
            close: Rc::new(move |cx| application.update(cx, Application::close_list)),
            close_focus: None,
        }
    }

    fn take_button(&self, colours: &WindowColours) -> Stateful<Div> {
        let name = UnderlinedName {
            id: "take-snapshot",
            label: "Take snapshot",
        };
        underlined_button(name, colours)
            .on_click(when_clicked(&self.application, Application::take_snapshot))
    }

    fn way_back(&self, way_back: &WayBack, colours: &WindowColours) -> AnyElement {
        let text = way_back_text(&way_back.replacement);
        let go_back = text_button("go-back", "Go back", colours)
            .on_click(self.on_click_bring(WantedLayout::Earlier(way_back.layout.clone())));
        div()
            .flex()
            .items_center()
            .gap(sized(SIDE_PADDING))
            .mt(sized(SIDE_PADDING))
            .p(sized(SIDE_PADDING))
            .rounded(sized(CORNER))
            .bg(colours.strip)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .min_w_0()
                    .child(div().truncate().child(text))
                    .child(quiet_line(counts_text(&way_back.layout), colours)),
            )
            .child(go_back)
            .into_any_element()
    }

    fn section(&self, section: &Section<'_>, cx: &Context<Self>) -> Div {
        let colours = *self.application.read(cx).appearance().colours();
        let heading = div()
            .flex()
            .justify_between()
            .px(sized(SMALL_PADDING))
            .pt(sized(HEADING_TOP))
            .pb(sized(SMALL_PADDING))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(section.title))
            .child(
                div()
                    .text_color(colours.quiet)
                    .child(format!("Last {}", section.most)),
            );
        let rows = section
            .snapshots
            .iter()
            .map(|snapshot| self.row(snapshot, cx));
        let is_empty = section.snapshots.is_empty();
        div().child(heading).children(rows).when(is_empty, |part| {
            part.child(nothing_yet(section.when_empty, &colours))
        })
    }

    fn row(&self, snapshot: &Snapshot, cx: &Context<Self>) -> AnyElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let open = self.open.as_ref().filter(|open| open.id == snapshot.id);
        let look = EntryLook {
            id: &snapshot.id,
            name: application.name_of_snapshot(snapshot).into(),
            note: counts_text(&snapshot.layout).into(),
            layout: &snapshot.layout,
            is_open: open.is_some(),
        };
        let opened = EntryToOpen {
            id: snapshot.id.clone(),
            layout: snapshot.layout.clone(),
        };
        let button = entry_button(&look, &colours).on_click(cx.listener(move |list, _, _, cx| {
            list.switch_entry(&opened, cx);
        }));
        entry_frame(open.is_some(), &colours)
            .child(button)
            .when_some(open, |frame, open| {
                let tabs = EntryTabs {
                    layout: &snapshot.layout,
                    open,
                    home: application.home(),
                };
                frame
                    .children(tab_lines(&tabs, &colours))
                    .child(actions_line(self.actions(snapshot, cx)))
            })
            .into_any_element()
    }

    fn actions(&self, snapshot: &Snapshot, cx: &App) -> Vec<AnyElement> {
        let application = self.application.read(cx);
        let colours = application.appearance().colours();
        let name = application.name_of_snapshot(snapshot);
        let restore = match application.is_same_as_now(&snapshot.layout) {
            true => same_as_now(colours),
            false => main_button("restore-snapshot", "Restore", colours)
                .aria_label(format!("Restore {name}"))
                .on_click(self.on_click_bring(WantedLayout::Snapshot(snapshot.id.clone())))
                .into_any_element(),
        };
        let source = LayoutSource::Snapshot(snapshot.id.clone());
        let save = when_clicked(&self.application, move |application, cx| {
            application.ask_for_layout_name(source.clone(), cx);
        });
        let keep = text_button("keep-snapshot", "Save as layout", colours)
            .aria_label(format!("Save {name} as layout"))
            .on_click(save);
        vec![restore, keep.into_any_element()]
    }

    fn on_click_bring(
        &self,
        wanted: WantedLayout,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        when_clicked(&self.application, move |application, cx| {
            application.bring_layout_when_agreed(wanted.clone(), cx);
        })
    }
}

impl Render for SnapshotsList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let snapshots = application.stored_layouts().snapshots().clone();
        let manual = Section {
            title: "Taken by you",
            most: MOST_MANUAL_SNAPSHOTS,
            snapshots: &snapshots.manual,
            when_empty: NO_MANUAL_SNAPSHOTS,
        };
        let daily = Section {
            title: "Daily",
            most: MOST_DAILY_SNAPSHOTS,
            snapshots: &snapshots.daily,
            when_empty: NO_DAILY_SNAPSHOTS,
        };
        let way_back = snapshots
            .way_back
            .as_ref()
            .map(|way_back| self.way_back(way_back, &colours));
        let rows = scrolling_rows("snapshots", &self.scroll)
            .px(sized(SIDE_PADDING))
            .children(way_back)
            .child(self.section(&manual, cx))
            .child(self.section(&daily, cx));
        let frame = self.frame();
        let parts = vec![
            frame.header(self.take_button(&colours), &colours),
            rows.into_any_element(),
        ];
        frame.around(parts, &colours)
    }
}
