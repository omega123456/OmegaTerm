mod measured_window;
#[cfg(target_os = "macos")]
mod off_screen;
mod pictures;
mod report;
mod scrolling;
mod steps;
mod typing;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context as _;
use futures::FutureExt as _;
use futures::channel::mpsc::UnboundedReceiver;
use futures::{StreamExt as _, select_biased};
use gpui::{AnyWindowHandle, AsyncApp};
use omegaterm_app::application;
use omegaterm_app::bundled_assets::BundledAssets;

use measured_window::{DrawnFrame, open_window};

const OFF_SCREEN_OPTION: &str = "--off-screen";
const APP_ZOOM_OPTION: &str = "--app-zoom=";
const USUAL_APP_ZOOM: &str = "100";
const SAVED_LINES_OPTION: &str = "--saved-lines=";
const USUAL_SAVED_LINES: usize = 10_000;
const PICTURES_HEADING: &str =
    "Drawing one frame on the graphics chip and copying the picture back";
const REPORT_FILE: &str = "../../test-results/typing_and_drawing.txt";
const LONGEST_START: Duration = Duration::from_secs(20);
const QUIET_TIME: Duration = Duration::from_millis(700);

pub struct Measurement {
    pub window: AnyWindowHandle,
    pub frames: UnboundedReceiver<DrawnFrame>,
    pub cx: AsyncApp,
}

impl Measurement {
    pub async fn next_frame_within(&mut self, limit: Duration) -> Option<DrawnFrame> {
        let mut is_too_late = self.cx.background_executor().timer(limit).fuse();
        select_biased! {
            frame = self.frames.next() => frame,
            () = is_too_late => None,
        }
    }

    pub async fn pause(&self, duration: Duration) {
        self.cx.background_executor().timer(duration).await;
    }

    pub fn forget_earlier_frames(&mut self) {
        while self.frames.try_recv().is_ok() {}
    }

    async fn wait_until_ready(&mut self) -> anyhow::Result<()> {
        while !self.next_starting_frame().await?.is_ready() {}
        while self.next_frame_within(QUIET_TIME).await.is_some() {}
        Ok(())
    }

    async fn next_starting_frame(&mut self) -> anyhow::Result<DrawnFrame> {
        let frame = self.next_frame_within(LONGEST_START).await;
        frame.context("the window was not drawn. Is the screen on and unlocked?")
    }
}

fn main() {
    if is_off_screen() {
        measure_off_screen();
        return;
    }
    gpui_platform::application()
        .with_assets(BundledAssets)
        .run(|cx| {
            application::prepare(cx);
            cx.activate(true);
            cx.spawn(async |cx| {
                show_measurement(cx).await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}

pub fn is_off_screen() -> bool {
    std::env::args().any(|argument| argument == OFF_SCREEN_OPTION)
}

pub fn wanted_app_zoom() -> String {
    option_value(APP_ZOOM_OPTION).unwrap_or_else(|| USUAL_APP_ZOOM.into())
}

pub fn wanted_saved_lines() -> usize {
    option_value(SAVED_LINES_OPTION).map_or(USUAL_SAVED_LINES, |lines| {
        lines.parse().expect("--saved-lines needs a number")
    })
}

fn option_value(option: &str) -> Option<String> {
    std::env::args().find_map(|argument| argument.strip_prefix(option).map(str::to_owned))
}

#[cfg(target_os = "macos")]
fn measure_off_screen() {
    off_screen::run(show_measurement);
}

#[cfg(not(target_os = "macos"))]
fn measure_off_screen() {
    eprintln!("Only a Mac can measure without a window on the screen");
}

async fn show_measurement(cx: &AsyncApp) {
    match measure_in_window(cx).await {
        Ok(report) => println!("{report}"),
        Err(problem) => eprintln!("The measurement failed: {problem:#}"),
    }
}

async fn measure_in_window(cx: &AsyncApp) -> anyhow::Result<String> {
    let home = tempfile::tempdir()?;
    let mut measurement = start(home.path(), cx).await?;
    let mut report = report::heading(&measurement)?;
    measurement.wait_until_ready().await?;
    let typed = typing::measure(&mut measurement).await?;
    write!(report, "{typed}")?;
    let scrolled = scrolling::measure(&mut measurement).await?;
    write!(report, "{scrolled}")?;
    let burst = scrolling::measure_burst(&mut measurement, &scrolled).await?;
    write!(report, "{burst}")?;
    report.push_str(&scrolling::measure_reversals(&mut measurement).await?);
    if let Ok(pictures) = pictures::measure(&mut measurement) {
        writeln!(report, "\n{PICTURES_HEADING}\n{pictures}")?;
    }
    let steps = steps::measure(home.path(), cx).await?;
    write!(report, "{steps}")?;
    save(&report)?;
    close(&measurement)?;
    Ok(report)
}

async fn start(home: &Path, cx: &AsyncApp) -> anyhow::Result<Measurement> {
    let (sender, frames) = futures::channel::mpsc::unbounded();
    let opening = cx.update(|cx| open_window(home, sender, cx))?;
    Ok(Measurement {
        window: opening.await?.into(),
        frames,
        cx: cx.clone(),
    })
}

fn close(measurement: &Measurement) -> anyhow::Result<()> {
    let mut cx = measurement.cx.clone();
    measurement
        .window
        .update(&mut cx, |_, window, _cx| window.remove_window())
}

fn save(report: &str) -> anyhow::Result<()> {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(REPORT_FILE);
    let folder = file.parent().context("the report has no folder")?;
    fs::create_dir_all(folder)?;
    Ok(fs::write(file, report)?)
}
