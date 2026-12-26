use std::path::Path;
use std::time::Duration;

use gpui::{Context, Task};
use omegaterm_engine::contract::background_agents::{
    AgentPlace, BackgroundAgent, BackgroundAgentId,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::NewAgents;
use omegaterm_engine::workspace::agent_places::{AgentPlacement, AgentPreview};
use omegaterm_engine::workspace::areas::Area;

use crate::background_agents::agent_group::{AgentGroup, GroupKey, agents_in, counted_agents};
use crate::background_agents::offers::{AgentIds, AgentOffers, OfferCard, ReasonToAsk};

use super::events::ApplicationEvent;
use super::feedback::Feedback;
use super::opening_agents::UsualOpening;
use super::state::Application;

const TIME_FOR_ONE_GROUP: Duration = Duration::from_secs(2);
const ENDED_NOTE: &str = "The agent has ended, so it can't be opened";

#[derive(Default)]
pub struct BackgroundWork {
    pub(super) offers: AgentOffers,
    pub(super) preview: Option<PreviewedPlace>,
    arrivals: Option<Arrivals>,
    has_card_keyboard: bool,
}

struct Arrivals {
    agents: AgentIds,
    _end: Task<()>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentAnnouncement {
    pub headline: String,
    pub invitation: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewedPlace {
    pub group: GroupKey,
    pub place: AgentPlace,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentDropArea {
    pub area: Area,
    pub names: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupPlace {
    pub project: String,
    pub tab: Option<String>,
}

impl AgentAnnouncement {
    fn about(groups: &[AgentGroup]) -> Option<Self> {
        let agents = agents_in(groups);
        let headline = match groups {
            [] => return None,
            [group] => group.title(),
            groups => format!(
                "{} from {} projects started in the background",
                counted_agents(agents),
                groups.len()
            ),
        };
        let invitation = match agents {
            1 => "Click to choose where it opens.",
            _ => "Click to choose where they open.",
        };
        Some(Self {
            headline,
            invitation,
        })
    }
}

impl GroupPlace {
    pub fn text(&self) -> String {
        self.starting_tab().map_or_else(
            || self.project.clone(),
            |tab| format!("{} · {tab}", self.project),
        )
    }

    pub fn starting_tab(&self) -> Option<String> {
        self.tab
            .as_ref()
            .filter(|tab| **tab != self.project)
            .map(|tab| format!("from \"{tab}\""))
    }
}

impl Application {
    pub const fn agent_offers(&self) -> &AgentOffers {
        &self.agents.offers
    }

    pub fn agent_card(&self) -> Option<OfferCard> {
        let is_list_open = self.open_list.is_some();
        self.agents.offers.card().filter(|_| !is_list_open)
    }

    pub(super) fn receive_background_agents(
        &mut self,
        agents: Vec<BackgroundAgent>,
        cx: &mut Context<Self>,
    ) {
        let arrived = self.agents.offers.new_agents_among(&agents);
        self.change_offers(|offers| offers.with_agents(agents), cx);
        let stays_quiet = self.settings.general.new_agents == NewAgents::StayInBackground;
        if !arrived.is_empty() && !stays_quiet {
            self.note_arrivals(arrived, cx);
        }
    }

    pub(super) fn change_offers(
        &mut self,
        change: impl FnOnce(&AgentOffers) -> AgentOffers,
        cx: &mut Context<Self>,
    ) {
        let earlier = std::mem::take(&mut self.agents.offers);
        self.agents.offers = change(&earlier);
        let has_stopped_asking = earlier.is_asking() && !self.agents.offers.is_asking();
        if has_stopped_asking {
            cx.emit(ApplicationEvent::AgentsNoLongerAsked);
        }
        if earlier.shown_group() != self.agents.offers.shown_group() {
            self.agents.preview = None;
            self.take_keyboard_from_card(cx);
        }
        cx.notify();
    }

    fn take_keyboard_from_card(&mut self, cx: &mut Context<Self>) {
        if self.agents.has_card_keyboard {
            self.agents.has_card_keyboard = false;
            self.give_keyboard_back(cx);
        }
    }

    pub(super) fn follow_open_agents(&mut self, cx: &mut Context<Self>) {
        let open: AgentIds = self
            .workspace
            .layout()
            .tabs
            .iter()
            .flat_map(|tab| tab.splits.panes())
            .filter_map(|pane| pane.agent.as_ref()?.background_agent())
            .collect();
        self.change_offers(|offers| offers.with_open_agents(open), cx);
    }

    fn note_arrivals(&mut self, arrived: AgentIds, cx: &mut Context<Self>) {
        if self.settings.general.new_agents == NewAgents::Ask {
            let ask = |offers: &AgentOffers| offers.asking_about(&arrived, ReasonToAsk::NewAgents);
            self.change_offers(ask, cx);
        }
        if let Some(arrivals) = &mut self.agents.arrivals {
            arrivals.agents.extend(arrived);
            return;
        }
        let time_is_up = cx.background_executor().timer(TIME_FOR_ONE_GROUP);
        let end = cx.spawn(async move |application, cx| {
            time_is_up.await;
            let _ = application.update(cx, Self::finish_arrivals);
        });
        self.agents.arrivals = Some(Arrivals {
            agents: arrived,
            _end: end,
        });
    }

    fn finish_arrivals(&mut self, cx: &mut Context<Self>) {
        let Some(arrivals) = self.agents.arrivals.take() else {
            return;
        };
        let to_ask_about = match self.settings.general.new_agents.usual_place() {
            Some(place) => {
                let agents = &arrivals.agents;
                self.open_by_themselves(UsualOpening { agents, place }, cx)
            }
            None => arrivals.agents,
        };
        let groups = self.agents.offers.groups_of(&to_ask_about);
        if let Some(announcement) = AgentAnnouncement::about(&groups) {
            self.say(announcement.headline.clone(), cx);
            cx.emit(ApplicationEvent::AgentsAnnounced(announcement));
        }
    }

    pub fn put_agents_away(&mut self, group: &AgentGroup, cx: &mut Context<Self>) {
        let agents: AgentIds = group.ids().cloned().collect();
        self.change_offers(|offers| offers.put_away(&agents), cx);
        let verb = match group.agents.len() {
            1 => "keeps",
            _ => "keep",
        };
        let text = format!("{} {verb} running under the bell", group.short_name());
        self.show_feedback(Feedback::AgentsPutAway(text), cx);
        self.give_keyboard_back(cx);
    }

    pub fn put_all_agents_away(&mut self, cx: &mut Context<Self>) {
        let count = agents_in(&self.agents.offers.asked_groups());
        self.change_offers(AgentOffers::all_put_away, cx);
        let text = format!("{} keep running under the bell", counted_agents(count));
        self.show_feedback(Feedback::AgentsPutAway(text), cx);
        self.give_keyboard_back(cx);
    }

    pub fn show_waiting_agents_again(&mut self, cx: &mut Context<Self>) {
        self.hide_feedback(cx);
        self.move_agents_under_the_bell(cx);
        self.open_list = None;
        self.switch_notice_list(cx);
    }

    pub(super) fn move_agents_under_the_bell(&mut self, cx: &mut Context<Self>) {
        self.change_offers(|offers| offers.all_put_away().all_seen(), cx);
    }

    pub(super) fn tell_that_agents_still_wait(&mut self, cx: &mut Context<Self>) {
        let count = self.agents.offers.waiting_count();
        if count > 0 {
            let text = format!("{} still waiting under the bell", counted_agents(count));
            self.show_feedback(Feedback::AgentsPutAway(text), cx);
        }
    }

    pub fn show_pictures_for(&mut self, group: GroupKey, cx: &mut Context<Self>) {
        self.change_offers(|offers| offers.showing(group), cx);
        cx.emit(ApplicationEvent::KeyboardWantedInAgentCard);
    }

    pub fn try_again_to_open_agents(&mut self, cx: &mut Context<Self>) {
        let ask = |offers: &AgentOffers| {
            let asked = offers.asked_groups();
            let agents: AgentIds = asked.iter().flat_map(AgentGroup::ids).cloned().collect();
            let put_away = offers.put_away(&agents);
            put_away.asking_about(&agents, ReasonToAsk::NewAgents)
        };
        self.change_offers(ask, cx);
        cx.emit(ApplicationEvent::KeyboardWantedInAgentCard);
    }

    pub(super) fn take_back_unopened_agent(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let agent = self
            .workspace
            .pane(pane)
            .and_then(|pane| pane.agent.clone());
        let agent: Option<BackgroundAgentId> = agent.and_then(|agent| agent.background_agent());
        self.hide_feedback(cx);
        self.take_step_and_type(self.workspace.close_for_good(&[pane]), cx);
        let agents: AgentIds = agent.into_iter().collect();
        let ask = |offers: &AgentOffers| offers.asking_about(&agents, ReasonToAsk::NotOpened);
        self.change_offers(ask, cx);
        if self.agents.offers.groups_of(&agents).is_empty() {
            self.show_note(ENDED_NOTE, cx);
        }
    }

    pub fn note_typing(&mut self, cx: &mut Context<Self>) {
        if self.agents.offers.shrinks_while_typing() {
            self.change_offers(AgentOffers::on_one_line, cx);
        }
    }

    pub const fn note_keyboard_in_agent_card(&mut self, has_keyboard: bool) {
        self.agents.has_card_keyboard = has_keyboard;
    }

    pub fn go_to_agent_card(&mut self, cx: &mut Context<Self>) {
        if self.agent_card().is_some() {
            cx.emit(ApplicationEvent::KeyboardWantedInAgentCard);
            return;
        }
        self.show_waiting_agents_again(cx);
    }

    pub(super) fn can_go_to_agent_card(&self) -> bool {
        self.agent_card().is_some() && !self.agents.has_card_keyboard
    }

    pub fn place_of_group(&self, group: &GroupKey) -> GroupPlace {
        match group {
            GroupKey::ClosedPane(folder) => GroupPlace {
                project: name_of_folder(folder),
                tab: None,
            },
            GroupKey::Pane(pane) => {
                let state = self.pane(*pane);
                let tab = self.workspace.tab_holding(*pane);
                GroupPlace {
                    project: state
                        .map(|state| state.name_for_a_tab())
                        .unwrap_or_default(),
                    tab: tab.map(|tab| tab.name.clone()),
                }
            }
        }
    }

    pub fn places_for(&self, group: &GroupKey) -> Vec<&'static [AgentPlace]> {
        let tab = group
            .starter()
            .and_then(|pane| self.workspace.tab_holding(pane));
        match tab {
            None => Vec::new(),
            Some(tab) if tab.splits.has_several_panes() => {
                vec![&AgentPlace::ACROSS_THE_TAB, &AgentPlace::BESIDE_THE_STARTER]
            }
            Some(_) => vec![&AgentPlace::BESIDE_THE_STARTER],
        }
    }

    pub(super) fn placement_of_agents(
        &self,
        group: &GroupKey,
        place: AgentPlace,
    ) -> Option<AgentPlacement> {
        Some(AgentPlacement {
            place,
            starter: group.starter(),
            room: self.room?,
        })
    }

    pub fn preview_of_agents(&self, group: &AgentGroup, place: AgentPlace) -> Option<AgentPreview> {
        let placement = self.placement_of_agents(&group.key, place)?;
        self.workspace
            .preview_of_agents(group.agents.len(), placement)
    }

    pub fn preview_place(&mut self, wanted: Option<PreviewedPlace>, cx: &mut Context<Self>) {
        if self.agents.preview != wanted {
            self.agents.preview = wanted;
            cx.notify();
        }
    }

    pub fn agent_drop_area(&self) -> Option<AgentDropArea> {
        let preview = self.agents.preview.as_ref()?;
        preview.place.in_tab()?;
        let starter = preview.group.starter()?;
        let tab = self.workspace.tab_holding(starter)?;
        let is_shown = self.workspace.active_tab().map(|active| active.id) == Some(tab.id);
        let groups = self.agents.offers.waiting_groups();
        let group = groups.iter().find(|group| group.key == preview.group)?;
        let can_be_drawn = is_shown && tab.zoomed_pane.is_none();
        can_be_drawn.then_some(())?;
        let shown = self.preview_of_agents(group, preview.place)?;
        let added = shown.added.iter();
        let added = added.filter_map(|pane| shown.splits.area_of(*pane));
        Some(AgentDropArea {
            area: Area::around(added)?,
            names: group.names().map(str::to_owned).collect(),
        })
    }
}

fn name_of_folder(folder: &Path) -> String {
    folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
