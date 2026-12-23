use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use anyhow::Context as _;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::{App, AppContext as _, AsyncApp, Entity, WindowHandle};
use gpui_component::Root;
use omegaterm_engine::contract::events::{Event, EventReceiver};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{Platform, ShellDescription};
use omegaterm_engine::engine::{Engine, EnginePlaces, OpenedEngine};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::shells::catalogue::PlacesToLook;

use crate::main_window;

use super::app_menu;
use super::single_copy::RunningCopy;
use super::state::{Application, ApplicationSetup};

const MOST_EVENTS_AT_ONCE: usize = 256;

pub fn start(
    folders: PersonalFolders,
    running_copy: RunningCopy,
    cx: &mut App,
) -> anyhow::Result<()> {
    let bundled =
        BundledFolders::of_current_program().context("the bundled programs are missing")?;
    let application = open_application(EnginePlaces { folders, bundled }, cx)?;
    app_menu::install(application.downgrade(), cx);
    cx.on_app_quit({
        let application = application.clone();
        move |cx| {
            application.update(cx, |application, _| application.release_engine());
            async {}
        }
    })
    .detach();
    show_window(application, running_copy, cx);
    Ok(())
}

pub fn open_application(places: EnginePlaces, cx: &mut App) -> anyhow::Result<Entity<Application>> {
    let folders = places.folders.clone();
    let (send_event, events) = event_channel();
    let OpenedEngine { engine, saved } = Engine::open(places, send_event)?;
    let shells = default_shell_if_installed(&saved.settings);
    let setup = ApplicationSetup {
        engine: Rc::new(engine),
        saved,
        shells,
        platform: Platform::current(),
        home: folders
            .root()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default(),
        settings_file: folders.settings_file(),
    };
    let application = cx.new(|cx| Application::new(setup, cx));
    pass_events_on(events, &application, cx);
    application.update(cx, |application, _| {
        application.request(Request::FindShells)
    });
    Ok(application)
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
            let received = application.update(cx, |application, cx| {
                batch
                    .into_iter()
                    .for_each(|event| application.receive(event, cx));
            });
            if received.is_err() {
                return;
            }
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
        let shown = window.update(cx, |_, window, cx| {
            cx.activate(true);
            window.activate_window();
        });
        if shown.is_err() {
            return;
        }
    }
}
