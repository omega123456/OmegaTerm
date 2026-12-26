use gpui::Context;
use omegaterm_engine::contract::background_agents::AgentPlace;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::{NewAgents, SettingChange, SettingsRequest};

use crate::background_agents::agent_group::{AgentGroup, GroupKey, agents_in, counted_agents};
use crate::background_agents::offers::{
    AgentIds, AgentOffers, MOST_AGENTS_OPENED_BY_THEMSELVES, ReasonToAsk,
};

use super::changing::NO_ROOM_NOTE;
use super::feedback::Feedback;
use super::open_list::OpenList;
use super::questions::{AnswerLabels, Question, QuestionKind};
use super::state::Application;

const MOST_AGENTS_OPENED_WITHOUT_A_QUESTION: usize = 10;
const NOTE_ABOUT_VIEWERS: &str = "Each one runs a viewer of its own, which uses some memory.";
const OPEN_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Cancel",
    other: None,
    confirm: "Open",
};

#[derive(Clone, Debug, PartialEq)]
pub struct AgentOrder {
    pub group: AgentGroup,
    pub place: AgentPlace,
    pub is_always_wanted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpenedAgentsNote {
    pub text: String,
    pub button: ButtonAfterOpening,
    panes: Vec<PaneId>,
    agents: AgentIds,
    brings_asking_back: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonAfterOpening {
    Show,
    Undo,
    AskAgain,
}

impl ButtonAfterOpening {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Show => "Show",
            Self::Undo => "Undo",
            Self::AskAgain => "Ask me again",
        }
    }
}

pub(super) struct UsualOpening<'arrivals> {
    pub agents: &'arrivals AgentIds,
    pub place: AgentPlace,
}

struct OpenedGroup {
    panes: Vec<PaneId>,
    was_starter_shown: bool,
}

impl Application {
    pub fn open_agents(&mut self, order: &AgentOrder, cx: &mut Context<Self>) {
        let Some(opened) = self.open_group(order, cx) else {
            self.show_note(NO_ROOM_NOTE, cx);
            return;
        };
        if order.is_always_wanted {
            self.use_for_new_agents(NewAgents::always_at(order.place));
        }
        self.agents.preview = None;
        let is_new_tab = order.place == AgentPlace::NewTab;
        let list_goes_on =
            self.open_list == Some(OpenList::Notices) && self.agents.offers.waiting_count() > 0;
        let stays_out_of_sight = !is_new_tab && !opened.was_starter_shown;
        if !list_goes_on {
            self.open_list = None;
        }
        match list_goes_on || stays_out_of_sight {
            true => self.give_keyboard_back(cx),
            false => self.focus_first_of(&opened.panes, cx),
        }
        let where_to = self.where_agents_opened(order, stays_out_of_sight);
        self.show_feedback(
            Feedback::OpenedAgents(OpenedAgentsNote {
                text: format!("Opened {} {where_to}", order.group.short_name()),
                button: match stays_out_of_sight {
                    true => ButtonAfterOpening::Show,
                    false => ButtonAfterOpening::Undo,
                },
                panes: opened.panes,
                agents: order.group.ids().cloned().collect(),
                brings_asking_back: order.is_always_wanted,
            }),
            cx,
        );
    }

    pub fn open_agents_in_tabs_when_agreed(&mut self, agents: AgentIds, cx: &mut Context<Self>) {
        let count = agents.len();
        if count <= MOST_AGENTS_OPENED_WITHOUT_A_QUESTION {
            self.open_agents_in_tabs(&agents, cx);
            return;
        }
        let title = format!("Open {}?", counted_agents(count));
        let kind = QuestionKind::OpenAgents(agents);
        self.ask(
            Question {
                notes: vec![NOTE_ABOUT_VIEWERS.into()],
                ..Question::new(kind, title, OPEN_ANSWERS)
            },
            cx,
        );
    }

    pub(super) fn open_agents_in_tabs(&mut self, agents: &AgentIds, cx: &mut Context<Self>) {
        let groups = self.agents.offers.groups_of(agents);
        let panes: Vec<PaneId> = groups
            .iter()
            .filter_map(|group| {
                let order = AgentOrder {
                    group: group.clone(),
                    place: AgentPlace::NewTab,
                    is_always_wanted: false,
                };
                self.open_group(&order, cx)
            })
            .flat_map(|opened| opened.panes)
            .collect();
        if self.agents.offers.waiting_count() == 0 {
            self.open_list = None;
            self.focus_first_of(&panes, cx);
        }
        let count = counted_agents(agents_in(&groups));
        self.show_feedback(
            Feedback::OpenedAgents(OpenedAgentsNote {
                text: format!("Opened {count}, one tab per project"),
                button: ButtonAfterOpening::Undo,
                panes,
                agents: groups.iter().flat_map(AgentGroup::ids).cloned().collect(),
                brings_asking_back: false,
            }),
            cx,
        );
    }

    pub(super) fn open_by_themselves(
        &mut self,
        UsualOpening { agents, place }: UsualOpening<'_>,
        cx: &mut Context<Self>,
    ) -> AgentIds {
        let mut outcome = OpenedByThemselves::default();
        for group in self.agents.offers.groups_of(agents) {
            let order = AgentOrder {
                group,
                place,
                is_always_wanted: false,
            };
            let attempt = outcome
                .may_open(&order.group)
                .then(|| self.open_group(&order, cx));
            outcome.note(&order.group, attempt);
        }
        let OpenedByThemselves {
            panes,
            opened,
            refused,
            reason,
        } = outcome;
        if !panes.is_empty() {
            let count = counted_agents(opened.len());
            let where_to = place.words();
            let note = OpenedAgentsNote {
                text: format!("Opened {count} {where_to}, as always"),
                button: ButtonAfterOpening::AskAgain,
                panes,
                agents: opened,
                brings_asking_back: true,
            };
            self.show_feedback(Feedback::OpenedAgents(note), cx);
        }
        self.change_offers(|offers| offers.asking_about(&refused, reason), cx);
        refused
    }

