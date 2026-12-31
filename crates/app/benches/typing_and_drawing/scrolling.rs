use std::fmt::{self, Display};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use gpui::{Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, point, px};

use crate::measured_window::DrawnFrame;
use crate::report::{Durations, verdict};
use crate::{Measurement, wanted_saved_lines};

const LINES: usize = 9_900;
const DISTANCE_PER_FRAME: ScrollDelta = ScrollDelta::Pixels(point(px(0.0), px(180.0)));
const EVENTS_IN_A_BURST: usize = 60;
const DISTANCE_PER_BURST_EVENT: ScrollDelta = ScrollDelta::Pixels(point(px(0.0), px(-40.0)));
const SUSTAINED_EVENTS: usize = 400;
const EVENT_INTERVAL: Duration = Duration::from_millis(1);
const PIXEL_MOVEMENT: ScrollDelta = ScrollDelta::Pixels(point(px(0.0), px(-100.0)));
const LINE_MOVEMENT: ScrollDelta = ScrollDelta::Lines(point(0.0, -6.0));
const QUIET_TIME: Duration = Duration::from_millis(200);
const POINTER_IN_THE_FIRST_PANE: Point<Pixels> = point(px(400.0), px(200.0));
const LONGEST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_FRAME: Duration = Duration::from_micros(16_700);

pub struct ScrollingReport {
    frames: Vec<DrawnFrame>,
}

pub struct BurstReport {
    screens: usize,
    lines: usize,
    time_until_still: Duration,
}

pub async fn measure(measurement: &mut Measurement) -> anyhow::Result<ScrollingReport> {
    let mut report = ScrollingReport { frames: Vec::new() };
    measurement.forget_earlier_frames();
    let mut lines_below = 0;
    while lines_below < LINES {
        scroll(DISTANCE_PER_FRAME, measurement)?;
        let frame = wait_for_frame(measurement, |frame| frame.lines_below > lines_below).await?;
        lines_below = frame.lines_below;
        report.frames.push(frame);
    }
    Ok(report)
}

pub async fn measure_burst(
    measurement: &mut Measurement,
    scrolled: &ScrollingReport,
) -> anyhow::Result<BurstReport> {
    let before = scrolled
        .frames
        .last()
        .context("no frame before the burst")?;
    measurement.forget_earlier_frames();
    let began = Instant::now();
    for _ in 0..EVENTS_IN_A_BURST {
        scroll(DISTANCE_PER_BURST_EVENT, measurement)?;
    }
    let frames = changed_frames(measurement, before.lines_below).await;
    let last = frames.last().context("the burst did not move the text")?;
    Ok(BurstReport {
        screens: frames.len(),
        lines: before.lines_below - last.lines_below,
        time_until_still: last.finished - began,
    })
}

async fn changed_frames(measurement: &mut Measurement, mut lines_below: usize) -> Vec<DrawnFrame> {
    let mut frames = Vec::new();
    while let Some(frame) = measurement.next_frame_within(QUIET_TIME).await {
        if frame.lines_below == lines_below {
            continue;
        }
        lines_below = frame.lines_below;
        frames.push(frame);
    }
    frames
}

pub async fn measure_reversals(measurement: &mut Measurement) -> anyhow::Result<String> {
    use std::fmt::Write as _;

    let mut report = String::new();
    for movement in [PIXEL_MOVEMENT, LINE_MOVEMENT] {
        let top = overshoot_top(measurement).await?;
        let reversed = Instant::now();
        keep_scrolling(measurement, movement).await?;
        let frames = changed_frames(measurement, top).await;
        let first = frames
            .first()
            .context("the reversal did not move the text")?;
        let delay = first.finished - reversed;
        let count = frames.len();
        anyhow::ensure!(count > 1, "the reversal drew only one new screen");
        writeln!(
            report,
            "\n{SUSTAINED_EVENTS} movements of {movement:?} after reaching the top"
        )?;
        writeln!(
            report,
            "  first movement after {delay:.2?}, {count} changed frames"
        )?;
        writeln!(report, "{}", frame_gaps(&frames))?;
    }
    Ok(report)
}

async fn keep_scrolling(
    measurement: &mut Measurement,
    movement: ScrollDelta,
) -> anyhow::Result<()> {
    for _ in 0..SUSTAINED_EVENTS {
        scroll(movement, measurement)?;
        measurement.pause(EVENT_INTERVAL).await;
    }
    Ok(())
}

async fn overshoot_top(measurement: &mut Measurement) -> anyhow::Result<usize> {
    measurement.forget_earlier_frames();
    let history = Pixels::from(wanted_saved_lines()).as_f32();
    scroll(ScrollDelta::Lines(point(0.0, history)), measurement)?;
    let top = wait_for_frame(measurement, |frame| frame.is_at_top).await?;
    for _ in 0..EVENTS_IN_A_BURST {
        scroll(DISTANCE_PER_FRAME, measurement)?;
    }
    measurement.forget_earlier_frames();
    Ok(top.lines_below)
}

fn frame_gaps(frames: &[DrawnFrame]) -> Durations {
    let gaps = frames
        .windows(2)
        .map(|pair| pair[1].finished - pair[0].finished);
    Durations::new("time between frames", gaps)
}

fn scroll(delta: ScrollDelta, measurement: &mut Measurement) -> anyhow::Result<()> {
    let event = ScrollEvent {
        position: POINTER_IN_THE_FIRST_PANE,
        delta,
        ..ScrollEvent::default()
    };
    measurement
        .window
        .update(&mut measurement.cx, |_, window, cx| {
            window.dispatch_event(PlatformInput::Scroll(event), cx);
        })
}

async fn wait_for_frame(
    measurement: &mut Measurement,
    reached: impl Fn(&DrawnFrame) -> bool,
) -> anyhow::Result<DrawnFrame> {
    let deadline = Instant::now() + LONGEST_WAIT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let frame = measurement
            .next_frame_within(remaining)
            .await
            .context("scrolling stopped before the end")?;
        if reached(&frame) {
            return Ok(frame);
        }
    }
}

impl Display for ScrollingReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let work = self.frames.iter().map(|frame| frame.finished - frame.began);
        let work = Durations::new("work for one frame", work);
        let between = frame_gaps(&self.frames);
        let count = self.frames.len();
        writeln!(
            formatter,
            "\nScrolling through {LINES} of {} saved lines, {count} frames",
            wanted_saved_lines()
        )?;
        writeln!(formatter, "{work}")?;
        writeln!(formatter, "{between}")?;
        let is_met = work.most() <= LONGEST_FRAME;
        let target = "95% of the frames take 16.7 ms or less";
        writeln!(formatter, "  target: {target}: {}", verdict(is_met))
    }
}

impl Display for BurstReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            screens,
            lines,
            time_until_still,
        } = self;
        writeln!(
            formatter,
            "\n{EVENTS_IN_A_BURST} movements at once: {lines} lines in {screens} new screens, still after {time_until_still:.1?}"
        )
    }
}
