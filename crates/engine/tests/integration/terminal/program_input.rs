use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, TryRecvError, bounded};
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::logging;
use omegaterm_engine::terminal::program_input::ProgramInput;
use tempfile::TempDir;

use crate::engine::privacy::text_of_files_in;

const LONGEST_WAIT: Duration = Duration::from_secs(5);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(1);
const MOST_WAITING_REPLY_BYTES: usize = 64 * 1024;
const REPLY: &str = "\x1b[24;80R";
const NEW_REPLY: &str = "\x1b[?6c";
const REPLIES_IN_ONE_MEGABYTE: usize = 125_000;
const REPLIES_BETWEEN_KEYS: usize = 1000;
const LONG_PASTE_BYTES: usize = 5_000_000;
const WARNING: &str = "does not read its replies";

#[derive(Default)]
struct Written {
    bytes: Mutex<Vec<u8>>,
}

impl Written {
    fn text(&self) -> String {
        String::from_utf8(self.bytes.lock().unwrap().clone()).unwrap()
    }
}

struct HeldBackKeyboard {
    may_write: Receiver<()>,
    written: Arc<Written>,
    _ends_when_dropped: Sender<()>,
}

impl Write for HeldBackKeyboard {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let _ = self.may_write.recv();
        self.written.bytes.lock().unwrap().extend(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct BrokenKeyboard {
    _ends_when_dropped: Sender<()>,
}

impl Write for BrokenKeyboard {
    fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct HeldBackProgram {
    input: ProgramInput,
    written: Arc<Written>,
    held_back: Sender<()>,
    end: Receiver<()>,
}

impl HeldBackProgram {
    fn start() -> Self {
        let written = Arc::<Written>::default();
        let (held_back, may_write) = bounded(0);
        let (ends_when_dropped, end) = bounded(0);
        let keyboard = HeldBackKeyboard {
            may_write,
            written: Arc::clone(&written),
            _ends_when_dropped: ends_when_dropped,
        };
        Self {
            input: ProgramInput::written_to(Box::new(keyboard)),
            written,
            held_back,
            end,
        }
    }

    fn everything_written_until_the_end(self) -> String {
        drop(self.held_back);
        drop(self.input);
        wait_for_the_end_of_writing(&self.end);
        self.written.text()
    }
}

fn wait_for_the_end_of_writing(end: &Receiver<()>) {
    let ended = end.recv_timeout(LONGEST_WAIT);
    assert_eq!(ended, Err(RecvTimeoutError::Disconnected));
}

fn send_one_megabyte_of_replies(input: &ProgramInput) {
    for _ in 0..REPLIES_IN_ONE_MEGABYTE {
        input.reply(REPLY);
    }
}

fn warnings_logged_during(action: impl FnOnce()) -> String {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    folders.create().unwrap();
    let running_log = logging::start(&folders).unwrap();
    action();
    log::logger().flush();
    drop(running_log);
    text_of_files_in(&folders.logs())
}

#[test]
fn at_most_64_kib_of_replies_wait_for_a_program_that_does_not_read() {
    let program = HeldBackProgram::start();

    send_one_megabyte_of_replies(&program.input);

    let written = program.everything_written_until_the_end();
    let most_replies = MOST_WAITING_REPLY_BYTES / REPLY.len();
    assert_eq!(written.len(), MOST_WAITING_REPLY_BYTES);
    assert!(written == REPLY.repeat(most_replies));
}

#[test]
fn a_reply_that_does_not_fit_is_dropped_whole() {
    let program = HeldBackProgram::start();
    let almost_everything = "r".repeat(MOST_WAITING_REPLY_BYTES - NEW_REPLY.len());

    program.input.reply(almost_everything.as_str());
    program.input.reply(REPLY);
    program.input.reply(NEW_REPLY);
    program.input.reply("r");

    let written = program.everything_written_until_the_end();
    assert!(written == almost_everything + NEW_REPLY);
}

#[test]
fn typed_text_and_pastes_between_dropped_replies_arrive_complete_and_in_order() {
    let program = HeldBackProgram::start();
    let paste = "pasted ".repeat(LONG_PASTE_BYTES / "pasted ".len());
    let mut typed = String::new();

    for number in 0..REPLIES_IN_ONE_MEGABYTE / REPLIES_BETWEEN_KEYS {
        let keys = format!("key {number} ");
        program.input.type_in(keys.as_str());
        typed.push_str(&keys);
        for _ in 0..REPLIES_BETWEEN_KEYS {
            program.input.reply(REPLY);
        }
    }
    program.input.type_in(paste.as_str());
    program.input.reply(REPLY);
    program.input.type_in("last key");

    let written = program.everything_written_until_the_end();
    let replies_after_a_key = REPLY.repeat(REPLIES_BETWEEN_KEYS);
    assert!(written.starts_with(&format!("key 0 {replies_after_a_key}key 1 {REPLY}")));
    assert!(written.replace(REPLY, "") == typed + &paste + "last key");
}

#[test]
fn a_program_that_reads_again_gets_new_replies() {
    let program = HeldBackProgram::start();
    send_one_megabyte_of_replies(&program.input);

    drop(program.held_back);

    let give_up = Instant::now() + LONGEST_WAIT;
    while !program.written.text().contains(NEW_REPLY) && Instant::now() < give_up {
        program.input.reply(NEW_REPLY);
        thread::sleep(TIME_BETWEEN_LOOKS);
    }
    assert!(program.written.text().contains(NEW_REPLY));
}

#[test]
fn one_warning_without_the_replies_tells_that_replies_are_dropped() {
    let log = warnings_logged_during(|| {
        let program = HeldBackProgram::start();
        send_one_megabyte_of_replies(&program.input);
    });

    assert_eq!(log.matches(WARNING).count(), 1);
    assert!(!log.contains("24;80"));
}

#[test]
fn replies_to_a_program_that_has_ended_take_no_room() {
    let log = warnings_logged_during(|| {
        let (ends_when_dropped, end) = bounded(0);
        let input = ProgramInput::written_to(Box::new(BrokenKeyboard {
            _ends_when_dropped: ends_when_dropped,
        }));
        input.reply("r".repeat(MOST_WAITING_REPLY_BYTES));
        wait_for_the_end_of_writing(&end);
        send_one_megabyte_of_replies(&input);
    });

    assert!(!log.contains(WARNING));
}

#[cfg(unix)]
mod closed_terminals {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};

    use super::*;

    struct WatchedKeyboard {
        keyboard: Box<dyn Write + Send>,
        begins_to_write: Sender<()>,
    }

    impl Write for WatchedKeyboard {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let _ = self.begins_to_write.try_send(());
            self.keyboard.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.keyboard.flush()
        }
    }

    #[test]
    fn writing_ends_with_the_terminal_of_a_program_that_never_reads() {
        let terminal = native_pty_system().openpty(PtySize::default()).unwrap();
        let mut command = CommandBuilder::new("/bin/sleep");
        command.arg("60");
        let mut program = terminal.slave.spawn_command(command).unwrap();
        drop(terminal.slave);
        let (begins_to_write, beginnings) = bounded(1);
        let input = ProgramInput::written_to(Box::new(WatchedKeyboard {
            keyboard: terminal.master.take_writer().unwrap(),
            begins_to_write,
        }));
        input.type_in("x".repeat(LONG_PASTE_BYTES));
        send_one_megabyte_of_replies(&input);
        beginnings.recv_timeout(LONGEST_WAIT).unwrap();

        program.kill().unwrap();
        program.wait().unwrap();
        drop(terminal.master);
        drop(input);

        while beginnings.recv_timeout(LONGEST_WAIT).is_ok() {}
        assert_eq!(beginnings.try_recv(), Err(TryRecvError::Disconnected));
    }
}
