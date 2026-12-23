use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::Instant;

use futures::channel::mpsc::UnboundedSender;
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, Focusable as _, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Task, Window, WindowBounds, WindowHandle, WindowOptions,
    canvas, div, px, size,
};
use gpui_component::Root;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::snapshot::PaneSnapshot;
use omegaterm_engine::folders::PersonalFolders;

use crate::live_panes::{LivePanes, LivePanesSetup};

const PANE_COUNT: usize = 4;
const LINE_COUNT: usize = 10_000;
const WORDS_PER_LINE: usize = 8;
const COLOUR_COUNT: usize = 6;
const FIRST_COLOUR_CODE: usize = 31;
const TEXT_FILE: &str = "coloured.txt";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandLineCursor {
    pub row: usize,
    pub column: usize,
}

impl CommandLineCursor {
    pub const fn moved_by(self, columns: usize) -> Self {
        Self {
            column: self.column + columns,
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
    pub are_all_panes_full: bool,
}

impl DrawnFrame {
    pub const fn is_ready(&self) -> bool {
        self.are_all_panes_full && self.cursor.is_some()
    }
}

pub struct MeasuredWindow {
    live_panes: Entity<LivePanes>,
    snapshot_arrived: Instant,
    frames: UnboundedSender<DrawnFrame>,
    _events: Subscription,
}

pub fn open_window(
    home: &Path,
    frames: UnboundedSender<DrawnFrame>,
    cx: &mut App,
) -> anyhow::Result<Task<anyhow::Result<WindowHandle<Root>>>> {
    fs::write(home.join(TEXT_FILE), coloured_text()?)?;
    let live_panes = LivePanes::open(
        LivePanesSetup {
            personal: PersonalFolders::in_home(home),
            settings: Settings::default(),
            shell: ShellId::system_default(Platform::current()),
            folder: home.into(),
            first_command: Some(command_that_shows_the_text()),
        },
        cx,
    )?;
    let bounds = Bounds::centered(None, size(px(1200.0), px(760.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        inactive_frame_interval: None,
        ..WindowOptions::default()
    };
    Ok(cx.open_window(options, |window, cx| {
        let content = cx.new(|cx| MeasuredWindow::new(live_panes, frames, cx));
        content.update(cx, |content, cx| content.add_panes(window, cx));
        cx.new(|cx| Root::new(content, window, cx))
    }))
}

fn command_that_shows_the_text() -> String {
    match Platform::current() {
        Platform::Mac => format!("cat {TEXT_FILE}"),
        Platform::Windows => format!("type {TEXT_FILE}"),
    }
}

fn coloured_text() -> Result<String, std::fmt::Error> {
    let mut text = String::new();
    for line in 0..LINE_COUNT {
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
    fn new(
        live_panes: Entity<LivePanes>,
        frames: UnboundedSender<DrawnFrame>,
        cx: &mut Context<Self>,
    ) -> Self {
        let events = cx.subscribe(&live_panes, |view, _, event, cx| view.note(event, cx));
        Self {
            live_panes,
            snapshot_arrived: Instant::now(),
            frames,
            _events: events,
        }
    }

    fn add_panes(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.live_panes.update(cx, |live_panes, cx| {
            (0..PANE_COUNT).for_each(|_| live_panes.add_pane(window, cx));
        });
        let first_pane = self.live_panes.read(cx).panes[0].view.clone();
        first_pane.read(cx).focus_handle(cx).focus(window, cx);
    }

    fn note(&mut self, event: &Event, cx: &Context<Self>) {
        let Event::Pane {
            pane,
            event: PaneEvent::ScreenChanged(_),
        } = event
        else {
            return;
        };
        if self.live_panes.read(cx).panes[0].id == *pane {
            self.snapshot_arrived = Instant::now();
        }
    }

    fn frame_that_began(&self, began: Instant, cx: &App) -> DrawnFrame {
        let panes = &self.live_panes.read(cx).panes;
        let first = panes[0].view.read(cx).snapshot();
        DrawnFrame {
            snapshot_arrived: self.snapshot_arrived,
            began,
            finished: Instant::now(),
            cursor: command_line_cursor(first),
            lines_below: first.scroll.lines_below,
            are_all_panes_full: panes
                .iter()
                .all(|pane| pane.view.read(cx).snapshot().scroll.total_lines >= LINE_COUNT),
        }
    }
}

fn command_line_cursor(snapshot: &PaneSnapshot) -> Option<CommandLineCursor> {
    let cursor = snapshot.command_line.as_ref()?.cursor?;
    Some(CommandLineCursor {
        row: cursor.visible_row,
        column: cursor.column,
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
                let _ = measured.frames.unbounded_send(frame);
            },
        );
        div()
            .size_full()
            .child(self.live_panes.clone())
            .child(last_drawn_part.absolute().size_full())
    }
}
