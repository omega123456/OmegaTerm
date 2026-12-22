pub mod adapter;
pub mod bash;
pub mod catalogue;
pub mod cmd;
pub mod environment;
#[cfg(windows)]
mod linux_distributions;
pub mod names;
pub mod plain;
pub mod posix_paths;
pub mod power_shell;
#[cfg(windows)]
pub mod private_pipe;
pub mod secret;
pub mod zsh;
