use omegaterm_engine::contract::layout::{TabBarMode, WindowPlacement};
use omegaterm_engine::workspace::state::Workspace;

use super::support::new_workspace;

const PLACEMENT: WindowPlacement = WindowPlacement {
    left: 10.0,
    top: 20.0,
    width: 1200.0,
    height: 800.0,
    is_maximised: false,
};

fn width_after(workspace: &Workspace, width: f64) -> String {
    let changed = workspace.with_tab_bar_width(width);
    changed.layout().tab_bar.width.to_string()
}

#[test]
fn the_window_and_the_tab_bar_belong_to_the_layout() {
    let workspace = new_workspace()
        .with_window(PLACEMENT)
        .with_tab_bar_mode(TabBarMode::Icons);

    assert_eq!(workspace.layout().window, Some(PLACEMENT));
    assert_eq!(workspace.layout().tab_bar.mode, TabBarMode::Icons);
}

#[test]
fn the_tab_bar_stays_within_its_limits() {
    let workspace = new_workspace();

    assert_eq!(width_after(&workspace, 200.0), "200");
    assert_eq!(width_after(&workspace, 20.0), "180");
    assert_eq!(width_after(&workspace, 900.0), "360");
    assert_eq!(width_after(&workspace, f64::NAN), "248");
}
