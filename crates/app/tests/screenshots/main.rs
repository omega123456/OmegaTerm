#![cfg(target_os = "macos")]

mod agent_overview;
mod alerts;
mod background_agents;
mod icons;
mod main_window;
mod panes;
mod project_commands;
#[path = "../integration/support/sample_events.rs"]
mod sample_events;
mod sample_window;
mod sample_worktrees;
mod scene;
mod settings_panel;
mod shell_marks;
mod stored_layouts;
mod support;
mod tab_bar;
mod terminal_pane;
mod window;
mod worktrees;