    pub fn press_button_after_opening_agents(&mut self, cx: &mut Context<Self>) {
        let Some(Feedback::OpenedAgents(note)) = self.feedback().cloned() else {
            return;
        };
        self.hide_feedback(cx);
        match note.button {
            ButtonAfterOpening::Show => self.focus_first_of(&note.panes, cx),
            ButtonAfterOpening::Undo | ButtonAfterOpening::AskAgain => {
                self.take_back_opened_agents(&note, cx);
            }
        }
    }

    fn take_back_opened_agents(&mut self, note: &OpenedAgentsNote, cx: &mut Context<Self>) {
        let still_open: Vec<PaneId> = note
            .panes
            .iter()
            .copied()
            .filter(|pane| self.workspace.pane(*pane).is_some())
            .collect();
        self.take_step_and_type(self.workspace.close_for_good(&still_open), cx);
        if note.brings_asking_back {
            self.use_for_new_agents(NewAgents::Ask);
        }
        let ask = |offers: &AgentOffers| offers.asking_about(&note.agents, ReasonToAsk::NewAgents);
        self.change_offers(ask, cx);
    }

    fn open_group(&mut self, order: &AgentOrder, cx: &mut Context<Self>) -> Option<OpenedGroup> {
        let group = &order.group;
        let placement = self.placement_of_agents(&group.key, order.place)?;
        let was_starter_shown = self.is_tab_of_group_shown(&group.key);
        let opened = self.workspace.open_agents(&group.to_open(), placement)?;
        self.take_step(opened.step, cx);
        Some(OpenedGroup {
            panes: opened.panes,
            was_starter_shown,
        })
    }

    fn is_tab_of_group_shown(&self, group: &GroupKey) -> bool {
        let starter = group.starter();
        let tab = starter.and_then(|starter| self.workspace.tab_holding(starter));
        tab.is_none_or(|tab| self.workspace.layout().active_tab == Some(tab.id))
    }

    fn focus_first_of(&mut self, panes: &[PaneId], cx: &mut Context<Self>) {
        if let Some(first) = panes.first() {
            self.focus_pane(*first, cx);
        }
    }

    fn use_for_new_agents(&self, choice: NewAgents) {
        self.change_settings(SettingsRequest::Change(SettingChange::NewAgents(choice)));
    }

    fn where_agents_opened(&self, order: &AgentOrder, stays_out_of_sight: bool) -> String {
        let tab = self.place_of_group(&order.group.key).tab;
        if let Some(tab) = tab.filter(|_| stays_out_of_sight) {
            return format!("in \"{tab}\"");
        }
        let are_together = order.place == AgentPlace::NewTab && order.group.agents.len() > 1;
        if are_together {
            return "together in a new tab".into();
        }
        order.place.words().into()
    }
}

#[derive(Default)]
struct OpenedByThemselves {
    panes: Vec<PaneId>,
    opened: AgentIds,
    refused: AgentIds,
    reason: ReasonToAsk,
}

impl OpenedByThemselves {
    fn may_open(&self, group: &AgentGroup) -> bool {
        self.opened.len() + group.agents.len() <= MOST_AGENTS_OPENED_BY_THEMSELVES
    }

    fn note(&mut self, group: &AgentGroup, attempt: Option<Option<OpenedGroup>>) {
        let agents = group.ids().cloned();
        match attempt {
            Some(Some(opened)) => {
                self.panes.extend(opened.panes);
                self.opened.extend(agents);
            }
            Some(None) => {
                self.refused.extend(agents);
                self.reason = match group.key {
                    GroupKey::Pane(_) => ReasonToAsk::NoRoomAtTheUsualPlace,
                    GroupKey::ClosedPane(_) => ReasonToAsk::NewAgents,
                };
            }
            None => {
                self.refused.extend(agents);
                self.reason = ReasonToAsk::TooManyAtOnce;
            }
        }
    }
}

pub trait PlaceInWords {
    fn words(self) -> &'static str;
    fn label(self) -> &'static str;
}

impl PlaceInWords for AgentPlace {
    fn words(self) -> &'static str {
        match self {
            Self::BottomOfTab => "across the bottom",
            Self::RightOfTab => "at the right edge",
            Self::TopOfTab => "across the top",
            Self::LeftOfTab => "at the left edge",
            Self::BelowStarter => "below the agent that started it",
            Self::RightOfStarter => "to the right of the agent that started it",
            Self::AboveStarter => "above the agent that started it",
            Self::LeftOfStarter => "to the left of the agent that started it",
            Self::NewTab => "in a new tab",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::BottomOfTab => "Bottom",
            Self::RightOfTab | Self::RightOfStarter => "Right",
            Self::TopOfTab => "Top",
            Self::LeftOfTab | Self::LeftOfStarter => "Left",
            Self::BelowStarter => "Below",
            Self::AboveStarter => "Above",
            Self::NewTab => "New tab",
        }
    }
}
