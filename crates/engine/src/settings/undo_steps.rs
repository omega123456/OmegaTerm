use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::contract::colour_roles::ColourRole;
use crate::contract::layout::{ColourOwner, OwnColours};
use crate::contract::settings::{SettingChange, Settings};

const MOST_STEPS: usize = 100;
const LONGEST_PAUSE_WHILE_DRAGGING: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq)]
pub enum UndoStep {
    Settings(Arc<Settings>),
    OwnColours(OwnColours),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DraggedControl {
    FontSize,
    LineHeight,
    Opacity,
    PanePadding,
    Colour(ColourRole),
    OwnColours(ColourOwner),
}

#[derive(Clone, Debug)]
struct RememberedStep {
    step: UndoStep,
    dragged: Option<DraggedControl>,
    last_moved: Instant,
}

#[derive(Clone, Debug, Default)]
pub struct UndoSteps {
    steps: Vec<RememberedStep>,
}

impl DraggedControl {
    pub const fn behind(change: &SettingChange) -> Option<Self> {
        match change {
            SettingChange::FontSize(_) => Some(Self::FontSize),
            SettingChange::LineHeight(_) => Some(Self::LineHeight),
            SettingChange::Opacity(_) => Some(Self::Opacity),
            SettingChange::PanePadding(_) => Some(Self::PanePadding),
            SettingChange::Colour(change) => Some(Self::Colour(change.role)),
            _ => None,
        }
    }
}

impl UndoSteps {
    pub fn remember(&mut self, step: UndoStep, dragged: Option<DraggedControl>) {
        let now = Instant::now();
        if let Some(last) = self.steps.last_mut()
            && last.is_same_drag(dragged, now)
        {
            last.last_moved = now;
            return;
        }
        if self.steps.len() == MOST_STEPS {
            self.steps.remove(0);
        }
        self.steps.push(RememberedStep {
            step,
            dragged,
            last_moved: now,
        });
    }

    pub fn take_last(&mut self) -> Option<UndoStep> {
        self.steps.pop().map(|remembered| remembered.step)
    }
}

impl RememberedStep {
    fn is_same_drag(&self, dragged: Option<DraggedControl>, now: Instant) -> bool {
        let is_same_control = dragged.is_some() && self.dragged == dragged;
        is_same_control && now.duration_since(self.last_moved) < LONGEST_PAUSE_WHILE_DRAGGING
    }
}
