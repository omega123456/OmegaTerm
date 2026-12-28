pub mod agent_offers;
pub mod app_menu;
pub mod arc_turn;
pub mod bringing_layouts;
pub mod changing;
pub mod command_palette;
pub mod counted;
pub mod engine_link;
pub mod events;
pub mod feedback;
mod first_start;
pub mod link_opening;
pub mod login_texts;
pub mod naming_layouts;
mod notices;
pub mod open_list;
pub mod opening_agents;
pub mod own_folders;
pub mod pane_state;
pub mod project_commands;
pub mod questions;
mod quitting;
mod receiving;
pub mod server_splits;
pub mod settings_view;
pub mod shell_choice;
mod shown_settings;
pub mod single_copy;
pub mod spoken;
mod start_time;
pub mod starting;
pub mod state;
pub mod stored_layouts;
mod strip_answers;
pub mod system_link;
pub mod waiting_events;
pub mod whereabouts;
pub mod window_placement;
pub mod worktrees;

use std::env;
use std::io::{self, Write as _};
use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command;
use std::time::Instant;

use anyhow::{Context as _, ensure};
use gpui::App;
use omegaterm_engine::agents::hooks::reporter::ReportCall;
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::logging::{self, RunningLog};

use crate::appearance::{follow_reduced_motion, keep_letters_as_thin_as_designed};
use crate::bundled_assets::{self, BundledAssets};
use crate::terminal_pane::keys::give_back_keys_that_gpui_kit_takes;
#[cfg(windows)]
use crate::updates::helper::HelperCall;
use crate::updates::start::{InstalledCopy, StartStep};
use crate::window::menus::bind_choice_keys;

use own_folders::AppIdentity;
use single_copy::Start;
use starting::StartingCopy;

pub fn run() {
    if let Some(call) = ReportCall::from_arguments(env::args_os().skip(1)) {
        let _ = io::stdout().write_all(call.carry_out().as_bytes());
        return;
    }
    if let Err(problem) = start_or_help() {
        eprintln!("omegaTerm did not start: {problem:#}");
    }
}

#[cfg(windows)]
fn start_or_help() -> anyhow::Result<()> {
    let helper_call = HelperCall::from_arguments(env::args_os().skip(1));
    helper_call.map_or_else(start_first_copy, |call| help_with_update(&call))
}

#[cfg(target_os = "macos")]
fn start_or_help() -> anyhow::Result<()> {
    start_first_copy()
}

fn home_folder() -> anyhow::Result<PathBuf> {
    env::home_dir().context("there is no home folder")
}

#[cfg(windows)]
fn help_with_update(call: &HelperCall) -> anyhow::Result<()> {
    let folders = own_folders::prepare(&call.program, &home_folder()?)?;
    let other_copies_stay_closed = single_copy::keep_other_copies_closed(&folders)?;
    let running_log = start_log(&folders);
    if let Err(problem) = call.carry_out(&folders) {
        log::error!("The update was not finished: {problem}");
    }
    drop(running_log);
    drop(other_copies_stay_closed);
    Command::new(&call.program).spawn()?;
    Ok(())
}

fn start_first_copy() -> anyhow::Result<()> {
    let started = Instant::now();
    let program = env::current_exe()?;
    let has_its_files = own_folders::has_its_files(&program);
    ensure!(has_its_files, "the bundled programs are missing");
    let folders = own_folders::prepare(&program, &home_folder()?)?;
    let Start::OnlyCopy(running_copy) = single_copy::claim(&folders)? else {
        return Ok(());
    };
    let _running_log = start_log(&folders).inspect_err(|problem| eprintln!("No log: {problem:#}"));
    let installed = InstalledCopy::of_current_program()?;
    let step = installed
        .as_ref()
        .map(|copy| copy.install_saved_update(&folders))
        .unwrap_or_default();
    match step {
        StartStep::OpenNewVersion(installation) => {
            drop(running_copy);
            installation.open_again()?;
        }
        StartStep::LeaveToHelper => {}
        StartStep::OpenWindow(update) => show_app(StartingCopy {
            identity: AppIdentity::of_program(&program),
            folders,
            running_copy: *running_copy,
            update,
            is_installed: installed.is_some(),
            started,
        }),
    }
    Ok(())
}

fn start_log(folders: &PersonalFolders) -> anyhow::Result<RunningLog> {
    Ok(logging::start(folders)?)
}

fn show_app(starting_copy: StartingCopy) {
    gpui_platform::application()
        .with_assets(BundledAssets)
        .run(move |cx| {
            let identity = starting_copy.identity;
            cx.set_app_identity(identity.identifier, identity.name);
            prepare(cx);
            follow_reduced_motion(cx);
            if let Err(problem) = starting::start(starting_copy, cx) {
                log::error!("omegaTerm did not start: {problem:#}");
                cx.quit();
            }
        });
}

pub fn prepare(cx: &mut App) {
    keep_letters_as_thin_as_designed();
    gpui_component::init(cx);
    give_back_keys_that_gpui_kit_takes(cx);
    bind_choice_keys(cx);
    if let Err(problem) = bundled_assets::load_fonts(cx) {
        log::error!("The bundled font did not load: {problem:#}");
    }
}
