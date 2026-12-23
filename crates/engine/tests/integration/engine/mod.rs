mod command_line;
mod heavy_output;
mod history;
mod live_checks;
#[cfg(unix)]
mod mac_command_line;
#[cfg(unix)]
mod own_fish;
mod pane_tester;
mod panes;
#[cfg(unix)]
mod plain_terminals;
#[cfg(unix)]
mod privacy;
#[cfg(unix)]
mod programs;
mod project_names;
#[cfg(unix)]
mod remote_shells;
mod saved_files;
#[cfg(unix)]
mod scripted_agents;
mod shell_ending;
#[cfg(unix)]
mod shell_restart;
#[cfg(unix)]
mod shells_own_prompt;
#[cfg(unix)]
mod ssh_sessions;
#[cfg(unix)]
mod ssh_stand_in;
#[cfg(unix)]
mod stand_in;
#[cfg(unix)]
mod unusual_folders;
mod viewing;
#[cfg(unix)]
mod windows_command_line;
