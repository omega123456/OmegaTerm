use gpui::{AssetSource, SharedString};
use omegaterm_app::bundled_assets::BundledAssets;
use omegaterm_app::icons::{
    ControlIcon, agent_icon_path, control_icon_path, status_mark_path, tab_icon_path,
};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::layout::TabIcon;

fn is_drawing(icon_path: SharedString) -> bool {
    BundledAssets
        .load(&icon_path)
        .unwrap()
        .is_some_and(|drawing| drawing.starts_with(b"<svg"))
}

#[test]
fn known_agent_icons_have_drawings_and_other_agents_keep_their_badges() {
    for agent_id in ["agy", "claude", "codex", "gemini", "pi"] {
        let path = agent_icon_path(agent_id).unwrap();
        assert_eq!(path.as_ref(), format!("omegaterm/agent/{agent_id}.svg"));
        assert!(is_drawing(path));
    }
    assert!(agent_icon_path("cline").is_none());
}

#[test]
fn every_icon_and_status_mark_has_a_drawing() {
    let tab_icons = TabIcon::ALL.iter().map(|icon| tab_icon_path(*icon));
    let control_icons = ControlIcon::ALL.iter().map(|icon| control_icon_path(*icon));
    let status_marks = AgentStatus::ALL
        .iter()
        .map(|status| status_mark_path(*status));

    assert!(
        tab_icons
            .chain(control_icons)
            .chain(status_marks)
            .all(is_drawing)
    );
}
