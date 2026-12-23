use std::time::{Duration, Instant};

use super::shell_side::send_output_of;
use super::{OutputSource, PaneSession};
use crate::command_line::hidden_fish::{FishRequest, FishSetup, HiddenFish};
use crate::command_line::outbox::FishMessage;
use crate::contract::activity::ExitStatus;
use crate::shells::adapter::CompletionSource;
use crate::terminal::messages::StreamPiece;

const MOST_QUICK_RESTARTS: usize = 3;
const QUICK_RESTART_TIME: Duration = Duration::from_secs(60);
const CLEAR_SCREEN: &[u8] = b"\x1b[H\x1b[2J";

#[derive(Default)]
pub struct FishRestarts {
    recent: Vec<Instant>,
}

impl FishRestarts {
    fn allows_another(&mut self, now: Instant) -> bool {
        self.recent
            .retain(|restart| now.duration_since(*restart) < QUICK_RESTART_TIME);
        self.recent.push(now);
        self.recent.len() <= MOST_QUICK_RESTARTS
    }
}

impl PaneSession {
    pub(super) fn start_fish(&mut self) {
        let setup = FishSetup {
            folders: self.setup.places.folders.clone(),
            bundled: self.setup.places.bundled.clone(),
            home: self.setup.places.home.clone(),
            start_folder: self.facts.folder.clone(),
            messages: self.messages.clone(),
            secret: self.secret.clone(),
            engine_draws_list: self.shell.adapter.completions() != CompletionSource::Fish,
            size: self.setup.size,
            palette: self.setup.palette.clone(),
        };
        let send_output = send_output_of(OutputSource::Fish, &self.setup.links);
        match HiddenFish::start(&setup, send_output) {
            Ok(fish) => self.fish = Some(fish),
            Err(error) => {
                self.fish = None;
                self.report_not_started(error.to_string());
            }
        }
    }

    pub(super) fn fish_ended(&mut self, status: ExitStatus) {
        self.fish = None;
        self.note_change();
        if !self.fish_restarts.allows_another(Instant::now()) {
            let reason = format!("the command line stopped with exit status {}", status.0);
            self.report_not_started(reason);
            return;
        }
        self.start_fish();
        self.renew_windows_names();
        self.refresh_prompt();
    }

    pub(super) fn tell_fish(&mut self, message: FishMessage) {
        if let Some(fish) = &mut self.fish {
            fish.send(message);
        }
    }

    pub(super) fn fish_update_ends(&self) -> Option<Instant> {
        self.fish.as_ref()?.emulator().unfinished_update_ends()
    }

    pub(super) fn fish_repeat_due(&self) -> Option<Instant> {
        self.fish.as_ref()?.repeat_due()
    }

    pub(super) fn repeat_unanswered_message(&mut self, now: Instant) {
        if let Some(fish) = &mut self.fish {
            fish.repeat_unanswered_message(now);
        }
    }

    pub(super) fn take_fish_output(&mut self, bytes: &[u8]) {
        let pieces = self
            .fish
            .as_mut()
            .map(|fish| fish.split(bytes))
            .unwrap_or_default();
        for piece in pieces {
            self.take_fish_piece(piece);
        }
        self.note_change();
    }

    fn take_fish_piece(&mut self, piece: StreamPiece) {
        let request = self.fish.as_mut().and_then(|fish| fish.take(piece));
        if let Some(request) = request {
            self.take_fish_request(request);
        }
    }

    fn take_fish_request(&mut self, request: FishRequest) {
        match request {
            FishRequest::Started => self.release_held_input(),
            FishRequest::Submit(text) => self.submit_typed(text),
            FishRequest::Complete(typed) => self.look_for_completions(typed),
            FishRequest::ClearScreen => self.clear_screen(),
            FishRequest::ChangeFolder(folder) => {
                let command = self.shell.adapter.change_folder(&folder);
                self.submit_for_command_line(command);
            }
        }
    }

    fn clear_screen(&mut self) {
        if self.shell.adapter.clears_its_screen() {
            return;
        }
        match self.shell.adapter.clear_screen_command() {
            Some(command) => self.submit_for_command_line(command.into()),
            None => self.show_output(CLEAR_SCREEN),
        }
    }
}
