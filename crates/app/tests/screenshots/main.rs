#![cfg(target_os = "macos")]

mod alerts;
mod icons;
mod main_window;
mod panes;
#[path = "../integration/support/sample_application.rs"]
mod sample_application;
mod sample_window;
mod settings_panel;
mod support;
mod tab_bar;
mod terminal_pane;
mod window;
