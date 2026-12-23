use std::fmt::{self, Display};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use gpui::{Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, point, px};

use crate::measured_window::DrawnFrame;
use crate::report::{Durations, verdict};
use crate::{Measurement, wanted_saved_lines};

const LINES: usize = 9_900;
const DISTANCE_PER_FRAME: Pixels = px(180.0);
const EVENTS_IN_A_BURST: usize = 60;
const DISTANCE_PER_BURST_EVENT: Pixels = px(-40.0);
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
        let frame = frame_beyond(lines_below, measurement).await?;
        lines_below = frame.lines_below;
        report.frames.push(frame);
    }
    Ok(report)
}

pub async fn measure_burst(measurement: &mut Measurement) -> anyhow::Result<BurstReport> {
    let mut frames: Vec<DrawnFrame> = Vec::new();
    let began = Instant::now();
    for _ in 0..EVENTS_IN_A_BURST {
        scroll(DISTANCE_PER_BURST_EVENT, measurement)?;
    }
    while let Some(frame) = measurement.next_frame_within(QUIET_TIME).await {
        frames.push(frame);
    }
    let first = frames.first().context("the burst drew nothing")?;
    let last = frames.last().context("the burst drew nothing")?;
    let new_screens = frames
        .windows(2)
        .filter(|pair| pair[0].lines_below != pair[1].lines_below);
    Ok(BurstReport {
        screens: new_screens.count(),
        lines: first.lines_below - last.lines_below,
        time_until_still: last.finished - began,
    })
}

fn scroll(distance: Pixels, measurement: &mut Measurement) -> anyhow::Result<()> {
    let event = ScrollEvent {
        position: POINTER_IN_THE_FIRST_PANE,
        delta: ScrollDelta::Pixels(point(px(0.0), distance)),
        ..ScrollEvent::default()
    };
    measurement
        .window
        .update(&mut measurement.cx, |_, window, cx| {
            window.dispatch_event(PlatformInput::Scroll(event), cx);
        })
}

async fn frame_beyond(
    lines_below: usize,
    measurement: &mut Measurement,
) -> anyhow::Result<DrawnFrame> {
    loop {
        let frame = measurement
            .next_frame_within(LONGEST_WAIT)
            .await
            .context("scrolling stopped before the end")?;
        if frame.lines_below > lines_below {
            return Ok(frame);
        }
    }
}

impl Display for ScrollingReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let work = self.frames.iter().map(|frame| frame.finished - frame.began);
        let work = Durations::new("work for one frame", work);
        let times_between = self
            .frames
            .windows(2)
            .map(|pair| pair[1].finished - pair[0].finished);
        let between = Durations::new("time between frames", times_between);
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
