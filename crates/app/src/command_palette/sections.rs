use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::project_commands::{ProjectCommand, SourceNotice};

use crate::application::command_palette::{ChosenProjectCommand, RecentChoice};
use crate::application::state::Application;

use super::action_rows::{ActionRow, ActionSource, is_listed, offered_actions, words_related_to};
use super::filter::PaletteFilter;
use super::opening_order::OpeningOrder;
use super::palette_only_rows::PaletteOnlyRow;
use super::pane_rows::searched_texts;
use super::project_commands::{KnownCommands, related_texts, section_of_source};
use super::ranking::{MatchRank, SearchedTexts};
use super::rows::{PaletteRow, RowContent, RowKind};

const MOST_RECENT_ROWS: usize = 5;
const MOST_COMMANDS_BESIDE_OTHERS: usize = 5;
const RECENT_DETAIL: &str = "since the app started";
const PANES_DETAIL: &str = "last visited first";

#[derive(Clone, Debug)]
pub(super) struct Heading {
    pub title: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Section {
    pub heading: Option<Heading>,
    pub notices: Vec<SourceNotice>,
    pub rows: Vec<PaletteRow>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct RowCounts {
    pub agents: usize,
    pub panes: usize,
    pub actions: usize,
    pub project_commands: usize,
}

#[derive(Default)]
pub(super) struct FoundRows {
    pub sections: Vec<Section>,
    pub counts: RowCounts,
}

#[derive(Clone, Copy)]
pub(super) struct RowSource<'source> {
    pub application: &'source Application,
    pub order: &'source OpeningOrder,
    pub commands: KnownCommands<'source>,
}

impl Heading {
    fn new(title: &str, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
        }
    }
}

impl Section {
    fn headed(heading: Heading, contents: impl IntoIterator<Item = RowContent>) -> Self {
        Self {
            heading: Some(heading),
            notices: Vec::new(),
            rows: contents.into_iter().map(PaletteRow::listed).collect(),
        }
    }

    pub fn count_beside_rows(&self) -> usize {
        usize::from(self.heading.is_some()) + self.notices.len()
    }

    pub const fn has_something(&self) -> bool {
        !self.rows.is_empty() || !self.notices.is_empty()
    }
}

impl RowCounts {
    fn of<'rows>(contents: impl IntoIterator<Item = &'rows RowContent>) -> Self {
        let mut counts = Self::default();
        for content in contents {
            match content.kind() {
                RowKind::Agent => counts.agents += 1,
                RowKind::Pane => counts.panes += 1,
                RowKind::Action => counts.actions += 1,
                RowKind::ProjectCommand => counts.project_commands += 1,
            }
        }
        counts
    }

    pub const fn shown_with(self, filter: PaletteFilter) -> usize {
        match filter {
            PaletteFilter::All => self.panes + self.actions + self.project_commands,
            PaletteFilter::Project => self.project_commands,
            PaletteFilter::Agents => self.agents,
            PaletteFilter::Panes => self.panes,
            PaletteFilter::Actions => self.actions,
        }
    }
}

