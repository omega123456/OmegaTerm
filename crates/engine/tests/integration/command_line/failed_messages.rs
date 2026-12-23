use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::command_line::hidden_fish::{FishSetup, HiddenFish};
use omegaterm_engine::command_line::outbox::FishMessage;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::logging;
use omegaterm_engine::terminal::pseudo_terminal::TerminalOutput;
use tempfile::TempDir;

use crate::read_only_file::ReadOnlyFile;

const LONGEST_WAIT: Duration = Duration::from_secs(8);
const LONGEST_TIME_BETWEEN_WRITES: Duration = Duration::from_millis(200);
const WRITES_AFTER_THE_FIRST: usize = 4;
const PRIVATE_TEXT: &str = "export PASSWORD=hunter2";

struct FishTester {
    fish: HiddenFish,
    outputs: Receiver<TerminalOutput>,
    folders: PersonalFolders,
    message_file: PathBuf,
    _files: TempDir,
}

impl FishTester {
    fn start() -> Self {
        let files = TempDir::new().unwrap();
        let folders = PersonalFolders::in_home(files.path());
        folders.create().unwrap();
        let messages = files.path().join("messages");
        fs::create_dir(&messages).unwrap();
        let bundled = BundledFolders::of_current_program().unwrap();
        bundled.make_runtime_libraries_findable().unwrap();
        let setup = FishSetup {
            folders: folders.clone(),
            bundled,
            home: files.path().into(),
            start_folder: files.path().into(),
            messages: messages.clone(),
            secret: "secret".into(),
            history_elsewhere: None,
            engine_draws_list: false,
            size: PaneSize::default(),
            palette: Arc::default(),
        };
        let (sender, outputs) = unbounded();
        let send_output = Arc::new(move |output| {
            let _ = sender.send(output);
        });
        let mut tester = Self {
            fish: HiddenFish::start(&setup, send_output).unwrap(),
            outputs,
            folders,
            message_file: messages.join("message"),
            _files: files,
        };
        tester.wait_until("fish has started", |tester| tester.fish.is_started());
        tester
    }

    fn wait_until(&mut self, what: &str, is_true: impl Fn(&Self) -> bool) {
        let give_up = Instant::now() + LONGEST_WAIT;
        while !is_true(self) {
            let bytes = self
                .next_output(give_up)
                .unwrap_or_else(|| panic!("waited in vain until {what}: {:?}", self.shown_text()));
            self.show(&bytes);
        }
    }

    fn next_output(&self, give_up: Instant) -> Option<Vec<u8>> {
        match self.outputs.recv_deadline(give_up) {
            Ok(TerminalOutput::Bytes(bytes)) => Some(bytes),
            Ok(TerminalOutput::Ended(_)) | Err(_) => None,
        }
    }

    fn show(&mut self, bytes: &[u8]) {
        for piece in self.fish.split(bytes) {
            self.fish.take(piece);
        }
    }

    fn shown_text(&self) -> String {
        self.fish.emulator().live_text().concat()
    }

    fn wait_for_text(&mut self, text: &str) {
        self.wait_until(text, |tester| tester.shown_text().contains(text));
    }

    fn insert(&mut self, text: &str) {
        self.fish.send(FishMessage::Insert(text.into()));
    }

    fn write_again_when_due(&mut self) {
        let due = self.fish.repeat_due().unwrap();
        assert!(due <= Instant::now() + LONGEST_TIME_BETWEEN_WRITES);
        self.fish.repeat_unanswered_message(due);
    }

    fn fail_every_write_after_the_first(&mut self) {
        for _ in 0..WRITES_AFTER_THE_FIRST {
            assert!(!self.fish.is_settled());
            self.write_again_when_due();
        }
    }
}

#[test]
fn a_message_that_was_not_written_the_first_time_arrives_in_order() {
    let mut tester = FishTester::start();
    let protected = ReadOnlyFile::protect(&tester.message_file);
    tester.insert("one ");
    tester.fish.press("two ".into());
    tester.insert("three");
    assert!(!tester.fish.is_settled());

    drop(protected);
    tester.write_again_when_due();

    tester.wait_for_text("one two three");
    tester.wait_until("nothing is left to send", |tester| tester.fish.is_settled());
}

#[test]
fn typed_keys_go_on_after_the_last_failed_write() {
    let mut tester = FishTester::start();
    let protected = ReadOnlyFile::protect(&tester.message_file);
    tester.insert("lost ");
    tester.fish.press("typed ".into());

    tester.fail_every_write_after_the_first();

    assert!(tester.fish.is_settled());
    assert_eq!(tester.fish.repeat_due(), None);
    tester.wait_for_text("typed");
    assert!(!tester.shown_text().contains("lost"));

    drop(protected);
    tester.insert("later");
    tester.wait_for_text("typed later");
}

#[test]
fn a_message_that_is_given_up_is_not_quoted_in_the_log() {
    let mut tester = FishTester::start();
    let running_log = logging::start(&tester.folders).unwrap();
    let _protected = ReadOnlyFile::protect(&tester.message_file);
    tester.insert(PRIVATE_TEXT);

    tester.fail_every_write_after_the_first();

    log::logger().flush();
    drop(running_log);
    let log_text: String = fs::read_dir(tester.folders.logs())
        .unwrap()
        .map(|file| fs::read_to_string(file.unwrap().path()).unwrap())
        .collect();
    let failure = "a message for the command line could not be written";
    assert_eq!(log_text.matches(failure).count(), 1, "{log_text}");
    assert!(!log_text.contains(PRIVATE_TEXT));
}
