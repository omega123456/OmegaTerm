use std::future::ready;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context as _;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::{App, AppContext as _, AsyncApp, Entity, WindowHandle};
use gpui_component::Root;
use omegaterm_engine::agents::rule_updates::Publisher;
use omegaterm_engine::contract::events::{Event, EventReceiver};
use omegaterm_engine::contract::input::KeyboardLayout;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{Platform, ShellDescription};
use omegaterm_engine::engine::{Engine, EnginePlaces, OpenedEngine};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::shells::catalogue::PlacesToLook;

use crate::alerts::this_computer::ThisComputer;
use crate::main_window;
use crate::updates::publisher::UpdatePublisher;
use crate::updates::start::{RUNNING_VERSION, running_version};
use crate::updates::updater::{self, UpdaterSetup};
use crate::window::update_stage::UpdateStage;

use super::app_menu;
use super::own_folders::AppIdentity;
use super::single_copy::RunningCopy;
use super::start_time::log_when_first_command_line_shows;
use super::state::{Application, ApplicationSetup};
use super::system_link::SystemLink;

const MOST_EVENTS_AT_ONCE: usize = 256;

pub struct StartingCopy {
    pub identity: AppIdentity,
    pub folders: PersonalFolders,
    pub running_copy: RunningCopy,
    pub update: UpdateStage,
    pub is_installed: bool,
    pub started: Instant,
}

pub fn start(copy: StartingCopy, cx: &mut App) -> anyhow::Result<()> {
    let bundled =
        BundledFolders::of_current_program().context("the bundled programs are missing")?;
    let places = EnginePlaces {
        folders: copy.folders.clone(),
        bundled,
        rule_publisher: Some(Publisher::project()?),
    };
    let application = open_application(places, Rc::new(ThisComputer::default()), cx)?;
    app_menu::install(application.downgrade(), cx);
    release_engine_on_quit(application.clone(), cx);
    application.update(cx, |application, cx| {
        application.show_update(copy.update, cx);
    });
    log_when_first_command_line_shows(copy.started, &application, cx);
    let updates = UpdaterSetup {
        publisher: UpdatePublisher::project()?,
        folders: copy.folders,
        version: running_version()?,
        checks_by_itself: copy.is_installed,
    };
    updater::start(updates, &application, cx);
    show_window(application, copy.running_copy, cx);
    Ok(())
}

fn release_engine_on_quit(application: Entity<Application>, cx: &App) {
    cx.on_app_quit(move |cx| {
        application.update(cx, |application, _| application.release_engine());
        ready(())
    })
    .detach();
}

pub fn open_application(
    places: EnginePlaces,
    system: Rc<dyn SystemLink>,
    cx: &mut App,
) -> anyhow::Result<Entity<Application>> {
    let folders = places.folders.clone();
    let (send_event, events) = event_channel();
    let OpenedEngine { engine, saved } = Engine::open(places, send_event)?;
    let shells = default_shell_if_installed(&saved.settings);
    let setup = ApplicationSetup {
        version: RUNNING_VERSION,
        engine: Rc::new(engine),
        saved,
        shells,
        platform: Platform::current(),
        home: folders
            .root()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default(),
        folders,
        system,
    };
    let application = cx.new(|cx| Application::new(setup, cx));
    pass_events_on(events, &application, cx);
    follow_keyboard_layout(&application, cx);
    application.update(cx, |application, _| {
        application.request(Request::FindShells)
    });
    Ok(application)
}

pub fn follow_keyboard_layout(application: &Entity<Application>, cx: &mut App) {
    report_keyboard_layout(application, cx);
    let application = application.downgrade();
    cx.on_keyboard_layout_change(move |cx| {
        if let Some(application) = application.upgrade() {
            report_keyboard_layout(&application, cx);
        }
    })
    .detach();
}

fn report_keyboard_layout(application: &Entity<Application>, cx: &App) {
    let layout = KeyboardLayout {
        system_name: cx.keyboard_layout().id().into(),
    };
    application
        .read(cx)
        .request(Request::UseKeyboardLayout(layout));
}

fn event_channel() -> (EventReceiver, UnboundedReceiver<Event>) {
    let (sender, events) = unbounded();
    let send_event = Arc::new(move |event| {
        let _ = sender.unbounded_send(event);
    });
    (send_event, events)
}

fn default_shell_if_installed(settings: &Settings) -> Vec<ShellDescription> {
    let wanted = settings.general.default_shell(Platform::current());
    PlacesToLook::on_this_computer()
        .find(wanted)
        .into_iter()
        .collect()
}

fn pass_events_on(events: UnboundedReceiver<Event>, application: &Entity<Application>, cx: &App) {
    let application = application.downgrade();
    cx.spawn(async move |cx: &mut AsyncApp| {
        let mut batches = events.ready_chunks(MOST_EVENTS_AT_ONCE);
        while let Some(batch) = batches.next().await {
            let _ = application.update(cx, |application, cx| application.receive_all(batch, cx));
        }
    })
    .detach();
}

fn show_window(application: Entity<Application>, running_copy: RunningCopy, cx: &mut App) {
    let opening = main_window::open(&application, cx);
    cx.spawn(async move |cx| match opening.await {
        Ok(window) => come_to_front_when_called(window, running_copy, cx).await,
        Err(problem) => {
            log::error!("The window did not open: {problem:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    cx.activate(true);
}

async fn come_to_front_when_called(
    window: WindowHandle<Root>,
    mut running_copy: RunningCopy,
    cx: &mut AsyncApp,
) {
    while running_copy.calls.next().await.is_some() {
        let _ = window.update(cx, |_, window, cx| {
            cx.activate(true);
            window.activate_window();
        });
    }
}
