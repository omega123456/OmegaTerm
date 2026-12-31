use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use anyhow::Context as _;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, relative,
};
use omegaterm_app::terminal_pane::messages::{MatchKeys, PaneLook, PaneSetup};
use omegaterm_app::terminal_pane::pane::TerminalPane;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::KeyboardLayout;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::engine::{Engine, EngineSetup};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::settings::themes::palette_with_changes;

const HALF: f32 = 0.5;

pub struct LivePanesSetup {
    pub personal: PersonalFolders,
    pub settings: Settings,
    pub shell: ShellId,
    pub folder: PathBuf,
    pub first_command: Option<String>,
}

pub struct LivePane {
    pub id: PaneId,
    pub view: Entity<TerminalPane>,
}

pub struct LivePanes {
    pub panes: Vec<LivePane>,
    engine: Arc<Engine>,
    look: PaneLook,
    shell: ShellId,
    folder: PathBuf,
    first_command: Option<String>,
}

impl EventEmitter<Event> for LivePanes {}

impl LivePanes {
    pub fn open(setup: LivePanesSetup, cx: &mut App) -> anyhow::Result<Entity<Self>> {
        let bundled = BundledFolders::of_current_program().context("no bundled programs")?;
        let (sender, events) = unbounded();
        let palette = palette_with_changes(setup.settings.look.theme, [&setup.settings.colors]);
        let engine = Engine::start(EngineSetup {
            folders: setup.personal,
            bundled,
            settings: setup.settings.clone(),
            send_event: Arc::new(move |event| {
                let _ = sender.unbounded_send(event);
            }),
        })?;
        tell_keyboard_layout(&engine, cx);
        let live_panes = cx.new(|cx| {
            forward_events(events, cx);
            Self {
                panes: Vec::new(),
                engine: Arc::new(engine),
                look: PaneLook {
                    settings: Arc::new(setup.settings),
                    palette: Arc::new(palette),
                    match_keys: MatchKeys::default(),
                    scroll_to_bottom_keys: None,
                },
                shell: setup.shell,
                folder: setup.folder,
                first_command: setup.first_command,
            }
        });
        Ok(live_panes)
    }

    pub fn add_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = PaneId::unique();
        self.engine.request(Request::OpenPane {
            launch: PaneLaunch {
                pane: id,
                shell: self.shell.clone(),
                folder: self.folder.clone(),
                first_command: self.first_command.clone(),
                resumed_agent: None,
                is_agent_wanted_now: false,
            },
            size: PaneSize::default(),
        });
        let engine = Arc::clone(&self.engine);
        let setup = PaneSetup {
            look: self.look.clone(),
            command_line: self.shell.command_line(),
            send_request: Rc::new(move |request| {
                engine.request(Request::Pane { pane: id, request });
            }),
        };
        let view = cx.new(|cx| TerminalPane::new(setup, window, cx));
        self.panes.push(LivePane { id, view });
        cx.notify();
    }

    fn receive(&self, event: Event, cx: &mut Context<Self>) {
        self.pass_on(&event, cx);
        cx.emit(event);
    }

    fn pass_on(&self, event: &Event, cx: &mut Context<Self>) {
        let Event::Pane { pane, event } = event else {
            return;
        };
        let receiver = self.panes.iter().find(|live_pane| live_pane.id == *pane);
        if let Some(live_pane) = receiver {
            live_pane
                .view
                .update(cx, |view, cx| view.receive(event.clone(), cx));
        }
    }
}

fn forward_events(mut events: UnboundedReceiver<Event>, cx: &Context<LivePanes>) {
    cx.spawn(async move |live_panes, cx| {
        while let Some(event) = events.next().await {
            let _ = live_panes.update(cx, |live_panes, cx| live_panes.receive(event, cx));
        }
    })
    .detach();
}

fn tell_keyboard_layout(engine: &Engine, cx: &App) {
    engine.request(Request::UseKeyboardLayout(KeyboardLayout {
        system_name: cx.keyboard_layout().id().into(),
    }));
}

impl Render for LivePanes {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let share = share_of_side(self.panes.len());
        let cell = |live_pane: &LivePane| {
            div()
                .w(relative(share))
                .h(relative(share))
                .child(live_pane.view.clone())
        };
        div()
            .size_full()
            .flex()
            .flex_wrap()
            .children(self.panes.iter().map(cell))
    }
}

const fn share_of_side(pane_count: usize) -> f32 {
    if pane_count > 1 {
        return HALF;
    }
    1.0
}
