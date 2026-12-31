use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context as _;
use futures::channel::mpsc::UnboundedSender;
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Task, Window, WindowBounds, WindowHandle, WindowOptions, canvas,
    div, px, size,
};
use gpui_component::Root;
use omegaterm_app::alerts::this_computer::ThisComputer;
use omegaterm_app::application::events::{ApplicationEvent, ReceivedPaneEvent};
use omegaterm_app::application::starting::open_application;
use omegaterm_app::application::state::Application;
use omegaterm_app::main_window::MainWindow;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::snapshot::PaneSnapshot;
use omegaterm_engine::engine::EnginePlaces;
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::workspace::panes::PanePlacement;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};
use omegaterm_engine::workspace::state::WorkspaceStep;
use omegaterm_engine::workspace::tab_room::{CellSpan, TabRoom};

use crate::{wanted_app_zoom, wanted_saved_lines};

const LARGE_ROOM: TabRoom = TabRoom {
    whole_tab: CellSpan {
        columns: 200.0,
        rows: 60.0,
    },
    lost_in_each_pane: CellSpan {
        columns: 0.0,
        rows: 0.0,
    },
};
const WORDS_PER_LINE: usize = 8;
const COLOUR_COUNT: usize = 6;
const FIRST_COLOUR_CODE: usize = 31;
const TEXT_FILE: &str = "coloured.txt";
const STATE_AFTER_THE_FIRST_START: &str = "tips_shown = true\n";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandLineCursor {
    pub row: usize,
    pub column: usize,
    pub columns_in_row: usize,
}

