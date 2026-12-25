use gpui::{
    AppContext as _, Context, Div, FontWeight, IntoElement, ParentElement as _, Render,
    Styled as _, Svg, Window, div, px, rgb, size,
};
use omegaterm_app::icons::{ControlIcon, control_icon, progress_ring, status_mark, tab_icon};
use omegaterm_engine::contract::agents::{AgentStatus, Percentage};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::layout::TabIcon;

use crate::support::{Screen, assert_matches_accepted};

const SAMPLE_TEXT: &str = "git checkout main && cargo build => != 0O 1lI |>";
const SAMPLE_PERCENTAGES: [u8; 4] = [0, 25, 62, 100];

struct Gallery {
    colours: ColourPalette,
}

impl Gallery {
    fn row_of(&self, icons: impl IntoIterator<Item = Svg>, role: ColourRole) -> Div {
        let colour = rgb(self.colours.colour(role).to_hex());
        let sized_icons = icons
            .into_iter()
            .map(move |icon| icon.size(px(32.0)).text_color(colour));
        div().flex().gap_4().children(sized_icons)
    }

    fn status_marks(&self) -> Div {
        let marks = AgentStatus::ALL
            .iter()
            .map(|status| self.row_of([status_mark(*status)], role_of(*status)));
        div().flex().gap_4().children(marks)
    }

    fn progress_rings(&self) -> Div {
        let rings = SAMPLE_PERCENTAGES.map(|value| progress_ring(Percentage::limited(value)));
        self.row_of(rings, ColourRole::AgentWorking)
    }
}

const fn role_of(status: AgentStatus) -> ColourRole {
    match status {
        AgentStatus::NeedsYou => ColourRole::AgentNeedsYou,
        AgentStatus::Failed => ColourRole::AgentFailed,
        AgentStatus::Done => ColourRole::AgentDone,
        AgentStatus::Working => ColourRole::AgentWorking,
        AgentStatus::MayBeWaiting | AgentStatus::Stopped | AgentStatus::Idle => {
            ColourRole::QuietText
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let hex = |role| rgb(self.colours.colour(role).to_hex());
        let text = || div().child(SAMPLE_TEXT);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .bg(hex(ColourRole::TabBar))
            .text_color(hex(ColourRole::Foreground))
            .text_size(px(15.0))
            .font_family("JetBrains Mono")
            .child(self.row_of(
                TabIcon::ALL.iter().copied().map(tab_icon),
                ColourRole::QuietText,
            ))
            .child(self.row_of(ControlIcon::ALL.map(control_icon), ColourRole::Foreground))
            .child(self.status_marks())
            .child(self.progress_rings())
            .child(text())
            .child(text().font_weight(FontWeight::BOLD))
            .child(text().italic())
    }
}

#[test]
fn every_icon_and_status_mark_and_the_bundled_font_can_be_drawn() {
    let screenshot = Screen::new().show(size(px(664.0), px(340.0)), |_window, cx| {
        cx.new(|_cx| Gallery {
            colours: ColourPalette::default(),
        })
    });

    assert_matches_accepted("icons", &screenshot);
}
