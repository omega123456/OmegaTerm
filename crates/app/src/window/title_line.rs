use gpui::{
    Div, FontWeight, InteractiveElement as _, ParentElement as _, Pixels, Styled as _, Window, div,
};
use omegaterm_engine::contract::identifiers::PaneId;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;

use super::controls::SMALL_TEXT_SIZE;
use super::text_width::LetterLook;
use super::whole_name::name_told_whole_when_cut;

const LINE_HEIGHT: f32 = 20.0;
const GAP: f32 = 6.0;
const LEAST_ROOM_FOR_A_PROJECT: f32 = 32.0;
const LEAST_ROOM_FOR_A_BRANCH: f32 = 44.0;
const MOST_ROOM_KEPT_FOR_A_PROJECT: f32 = 160.0;
const BRANCH_START: &str = " · ";

#[derive(Clone, Copy, Debug)]
pub enum TitleLinePlace {
    TabBar,
    Header,
}

pub struct TitleLine {
    pub pane: PaneId,
    pub place: TitleLinePlace,
    pub title: String,
    pub project: Option<String>,
    pub branch: Option<String>,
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
        Self {
            branch: None,
            ..self
        }
    }

    pub fn width_with_project(&self, window: &Window) -> Option<Pixels> {
        let project = self.project.as_ref()?;
        let title = LetterLook::small(FontWeight::SEMIBOLD).width_of(&self.title, window);
        let whole_project = LetterLook::small(FontWeight::NORMAL).width_of(project, window);
        let project = whole_project.min(drawn_length(MOST_ROOM_KEPT_FOR_A_PROJECT, window));
        Some(title + drawn_length(GAP, window) + project)
    }

    pub fn drawn(self, colours: &WindowColours) -> Div {
        let details = self
            .project
            .as_ref()
            .map(|project| self.details(project, colours));
        line_that_hides_what_has_no_room()
            .gap_x(sized(GAP))
            .child(self.title_part())
            .children(details)
    }

    fn title_part(&self) -> Div {
        let title = self.part("title").flex_none().max_w_full();
        match self.place {
            TitleLinePlace::TabBar => title.child(name_told_whole_when_cut(self.title.clone())),
            TitleLinePlace::Header => title
                .flex()
                .flex_col()
                .child(room_for_the_semibold_title(&self.title))
                .child(name_told_whole_when_cut(self.title.clone())),
        }
    }

    fn details(&self, project: &str, colours: &WindowColours) -> Div {
        let branch = self.branch.as_ref().map(|branch| {
            self.part("branch")
                .flex_1()
                .min_w(sized(LEAST_ROOM_FOR_A_BRANCH))
                .child(format!("{BRANCH_START}{branch}"))
        });
        let project = self
            .part("project")
            .flex_none()
            .max_w_full()
            .child(project.to_owned());
        line_that_hides_what_has_no_room()
            .min_w(sized(LEAST_ROOM_FOR_A_PROJECT))
            .text_size(sized(SMALL_TEXT_SIZE))
            .font_weight(FontWeight::NORMAL)
            .text_color(colours.quiet)
            .child(project)
            .children(branch)
    }

    fn part(&self, name: &str) -> Div {
        let selector = format!("{}-{name}-{}", self.place.name(), self.pane.number());
        div().debug_selector(move || selector).truncate()
    }
}

fn room_for_the_semibold_title(title: &str) -> Div {
    div()
        .h_0()
        .invisible()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.to_owned())
}

fn line_that_hides_what_has_no_room() -> Div {
    div()
        .flex()
        .flex_1()
        .flex_wrap()
        .content_start()
        .min_w_0()
        .h(sized(LINE_HEIGHT))
        .line_height(sized(LINE_HEIGHT))
        .overflow_hidden()
}
