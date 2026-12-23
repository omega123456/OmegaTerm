use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::remembered_state::RememberRequest;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::terminal_pane::first_start_tips::FirstStartFacts;

use super::state::Application;

const NEW_TAB_BUTTON: &str = "The plus button";
const SPLIT_BUTTON: &str = "the split button";

pub struct FirstStartTips {
    pub pane: PaneId,
    pub facts: FirstStartFacts,
}

pub(super) struct CopiedHistory {
    pub entries: usize,
}

impl CopiedHistory {
    pub const NONE: Self = Self { entries: 0 };
}

impl Application {
    pub(super) fn prepare_first_start(&mut self, cx: &mut Context<Self>) {
        if !self.remembered.history_imported {
            self.request(Request::ImportHistory);
            return;
        }
        self.prepare_first_start_tips(CopiedHistory::NONE, cx);
    }

    pub(super) fn prepare_first_start_tips(
        &mut self,
        history: CopiedHistory,
        cx: &mut Context<Self>,
    ) {
        if self.remembered.tips_shown {
            return;
        }
        let Some(pane) = self.workspace.focused_pane() else {
            return;
        };
        self.first_start_tips = Some(FirstStartTips {
            pane: pane.id,
            facts: FirstStartFacts {
                shell_name: pane.shell.label(),
                has_copied_history: history.entries > 0,
                new_tab_keys: self.keys_or(ShortcutAction::NewTerminal, NEW_TAB_BUTTON),
                split_right_keys: self.keys_or(ShortcutAction::SplitRight, SPLIT_BUTTON),
            },
        });
        cx.notify();
    }

    fn keys_or(&self, action: ShortcutAction, button: &str) -> String {
        self.keys_text(action).unwrap_or_else(|| button.into())
    }

    pub fn take_first_start_tips(&mut self) -> Option<FirstStartTips> {
        let tips = self.first_start_tips.take()?;
        self.request(Request::Remember(RememberRequest::TipsShown));
        Some(tips)
    }
}
