mod agent_hooks;
mod command_line;
mod heavy_output;
mod history;
mod live_checks;
#[cfg(unix)]
mod live_prompt;
#[cfg(unix)]
mod login_notices;
#[cfg(unix)]
mod mac_command_line;
#[cfg(unix)]
mod own_fish;
mod pane_tester;
mod panes;
#[cfg(unix)]
mod panes_on_servers;
#[cfg(unix)]
mod plain_terminals;
#[cfg(unix)]
pub mod privacy;
#[cfg(unix)]
mod programs;
mod project_names;
#[cfg(unix)]
pub mod remote_shells;
#[cfg(windows)]
mod reported_folders;
#[cfg(unix)]
mod resumed_agents;
mod saved_files;
#[cfg(unix)]
mod scripted_agents;
#[cfg(unix)]
mod server_splits;
mod shell_ending;
#[cfg(unix)]
mod shell_restart;
#[cfg(unix)]
mod shells_own_prompt;
#[cfg(unix)]
mod ssh_sessions;
#[cfg(unix)]
pub mod ssh_stand_in;
#[cfg(unix)]
mod stand_in;
#[cfg(unix)]
mod switched_users;
#[cfg(unix)]
mod text_from_servers;
#[cfg(unix)]
mod unusual_folders;
#[cfg(unix)]
pub mod user_stand_ins;
mod viewing;
#[cfg(unix)]
mod windows_command_line;
mod worktrees;
