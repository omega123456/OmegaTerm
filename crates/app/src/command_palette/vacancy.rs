use super::filter::PaletteFilter;
use super::project_commands::KnownCommands;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Vacancy {
    ReadingProject,
    ProjectNotAvailable,
    EmptyProject,
    NoAgents,
    NoOtherPane,
    NothingMatches {
        typed_text: String,
        matches_elsewhere: usize,
    },
}

impl Vacancy {
    pub fn of_the_project(commands: KnownCommands<'_>, query: &str) -> Option<Self> {
        match commands {
            KnownCommands::BeingRead => Some(Self::ReadingProject),
            KnownCommands::Unavailable => Some(Self::ProjectNotAvailable),
            KnownCommands::Read(_) => query.is_empty().then_some(Self::EmptyProject),
        }
    }

    pub const fn of_an_empty_list(filter: PaletteFilter) -> Self {
        match filter {
            PaletteFilter::Agents => Self::NoAgents,
            _ => Self::NoOtherPane,
        }
    }

    pub fn title(&self) -> String {
        match self {
            Self::ReadingProject => "Reading project commands…".into(),
            Self::ProjectNotAvailable => "Not available in this pane".into(),
            Self::EmptyProject => "No commands in this project".into(),
            Self::NoAgents => "No agents yet".into(),
            Self::NoOtherPane => "No other pane is open".into(),
            Self::NothingMatches { typed_text, .. } => format!("Nothing matches “{typed_text}”"),
        }
    }

    pub fn note(&self) -> String {
        match self {
            Self::ReadingProject => {
                "Checking package.json, Makefile, justfile and .cargo/config.toml.".into()
            }
            Self::ProjectNotAvailable => {
                "Project commands work only for folders on this computer.".into()
            }
            Self::EmptyProject => {
                "omegaTerm looks in package.json, Makefile, justfile and .cargo/config.toml.".into()
            }
            Self::NoAgents => {
                "Start Claude Code, Codex or Gemini CLI in a pane and it appears here.".into()
            }
            Self::NoOtherPane => "Open a tab or split this pane to see it here.".into(),
            Self::NothingMatches {
                matches_elsewhere: 0,
                ..
            } => "Press Esc to clear the search.".into(),
            Self::NothingMatches {
                matches_elsewhere, ..
            } => format!("{matches_elsewhere} in All. Press Tab to change the filter."),
        }
    }
}
