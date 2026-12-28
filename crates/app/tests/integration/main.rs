mod actions;
mod agent_overview;
mod alerts;
mod appearance;
mod application;
mod background_agents;
mod bundled_assets;
mod command_palette;
mod icons;
mod main_window;
mod panes;

#[cfg(unix)]
#[path = "../../../engine/tests/integration/scripts_to_run.rs"]
mod scripts_to_run;
mod settings_panel;
mod stored_layouts;
mod support;
mod tab_bar;
mod terminal_pane;
mod updates;
mod window;
