use std::time::Duration;

use gpui::{AsyncApp, Context, Task, WeakEntity};

use super::questions::Question;
use super::state::Application;

const STEPS_IN_A_TURN: u8 = 16;
const TIME_BETWEEN_STEPS: Duration = Duration::from_millis(100);
const TIME_BETWEEN_SECONDS: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ArcTurn {
    step: u8,
}

impl ArcTurn {
    pub const STILL: Self = Self { step: 0 };

    pub fn share_of_turn(self) -> f32 {
        f32::from(self.step) / f32::from(STEPS_IN_A_TURN)
    }

    const fn next(self) -> Self {
        Self {
            step: (self.step + 1) % STEPS_IN_A_TURN,
        }
    }
}

pub struct PassingTime {
    pub pace: Pace,
    _ticking: Task<()>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pace {
    TurningArc,
    OnlySeconds,
}

impl Pace {
    const fn pause(self) -> Duration {
        match self {
            Self::TurningArc => TIME_BETWEEN_STEPS,
            Self::OnlySeconds => TIME_BETWEEN_SECONDS,
        }
    }
}

impl PassingTime {
    fn at(pace: Pace, cx: &Context<Application>) -> Self {
        let ticking = cx.spawn(async move |application, cx| tick(application, pace, cx).await);
        Self {
            pace,
            _ticking: ticking,
        }
    }
}

async fn tick(application: WeakEntity<Application>, pace: Pace, cx: &mut AsyncApp) {
    let mut is_open = true;
    while is_open {
        cx.background_executor().timer(pace.pause()).await;
        is_open = application
            .update(cx, |application, cx| application.pass_time(pace, cx))
            .is_ok();
    }
}

impl Application {
    pub fn keep_time(&mut self, cx: &mut Context<Self>) {
        let wanted = self.wanted_pace(cx);
        let current = self.passing_time.as_ref().map(|passing| passing.pace);
        if wanted != current {
            self.passing_time = wanted.map(|pace| PassingTime::at(pace, cx));
        }
    }

    fn wanted_pace(&self, cx: &Context<Self>) -> Option<Pace> {
        let turns = self.has_working_program() && !cx.reduce_motion();
        if turns {
            return Some(Pace::TurningArc);
        }
        let lists_programs = self.question().is_some_and(Question::stops_programs);
        let shows_seconds = self.shows_passing_time() || lists_programs;
        shows_seconds.then_some(Pace::OnlySeconds)
    }

    fn pass_time(&mut self, pace: Pace, cx: &mut Context<Self>) {
        if pace == Pace::TurningArc {
            self.arc_turn = self.arc_turn.next();
        }
        cx.notify();
    }

    pub fn is_animating(&self) -> bool {
        self.passing_time
            .as_ref()
            .is_some_and(|passing| passing.pace == Pace::TurningArc)
    }
}
