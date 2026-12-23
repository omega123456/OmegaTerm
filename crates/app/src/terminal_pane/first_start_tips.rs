use gpui::{
    AnyElement, Context, IntoElement as _, ParentElement as _, Rems, SharedString, Styled as _,
    div, relative,
};
use omegaterm_engine::contract::colour_roles::ColourRole;

use super::cell_colours::role_colour;
use super::pane::TerminalPane;
use super::tool_button::{ButtonColours, ButtonText, ToolButton};
use crate::app_zoom::sized;
use crate::icons::{ControlIcon, control_icon};

const HISTORY_TIP: &str = "Your command history was copied in from fish, zsh and PowerShell, so suggestions work straight away.";
const TEXT_SIZE: Rems = sized(13.0);
const LINE_HEIGHT: f32 = 1.375;
const LONGEST_LINE: Rems = sized(400.0);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FirstStartFacts {
    pub shell_name: String,
    pub has_copied_history: bool,
    pub new_tab_keys: String,
    pub split_right_keys: String,
}

impl FirstStartFacts {
    fn tips(&self) -> Vec<SharedString> {
        let Self {
            shell_name,
            new_tab_keys,
            split_right_keys,
            ..
        } = self;
        let shell = format!(
            "This tab runs {shell_name}. Change the default in Settings, on the General page."
        );
        let tabs = format!(
            "Tabs are on the left. {new_tab_keys} opens a tab and {split_right_keys} splits it."
        );
        let history = self
            .has_copied_history
            .then(|| SharedString::from(HISTORY_TIP));
        [Some(shell.into()), history, Some(tabs.into())]
            .into_iter()
            .flatten()
            .collect()
    }
}

impl TerminalPane {
    pub fn show_tips(&mut self, facts: &FirstStartFacts, cx: &mut Context<Self>) {
        self.tips = facts.tips();
        cx.notify();
    }

    fn dismiss_tip(&mut self, dismissed: &SharedString, cx: &mut Context<Self>) {
        self.tips.retain(|tip| tip != dismissed);
        cx.notify();
    }

    pub(super) fn tip_list(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if self.tips.is_empty() {
            return None;
        }
        let palette = &self.look.palette;
        let padding = self.padding();
        let list = div()
            .flex_none()
            .px(padding)
            .pt(padding)
            .bg(role_colour(palette, ColourRole::Background).opacity(self.background_opacity()))
            .text_size(TEXT_SIZE)
            .line_height(relative(LINE_HEIGHT))
            .text_color(role_colour(palette, ColourRole::QuietText))
            .children(self.tips.iter().map(|tip| self.tip_row(tip, cx)));
        Some(list.into_any_element())
    }

    fn tip_row(&self, tip: &SharedString, cx: &Context<Self>) -> AnyElement {
        let dismissed = tip.clone();
        let colours = ButtonColours::new(ColourRole::QuietText, &self.look.palette);
        let text = ButtonText {
            name: format!("Dismiss this tip: {tip}").into(),
            hint: "Dismiss this tip".into(),
        };
        let dismiss = ToolButton::new(control_icon(ControlIcon::Close), text, colours)
            .on_click(cx.listener(move |pane, _, _window, cx| pane.dismiss_tip(&dismissed, cx)));
        div()
            .flex()
            .items_start()
            .gap_2()
            .py_1()
            .child(div().flex_1().max_w(LONGEST_LINE).child(tip.clone()))
            .child(dismiss)
            .into_any_element()
    }
}
