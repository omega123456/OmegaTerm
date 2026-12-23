use std::mem::zeroed;

use libc::{
    ECHO, ICANON, ICRNL, IEXTEN, ISIG, IXON, STDIN_FILENO, TCSANOW, VMIN, VTIME, tcgetattr,
    tcsetattr, termios,
};

pub struct TypingMode {
    before: termios,
}

impl TypingMode {
    pub fn without_echo() -> Self {
        let mut mode = unsafe { zeroed::<termios>() };
        let result = unsafe { tcgetattr(STDIN_FILENO, &raw mut mode) };
        assert_eq!(result, 0, "the settings of the terminal could not be read");
        let before = mode;
        mode.c_lflag &= !(ICANON | ECHO | ISIG | IEXTEN);
        mode.c_iflag &= !(ICRNL | IXON);
        mode.c_cc[VMIN] = 1;
        mode.c_cc[VTIME] = 0;
        assert!(is_used(&mode), "the terminal could not stop its echo");
        Self { before }
    }
}

impl Drop for TypingMode {
    fn drop(&mut self) {
        if !is_used(&self.before) {
            eprintln!("the settings of the terminal could not be brought back");
        }
    }
}

fn is_used(mode: &termios) -> bool {
    unsafe { tcsetattr(STDIN_FILENO, TCSANOW, mode) == 0 }
}
