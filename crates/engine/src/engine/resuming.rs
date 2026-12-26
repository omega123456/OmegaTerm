use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;

use crate::agents::background::RunningAgents;
use crate::agents::catalogue::Catalogue;
use crate::contract::events::{Event, EventReceiver, PaneEvent};
use crate::contract::layout::PaneAgent;
use crate::contract::problems::Problem;
use crate::contract::shells::PaneLaunch;

const LONGEST_WAIT_FOR_CLOSING_PANES: Duration = Duration::from_secs(5);

pub(super) enum PaneEnd {}

#[derive(Default)]
pub(super) struct ClosingPanes {
    pub ends: Vec<Receiver<PaneEnd>>,
}

impl ClosingPanes {
    pub fn wait_until_ended(&self) {
        let give_up = Instant::now() + LONGEST_WAIT_FOR_CLOSING_PANES;
        for end in &self.ends {
            let _ = end.recv_deadline(give_up);
        }
    }
}

pub(super) struct Resuming<'engine> {
    pub catalogue: Option<&'engine Arc<Catalogue>>,
    pub home: &'engine Path,
    pub is_wanted: bool,
    pub send_event: &'engine EventReceiver,
}

impl Resuming<'_> {
    pub fn prepare(&self, launch: PaneLaunch) -> PaneLaunch {
        let Some(agent) = &launch.resumed_agent else {
            return launch;
        };
        let command = self
            .catalogue
            .filter(|_| self.is_wanted || launch.is_agent_wanted_now)
            .and_then(|catalogue| {
                let agent = agent_to_start(agent.clone(), &RunningAgents::of(catalogue, self.home));
                catalogue.command_to_start(&agent?, &launch.shell)
            });
        if command.is_none() && launch.is_agent_wanted_now {
            let problem = Problem::AgentNotOpened { pane: launch.pane };
            (self.send_event)(Event::ProblemFound(problem));
        }
        if command.is_none() {
            (self.send_event)(Event::Pane {
                pane: launch.pane,
                event: PaneEvent::ResumableAgentChanged(None),
            });
        }
        PaneLaunch {
            resumed_agent: launch.resumed_agent.filter(|_| command.is_some()),
            first_command: command,
            ..launch
        }
    }
}

fn agent_to_start(agent: PaneAgent, running: &RunningAgents<'_>) -> Option<PaneAgent> {
    let Some(session) = agent.background_agent() else {
        return Some(agent);
    };
    if running.contains(&session) {
        return Some(agent);
    }
    let can_continue = agent.conversation.is_some();
    can_continue.then_some(PaneAgent {
        background_session: None,
        ..agent
    })
}
