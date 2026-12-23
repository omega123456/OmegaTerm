use gpui::{Modifiers, MouseButton, MouseDownEvent, TestAppContext};
use omegaterm_app::terminal_pane::messages::PaneMessage;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::snapshot::{CellRange, Link, LinkTarget};

use super::pane_tester::{PaneTester, output_point, pressed};
use super::snapshots::output;

const ADDRESS: &str = "https://example.com/docs";

fn link_to(target: LinkTarget) -> PaneEvent {
    PaneEvent::LinkFound(Some(Link {
        range: CellRange {
            first: output_point(0, 4),
            last: output_point(0, 27),
        },
        target,
    }))
}

fn link_to_address() -> PaneEvent {
    link_to(LinkTarget::Address(ADDRESS.into()))
}

struct LinkTester {
    tester: PaneTester,
    opening_key: Modifiers,
}

impl LinkTester {
    fn open(cx: &mut TestAppContext) -> Self {
        let opening_key = cx.read(Modifiers::secondary_key);
        let mut tester = PaneTester::open(cx);
        tester.show(output(&["see https://example.com/docs for more"]));
        tester.take_requests();
        Self {
            tester,
            opening_key,
        }
    }

    fn point_at(&mut self, column: u16) {
        let position = self.tester.cell(0, column);
        self.tester.move_mouse(position, self.opening_key);
    }

    fn click(&mut self, column: u16) {
        let position = self.tester.cell(0, column);
        self.tester.press_mouse(MouseDownEvent {
            modifiers: self.opening_key,
            ..pressed(MouseButton::Left, position)
        });
        self.tester.release_mouse(MouseButton::Left, position);
    }

    fn opened_address(&self) -> Option<String> {
        self.chosen_targets()
            .into_iter()
            .find_map(|target| match target {
                LinkTarget::Address(address) => Some(address),
                LinkTarget::File { .. } => None,
            })
    }

    fn chosen_targets(&self) -> Vec<LinkTarget> {
        self.tester
            .take_messages()
            .into_iter()
            .filter_map(|message| match message {
                PaneMessage::LinkChosen(target) => Some(target),
                _ => None,
            })
            .collect()
    }
}

#[gpui::test]
fn a_click_with_the_opening_key_opens_an_address(cx: &mut TestAppContext) {
    let mut links = LinkTester::open(cx);

    links.point_at(10);
    let question = PaneRequest::FindLink(output_point(0, 10));
    assert_eq!(links.tester.take_requests(), [question]);
    links.tester.receive(link_to_address());
    links.click(10);

    assert_eq!(links.opened_address().as_deref(), Some(ADDRESS));
    assert!(links.tester.take_requests().is_empty());
}

#[gpui::test]
fn a_click_before_the_answer_opens_the_link_when_it_arrives(cx: &mut TestAppContext) {
    let mut links = LinkTester::open(cx);

    links.point_at(10);
    links.click(10);
    assert_eq!(links.opened_address(), None);
    links.tester.receive(link_to_address());

    assert_eq!(links.opened_address().as_deref(), Some(ADDRESS));
}

#[gpui::test]
fn a_click_on_a_file_passes_its_path_on(cx: &mut TestAppContext) {
    let mut links = LinkTester::open(cx);
    let file = LinkTarget::File {
        path: "/project/main.rs".into(),
        position: None,
    };

    links.point_at(10);
    links.tester.receive(link_to(file.clone()));
    links.click(10);

    assert_eq!(links.chosen_targets(), [file]);
}

#[gpui::test]
fn a_click_without_the_opening_key_opens_nothing(cx: &mut TestAppContext) {
    let mut links = LinkTester::open(cx);
    links.point_at(10);
    links.tester.receive(link_to_address());

    links.opening_key = Modifiers::none();
    links.point_at(10);
    links.click(10);

    assert_eq!(links.opened_address(), None);
}

#[gpui::test]
fn an_answer_for_an_earlier_place_is_ignored(cx: &mut TestAppContext) {
    let mut links = LinkTester::open(cx);

    links.point_at(10);
    links.point_at(1);
    links.tester.receive(link_to_address());
    links.tester.receive(PaneEvent::LinkFound(None));
    links.click(1);

    assert_eq!(links.opened_address(), None);
}

#[gpui::test]
fn new_output_under_the_pointer_is_looked_at_again(cx: &mut TestAppContext) {
    let mut links = LinkTester::open(cx);
    links.point_at(10);
    links.tester.receive(link_to_address());
    links.tester.take_requests();

    links.tester.show(output(&["other output"]));
    let question = PaneRequest::FindLink(output_point(0, 10));
    assert_eq!(links.tester.take_requests(), [question]);
    links.tester.receive(PaneEvent::LinkFound(None));
    links.click(10);

    assert_eq!(links.opened_address(), None);
}
