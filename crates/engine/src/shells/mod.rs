pub mod adapter;
pub mod bash;
pub mod catalogue;
pub mod cmd;
pub mod environment;
pub mod fish;
#[cfg(windows)]
mod linux_distributions;
pub mod module_commands;
pub mod names;
pub mod plain;
pub mod posix_paths;
pub mod power_shell;
#[cfg(windows)]
pub mod private_pipe;
pub mod program_environment;
pub mod remote;
pub mod secret;
pub mod windows_names;
pub mod zsh;
