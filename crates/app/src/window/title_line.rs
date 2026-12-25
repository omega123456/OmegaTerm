use gpui::{
    Div, FontWeight, InteractiveElement as _, ParentElement as _, Pixels, Styled as _, Window, div,
    relative,
};
use omegaterm_engine::contract::identifiers::PaneId;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::pane_state::{PaneText, PaneTitle};

use super::controls::SMALL_TEXT_SIZE;
use super::marks::{BRANCH_MARK_SIZE, branch_mark};
use super::text_width::LetterLook;
use super::whole_name::name_told_whole_when_cut;

const LINE_HEIGHT: f32 = 20.0;
const GAP: f32 = 6.0;
const LEAST_ROOM_FOR_A_PROJECT: f32 = 32.0;
const LEAST_ROOM_FOR_A_BRANCH: f32 = 44.0;
const MOST_ROOM_KEPT_FOR_A_PROJECT: f32 = 160.0;
const MOST_SHARE_OF_KEPT_QUIET_TEXT: f32 = 0.6;
const BRANCH_MARK_GAP: f32 = 4.0;
const BRANCH_START: &str = " · ";

#[derive(Clone, Copy, Debug)]
pub enum TitleLinePlace {
    TabBar,
    Header,
}

pub struct TitleLine {
    pub pane: PaneId,
    pub place: TitleLinePlace,
    pub text: PaneText,
}

impl TitleLinePlace {
    const fn name(self) -> &'static str {
        match self {
            Self::TabBar => "row",
            Self::Header => "header",
        }
    }
}

impl TitleLine {
    pub fn without_branch(self) -> Self {
        let text = PaneText {
            branch: None,
            ..self.text
        };
        Self { text, ..self }
    }

    pub fn width_with_project(&self, window: &Window) -> Option<Pixels> {
        let most_room = drawn_length(MOST_ROOM_KEPT_FOR_A_PROJECT, window);
        let letters = LetterLook::small(FontWeight::SEMIBOLD).width_of(self.title(), window);
        let title = letters + self.width_of_the_mark(window);
        if let Some(quiet) = &self.text.quiet {
            let whole_quiet_text = LetterLook::small(FontWeight::NORMAL).width_of(quiet, window);
            return Some(title + drawn_length(GAP, window) + whole_quiet_text.min(most_room));
        }
        match self.text.title {
            PaneTitle::Project(_) | PaneTitle::Worktree(_) => Some(title.min(most_room)),
            PaneTitle::Name(_) => None,
        }
    }

    fn width_of_the_mark(&self, window: &Window) -> Pixels {
        if !self.is_named_after_a_worktree() {
            return Pixels::ZERO;
        }
        drawn_length(BRANCH_MARK_SIZE + BRANCH_MARK_GAP, window)
    }

    pub fn drawn(self, colours: &WindowColours) -> Div {
        let mark = self.is_named_after_a_worktree().then(|| {
            let selector = self.selector("mark");
            branch_mark(colours).debug_selector(move || selector)
        });
        let line = self.line_of_text(colours);
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(sized(BRANCH_MARK_GAP))
            .overflow_hidden()
            .children(mark)
            .child(line)
    }

    const fn is_named_after_a_worktree(&self) -> bool {
        matches!(self.text.title, PaneTitle::Worktree(_))
    }

    fn line_of_text(&self, colours: &WindowColours) -> Div {
        match (self.place, &self.text.title, &self.text.quiet) {
            (
                TitleLinePlace::TabBar,
                PaneTitle::Project(_) | PaneTitle::Worktree(_),
                Some(quiet),
            ) => self.with_kept_quiet_text(quiet, colours),
            _ => line_that_hides_what_has_no_room()
                .child(self.title_part())
                .children(self.details(colours)),
        }
    }

    fn title(&self) -> &str {
        self.text.title.text()
    }

    fn with_kept_quiet_text(&self, quiet: &str, colours: &WindowColours) -> Div {
        let title = self
            .part("title")
            .min_w_0()
            .child(name_told_whole_when_cut(self.title().to_owned()));
        let quiet = quiet_look(self.part("quiet"), colours)
            .flex_none()
            .max_w(relative(MOST_SHARE_OF_KEPT_QUIET_TEXT))
            .child(quiet.to_owned());
        one_line().child(title).child(quiet)
    }

    fn title_part(&self) -> Div {
        let title = self.part("title").flex_none().max_w_full();
        let name = name_told_whole_when_cut(self.title().to_owned());
        match self.place {
            TitleLinePlace::TabBar => title.child(name),
            TitleLinePlace::Header => title
                .flex()
                .flex_col()
                .child(room_for_the_semibold_title(self.title()))
                .child(name),
        }
    }

    fn details(&self, colours: &WindowColours) -> Option<Div> {
        let line = quiet_look(line_that_hides_what_has_no_room(), colours).gap_x_0();
        let branch = self.text.branch.as_ref();
        let Some(quiet) = &self.text.quiet else {
            let branch = self.branch_part(branch?.clone());
            return Some(line.min_w(sized(LEAST_ROOM_FOR_A_BRANCH)).child(branch));
        };
        let quiet = self
            .part("quiet")
            .flex_none()
            .max_w_full()
            .child(quiet.clone());
        let branch = branch.map(|branch| self.branch_part(format!("{BRANCH_START}{branch}")));
        Some(
            line.min_w(sized(LEAST_ROOM_FOR_A_PROJECT))
                .child(quiet)
                .children(branch),
        )
    }

    fn branch_part(&self, text: String) -> Div {
        self.part("branch")
            .flex_1()
            .min_w(sized(LEAST_ROOM_FOR_A_BRANCH))
            .child(text)
    }

    fn part(&self, name: &str) -> Div {
        let selector = self.selector(name);
        div().debug_selector(move || selector).truncate()
    }

    fn selector(&self, part: &str) -> String {
        format!("{}-{part}-{}", self.place.name(), self.pane.number())
    }
}

fn quiet_look(text: Div, colours: &WindowColours) -> Div {
    text.text_size(sized(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::NORMAL)
        .text_color(colours.quiet)
}

fn room_for_the_semibold_title(title: &str) -> Div {
    div()
        .h_0()
        .invisible()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.to_owned())
}

fn line_that_hides_what_has_no_room() -> Div {
    one_line().flex_wrap().content_start()
}

fn one_line() -> Div {
    div()
        .flex()
        .flex_1()
        .gap_x(sized(GAP))
        .min_w_0()
        .h(sized(LINE_HEIGHT))
        .line_height(sized(LINE_HEIGHT))
        .overflow_hidden()
}
