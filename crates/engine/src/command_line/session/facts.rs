use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::PaneSession;
use super::levels::LevelNumber;
use super::stages::Stage;
use crate::contract::activity::ExitStatus;
use crate::contract::agents::{
    CommandFacts, PaneFacts, PanePlace, PaneProcesses, PaneVisibility, Progress, ScreenFacts,
};
use crate::contract::events::PaneEvent;
use crate::contract::shells::{CommandLineKind, ShellId};
use crate::terminal::messages::ProgressReport;

const TIME_FOR_A_PROGRAM_TO_START: Duration = Duration::from_millis(250);
const CHECKS_FOR_A_SLOW_START: u32 = 3;
const TIME_BETWEEN_PROGRAM_CHECKS: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug)]
pub struct ProgramCheck {
    due: Instant,
    checks_left: u32,
}

impl ProgramCheck {
    fn after_activity(now: Instant) -> Self {
        Self {
            due: now + TIME_FOR_A_PROGRAM_TO_START,
            checks_left: CHECKS_FOR_A_SLOW_START,
        }
    }

    const fn with_all_checks_left(self) -> Self {
        Self {
            checks_left: CHECKS_FOR_A_SLOW_START,
            ..self
        }
    }

    fn next(self, now: Instant) -> Option<Self> {
        Some(Self {
            due: now + TIME_BETWEEN_PROGRAM_CHECKS,
            checks_left: self.checks_left.checked_sub(1)?,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct KnownFacts {
    pub title: String,
    pub progress_code: String,
    pub progress: Option<Progress>,
    pub last_output: Option<Instant>,
    pub last_interrupt_key: Option<Instant>,
    pub last_control_c: Option<Instant>,
    pub last_leaving_key: Option<Instant>,
    pub reports_commands: bool,
    pub program_check: Option<ProgramCheck>,
}

impl KnownFacts {
    pub fn next_program_check(&self) -> Option<Instant> {
        self.program_check.map(|check| check.due)
    }
}

pub struct PaneWatchFacts {
    pub pane: PaneFacts,
    pub local_folder: Option<PathBuf>,
}

impl PaneSession {
    pub(super) fn pane_facts(&mut self) -> PaneWatchFacts {
        let level = self.levels.shown();
        let local_folder =
            (!level.is_asked_through_the_terminal()).then(|| level.facts.folder.clone());
        PaneWatchFacts {
            pane: self.agent_facts(),
            local_folder,
        }
    }

    fn agent_facts(&mut self) -> PaneFacts {
        let live_text = self.live_text.of(&self.shell.emulator);
        let level = self.levels.shown();
        PaneFacts {
            pane: self.setup.launch.pane,
            place: PanePlace {
                tab_name: String::new(),
                project: level.facts.place.project.clone(),
                branch: level.facts.place.branch.clone(),
            },
            processes: PaneProcesses {
                shell: self.shell.program(),
                foreground_group: self.shell.foreground_group(),
                known_programs: self.shell.known_programs(),
            },
            command: CommandFacts {
                running_since: level.stage.running_since(),
                last_exit_status: level.facts.last_status,
                text: self.typed_command_here(),
            },
            screen: ScreenFacts {
                live_bottom: live_text,
                title: self.facts.title.clone(),
                progress_code: self.facts.progress_code.clone(),
                progress: self.facts.progress.clone(),
                last_output: self.facts.last_output,
            },
            last_interrupt_key: self.facts.last_interrupt_key,
            last_control_c: self.facts.last_control_c,
            visibility: PaneVisibility::default(),
            shell: Some(self.setup.shell.id.clone()),
        }
    }

    fn typed_command_here(&self) -> Option<String> {
        let level = self.levels.shown();
        let is_the_panes_own_shell = level.identity.number == LevelNumber::FIRST;
        level
            .stage
            .submitted_text()
            .filter(|_| is_the_panes_own_shell)
            .map(str::to_owned)
    }

    pub(super) fn use_title(&mut self, title: String) {
        if title == self.facts.title {
            return;
        }
        self.facts.title.clone_from(&title);
        self.events.send(PaneEvent::TitleChanged(title));
    }

    pub(super) fn use_progress(&mut self, report: ProgressReport) {
        self.facts.progress_code = report.code;
        if report.progress == self.facts.progress {
            return;
        }
        self.facts.progress.clone_from(&report.progress);
        self.events
            .send(PaneEvent::ProgressChanged(report.progress));
    }

    pub(super) fn forget_program_details(&mut self) {
        self.use_title(String::new());
        self.use_progress(ProgressReport {
            code: String::new(),
            progress: None,
        });
    }

    pub(super) fn expect_program_change(&mut self) {
        let is_linux = matches!(self.setup.shell.id, ShellId::Wsl(_));
        let has_hooks = self.setup.shell.id.command_line() == CommandLineKind::HiddenFish;
        if is_linux || has_hooks || self.facts.reports_commands {
            return;
        }
        let check = self.facts.program_check.map_or_else(
            || ProgramCheck::after_activity(Instant::now()),
            ProgramCheck::with_all_checks_left,
        );
        self.facts.program_check = Some(check);
    }

    pub(super) fn check_programs(&mut self, now: Instant) {
        let Some(check) = self.facts.program_check.filter(|check| check.due <= now) else {
            return;
        };
        self.facts.program_check = check.next(now);
        let is_running = self.shell.has_running_program();
        if is_running {
            self.facts.program_check = check.with_all_checks_left().next(now);
        }
        let has_changed = is_running != self.levels.current().stage.is_running();
        if has_changed && !self.facts.reports_commands {
            self.note_found_programs(is_running);
        }
    }

    fn note_found_programs(&mut self, is_running: bool) {
        if is_running {
            self.note_plain_command(is_running, None);
            return;
        }
        self.finish_plain_command(None);
    }

    pub(super) fn finish_plain_command(&mut self, status: Option<ExitStatus>) {
        let level = self.levels.current_mut();
        let Stage::Running(command) = &level.stage else {
            return;
        };
        level.facts.last_status = status;
        let finished = command.finished_with(status);
        self.events.send(PaneEvent::CommandFinished(finished));
        self.note_plain_command(false, None);
    }

    pub(super) fn note_plain_command(&mut self, is_running: bool, text: Option<String>) {
        self.levels.current_mut().stage = Stage::for_plain_terminal(is_running, text);
        self.report_activity();
        self.note_change();
    }
}
