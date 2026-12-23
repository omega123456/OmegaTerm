use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{Layout, NameOrigin, Tab};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::split_tree::Edge;
use omegaterm_engine::workspace::state::Workspace;

use super::support::{
    active_panes, active_tab, focused, new_panes, new_workspace, split, tab_names, with_named_tabs,
};

fn named_after_one_project(workspace: &Workspace) -> Workspace {
    workspace.with_automatic_names(|_| Some("omegaTerm".into()))
}

fn restored_with_old_name(name: &str) -> Workspace {
    let saved = new_workspace().layout().clone();
    let old_tab = Tab {
        name: name.into(),
        name_origin: None,
        ..saved.tabs[0].clone()
    };
    let old_layout = Layout {
        tabs: vec![old_tab],
        ..saved
    };
    Workspace::restore(&old_layout, new_panes()).workspace
}

#[test]
fn an_automatic_name_follows_the_focused_pane() {
    let workspace = new_workspace();
    let two = split(&workspace, focused(&workspace), Edge::Right);
    let panes = active_panes(&two);
    let left = panes[0];
    let name_of = |pane: PaneId| {
        let name = match pane == left {
            true => "omegaTerm",
            false => "AxoPane",
        };
        Some(name.into())
    };

    let on_the_right = two.with_automatic_names(name_of);
    let on_the_left = two.with_focused_pane(left).with_automatic_names(name_of);

    assert_eq!(tab_names(&on_the_right), ["AxoPane"]);
    assert_eq!(tab_names(&on_the_left), ["omegaTerm"]);
}

#[test]
fn a_typed_name_stays_even_when_it_looks_automatic() {
    for typed in ["Dev server", "Terminal", "New agent", "omegaTerm copy"] {
        let workspace = new_workspace();
        let renamed = workspace.with_renamed_tab(active_tab(&workspace), &format!("  {typed} "));

        let restarted = Workspace::restore(renamed.layout(), new_panes()).workspace;

        assert_eq!(tab_names(&named_after_one_project(&renamed)), [typed]);
        assert_eq!(tab_names(&named_after_one_project(&restarted)), [typed]);
    }
}

#[test]
fn clearing_the_name_brings_the_automatic_one_back() {
    let workspace = with_named_tabs(&["Dev server"]);

    let cleared = workspace.with_renamed_tab(active_tab(&workspace), "   ");

    assert_eq!(tab_names(&named_after_one_project(&cleared)), ["omegaTerm"]);
}

#[test]
fn a_tab_whose_project_is_not_known_yet_keeps_its_name() {
    let named = named_after_one_project(&new_workspace());

    let without_project = named.with_automatic_names(|_| None);

    assert_eq!(tab_names(&without_project), ["omegaTerm"]);
}

#[test]
fn a_copy_of_an_automatic_name_is_automatic_too() {
    let named = named_after_one_project(&new_workspace());

    let copied = named.duplicate_tab(active_tab(&named)).workspace;

    assert_eq!(tab_names(&copied), ["omegaTerm", "omegaTerm"]);
    let moved = copied.with_automatic_names(|_| Some("AxoPane".into()));
    assert_eq!(tab_names(&moved), ["AxoPane", "AxoPane"]);
}

#[test]
fn a_copy_of_a_typed_name_stays() {
    let named = with_named_tabs(&["Dev server"]);

    let copied = named.duplicate_tab(active_tab(&named)).workspace;

    assert_eq!(
        tab_names(&named_after_one_project(&copied)),
        ["Dev server", "Dev server copy"]
    );
}

#[test]
fn a_reopened_tab_keeps_the_kind_of_name_it_had() {
    let named = with_named_tabs(&["Dev server"]);
    let with_automatic = named.open_tab(&ShellId::Zsh, None).workspace;
    let automatic_tab = active_tab(&with_automatic);
    let typed_tab = with_automatic.layout().tabs[0].id;

    for closed in [automatic_tab, typed_tab] {
        let reopened = with_automatic
            .close_tab(closed)
            .workspace
            .reopen_closed()
            .workspace;
        assert_eq!(
            tab_names(&named_after_one_project(&reopened)),
            ["Dev server", "omegaTerm"]
        );
    }
}

#[test]
fn a_pane_moved_to_its_own_tab_gets_an_automatic_name() {
    let named = with_named_tabs(&["Dev server"]);
    let two = split(&named, focused(&named), Edge::Right);

    let moved = two.with_pane_in_own_tab(focused(&two));

    assert_eq!(
        tab_names(&named_after_one_project(&moved)),
        ["Dev server", "omegaTerm"]
    );
}

#[test]
fn the_names_older_versions_gave_are_automatic() {
    let given_names = [
        "Terminal",
        "New agent",
        "Terminal copy",
        "New agent copy copy",
        "zsh",
        "zsh copy",
        "bash",
        "fish",
        "PowerShell",
        "PowerShell 7",
        "cmd",
        "Git Bash",
        "Git Bash copy",
        "Ubuntu-24.04 (WSL)",
        "Ubuntu-24.04 (WSL) copy",
    ];
    for name in given_names {
        let restored = restored_with_old_name(name);
        assert_eq!(tab_names(&restored), [name]);
        assert_eq!(
            tab_names(&named_after_one_project(&restored)),
            ["omegaTerm"]
        );
    }
}

#[test]
fn every_other_name_from_an_older_version_is_the_persons() {
    let typed_names = [
        "Dev server",
        "Dev server copy",
        "Terminal 2",
        "copy",
        "zsh 2",
        "git_bash",
        " (WSL)",
    ];
    for name in typed_names {
        let restored = restored_with_old_name(name);
        let origin = restored.active_tab().unwrap().name_origin;
        assert_eq!(origin, Some(NameOrigin::Person));
        assert_eq!(tab_names(&named_after_one_project(&restored)), [name]);
    }
}
