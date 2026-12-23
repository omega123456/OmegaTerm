use omegaterm_engine::contract::shells::{CommandLineKind, Platform, ShellId, UnknownShell};

struct ExpectedShell {
    id: ShellId,
    name: &'static str,
    label: &'static str,
    platform: Platform,
    command_line: CommandLineKind,
}

const fn mac_shell(
    id: ShellId,
    name: &'static str,
    command_line: CommandLineKind,
) -> ExpectedShell {
    ExpectedShell {
        id,
        name,
        label: name,
        platform: Platform::Mac,
        command_line,
    }
}

fn windows_shell(id: ShellId, name: &'static str, label: &'static str) -> ExpectedShell {
    ExpectedShell {
        id,
        name,
        label,
        platform: Platform::Windows,
        command_line: CommandLineKind::HiddenFish,
    }
}

fn plain_windows_shell(id: ShellId, name: &'static str, label: &'static str) -> ExpectedShell {
    ExpectedShell {
        command_line: CommandLineKind::Plain,
        ..windows_shell(id, name, label)
    }
}

fn expected_shells() -> Vec<ExpectedShell> {
    vec![
        mac_shell(ShellId::Zsh, "zsh", CommandLineKind::HiddenFish),
        mac_shell(ShellId::Bash, "bash", CommandLineKind::HiddenFish),
        mac_shell(ShellId::Fish, "fish", CommandLineKind::OwnFish),
        windows_shell(ShellId::PowerShell, "powershell", "PowerShell"),
        windows_shell(ShellId::PowerShell7, "pwsh", "PowerShell 7"),
        windows_shell(ShellId::Cmd, "cmd", "cmd"),
        plain_windows_shell(ShellId::GitBash, "git_bash", "Git Bash"),
        plain_windows_shell(ShellId::Wsl("Ubuntu".into()), "wsl:Ubuntu", "Ubuntu (WSL)"),
    ]
}

#[test]
fn every_shell_is_described_as_in_the_new_tab_menu() {
    for shell in expected_shells() {
        assert_eq!(shell.id.to_string(), shell.name);
        assert_eq!(shell.id.label(), shell.label);
        assert!(ShellId::is_label(shell.label));
        assert_eq!(shell.id.platform(), shell.platform);
        assert_eq!(shell.id.command_line(), shell.command_line);
        assert_eq!(ShellId::try_from(shell.name.to_string()), Ok(shell.id));
    }
}

#[test]
fn unknown_shell_names_are_refused() {
    for name in ["tcsh", "wsl:", "", "Zsh"] {
        let refused = ShellId::try_from(name.to_string());
        assert_eq!(refused, Err(UnknownShell(name.into())));
    }
}

#[test]
fn the_current_platform_matches_this_computer() {
    assert_eq!(Platform::current() == Platform::Windows, cfg!(windows));
}
