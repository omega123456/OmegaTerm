mod agents;
mod command_line;
mod contract;
mod elapsed;
mod engine;
mod folders;
mod git;
mod git_branch;
mod git_changes;
mod logging;
mod network_paths;
mod project;
mod project_commands;
mod read_only_file;
mod real_repository;
mod repository_settings;
#[cfg(unix)]
mod running_programs;
#[cfg(unix)]
mod scripts_to_run;
mod settings;
#[cfg(unix)]
mod shell_checks;
mod shells;
mod terminal;
mod workspace;
mod worktrees;
