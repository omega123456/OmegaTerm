use std::sync::Arc;

use gpui::{Bounds, Pixels, TestAppContext, px, size};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::{LookSettings, Settings, TabRows};
use omegaterm_engine::workspace::state::{NARROWEST_TAB_BAR, WIDEST_TAB_BAR};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, branch_event, project_event};
use crate::support::window_tester::WindowTester;

const ROOM_FOR_EVERYTHING_AT_THE_LARGEST_ZOOM: f32 = 3200.0;
const HALF_A_PIXEL: Pixels = px(0.5);
const SHORT_PROJECT: &str = "shop";
const LONG_PROJECT: &str = "a-project-with-a-name-that-never-ends-because-somebody-liked-words";
const LONG_BRANCH: &str = "feature/a-branch-with-a-name-that-never-ends-either-for-the-same-reason";

struct TitleLineTester<'test> {
    window: WindowTester<'test>,
    pane: PaneId,
}

#[derive(Clone, Copy)]
struct ShownNames<'name> {
    project: &'name str,
    branch: &'name str,
}

impl<'test> TitleLineTester<'test> {
    fn open(cx: &'test mut TestAppContext) -> Self {
        let mut window = WindowTester::open(SampleSetup::default(), cx);
        window.cx.update(|_, cx| cx.set_reduce_motion(true));
        let pane = window.focused_pane();
        window.receive(agent_event(pane, AgentStatus::Working));
        window.split_to_the_right();
        let tab = window.shown_tab().id;
        window.change(|application, cx| {
            application.change_with(|workspace| workspace.with_panes_listed(tab, true), cx);
        });
        Self { window, pane }
    }

    fn show(&mut self, names: ShownNames<'_>) {
        self.window.receive(project_event(self.pane, names.project));
        self.window.receive(branch_event(self.pane, names.branch));
    }

    fn use_look(&mut self, look: LookSettings) {
        let settings = Settings {
            look,
            ..Settings::default()
        };
        self.window
            .receive(Event::SettingsChanged(Arc::new(settings)));
    }

    fn use_tab_bar_width(&mut self, width: f64) {
        self.window.change(|application, cx| {
            application.change_with(|workspace| workspace.with_tab_bar_width(width), cx);
        });
    }

    fn use_window_width(&mut self, width: f32) {
        self.window.cx.simulate_resize(size(px(width), px(760.0)));
        self.window.cx.run_until_parked();
    }

    fn part(&mut self, name: &str) -> Bounds<Pixels> {
        self.window.place_of(&format!("{name}-{}", self.pane))
    }

    fn shows(&mut self, line: &str, part: &str) -> bool {
        let is_drawn = self
            .window
            .is_on_screen(&format!("{line}-{part}-{}", self.pane));
        if !is_drawn {
            return false;
        }
        let title = self.part(&format!("{line}-title"));
        let part = self.part(&format!("{line}-{part}"));
        part.top() < title.bottom()
    }

    fn assert_time_is_whole(&mut self) {
        let row = self.part("pane-row");
        let time = self.part("row-time");
        let title = self.part("row-title");
        assert!(time.right() <= row.right());
        assert!(title.right() <= time.left());
        if self.shows("row", "project") {
            let project = self.part("row-project");
            assert!(title.right() <= project.left());
            assert!(project.right() <= time.left());
        }
    }
}

const SHORT: ShownNames<'static> = ShownNames {
    project: SHORT_PROJECT,
    branch: "main",
};
const LONG: ShownNames<'static> = ShownNames {
    project: LONG_PROJECT,
    branch: LONG_BRANCH,
};

#[gpui::test]
fn the_project_follows_the_title_in_a_row_and_the_time_stays_whole(cx: &mut TestAppContext) {
    let mut tester = TitleLineTester::open(cx);
    tester.use_tab_bar_width(WIDEST_TAB_BAR);
    tester.show(SHORT);
    let whole_title = tester.part("row-title").size.width;
    let whole_time = tester.part("row-time").size.width;
    assert!(tester.shows("row", "project"));

    tester.show(LONG);

    assert!(tester.shows("row", "project"));
    assert_eq!(tester.part("row-title").size.width, whole_title);
    assert_eq!(tester.part("row-time").size.width, whole_time);
    tester.assert_time_is_whole();
}

