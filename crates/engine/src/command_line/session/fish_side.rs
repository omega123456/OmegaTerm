use std::time::{Duration, Instant};

use super::levels::LevelNumber;
use super::shell_side::send_output_of;
use super::{OutputSource, PaneSession};
use crate::command_line::hidden_fish::{FishRequest, FishSetup, HiddenFish};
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
    pub(super) fn start_fish(&mut self, number: LevelNumber) {
        let Some(level) = self.levels.numbered(number) else {
            return;
        };
        let setup = FishSetup {
            folders: self.setup.places.folders.clone(),
            bundled: self.setup.places.bundled.clone(),
            home: self.setup.places.home.clone(),
            start_folder: level.facts.folder.clone(),
            messages: level.identity.messages.clone(),
            secret: level.identity.secret.clone(),
            engine_draws_list: level.adapter.completions() != CompletionSource::Fish,
            size: self.setup.size,
            palette: self.setup.palette.clone(),
        };
        let send_output = send_output_of(OutputSource::Fish(number), &self.setup.links);
        let started = match level.history_elsewhere() {
            Some(history) => HiddenFish::start_elsewhere(&setup, &history, send_output),
            None => HiddenFish::start(&setup, send_output),
        };
        let problem = started.as_ref().err().map(ToString::to_string);
        level.fish = started.ok();
        if let Some(reason) = problem {
            self.report_not_started(reason);
        }
    }

    pub(super) fn fish_ended(&mut self, number: LevelNumber, status: ExitStatus) {
        let Some(level) = self.levels.numbered(number) else {
            return;
        };
        if level.fish.take().is_none() {
            return;
        }
        self.expects_submission = false;
        let starts_again = level.fish_restarts.allows_another(Instant::now());
        self.note_change();
        if !starts_again {
            let reason = format!("the command line stopped with exit status {}", status.0);
            self.report_not_started(reason);
            return;
        }
        self.start_fish(number);
        if let Some(level) = self.levels.numbered(number) {
            level.renew_windows_names();
            level.renew_names_elsewhere();
        }
        if self.levels.is_current(number) {
            self.refresh_prompt();
        }
    }

    pub(super) fn fish_update_ends(&self) -> Option<Instant> {
        let fishes = self.levels.all().filter_map(|level| level.fish.as_ref());
        fishes
            .filter_map(|fish| fish.emulator().unfinished_update_ends())
            .min()
    }

    pub(super) fn finish_late_fish_updates(&mut self, now: Instant) {
        let is_late = |fish: &HiddenFish| {
            let update_ends = fish.emulator().unfinished_update_ends();
            update_ends.is_some_and(|end| end <= now)
        };
        let mut has_changed = false;
        for fish in self.levels.fishes_mut().filter(|fish| is_late(fish)) {
            fish.finish_update();
            has_changed = true;
        }
        if has_changed {
            self.note_change();
        }
    }

    pub(super) fn fish_repeat_due(&self) -> Option<Instant> {
        let fishes = self.levels.all().filter_map(|level| level.fish.as_ref());
        fishes.filter_map(HiddenFish::repeat_due).min()
    }

    pub(super) fn repeat_unanswered_messages(&mut self, now: Instant) {
        for fish in self.levels.fishes_mut() {
            fish.repeat_unanswered_message(now);
        }
    }

    pub(super) fn take_fish_output(&mut self, number: LevelNumber, bytes: &[u8]) {
        let pieces = self
            .fish_of(number)
            .map(|fish| fish.split(bytes))
            .unwrap_or_default();
        for piece in pieces {
            self.take_fish_piece(number, piece);
        }
        self.note_change();
    }

    fn fish_of(&mut self, number: LevelNumber) -> Option<&mut HiddenFish> {
        self.levels.numbered(number)?.fish.as_mut()
    }

    fn take_fish_piece(&mut self, number: LevelNumber, piece: StreamPiece) {
        let request = self.fish_of(number).and_then(|fish| fish.take(piece));
        let is_current = self.levels.is_current(number);
        if let Some(request) = request.filter(|_| is_current) {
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
                let command = self.levels.current().adapter.change_folder(&folder);
                self.submit_for_command_line(command);
            }
        }
    }

    fn clear_screen(&mut self) {
        let adapter = &mut self.levels.current_mut().adapter;
        if adapter.clears_its_screen() {
            return;
        }
        match adapter.clear_screen_command() {
            Some(command) => self.submit_for_command_line(command.into()),
            None => {
                self.show_output(CLEAR_SCREEN);
                self.redraw_prompt();
            }
        }
    }
}