impl RowSource<'_> {
    pub fn browsed(&self, filter: PaletteFilter) -> FoundRows {
        let listed: Vec<RowContent> = self
            .agents()
            .chain(self.panes())
            .chain(self.listed_actions().map(RowContent::Action))
            .chain(self.commands.listed().map(RowContent::command))
            .collect();
        let sections = match filter {
            PaletteFilter::All => self.sections_of_everything(),
            PaletteFilter::Project => self.sections_of_the_project(),
            PaletteFilter::Agents => self.sections_of_agents(),
            PaletteFilter::Panes => self.sections_of_panes().into(),
            PaletteFilter::Actions => vec![
                self.recent_section(Some(RowKind::Action)),
                self.section_of_actions(),
            ],
        };
        FoundRows {
            sections: with_something(sections),
            counts: RowCounts::of(&listed),
        }
    }

    pub fn searched(&self, filter: PaletteFilter, query: &str) -> FoundRows {
        let matches = self.matches(query);
        let counts = RowCounts::of(&matches);
        let rows: Vec<PaletteRow> = matches
            .into_iter()
            .filter(|content| content.kind().is_in(filter))
            .map(PaletteRow::listed)
            .collect();
        if rows.is_empty() {
            return FoundRows {
                sections: Vec::new(),
                counts,
            };
        }
        let notices = self.notices_beside(filter);
        FoundRows {
            sections: vec![Section {
                heading: None,
                notices,
                rows,
            }],
            counts,
        }
    }

    fn matches(&self, query: &str) -> Vec<RowContent> {
        let everything = self
            .agents()
            .chain(self.panes())
            .chain(self.actions().map(RowContent::Action))
            .chain(self.palette_only_rows().map(RowContent::PaletteOnly))
            .chain(self.commands.all().map(RowContent::command));
        let mut ranked: Vec<(MatchRank, RowContent)> = everything
            .filter_map(|content| Some((self.rank(&content, query)?, content)))
            .collect();
        ranked.sort_by_key(|(rank, content)| {
            let is_unusable = !self.order.was_usable(content);
            let is_not_recent = !self.order.was_used_recently(content);
            (*rank, is_unusable, is_not_recent, content.kind())
        });
        ranked.into_iter().map(|(_, content)| content).collect()
    }

    fn rank(&self, content: &RowContent, query: &str) -> Option<MatchRank> {
        let related = match content {
            RowContent::Agent(row) => row.searched_texts(self.application),
            RowContent::Pane(row) => searched_texts(row.pane, self.application),
            RowContent::Action(row) => vec![words_related_to(row.action).into()],
            RowContent::PaletteOnly(row) => row.related_texts(),
            RowContent::ProjectCommand(command) => related_texts(command),
        };
        let searched = SearchedTexts {
            name: content.name(),
            related,
        };
        MatchRank::of(&searched, query)
    }

    fn agents(&self) -> impl Iterator<Item = RowContent> {
        self.order.agents().iter().cloned().map(RowContent::Agent)
    }

    fn panes(&self) -> impl Iterator<Item = RowContent> {
        self.order.panes().iter().cloned().map(RowContent::Pane)
    }

    fn actions(&self) -> impl Iterator<Item = ActionRow> {
        let source = ActionSource {
            application: self.application,
            pane: self.order.source_pane(),
        };
        offered_actions()
            .filter(move |action| source.offers(*action))
            .map(move |action| source.row_of(action))
    }

    fn listed_actions(&self) -> impl Iterator<Item = ActionRow> {
        self.actions().filter(|row| is_listed(row.action))
    }

    fn palette_only_rows(&self) -> impl Iterator<Item = PaletteOnlyRow> {
        PaletteOnlyRow::all_in(self.application)
    }

    fn sections_of_everything(&self) -> Vec<Section> {
        let [waiting, others] = self.sections_of_panes();
        vec![
            waiting,
            self.recent_section(None),
            others,
            self.section_of_first_commands(),
            self.section_of_actions(),
        ]
    }

    fn sections_of_agents(&self) -> Vec<Section> {
        AgentStatus::ALL
            .iter()
            .map(|status| self.section_of_agents_with(*status))
            .collect()
    }

    fn section_of_agents_with(&self, status: AgentStatus) -> Section {
        let rows = self
            .order
            .agents()
            .iter()
            .filter(|row| row.status_of_its_heading() == status)
            .cloned();
        Section::headed(
            Heading::new(status.label(), ""),
            rows.map(RowContent::Agent),
        )
    }

    fn sections_of_panes(&self) -> [Section; 2] {
        let (waiting, others): (Vec<_>, Vec<_>) = self
            .order
            .panes()
            .iter()
            .cloned()
            .partition(|row| self.order.was_waiting(row));
        [
            Section::headed(
                Heading::new("Waiting for you", ""),
                waiting.into_iter().map(RowContent::Pane),
            ),
            Section::headed(
                Heading::new("Panes", PANES_DETAIL),
                others.into_iter().map(RowContent::Pane),
            ),
        ]
    }

    fn sections_of_the_project(&self) -> Vec<Section> {
        let notices = self.notices_beside(PaletteFilter::Project);
        let about_the_project = Section {
            notices,
            ..Section::default()
        };
        [
            about_the_project,
            self.recent_section(Some(RowKind::ProjectCommand)),
        ]
        .into_iter()
        .chain(self.commands.listed_sources().map(section_of_source))
        .collect()
    }

    fn section_of_first_commands(&self) -> Section {
        let commands: Vec<&ProjectCommand> = self.commands.listed().collect();
        let detail = match commands.first() {
            Some(first) if commands.len() > MOST_COMMANDS_BESIDE_OTHERS => format!(
                "{MOST_COMMANDS_BESIDE_OTHERS} of {}, {} first",
                commands.len(),
                first.source_label
            ),
            _ => String::new(),
        };
        let first_commands = commands.into_iter().take(MOST_COMMANDS_BESIDE_OTHERS);
        Section::headed(
            Heading::new("Project", detail),
            first_commands.map(RowContent::command),
        )
    }

    fn section_of_actions(&self) -> Section {
        let listed = self.listed_actions().map(RowContent::Action);
        Section::headed(Heading::new("Actions", ""), listed)
    }

    fn recent_section(&self, only: Option<RowKind>) -> Section {
        let rows = self
            .order
            .recent_choices()
            .iter()
            .filter_map(|choice| self.offered(choice))
            .filter(|content| only.is_none_or(|kind| kind == content.kind()))
            .take(MOST_RECENT_ROWS)
            .map(PaletteRow::recent);
        Section {
            heading: Some(Heading::new("Used recently", RECENT_DETAIL)),
            notices: Vec::new(),
            rows: rows.collect(),
        }
    }

    fn offered(&self, choice: &RecentChoice) -> Option<RowContent> {
        match choice {
            RecentChoice::Action(action) => self
                .actions()
                .find(|offered| offered.action == *action)
                .map(RowContent::Action),
            RecentChoice::PaletteOnly(action) => self
                .palette_only_rows()
                .find(|offered| offered.action == *action)
                .map(RowContent::PaletteOnly),
            RecentChoice::ProjectCommand(chosen) => self
                .commands
                .all()
                .find(|command| ChosenProjectCommand::of(command) == *chosen)
                .map(RowContent::command),
        }
    }

    fn notices_beside(&self, filter: PaletteFilter) -> Vec<SourceNotice> {
        self.commands
            .result()
            .filter(|_| filter == PaletteFilter::Project)
            .map(|result| result.notices.clone())
            .unwrap_or_default()
    }
}

fn with_something(sections: Vec<Section>) -> Vec<Section> {
    sections
        .into_iter()
        .filter(Section::has_something)
        .collect()
}
