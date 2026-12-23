use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use omegaterm_engine::shells::module_commands::ModuleSearch;
use tempfile::TempDir;

const RUNNABLE: u32 = 0o700;
const PRETEND_POWER_SHELL: &str = "#!/bin/sh
echo asked >> \"$USERPROFILE/asked\"
printf 'Compress-Archive\\r\\n\\r\\n%s\\r\\n' \"$PSModulePath\"
";

fn search_with(home: &Path, power_shell: &str) -> ModuleSearch {
    ModuleSearch {
        power_shell: home.join(power_shell),
        home: home.into(),
        module_path: "Commands-Of-My-Modules".into(),
    }
}

#[test]
fn the_commands_of_installed_modules_are_listed_once() {
    let home = TempDir::new().unwrap();
    let search = search_with(home.path(), "pretend-power-shell");
    fs::write(&search.power_shell, PRETEND_POWER_SHELL).unwrap();
    fs::set_permissions(&search.power_shell, fs::Permissions::from_mode(RUNNABLE)).unwrap();

    let expected = ["Compress-Archive", "Commands-Of-My-Modules"];
    assert_eq!(search.commands(), expected);
    assert_eq!(search.commands(), expected);
    let asked = fs::read_to_string(home.path().join("asked")).unwrap();
    assert_eq!(asked.lines().count(), 1);
}

#[test]
fn a_missing_power_shell_lists_nothing() {
    let home = TempDir::new().unwrap();

    assert!(search_with(home.path(), "missing").commands().is_empty());
}
