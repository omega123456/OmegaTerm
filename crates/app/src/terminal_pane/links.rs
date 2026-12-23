use gpui::{Context, Modifiers, Pixels, Point};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::snapshot::{CellRange, GridPoint, Link, LinkTarget};

use super::pane::TerminalPane;

#[derive(Default)]
pub struct LinkSearch {
    place: Option<GridPoint>,
    found: Option<Link>,
    questions_without_answer: usize,
    opens_when_found: bool,
}

impl LinkSearch {
    pub const fn found(&self) -> Option<&Link> {
        self.found.as_ref()
    }

    const fn is_waiting(&self) -> bool {
        self.questions_without_answer > 0
    }

    fn link_at(&self, place: GridPoint) -> Option<&Link> {
        self.found
            .as_ref()
            .filter(|link| contains(link.range, place))
    }
}

impl TerminalPane {
    pub(super) fn look_for_link(&mut self, held: Modifiers, cx: &mut Context<Self>) {
        let pointed_at = self.pointer.position.and_then(|at| self.place_at(at));
        let Some(place) = pointed_at.filter(|_| opens_links(held)) else {
            self.forget_link(cx);
            return;
        };
        if self.links.place != Some(place) {
            self.ask_for_link(place);
        }
    }

    fn ask_for_link(&mut self, place: GridPoint) {
        self.links.place = Some(place);
        self.links.questions_without_answer += 1;
        self.send(PaneRequest::FindLink(place));
    }

    pub(super) fn look_for_link_again(&mut self) {
        if let Some(place) = self.links.place {
            self.ask_for_link(place);
        }
    }

    pub(super) fn forget_link(&mut self, cx: &mut Context<Self>) {
        self.links.place = None;
        self.links.opens_when_found = false;
        if self.links.found.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn take_found_link(&mut self, link: Option<Link>, cx: &mut Context<Self>) {
        let waiting = self.links.questions_without_answer.saturating_sub(1);
        self.links.questions_without_answer = waiting;
        let is_wanted = self.links.place.is_some() && waiting == 0;
        if !is_wanted {
            return;
        }
        if self.links.found != link {
            self.links.found = link;
            cx.notify();
        }
        let opens_now = std::mem::take(&mut self.links.opens_when_found);
        if let Some(link) = self.links.found().filter(|_| opens_now) {
            open(&link.target, cx);
        }
    }

    pub(super) fn is_on_link(&self, position: Point<Pixels>, held: Modifiers) -> bool {
        let Some(place) = self.place_at(position).filter(|_| opens_links(held)) else {
            return false;
        };
        self.links.is_waiting() || self.links.link_at(place).is_some()
    }

    pub(super) fn open_link_at(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.links.is_waiting() {
            self.links.opens_when_found = true;
            return;
        }
        let place = self.place_at(position);
        if let Some(link) = place.and_then(|place| self.links.link_at(place)) {
            open(&link.target, cx);
        }
    }
}

fn open(target: &LinkTarget, cx: &Context<TerminalPane>) {
    match target {
        LinkTarget::Address(address) => cx.open_url(address),
        LinkTarget::File { path, .. } => cx.open_with_system(path),
    }
}

const fn opens_links(held: Modifiers) -> bool {
    match Platform::current() {
        Platform::Mac => held.platform,
        Platform::Windows => held.control && !held.alt,
    }
}

fn contains(range: CellRange, place: GridPoint) -> bool {
    let is_same_area = range.first.area == place.area;
    let position = |point: GridPoint| (point.visible_row, point.column);
    let cells = position(range.first)..=position(range.last);
    is_same_area && cells.contains(&position(place))
}
