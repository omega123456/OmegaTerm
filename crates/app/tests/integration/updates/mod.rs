#[cfg(target_os = "macos")]
mod app_replacement;
mod check_times;
mod downloading;
mod feed_server;
mod installer_guard;
mod installing;
mod looking;
#[cfg(target_os = "macos")]
mod privileged_exchange;
mod restarting;
mod saved_file;
mod signed_package;
mod update_tester;
