use anyhow::Context as _;
use gpui::{
    App, AppContext as _, Bounds, Context, IntoElement, Pixels, Render, Size, Styled as _, Task,
    TitlebarOptions, Window, WindowBounds, WindowHandle, WindowOptions, div, px, rgb, size,
};
use gpui_component::Root;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::logging::{self, RunningLog};

use crate::bundled_assets::{self, BundledAssets};

const WINDOW_TITLE: &str = "omegaTerm";
const FIRST_WINDOW_SIZE: Size<Pixels> = size(px(1200.0), px(760.0));

struct EmptyWindow {
    colours: ColourPalette,
}

impl Render for EmptyWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let background = self.colours.colour(ColourRole::Background);
        div().size_full().bg(rgb(background.to_hex()))
    }
}

pub fn run() {
    let _running_log = start_log().inspect_err(|problem| eprintln!("No log: {problem:#}"));
    gpui_platform::application()
        .with_assets(BundledAssets)
        .run(|cx| {
            prepare(cx);
            start(cx);
        });
}

fn start_log() -> anyhow::Result<RunningLog> {
    let folders = PersonalFolders::of_current_person().context("there is no home folder")?;
    folders.create()?;
    logging::leave_note_on_crash(&folders);
    Ok(logging::start(&folders)?)
}

fn start(cx: &mut App) {
    cx.on_window_closed(|cx, _window| cx.quit()).detach();
    let opening = open_window(cx);
    cx.spawn(async move |cx| {
        if let Err(problem) = opening.await {
            log::error!("The window did not open: {problem:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    cx.activate(true);
}

pub fn prepare(cx: &mut App) {
    gpui_component::init(cx);
    if let Err(problem) = bundled_assets::load_fonts(cx) {
        log::error!("The bundled font did not load: {problem:#}");
    }
}

pub fn open_window(cx: &mut App) -> Task<anyhow::Result<WindowHandle<Root>>> {
    let bounds = Bounds::centered(None, FIRST_WINDOW_SIZE, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(WINDOW_TITLE.into()),
            ..TitlebarOptions::default()
        }),
        ..WindowOptions::default()
    };
    cx.open_window(options, |window, cx| {
        let content = cx.new(|_cx| EmptyWindow {
            colours: ColourPalette::default(),
        });
        cx.new(|cx| Root::new(content, window, cx))
    })
}
