use gpui::AssetSource;
use omegaterm_app::bundled_assets::BundledAssets;

const OWN_ICON_COUNT: usize = 34;

#[test]
fn own_icons_are_listed_and_readable() {
    let icon_paths = BundledAssets.list("omegaterm/").unwrap();

    assert_eq!(icon_paths.len(), OWN_ICON_COUNT);
    for icon_path in icon_paths {
        assert!(BundledAssets.load(&icon_path).unwrap().is_some());
    }
}

#[test]
fn icons_of_gpui_kit_are_still_available() {
    let icon = BundledAssets.load("icons/chevron-down.svg").unwrap();

    assert!(icon.is_some());
}

#[test]
fn a_missing_icon_is_noticed() {
    assert!(
        BundledAssets
            .load("omegaterm/tab/rocket.svg")
            .unwrap()
            .is_none()
    );
}
