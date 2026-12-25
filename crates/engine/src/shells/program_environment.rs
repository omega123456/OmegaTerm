use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

const VALUE_SEPARATOR: char = '=';

pub fn environment_of(program: Option<u32>) -> BTreeMap<String, String> {
    program
        .and_then(read_environment)
        .unwrap_or_else(own_environment)
}

pub fn read_environment(program: u32) -> Option<BTreeMap<String, String>> {
    let program = Pid::from_u32(program);
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[program]),
        true,
        ProcessRefreshKind::nothing().with_environ(UpdateKind::Always),
    );
    let variables: BTreeMap<String, String> = system
        .process(program)?
        .environ()
        .iter()
        .filter_map(name_and_value)
        .collect();
    (!variables.is_empty()).then_some(variables)
}

fn name_and_value(variable: &OsString) -> Option<(String, String)> {
    let variable = variable.to_string_lossy();
    let (name, value) = variable.split_once(VALUE_SEPARATOR)?;
    (!name.is_empty()).then(|| (name.into(), value.into()))
}

fn own_environment() -> BTreeMap<String, String> {
    let to_text = |text: OsString| text.to_string_lossy().into_owned();
    env::vars_os()
        .map(|(name, value)| (to_text(name), to_text(value)))
        .collect()
}
