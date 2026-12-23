use std::fmt::{self, Display};
use std::time::Duration;

use anyhow::Context as _;
use gpui::{Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, point, px};

use crate::Measurement;
use crate::measured_window::DrawnFrame;
use crate::report::{Durations, verdict};

const LINES: usize = 9_900;
const LINES_PER_FRAME: f32 = 10.0;
const POINTER_IN_THE_FIRST_PANE: Point<Pixels> = point(px(400.0), px(200.0));
const LONGEST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_FRAME: Duration = Duration::from_micros(16_700);

pub struct ScrollingReport {
    frames: Vec<DrawnFrame>,
}

pub async fn measure(measurement: &mut Measurement) -> anyhow::Result<ScrollingReport> {
    let mut report = ScrollingReport { frames: Vec::new() };
    measurement.forget_earlier_frames();
    let mut lines_below = 0;
    while lines_below < LINES {
        scroll(measurement)?;
        let frame = frame_beyond(lines_below, measurement).await?;
        lines_below = frame.lines_below;
        report.frames.push(frame);
    }
    Ok(report)
}

fn scroll(measurement: &mut Measurement) -> anyhow::Result<()> {
    let event = ScrollEvent {
        position: POINTER_IN_THE_FIRST_PANE,
        delta: ScrollDelta::Lines(point(0.0, LINES_PER_FRAME)),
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
            "\nScrolling through 10,000 lines, {count} frames"
        )?;
        writeln!(formatter, "{work}")?;
        writeln!(formatter, "{between}")?;
        let is_met = work.most() <= LONGEST_FRAME;
        let target = "95% of the frames take 16.7 ms or less";
        writeln!(formatter, "  target: {target}: {}", verdict(is_met))
    }
}
