use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{CommandLineKind, ShellId};

use super::pane_tester::PaneTester;
use super::project_names::{latest_branch, wait_for_project, write_repository};
use super::stand_in::{self, StandIn};

const RUNNABLE: u32 = 0o700;
const USUAL_SHELLS: [&str; 2] = ["/bin/bash", "/bin/zsh"];
const START_FILES: [&str; 2] = [".bash_profile", ".zshrc"];
const START_FILE: &str = "
alias far-alias='echo from far away'
PATH=$HOME/bin:$PATH
PS1='far> '
";
const LINUX: &str = r#"#!/bin/sh
for start_script; do :; done
export HOME="${0%/*}/linux" SHELL='LOGIN_SHELL' LANG=en_US.UTF-8
export TMPDIR="$HOME/tmp" PATH=/usr/bin:/bin:/usr/sbin:/sbin
cd "$HOME"
case $* in
    *--exec*) exec 'RECEIVING_SHELL' -c "exec sh -c '$start_script'" ;;
esac
echo "started plainly"
exec /bin/bash --norc --noprofile -i
"#;

struct Linux {
    login_shell: String,
    receiving_shell: String,
    distribution: &'static str,
    settings: Settings,
    start_folder: PathBuf,
}

impl Linux {
    fn with(login_shell: &str) -> Self {
        Self {
            login_shell: login_shell.into(),
            receiving_shell: "/bin/sh".into(),
            distribution: "Ubuntu",
            settings: Settings::default(),
            start_folder: r"C:\Users\me".into(),
        }
    }

    fn script(&self) -> String {
        LINUX
            .replace("LOGIN_SHELL", &self.login_shell)
            .replace("RECEIVING_SHELL", &self.receiving_shell)
    }

    fn start(&self) -> PaneTester {
        stand_in::start(StandIn {
            settings: self.settings.clone(),
            start_folder: Some(self.start_folder.clone()),
            prepare_home: prepare_linux,
            ..StandIn::of(ShellId::Wsl(self.distribution.into()), &self.script())
        })
    }
}

fn prepare_linux(home: &Path) {
    let linux = home.join("linux");
    for folder in ["bin", "tmp", "some folder/inner", "it's"] {
        fs::create_dir_all(linux.join(folder)).unwrap();
    }
    for file in START_FILES {
        fs::write(linux.join(file), START_FILE).unwrap();
    }
    for file in ["some file", ".hidden-file", "plain"] {
        fs::write(linux.join(file), "").unwrap();
    }
    write_program(&linux.join("bin/far-program"), "echo far");
}

fn write_program(file: &Path, text: &str) {
    fs::write(file, format!("#!/bin/sh\n{text}\n")).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(RUNNABLE)).unwrap();
}

fn login_shells() -> Vec<String> {
    let folders = env::var_os("PATH").unwrap_or_default();
    let newer_bash = env::split_paths(&folders)
        .map(|folder| folder.join("bash"))
        .filter(|bash| bash.is_file() && !USUAL_SHELLS.contains(&bash.to_str().unwrap()))
        .map(|bash| bash.to_string_lossy().into_owned())
        .take(1);
    USUAL_SHELLS
        .map(Into::into)
        .into_iter()
        .chain(newer_bash)
        .collect()
}

fn waiting_in(login_shell: &str) -> PaneTester {
    let tester = Linux::with(login_shell).start();
    tester.wait_for_command_line();
    tester
}

#[test]
fn commands_run_once_and_report_their_exit_status() {
    for shell in login_shells() {
        let tester = waiting_in(&shell);
        assert!(
            tester.command_line().starts_with('~'),
            "{}",
            tester.command_line()
        );
        let finished = tester.run("echo one; far-alias; far-program");
        assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
        tester.run("for n in 1 2; do\n\techo \"line $n\"\ndone");
        let failed = tester.run("(exit 7)");
        assert_eq!(failed.exit_status, ExitStatus(7));
        assert!(tester.command_line().contains("✘ 7"));
        let output = tester.output();
        assert!(
            output.contains("far-program\none\nfrom far away\nfar\n"),
            "{shell}\n{output}"
        );
        assert!(
            output.contains("done\nline 1\nline 2\n~\n(exit 7)\n"),
            "{shell}\n{output}"
        );
        assert_eq!(tester.finished_commands().len(), 3);
    }
}
