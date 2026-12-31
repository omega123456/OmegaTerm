use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::terminal_pane::messages::{MatchKeys, PaneLook};
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::settings::{Settings, ThemeName};
use omegaterm_engine::settings::themes::palette_with_changes;

use super::pane_tester::PaneTester;

#[gpui::test]
fn a_new_pane_tells_its_colours_and_size(cx: &mut TestAppContext) {
    let tester = PaneTester::open(cx);

    let requests = tester.take_requests();

    let colours = PaneRequest::UseColours(Arc::new(ColourPalette::default()));
    assert_eq!(requests.first(), Some(&colours));
    let is_resize = |request: &&PaneRequest| matches!(request, PaneRequest::Resize(_));
    assert_eq!(requests.iter().filter(is_resize).count(), 1);
}

#[gpui::test]
fn a_larger_font_leaves_room_for_fewer_cells(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.take_requests();
    let mut settings = Settings::default();
    settings.look.font_size *= 2.0;

    tester.use_settings(&settings);

    let requests = tester.take_requests();
    let [PaneRequest::Resize(size)] = requests.as_slice() else {
        panic!("one new size is expected, not {requests:?}");
    };
    assert!(size.columns < 80 && size.rows < 24);
}

#[gpui::test]
fn new_colours_reach_the_programs(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.take_requests();
    let paper = Arc::new(palette_with_changes(ThemeName::Paper, []));
    let look = PaneLook {
        settings: Arc::default(),
        palette: Arc::clone(&paper),
        match_keys: MatchKeys::default(),
        scroll_to_bottom_keys: None,
    };

    tester.update(|pane, cx| pane.use_look(look, cx));

    assert_eq!(tester.take_requests(), [PaneRequest::UseColours(paper)]);
}

#[gpui::test]
fn losing_the_window_focus_is_told_once(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let focus_changes = |tester: &PaneTester| {
        let requests = tester.take_requests().into_iter();
        requests
            .filter(|request| matches!(request, PaneRequest::ChangeFocus { .. }))
            .collect::<Vec<_>>()
    };
    let gained = PaneRequest::ChangeFocus { is_focused: true };
    assert_eq!(focus_changes(&tester), [gained]);

    tester.cx.deactivate_window();
    tester.cx.run_until_parked();

    let lost = PaneRequest::ChangeFocus { is_focused: false };
    assert_eq!(focus_changes(&tester), [lost]);
}

#[gpui::test]
fn the_zoom_multiplies_the_text_size_and_the_padding(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let mut zoomed = Settings::default();
    zoomed.look.app_zoom = 200;
    let mut enlarged = Settings::default();
    enlarged.look.font_size *= 2.0;
    enlarged.look.pane_padding *= 2;
    tester.use_settings(&enlarged);
    let requests = tester.take_requests();
    let size_when_enlarged = requests.last().cloned();
    tester.use_settings(&Settings::default());
    tester.take_requests();

    tester.use_settings(&zoomed);

    assert!(matches!(size_when_enlarged, Some(PaneRequest::Resize(_))));
    assert_eq!(tester.take_requests().last().cloned(), size_when_enlarged);
}
