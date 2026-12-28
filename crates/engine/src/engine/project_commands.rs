use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use crossbeam_channel::{Receiver, bounded};

use super::{Engine, LONGEST_WAIT_FOR_FACTS, PaneStart};
use crate::command_line::session::{PaneInput, PaneProjectContext, StrictFirstCommand};
use crate::contract::events::{Event, EventReceiver};
use crate::contract::project_commands::{
    InsertProjectCommand, InsertRefusalReason, LaunchProjectCommand, ProjectCommandsEvent,
    ProjectCommandsQuery, ProjectCommandsRequest, ProjectCommandsRound, UnavailableReason,
};
use crate::contract::shells::{PaneLaunch, Platform};
use crate::project_commands::tools::KnownTools;
use crate::project_commands::{DiscoveryInput, DiscoveryLimits, discover};

#[derive(Clone, Default)]
pub(super) struct ProjectCommandsDesk {
    current_round: Arc<Mutex<Option<ProjectCommandsRound>>>,
}

impl ProjectCommandsDesk {
    fn start(&self, round: ProjectCommandsRound) {
        *self
            .current_round
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(round);
    }

    pub(super) fn stop(&self) {
        *self
            .current_round
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn is_current(&self, round: ProjectCommandsRound) -> bool {
        *self
            .current_round
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            == Some(round)
    }
}

struct ReadJob {
    query: ProjectCommandsQuery,
    context_receiver: Receiver<PaneProjectContext>,
    home: PathBuf,
    desk: ProjectCommandsDesk,
    send_event: EventReceiver,
}

impl ReadJob {
    fn run(self) {
        let context = self
            .context_receiver
            .recv_timeout(LONGEST_WAIT_FOR_FACTS)
            .ok();
        if !self.desk.is_current(self.query.round) {
            return;
        }
        let input = match context {
            Some(context) => DiscoveryInput {
                pane: self.query.pane,
                shell: context.shell,
                folder: context.folder,
                home: self.home,
                platform: Platform::current(),
                has_draft: context.has_draft,
                unavailable: context.unavailable,
                known_tools: context.known_tools,
                limits: DiscoveryLimits::default(),
            },
            None => DiscoveryInput {
                pane: self.query.pane,
                shell: self.query.shell,
                folder: self.query.folder,
                home: self.home,
                platform: Platform::current(),
                has_draft: false,
                unavailable: Some(UnavailableReason::NoLocalFolder),
                known_tools: KnownTools::unknown(),
                limits: DiscoveryLimits::default(),
            },
        };
        let snapshot = discover(&input);
        if !self.desk.is_current(self.query.round) {
            return;
        }
        (self.send_event)(Event::ProjectCommands(ProjectCommandsEvent::Read {
            round: self.query.round,
            snapshot: Arc::new(snapshot),
        }));
    }
}

impl Engine {
    pub(super) fn use_project_commands(&self, request: ProjectCommandsRequest) {
        match request {
            ProjectCommandsRequest::Read(query) => self.read_project_commands(query),
            ProjectCommandsRequest::StopReading => self.project_commands_desk.stop(),
            ProjectCommandsRequest::Insert(request) => self.insert_project_command(request),
            ProjectCommandsRequest::OpenPane(request) => self.open_project_command_pane(request),
        }
    }

    fn read_project_commands(&self, query: ProjectCommandsQuery) {
        self.project_commands_desk.start(query.round);
        let (sender, receiver) = bounded(1);
        self.tell(query.pane, PaneInput::ReportProjectCommandsContext(sender));
        let job = ReadJob {
            query,
            context_receiver: receiver,
            home: self.places.home.clone(),
            desk: self.project_commands_desk.clone(),
            send_event: Arc::clone(&self.send_event),
        };
        thread::spawn(move || job.run());
    }

    fn insert_project_command(&self, request: InsertProjectCommand) {
        let pane = request.pane;
        let is_open = self.state().panes.get(&pane).is_some_and(|open| {
            open.inputs
                .send(PaneInput::InsertProjectCommand(request))
                .is_ok()
        });
        if !is_open {
            (self.send_event)(Event::ProjectCommands(
                ProjectCommandsEvent::InsertRefused {
                    pane,
                    reason: InsertRefusalReason::PaneNotFound,
                },
            ));
        }
    }

    fn open_project_command_pane(&self, request: LaunchProjectCommand) {
        let launch = PaneLaunch {
            first_command: None,
            ..request.launch
        };
        let strict = StrictFirstCommand {
            command: request.command,
            expected_folder: request.expected_folder,
        };
        self.open_pane_with(PaneStart {
            launch,
            size: request.size,
            strict_first_command: Some(strict),
            repeated_login: None,
        });
    }
}