#[gpui::test]
fn the_project_gives_way_before_the_title_in_a_narrow_tab_bar(cx: &mut TestAppContext) {
    let mut tester = TitleLineTester::open(cx);
    tester.show(LONG);
    tester.use_tab_bar_width(WIDEST_TAB_BAR);
    let whole_title = tester.part("row-title").size.width;
    let whole_time = tester.part("row-time").size.width;

    for width in [340.0, 300.0, 260.0, 220.0, NARROWEST_TAB_BAR] {
        tester.use_tab_bar_width(width);
        let is_title_shortened = tester.part("row-title").size.width < whole_title - HALF_A_PIXEL;

        tester.assert_time_is_whole();
        assert_eq!(tester.part("row-time").size.width, whole_time);
        let gives_way_in_order = !is_title_shortened || !tester.shows("row", "project");
        assert!(gives_way_in_order, "at {width}");
    }
}

#[gpui::test]
fn rows_and_headers_fit_at_every_zoom_step_and_row_height(cx: &mut TestAppContext) {
    let mut tester = TitleLineTester::open(cx);
    tester.use_window_width(ROOM_FOR_EVERYTHING_AT_THE_LARGEST_ZOOM);
    let looks = LookSettings::APP_ZOOM_STEPS
        .into_iter()
        .flat_map(|app_zoom| {
            [TabRows::OneLine, TabRows::TwoLines].map(|tab_rows| LookSettings {
                app_zoom,
                tab_rows,
                ..LookSettings::default()
            })
        });
    for look in looks {
        tester.use_look(look);
        for names in [SHORT, LONG] {
            tester.show(names);
            check_both_ends_of_the_tab_bar(&mut tester);
        }
    }
}

fn check_both_ends_of_the_tab_bar(tester: &mut TitleLineTester<'_>) {
    for width in [NARROWEST_TAB_BAR, WIDEST_TAB_BAR] {
        tester.use_tab_bar_width(width);
        tester.assert_time_is_whole();
        assert!(tester.shows("header", "project"));
        let branch = tester.part("header-branch");
        let first_button = tester.part("split_right");
        assert!(branch.right() <= first_button.left());
    }
}

#[gpui::test]
fn a_header_drops_the_branch_first_and_then_shortens_the_project(cx: &mut TestAppContext) {
    let mut tester = TitleLineTester::open(cx);
    tester.show(ShownNames {
        project: "a-project-with-a-long-name",
        branch: "main",
    });
    tester.use_window_width(1600.0);
    let whole_title = tester.part("header-title").size.width;
    let whole_project = tester.part("header-project").size.width;
    assert!(tester.shows("header", "branch"));

    let mut has_dropped_only_the_branch = false;
    let mut has_shortened_the_project = false;
    for width in (600..1600).rev().step_by(20) {
        tester.use_window_width(f32::from(u16::try_from(width).unwrap()));
        let shows_branch = tester.shows("header", "branch");
        let shows_project = tester.shows("header", "project");
        let has_whole_title = tester.part("header-title").size.width >= whole_title;
        let has_whole_project = tester.part("header-project").size.width >= whole_project;

        assert!(!shows_branch || has_whole_project, "at {width}");
        assert!(!shows_project || has_whole_title, "at {width}");
        has_dropped_only_the_branch |= !shows_branch && shows_project && has_whole_project;
        has_shortened_the_project |= shows_project && !has_whole_project;
    }
    assert!(has_dropped_only_the_branch);
    assert!(has_shortened_the_project);
}

#[gpui::test]
fn a_header_without_git_shows_only_the_project(cx: &mut TestAppContext) {
    let mut tester = TitleLineTester::open(cx);
    tester
        .window
        .receive(project_event(tester.pane, SHORT_PROJECT));

    assert!(tester.shows("header", "project"));
    let branch = format!("header-branch-{}", tester.pane);
    assert!(!tester.window.is_on_screen(&branch));
}
