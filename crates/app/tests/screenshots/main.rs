#![cfg(target_os = "macos")]

mod alerts;
mod icons;
mod main_window;
mod panes;
mod project_names;
#[path = "../integration/support/sample_events.rs"]
mod sample_events;
mod sample_window;
mod servers;
mod settings_panel;
mod shell_marks;
mod stored_layouts;
mod support;
mod tab_bar;
mod terminal_pane;
mod window;
mod worktrees;
