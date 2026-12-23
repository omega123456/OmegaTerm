use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError};

use crate::contract::events::{Event, EventReceiver};
use crate::contract::layout::OwnColours;
use crate::contract::problems::{Problem, SettingsProblem};
use crate::contract::settings::{Settings, SettingsRequest, UndoStep};

use super::reading::read_settings;
use super::replace_file::replace_file;
use super::undo_steps::{DraggedControl, UndoSteps};
use super::unreadable_lines::ReadableText;
use super::writing::{SettingsStep, text_after, text_of};

const PAUSE_BEFORE_READING: Duration = Duration::from_millis(500);
const MOST_READING_RETRIES: usize = 10;
const UNREADABLE_FILE: &str = "The file can't be read.";

#[derive(Clone, Debug)]
pub enum KeeperMessage {
    Request(SettingsRequest),
    FileTouched,
    PauseOver,
    Stop,
}

#[derive(Clone, Debug, Default)]
pub struct CurrentSettings {
    pub settings: Arc<Settings>,
    pub problems: Vec<SettingsProblem>,
}

#[derive(Clone, Default)]
pub struct SharedSettings(Arc<Mutex<CurrentSettings>>);

impl SharedSettings {
    pub fn get(&self) -> CurrentSettings {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, CurrentSettings> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct SavedFile {
    text: String,
    settings: Arc<Settings>,
}

#[derive(Clone, Copy)]
struct PlannedReading {
    at: Instant,
    retries_left: usize,
}

impl PlannedReading {
    fn after_pause(retries_left: usize) -> Self {
        Self {
            at: Instant::now() + PAUSE_BEFORE_READING,
            retries_left,
        }
    }
}

pub struct SettingsKeeper {
    file: PathBuf,
    events: EventReceiver,
    current: SharedSettings,
    saved: SavedFile,
    undo_steps: UndoSteps,
    announced_undo: Option<UndoStep>,
    planned_reading: Option<PlannedReading>,
    is_file_missing: bool,
    has_unsaved_changes: bool,
}

impl SettingsKeeper {
    pub fn open(file: PathBuf, events: EventReceiver) -> Self {
        let settings = Arc::new(Settings::default());
        let mut keeper = Self {
            file,
            events,
            current: SharedSettings::default(),
            saved: SavedFile {
                text: text_of(&settings),
                settings,
            },
            undo_steps: UndoSteps::default(),
            announced_undo: None,
            planned_reading: None,
            is_file_missing: false,
            has_unsaved_changes: false,
        };
        keeper.read_for_the_first_time();
        keeper
    }

    pub fn shared(&self) -> SharedSettings {
        self.current.clone()
    }

    pub fn run(mut self, messages: &Receiver<KeeperMessage>) {
        self.create_missing_file();
        while let Some(message) = self.next_message(messages) {
            self.handle(message);
            self.announce_next_undo();
            self.save_changes_after_last_of(messages);
            self.announce_next_undo();
        }
        self.save_changes();
    }

    fn save_changes_after_last_of(&mut self, messages: &Receiver<KeeperMessage>) {
        if messages.is_empty() {
            self.save_changes();
        }
    }

    fn next_message(&self, messages: &Receiver<KeeperMessage>) -> Option<KeeperMessage> {
        let received = match self.planned_reading {
            None => messages.recv().map_err(RecvTimeoutError::from),
            Some(planned) => messages.recv_deadline(planned.at),
        };
        match received {
            Ok(KeeperMessage::Stop) | Err(RecvTimeoutError::Disconnected) => None,
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => Some(KeeperMessage::PauseOver),
        }
    }

    fn handle(&mut self, message: KeeperMessage) {
        match message {
            KeeperMessage::Request(request) => self.handle_request(request),
            KeeperMessage::FileTouched => {
                self.planned_reading = Some(PlannedReading::after_pause(MOST_READING_RETRIES));
            }
            KeeperMessage::PauseOver => self.read_again(),
            KeeperMessage::Stop => {}
        }
    }

    fn handle_request(&mut self, request: SettingsRequest) {
        let settings = Settings::clone(&self.settings());
        match request {
            SettingsRequest::Change(change) => {
                let dragged = DraggedControl::behind(&change);
                self.change_to(settings.with_change(change), dragged);
            }
            SettingsRequest::ChangeInOneStep(changes) => {
                let changed = changes.into_iter().fold(settings, Settings::with_change);
                self.change_to(changed, None);
            }
            SettingsRequest::ChooseTheme(theme) => {
                self.change_to(settings.with_chosen_theme(theme), None);
            }
            SettingsRequest::RestoreShortcuts(platform) => {
                self.change_to(settings.with_default_shortcuts(platform), None);
            }
            SettingsRequest::RememberOwnColours(own) => {
                let dragged = DraggedControl::OwnColours(own.owner);
                self.remember_own_colours(own, Some(dragged));
            }
            SettingsRequest::RememberOwnColoursInOneStep(own) => {
                self.remember_own_colours(own, None);
            }
            SettingsRequest::Undo => self.undo(),
        }
    }

    fn remember_own_colours(&mut self, own: OwnColours, dragged: Option<DraggedControl>) {
        self.undo_steps.remember(UndoStep::OwnColours(own), dragged);
    }

    fn change_to(&mut self, settings: Settings, dragged: Option<DraggedControl>) {
        let before = self.settings();
        if settings == *before {
            return;
        }
        self.undo_steps
            .remember(UndoStep::Settings(before), dragged);
        self.undo_steps.forget_step_back_to(&settings);
        self.use_unsaved(Arc::new(settings));
    }

    fn undo(&mut self) {
        match self.undo_steps.take_last() {
            Some(UndoStep::Settings(settings)) => self.use_unsaved(settings),
            Some(UndoStep::OwnColours(own)) => (self.events)(Event::OwnColoursRestored(own)),
            None => {}
        }
    }

    fn use_unsaved(&mut self, settings: Arc<Settings>) {
        self.has_unsaved_changes = true;
        self.announce_settings(settings);
    }

    fn settings(&self) -> Arc<Settings> {
        Arc::clone(&self.current.lock().settings)
    }

    fn announce_settings(&self, settings: Arc<Settings>) {
        self.current.lock().settings = Arc::clone(&settings);
        (self.events)(Event::SettingsChanged(settings));
    }

    fn announce_next_undo(&mut self) {
        let next_undo = self.undo_steps.next();
        if next_undo == self.announced_undo.as_ref() {
            return;
        }
        self.announced_undo = next_undo.cloned();
        (self.events)(Event::NextUndoChanged(self.announced_undo.clone()));
    }

    fn announce_problems(&self, problems: Vec<SettingsProblem>) {
        if self.current.lock().problems == problems {
            return;
        }
        self.current.lock().problems.clone_from(&problems);
        (self.events)(Event::SettingsProblemsChanged(problems));
    }

    fn read_for_the_first_time(&mut self) {
        let text = match read_text(&self.file) {
            Ok(Some(text)) => text,
            Ok(None) => {
                self.is_file_missing = true;
                return;
            }
            Err(problem) => {
                self.planned_reading = Some(PlannedReading::after_pause(MOST_READING_RETRIES));
                self.current.lock().problems = vec![problem];
                return;
            }
        };
        let Some(file) = ReadableText::of(&text) else {
            self.current.lock().problems = vec![unreadable_file()];
            return;
        };
        let read = read_settings(&file, &self.saved.settings);
        let settings = Arc::new(read.settings);
        self.saved = SavedFile {
            text,
            settings: Arc::clone(&settings),
        };
        *self.current.lock() = CurrentSettings {
            settings,
            problems: read.problems,
        };
    }

    fn create_missing_file(&mut self) {
        if !self.is_file_missing {
            return;
        }
        self.is_file_missing = false;
        if let Err(error) = replace_file(&self.file, &self.saved.text) {
            self.report_not_saved(error.to_string());
        }
    }

    fn read_again(&mut self) {
        let retries_left = self
            .planned_reading
            .take()
            .map_or(0, |planned| planned.retries_left);
        match read_text(&self.file) {
            Ok(Some(text)) => self.use_file_text(text),
            Ok(None) => {}
            Err(problem) => {
                self.announce_problems(vec![problem]);
                self.planned_reading = retries_left.checked_sub(1).map(PlannedReading::after_pause);
            }
        }
    }

    fn use_file_text(&mut self, text: String) {
        let Some(file) = ReadableText::of(&text) else {
            self.announce_problems(vec![unreadable_file()]);
            return;
        };
        let before = self.settings();
        let read = read_settings(&file, &before);
        let settings = Arc::new(read.settings);
        self.saved = SavedFile {
            text,
            settings: Arc::clone(&settings),
        };
        if settings != before {
            self.undo_steps.remember(UndoStep::Settings(before), None);
            self.announce_settings(settings);
        }
        self.announce_problems(read.problems);
    }

    fn save_changes(&mut self) {
        if !self.has_unsaved_changes {
            return;
        }
        self.has_unsaved_changes = false;
        match self.write_changes() {
            Ok(text) => self.use_file_text(text),
            Err(reason) => self.report_not_saved(reason),
        }
    }

    fn write_changes(&self) -> Result<String, String> {
        let text_on_disk = read_text(&self.file).map_err(|problem| problem.message)?;
        let text = text_on_disk.unwrap_or_else(|| self.saved.text.clone());
        let file = ReadableText::of(&text).ok_or(UNREADABLE_FILE)?;
        let step = SettingsStep {
            before: &self.saved.settings,
            after: &self.settings(),
        };
        let new_text = text_after(&step, &file);
        replace_file(&self.file, &new_text).map_err(|error| error.to_string())?;
        Ok(new_text)
    }

    fn report_not_saved(&self, reason: String) {
        (self.events)(Event::ProblemFound(Problem::SettingsNotSaved { reason }));
    }
}

fn read_text(file: &PathBuf) -> Result<Option<String>, SettingsProblem> {
    match fs::read(file) {
        Ok(bytes) => text_from(bytes).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(SettingsProblem {
            line: None,
            message: format!("{UNREADABLE_FILE} {error}."),
        }),
    }
}

fn text_from(bytes: Vec<u8>) -> Result<String, SettingsProblem> {
    String::from_utf8(bytes).map_err(|error| {
        let readable_length = error.utf8_error().valid_up_to();
        let readable_bytes = &error.as_bytes()[..readable_length];
        SettingsProblem {
            line: Some(readable_bytes.split(|byte| *byte == b'\n').count()),
            message: "This line has characters that can't be read. Save the file as UTF-8.".into(),
        }
    })
}

fn unreadable_file() -> SettingsProblem {
    SettingsProblem {
        line: None,
        message: UNREADABLE_FILE.into(),
    }
}
