use crate::application::state::Application;
use crate::window::search_popup::Movement;

use super::filter::PaletteFilter;
use super::opening_order::OpeningOrder;
use super::project_commands::KnownCommands;
use super::rows::PaletteRow;
use super::sections::{FoundRows, RowCounts, RowSource, Section};
use super::vacancy::Vacancy;

#[derive(Default)]
pub(super) struct PaletteList {
    order: OpeningOrder,
    query: String,
    filter: PaletteFilter,
    sections: Vec<Section>,
    counts: RowCounts,
    vacancy: Option<Vacancy>,
    selected: usize,
}

impl PaletteList {
    pub fn opened(application: &Application) -> Self {
        Self {
            order: OpeningOrder::of(application),
            ..Self::default()
        }
        .updated(application, "")
    }

    pub fn updated(&self, application: &Application, typed_text: &str) -> Self {
        let query = normalized(typed_text);
        let filter = application
            .opened_palette()
            .map_or(self.filter, |palette| palette.filter);
        let order = self.order.following(application);
        let commands = KnownCommands::of(application);
        let source = RowSource {
            application,
            order: &order,
            commands,
        };
        let FoundRows { sections, counts } = match query.is_empty() {
            true => source.browsed(filter),
            false => source.searched(filter, &query),
        };
        let next = Self {
            order,
            query,
            filter,
            sections,
            counts,
            vacancy: None,
            selected: 0,
        };
        Self {
            selected: next.selection_after(self),
            vacancy: next.vacancy_with(commands, typed_text.trim()),
            ..next
        }
    }

    fn vacancy_with(&self, commands: KnownCommands<'_>, typed_text: &str) -> Option<Vacancy> {
        if !self.sections.is_empty() {
            return None;
        }
        let reason_in_the_project = Vacancy::of_the_project(commands, &self.query);
        if self.filter == PaletteFilter::Project && reason_in_the_project.is_some() {
            return reason_in_the_project;
        }
        if self.query.is_empty() {
            return Some(Vacancy::of_an_empty_list(self.filter));
        }
        Some(Vacancy::NothingMatches {
            typed_text: typed_text.into(),
            matches_elsewhere: self.counts.shown_with(PaletteFilter::All),
        })
    }

    fn selection_after(&self, earlier: &Self) -> usize {
        if self.shows_other_rows_than(earlier) {
            return 0;
        }
        earlier
            .selected_row()
            .and_then(|selected| self.rows().position(|row| row.is_same_as(selected)))
            .unwrap_or_else(|| self.nearest_index_to(earlier.selected))
    }

    fn nearest_index_to(&self, index: usize) -> usize {
        let last = self.rows().count().saturating_sub(1);
        index.min(last)
    }

    pub fn shows_other_rows_than(&self, earlier: &Self) -> bool {
        self.query != earlier.query || self.filter != earlier.filter
    }

    pub const fn filter(&self) -> PaletteFilter {
        self.filter
    }

    pub const fn counts(&self) -> RowCounts {
        self.counts
    }

    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    pub const fn vacancy(&self) -> Option<&Vacancy> {
        self.vacancy.as_ref()
    }

    pub fn rows(&self) -> impl Iterator<Item = &PaletteRow> {
        self.sections.iter().flat_map(|section| &section.rows)
    }

    pub const fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn selected_row(&self) -> Option<&PaletteRow> {
        self.rows().nth(self.selected)
    }

    pub fn select(&mut self, index: usize) {
        if index < self.rows().count() {
            self.selected = index;
        }
    }

    pub fn move_selection(&mut self, movement: Movement) {
        let count = self.rows().count();
        if count == 0 {
            return;
        }
        self.selected = match movement {
            Movement::Up => (self.selected + count - 1) % count,
            Movement::Down => (self.selected + 1) % count,
            Movement::First => 0,
            Movement::Last => count - 1,
        };
    }

    pub fn selected_scroll_position(&self) -> usize {
        if self.selected == 0 {
            return 0;
        }
        let mut first_row = 0;
        let sections_so_far = self.sections.iter().take_while(|section| {
            let has_started = first_row <= self.selected;
            first_row += section.rows.len();
            has_started
        });
        let items_beside_rows: usize = sections_so_far.map(Section::count_beside_rows).sum();
        items_beside_rows + self.selected
    }
}

fn normalized(typed_text: &str) -> String {
    typed_text
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
