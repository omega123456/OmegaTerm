#[cfg(unix)]
mod bash;
mod checks;
mod checks_elsewhere;
#[cfg(windows)]
mod cmd;
mod commands;
#[cfg(windows)]
mod linux;
#[cfg(unix)]
mod mac_checks;
mod passage;
#[cfg(windows)]
mod power_shell;
#[cfg(windows)]
mod power_shell_7;
mod server;
mod switched_users;
#[cfg(windows)]
mod windows_checks;
#[cfg(unix)]
mod zsh;

macro_rules! live_checks {
    ($checks:ident, $commands:expr => $($check:ident),+ $(,)?) => {
        $(
            #[test]
            fn $check() {
                super::$checks::$check(&$commands);
            }
        )+
    };
}

use live_checks;
