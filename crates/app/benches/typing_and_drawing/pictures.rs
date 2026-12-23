use std::time::{Duration, Instant};

use crate::Measurement;
use crate::report::Durations;

const PICTURE_COUNT: usize = 60;

pub fn measure(measurement: &mut Measurement) -> anyhow::Result<Durations> {
    let times = (0..PICTURE_COUNT)
        .map(|_| time_of_one_picture(measurement))
        .collect::<anyhow::Result<Vec<_>>>()?;
    Ok(Durations::new("one picture", times.into_iter()))
}

fn time_of_one_picture(measurement: &mut Measurement) -> anyhow::Result<Duration> {
    let began = Instant::now();
    measurement
        .window
        .update(&mut measurement.cx, |_, window, _cx| {
            window.render_to_image()
        })??;
    Ok(began.elapsed())
}
