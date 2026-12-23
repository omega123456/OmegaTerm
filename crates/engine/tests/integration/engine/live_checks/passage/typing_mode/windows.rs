use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Console::{
    CONSOLE_MODE, ENABLE_ECHO_INPUT, ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT,
    ENABLE_VIRTUAL_TERMINAL_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE, SetConsoleMode,
};

pub struct TypingMode {
    keyboard: HANDLE,
    before: CONSOLE_MODE,
}

impl TypingMode {
    pub fn without_echo() -> Self {
        let keyboard = unsafe { GetStdHandle(STD_INPUT_HANDLE) }.unwrap();
        let mut before = CONSOLE_MODE::default();
        unsafe { GetConsoleMode(keyboard, &raw mut before) }.unwrap();
        let left_out = ENABLE_ECHO_INPUT | ENABLE_LINE_INPUT | ENABLE_PROCESSED_INPUT;
        let mode = (before & !left_out) | ENABLE_VIRTUAL_TERMINAL_INPUT;
        unsafe { SetConsoleMode(keyboard, mode) }.unwrap();
        Self { keyboard, before }
    }
}

impl Drop for TypingMode {
    fn drop(&mut self) {
        if unsafe { SetConsoleMode(self.keyboard, self.before) }.is_err() {
            eprintln!("the settings of the terminal could not be brought back");
        }
    }
}
