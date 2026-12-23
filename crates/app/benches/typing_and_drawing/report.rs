use std::env::consts::{ARCH, OS};
use std::fmt::{self, Display};
use std::time::Duration;

use crate::{Measurement, is_off_screen, wanted_app_zoom};

const MILLISECONDS_PER_SECOND: f64 = 1000.0;
const MOST_PERCENTAGE: usize = 95;
const WHOLE_PERCENTAGE: usize = 100;

pub struct Durations {
    name: &'static str,
    sorted: Vec<Duration>,
}

impl Durations {
    pub fn new(name: &'static str, durations: impl Iterator<Item = Duration>) -> Self {
        let mut sorted: Vec<Duration> = durations.collect();
        sorted.sort_unstable();
        Self { name, sorted }
    }

    pub fn median(&self) -> Duration {
        self.at(WHOLE_PERCENTAGE / 2)
    }

    pub fn most(&self) -> Duration {
        self.at(MOST_PERCENTAGE)
    }

    fn at(&self, percentage: usize) -> Duration {
        let last = self.sorted.len().saturating_sub(1);
        let position = (last * percentage).div_ceil(WHOLE_PERCENTAGE);
        self.sorted.get(position).copied().unwrap_or(Duration::MAX)
    }
}

impl Display for Durations {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let median = milliseconds(self.median());
        let most = milliseconds(self.most());
        let slowest = milliseconds(self.at(WHOLE_PERCENTAGE));
        write!(
            formatter,
            "  {:<28} median {median:>6.2} ms   95% {most:>6.2} ms   slowest {slowest:>6.2} ms",
            self.name
        )
    }
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * MILLISECONDS_PER_SECOND
}

pub const fn verdict(is_met: bool) -> &'static str {
    if is_met {
        return "met";
    }
    "MISSED"
}

fn place_of_window() -> &'static str {
    if is_off_screen() {
        return "off screen";
    }
    "on screen"
}

pub fn heading(measurement: &Measurement) -> anyhow::Result<String> {
    let mut cx = measurement.cx.clone();
    measurement.window.update(&mut cx, |_, window, _cx| {
        let size = window.viewport_size();
        let scale = window.scale_factor();
        let place = place_of_window();
        let zoom = wanted_app_zoom();
        let rem = window.rem_size();
        format!("omegaTerm on {OS} {ARCH}, {place}, window {size:?} at scale {scale}, zoom {zoom}% with a rem of {rem}\n")
    })
}