impl CommandLineCursor {
    pub const fn moved_by(self, columns: usize) -> Self {
        let from_start_of_row = self.column + columns;
        Self {
            row: self.row + from_start_of_row / self.columns_in_row,
            column: from_start_of_row % self.columns_in_row,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DrawnFrame {
    pub snapshot_arrived: Instant,
    pub began: Instant,
    pub finished: Instant,
    pub cursor: Option<CommandLineCursor>,
    pub lines_below: usize,
    pub is_at_top: bool,
    pub are_all_panes_full: bool,
}

impl DrawnFrame {
    pub const fn is_ready(&self) -> bool {
        self.are_all_panes_full && self.cursor.is_some()
    }
}

struct MeasuredParts {
    application: Entity<Application>,
    panes: Vec<PaneId>,
    content: Entity<MainWindow>,
    frames: UnboundedSender<DrawnFrame>,
}

struct MeasuredWindow {
    parts: MeasuredParts,
    snapshot_arrived: Instant,
    _events: Subscription,
}

pub fn open_window(
    home: &Path,
    frames: UnboundedSender<DrawnFrame>,
    cx: &mut App,
) -> anyhow::Result<Task<anyhow::Result<WindowHandle<Root>>>> {
    fs::write(home.join(TEXT_FILE), coloured_text()?)?;
    let bundled = BundledFolders::of_current_program().context("no bundled programs")?;
    let folders = PersonalFolders::in_home(home);
    folders.create()?;
    let settings = format!(
        "app_zoom = {}\n[terminal]\nscrollback_lines = {}\n",
        wanted_app_zoom(),
        wanted_saved_lines()
    );
    fs::write(folders.settings_file(), settings)?;
    fs::write(folders.state_file(), STATE_AFTER_THE_FIRST_START)?;
    let places = EnginePlaces {
        folders,
        bundled,
        rule_publisher: None,
    };
    let application = open_application(places, Rc::new(ThisComputer::default()), cx)?;
    let panes = application.update(cx, open_four_panes);
    let bounds = Bounds::centered(None, size(px(1200.0), px(760.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        inactive_frame_interval: None,
        ..WindowOptions::default()
    };
    Ok(cx.open_window(options, |window, cx| {
        let main_window = cx.new(|cx| MainWindow::new(&application, window, cx));
        let parts = MeasuredParts {
            application,
            panes,
            content: main_window,
            frames,
        };
        let content = cx.new(|cx| MeasuredWindow::new(parts, cx));
        cx.new(|cx| Root::new(content, window, cx))
    }))
}

fn open_four_panes(application: &mut Application, cx: &mut Context<Application>) -> Vec<PaneId> {
    let tab = application
        .workspace()
        .open_tab(application.workspace().default_shell(), None);
    let top_left = show_text_in(application, tab, cx);
    let top_right = split(application, beside(top_left, Edge::Right), cx);
    let bottom_left = split(application, beside(top_left, Edge::Bottom), cx);
    let bottom_right = split(application, beside(top_right, Edge::Bottom), cx);
    application.focus_pane(top_left, cx);
    vec![top_left, top_right, bottom_left, bottom_right]
}

fn split(
    application: &mut Application,
    neighbour: Neighbour,
    cx: &mut Context<Application>,
) -> PaneId {
    let placement = PanePlacement {
        neighbour,
        room: LARGE_ROOM,
    };
    let step = application.workspace().split_pane(placement).unwrap();
    show_text_in(application, step, cx)
}

const fn beside(pane: PaneId, edge: Edge) -> Neighbour {
    Neighbour { pane, edge }
}

fn show_text_in(
    application: &mut Application,
    mut step: WorkspaceStep,
    cx: &mut Context<Application>,
) -> PaneId {
    let launch = &mut step.panes_to_start[0];
    launch.first_command = Some(command_that_shows_the_text());
    let pane = launch.pane;
    application.take_step(step, cx);
    pane
}

fn command_that_shows_the_text() -> String {
    match Platform::current() {
        Platform::Mac => format!("cat {TEXT_FILE}"),
        Platform::Windows => format!("type {TEXT_FILE}"),
    }
}

fn coloured_text() -> Result<String, std::fmt::Error> {
    let mut text = String::new();
    for line in 0..wanted_saved_lines() {
        write!(text, "{line:>6}")?;
        for word in 0..WORDS_PER_LINE {
            let colour = FIRST_COLOUR_CODE + (line + word) % COLOUR_COUNT;
            write!(text, " \x1b[{colour}mword{word}-{line}\x1b[0m")?;
        }
        text.push('\n');
    }
    Ok(text)
}

impl MeasuredWindow {
    fn new(parts: MeasuredParts, cx: &mut Context<Self>) -> Self {
        let events = cx.subscribe(&parts.application, |window, _, event, _| window.note(event));
        Self {
            parts,
            snapshot_arrived: Instant::now(),
            _events: events,
        }
    }

    fn note(&mut self, event: &ApplicationEvent) {
        let ApplicationEvent::PaneChanged(ReceivedPaneEvent {
            pane,
            event: PaneEvent::ScreenChanged(_),
        }) = event
        else {
            return;
        };
        if self.parts.panes[0] == *pane {
            self.snapshot_arrived = Instant::now();
        }
    }

    fn frame_that_began(&self, began: Instant, cx: &App) -> DrawnFrame {
        let application = self.parts.application.read(cx);
        let screens: Vec<&Arc<PaneSnapshot>> = self
            .parts
            .panes
            .iter()
            .filter_map(|pane| application.pane(*pane)?.screen())
            .collect();
        let are_all_panes_full = screens.len() == self.parts.panes.len()
            && screens
                .iter()
                .all(|screen| screen.scroll.total_lines >= wanted_saved_lines());
        let first = screens.first();
        DrawnFrame {
            snapshot_arrived: self.snapshot_arrived,
            began,
            finished: Instant::now(),
            cursor: first.and_then(|screen| command_line_cursor(screen)),
            lines_below: first.map_or(0, |screen| screen.scroll.lines_below),
            is_at_top: first.is_some_and(|screen| {
                let visible = usize::from(screen.size.rows);
                screen.scroll.lines_below + visible == screen.scroll.total_lines
            }),
            are_all_panes_full,
        }
    }
}

fn command_line_cursor(snapshot: &PaneSnapshot) -> Option<CommandLineCursor> {
    let cursor = snapshot.command_line.as_ref()?.cursor?;
    Some(CommandLineCursor {
        row: cursor.visible_row,
        column: cursor.column,
        columns_in_row: snapshot.size.columns.into(),
    })
}

impl Render for MeasuredWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let began = Instant::now();
        let view = cx.entity();
        let last_drawn_part = canvas(
            |_, _, _| {},
            move |_, (), _window, cx| {
                let measured = view.read(cx);
                let frame = measured.frame_that_began(began, cx);
                let _ = measured.parts.frames.unbounded_send(frame);
            },
        );
        div()
            .size_full()
            .child(self.parts.content.clone())
            .child(last_drawn_part.absolute().size_full())
    }
}
