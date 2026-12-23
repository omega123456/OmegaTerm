#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::TypingMode;
#[cfg(windows)]
pub use windows::TypingMode;
