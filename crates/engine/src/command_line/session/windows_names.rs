use std::path::PathBuf;
use std::thread;

use super::{PaneInput, PaneSession};
use crate::command_line::completions::files::{batch_files_in, exe_files_in};
use crate::contract::shells::ShellId;
use crate::shells::module_commands::ModuleSearch;
use crate::shells::names::ShellNames;
use crate::shells::power_shell::LinkMessage;
use crate::shells::program_environment::environment_of;
use crate::shells::windows_names::WindowsNames;

#[derive(Clone, Debug)]
pub struct NumberedNames {
    pub number: u64,
    pub names: ShellNames,
}

#[derive(Debug, Default)]
pub struct WindowsNamesState {
    reported: Option<WindowsNames>,
    module_commands: Vec<String>,
    last_number: u64,
}

impl WindowsNamesState {
    pub fn program_folders(&self) -> Vec<PathBuf> {
        self.reported.clone().unwrap_or_default().program_folders()
    }

    fn module_path(&self) -> Option<&str> {
        self.reported.as_ref()?.module_path()
    }
}

impl PaneSession {
    pub(super) fn know_cmd_names(&self) {
        let program = self.shell.program();
        let aliases = self.shell.adapter.aliases();
        let inputs = self.setup.links.inputs.clone();
        thread::spawn(move || {
            let names = WindowsNames::of_cmd(environment_of(program), aliases);
            let _ = inputs.send(PaneInput::Link(LinkMessage::Names(names)));
        });
    }

    pub(super) fn know_windows_names(&mut self, names: WindowsNames) {
        if self.windows_names.reported.as_ref() == Some(&names) {
            return;
        }
        let has_new_modules = self.windows_names.module_path() != names.module_path();
        self.windows_names.reported = Some(names);
        if has_new_modules {
            self.look_for_module_commands();
        }
        self.renew_windows_names();
    }

    fn look_for_module_commands(&self) {
        let shell = &self.setup.shell;
        let is_power_shell = matches!(shell.id, ShellId::PowerShell | ShellId::PowerShell7);
        let module_path = self
            .windows_names
            .module_path()
            .filter(|_| is_power_shell)
            .map(Into::into);
        let Some(module_path) = module_path else {
            return;
        };
        let search = ModuleSearch {
            power_shell: shell.program.clone(),
            home: self.setup.places.home.clone(),
            module_path,
        };
        let inputs = self.setup.links.inputs.clone();
        thread::spawn(move || {
            let _ = inputs.send(PaneInput::ModuleCommands(search.commands()));
        });
    }

    pub(super) fn know_module_commands(&mut self, commands: Vec<String>) {
        self.windows_names.module_commands = commands;
        self.renew_windows_names();
    }

    pub(super) fn renew_windows_names(&mut self) {
        let Some(reported) = self.windows_names.reported.clone() else {
            return;
        };
        self.windows_names.last_number += 1;
        let number = self.windows_names.last_number;
        let folders = self.windows_names.program_folders();
        let names = reported.with_commands(&self.windows_names.module_commands);
        let inputs = self.setup.links.inputs.clone();
        thread::spawn(move || {
            let names = names_unknown_to_fish(names.into_shell_names(), &folders);
            let _ = inputs.send(PaneInput::KnowNames(NumberedNames { number, names }));
        });
    }

    pub(super) fn know_latest_names(&mut self, names: NumberedNames) {
        if names.number == self.windows_names.last_number {
            self.know_names(names.names);
        }
    }
}

fn names_unknown_to_fish(mut names: ShellNames, folders: &[PathBuf]) -> ShellNames {
    for name in folders.iter().flat_map(|folder| batch_files_in(folder)) {
        names.add_command(&name);
    }
    let programs: Vec<String> = folders
        .iter()
        .flat_map(|folder| exe_files_in(folder))
        .collect();
    names.leave_out_commands(&programs);
    names
}
