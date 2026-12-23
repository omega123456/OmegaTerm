use std::fmt::{self, Display};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use gpui::AsyncApp;
use omegaterm_engine::command_line::hidden_fish::{FishSetup, HiddenFish};
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::terminal::drawing_clock::DrawingClock;
use omegaterm_engine::terminal::pseudo_terminal::TerminalOutput;

use crate::report::Durations;

const TYPED_KEYS: &str = "the quick brown fox jumps over the lazy dog";
const MESSAGES_FOLDER: &str = "measured-messages";
const SIZE: PaneSize = PaneSize {
    columns: 80,
    rows: 24,
};
const LONGEST_START: Duration = Duration::from_secs(20);
const LONGEST_ANSWER: Duration = Duration::from_secs(2);
const QUIET_TIME: Duration = Duration::from_millis(500);
const TIME_FOR_WHOLE_ANSWER: Duration = Duration::from_millis(40);
const SHORT_WAIT: Duration = Duration::from_millis(2);
const WAITS: usize = 40;

struct FishAnswer {
    first_part: Duration,
    last_part: Duration,
}

pub struct StepsReport {
    fish_program: PathBuf,
    answers: Vec<FishAnswer>,
    waits_of_clock: Vec<Duration>,
    waits_of_channel: Vec<Duration>,
}

struct LoneFish {
    fish: HiddenFish,
    outputs: Receiver<TerminalOutput>,
}

pub async fn measure(home: &Path, cx: &AsyncApp) -> anyhow::Result<StepsReport> {
    let home = home.to_path_buf();
    cx.background_executor()
        .spawn(async move { measure_steps(&home) })
        .await
}

fn measure_steps(home: &Path) -> anyhow::Result<StepsReport> {
    let bundled = BundledFolders::of_current_program().context("no bundled programs")?;
    let fish_program = bundled.fish_program();
    let mut fish = LoneFish::start(home, bundled)?;
    fish.wait_until_ready()?;
    let answers = TYPED_KEYS.bytes().map(|key| fish.answer_to(key));
    Ok(StepsReport {
        fish_program,
        answers: answers.collect::<anyhow::Result<_>>()?,
        waits_of_clock: waits_of_clock(),
        waits_of_channel: waits_of_channel(),
    })
}

impl LoneFish {
    fn start(home: &Path, bundled: BundledFolders) -> anyhow::Result<Self> {
        let folders = PersonalFolders::in_home(home);
        let messages = home.join(MESSAGES_FOLDER);
        std::fs::create_dir_all(&messages)?;
        let setup = FishSetup {
            folders,
            bundled,
            home: home.to_path_buf(),
            start_folder: home.to_path_buf(),
            messages,
            secret: "measured".into(),
            engine_draws_list: false,
            size: SIZE,
            palette: Arc::new(ColourPalette::default()),
        };
        let (sender, outputs) = channel();
        let send_output = Arc::new(move |output| {
            let _ = sender.send(output);
        });
        let fish = HiddenFish::start(&setup, send_output)?;
        Ok(Self { fish, outputs })
    }

    fn wait_until_ready(&mut self) -> anyhow::Result<()> {
        let give_up = Instant::now() + LONGEST_START;
        while !self.fish.is_started() {
            let remaining = give_up.saturating_duration_since(Instant::now());
            let is_answered = self.take_output_within(remaining);
            anyhow::ensure!(is_answered, "the command line did not start");
        }
        while self.take_output_within(QUIET_TIME) {}
        Ok(())
    }

    fn take_output_within(&mut self, limit: Duration) -> bool {
        let Ok(TerminalOutput::Bytes(bytes)) = self.outputs.recv_timeout(limit) else {
            return false;
        };
        for piece in self.fish.split(&bytes) {
            self.fish.take(piece);
        }
        true
    }

    fn answer_to(&mut self, key: u8) -> anyhow::Result<FishAnswer> {
        let pressed = Instant::now();
        self.fish.press(vec![key]);
        let is_answered = self.take_output_within(LONGEST_ANSWER);
        anyhow::ensure!(is_answered, "the command line did not answer a key");
        let first_part = pressed.elapsed();
        let mut last_part = first_part;
        while self.take_output_within(TIME_FOR_WHOLE_ANSWER) {
            last_part = pressed.elapsed();
        }
        Ok(FishAnswer {
            first_part,
            last_part,
        })
    }
}

fn waits_of_clock() -> Vec<Duration> {
    let mut clock = DrawingClock::start();
    let mut wait = || {
        let start = Instant::now();
        clock.ring_at(Some(start + SHORT_WAIT));
        let _ = clock.rings().recv();
        clock.note_ring();
        start.elapsed()
    };
    (0..WAITS).map(|_| wait()).collect()
}

fn waits_of_channel() -> Vec<Duration> {
    let (_sender, never_sent) = channel::<()>();
    let wait = || {
        let start = Instant::now();
        let _ = never_sent.recv_timeout(SHORT_WAIT);
        start.elapsed()
    };
    (0..WAITS).map(|_| wait()).collect()
}

impl Display for StepsReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let first_parts = self.answers.iter().map(|answer| answer.first_part);
        let last_parts = self.answers.iter().map(|answer| answer.last_part);
        let clock = self.waits_of_clock.iter().copied();
        let channel = self.waits_of_channel.iter().copied();
        writeln!(formatter, "\nThe steps between a key and its answer")?;
        writeln!(formatter, "  fish: {}", self.fish_program.display())?;
        for step in [
            Durations::new("first part from fish alone", first_parts),
            Durations::new("last part from fish alone", last_parts),
            Durations::new("2 ms on the drawing clock", clock),
            Durations::new("2 ms on a channel, unused", channel),
        ] {
            writeln!(formatter, "{step}")?;
        }
        Ok(())
    }
}
