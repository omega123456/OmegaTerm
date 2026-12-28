use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use omegaterm_engine::shells::module_commands::ModuleSearch;
use tempfile::TempDir;

use crate::running_programs::is_running;
use crate::scripts_to_run::write_program;

const LONG: Duration = Duration::from_secs(5);
const SHORT: Duration = Duration::from_secs(1);
const PRETEND_POWER_SHELL: &str = "#!/bin/sh
echo asked >> \"$USERPROFILE/asked\"
printf 'Compress-Archive\\r\\n\\r\\n%s\\r\\n' \"$PSModulePath\"
";
const NAMES_OF_LARGE_MODULES: usize = 100_000;
const POWER_SHELL_WITH_LARGE_MODULES: &str = "#!/bin/sh
yes Get-MgBetaUserAuthentication | head -n 100000
";
const NO_MODULES: &str = "No-Modules";
const ENDLESS_POWER_SHELL: &str = "#!/bin/sh
[ \"$PSModulePath\" = No-Modules ] && exit
sleep 60 &
echo $$ $! > \"$USERPROFILE/started\"
echo Compress-Archive
wait
";
const POWER_SHELL_THAT_STAYS_AFTER_ITS_ANSWER: &str = "#!/bin/sh
[ \"$PSModulePath\" = No-Modules ] && exit
echo Compress-Archive
exec >&-
sleep 60 &
echo $$ $! > \"$USERPROFILE/started\"
wait
";

fn search_with(home: &Path, power_shell: &str) -> ModuleSearch {
    ModuleSearch {
        power_shell: home.join(power_shell),
        home: home.into(),
        module_path: "Commands-Of-My-Modules".into(),
        patience: LONG,
    }
}

fn let_the_system_scan(search: &ModuleSearch) {
    let first_start = ModuleSearch {
        module_path: NO_MODULES.into(),
        patience: LONG,
        ..search.clone()
    };
    assert!(first_start.commands().is_empty());
}

#[test]
fn the_commands_of_installed_modules_are_listed_once() {
    let home = TempDir::new().unwrap();
    let search = search_with(home.path(), "pretend-power-shell");
    write_program(&search.power_shell, PRETEND_POWER_SHELL);

    let expected = ["Compress-Archive", "Commands-Of-My-Modules"];
    assert_eq!(search.commands(), expected);
    assert_eq!(search.commands(), expected);
    let asked = fs::read_to_string(home.path().join("asked")).unwrap();
    assert_eq!(asked.lines().count(), 1);
}

#[test]
fn the_names_of_very_large_modules_are_listed_in_full() {
    let home = TempDir::new().unwrap();
    let search = search_with(home.path(), "large-power-shell");
    write_program(&search.power_shell, POWER_SHELL_WITH_LARGE_MODULES);

    assert_eq!(search.commands().len(), NAMES_OF_LARGE_MODULES);
}

#[test]
fn a_missing_power_shell_lists_nothing() {
    let home = TempDir::new().unwrap();

    assert!(search_with(home.path(), "missing").commands().is_empty());
}

#[test]
fn a_listing_that_never_ends_is_stopped_with_its_programs() {
    let home = TempDir::new().unwrap();
    let search = ModuleSearch {
        patience: SHORT,
        ..search_with(home.path(), "endless-power-shell")
    };
    write_program(&search.power_shell, ENDLESS_POWER_SHELL);
    let_the_system_scan(&search);

    let started = Instant::now();
    assert!(search.commands().is_empty());
    assert!(started.elapsed() < LONG);
    let programs = fs::read_to_string(home.path().join("started")).unwrap();
    assert_eq!(programs.split_whitespace().count(), 2);
    assert!(!programs.split_whitespace().any(is_running));
}

#[test]
fn a_listing_that_stays_after_its_answer_is_stopped_with_its_programs() {
    let home = TempDir::new().unwrap();
    let search = ModuleSearch {
        patience: SHORT,
        ..search_with(home.path(), "staying-power-shell")
    };
    write_program(&search.power_shell, POWER_SHELL_THAT_STAYS_AFTER_ITS_ANSWER);
    let_the_system_scan(&search);

    assert_eq!(search.commands(), ["Compress-Archive"]);
    let programs = fs::read_to_string(home.path().join("started")).unwrap();
    assert_eq!(programs.split_whitespace().count(), 2);
    assert!(!programs.split_whitespace().any(is_running));
}
