use std::fs;

use gpui::TestAppContext;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::layout::{
    ColourOwner, GROUP_COLOURS, Layout, LayoutPane, OwnColours, TabBarMode, TabIcon,
    WindowPlacement,
};
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};
use tempfile::TempDir;

use super::live_app::{LiveApp, full_path};

const PLACEMENT: WindowPlacement = WindowPlacement {
    left: 30.0,
    top: 50.0,
    width: 1000.0,
    height: 700.0,
    is_maximised: false,
};

#[gpui::test]
fn everything_but_the_programs_comes_back_after_a_restart(cx: &mut TestAppContext) {
    let files = TempDir::new().unwrap();
    let home = full_path(files.path());
    let project = home.join("project");
    fs::create_dir(&project).unwrap();
    let mut app = LiveApp::start_in(&home, cx);
    app.wait_for_every_shell();
    app.enter("cd project");
    app.wait_until("the folder has changed", |application| {
        let pane = application.workspace().focused_pane().unwrap();
        pane.folder.ends_with("project")
    });
    arrange(&mut app);
    app.wait_for_every_shell();
    let before = app.workspace();
    app.end();

    let mut app = LiveApp::start_in(&home, cx);
    app.wait_for_every_shell();
    let after = app.workspace();
    app.end();

    assert_eq!(shape_of(before.layout()), shape_of(after.layout()));
    let old_panes = before.all_panes();
    assert!(
        after
            .all_panes()
            .iter()
            .all(|pane| !old_panes.contains(pane))
    );
    assert!(
        folders_in(after.layout())
            .iter()
            .any(|folder| folder.ends_with("project"))
    );
}

#[gpui::test]
fn an_automatic_name_follows_cd_and_a_typed_one_stays_after_a_restart(cx: &mut TestAppContext) {
    let files = TempDir::new().unwrap();
    let home = full_path(files.path());
    let repository = home.join("shop/.git");
    fs::create_dir_all(home.join("shop/src")).unwrap();
    fs::create_dir(&repository).unwrap();
    fs::write(repository.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let mut app = LiveApp::start_in(&home, cx);
    app.wait_for_every_shell();
    app.change(|application, cx| {
        let tab = application.workspace().active_tab().unwrap().id;
        application.change_with(|workspace| workspace.with_renamed_tab(tab, "Terminal"), cx);
        application.open_default_tab(cx);
    });
    app.wait_for_every_shell();
    app.enter("cd shop/src");
    app.wait_until("the tab is named after the project", |application| {
        application.workspace().active_tab().unwrap().name == "shop"
    });
    app.end();

    let mut app = LiveApp::start_in(&home, cx);
    app.wait_until("the project is read again", |application| {
        let names = application.workspace().layout().tabs.iter();
        names.map(|tab| tab.name.as_str()).eq(["Terminal", "shop"])
    });
    app.end();
}

fn arrange(app: &mut LiveApp<'_>) {
    let pane = app.focused_pane();
    let beside = Neighbour {
        pane,
        edge: Edge::Right,
    };
    app.change(|application, cx| application.split_pane(beside, cx));
    app.change(|application, cx| {
        application.change_with(
            |workspace| {
                let tab = workspace.active_tab().unwrap().id;
                let grouped = workspace.with_tab_in_new_group(tab);
                let group = grouped.layout().groups[0].id;
                grouped
                    .with_renamed_tab(tab, "Work")
                    .with_tab_icon(tab, Some(TabIcon::Flask))
                    .with_renamed_group(group, "Projects")
                    .with_group_colour(group, GROUP_COLOURS[3])
                    .with_own_colours(OwnColours {
                        owner: ColourOwner::Tab(tab),
                        colours: ColourChanges::from([(
                            ColourRole::Background,
                            Colour::from_hex(0x10_20_30),
                        )]),
                    })
                    .with_divider_moved(pane, Edge::Left)
                    .with_tab_bar_width(300.0)
                    .with_tab_bar_mode(TabBarMode::Open)
                    .with_window(PLACEMENT)
            },
            cx,
        );
    });
}

fn folders_in(layout: &Layout) -> Vec<std::path::PathBuf> {
    layout
        .tabs
        .iter()
        .flat_map(|tab| tab.splits.panes())
        .map(|pane| pane.folder.clone())
        .collect()
}

fn shape_of(layout: &Layout) -> Layout {
    use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};

    let mut shape = layout.clone();
    let same_group = GroupId::from_number(0);
    shape.active_tab = shape.active_tab.map(|_| TabId::from_number(0));
    for group in &mut shape.groups {
        group.id = same_group;
    }
    for tab in &mut shape.tabs {
        let focused = tab.focused_pane;
        tab.id = TabId::from_number(0);
        tab.group = tab.group.map(|_| same_group);
        tab.focused_pane = PaneId::from_number(0);
        tab.splits = tab.splits.with_each_pane(&|pane| LayoutPane {
            id: PaneId::from_number(u64::from(pane.id == focused)),
            ..pane.clone()
        });
    }
    shape
}
