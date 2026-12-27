use std::path::PathBuf;

use omegaterm_engine::contract::worktrees::{RepositoryPlace, WorktreeEntry};

use crate::application::counted::counted;
use crate::application::questions::{AnswerLabels, Question, QuestionChoice, QuestionKind};

const ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Keep them",
    other: None,
    confirm: "Remove worktrees",
};
const IGNORED_FILES_NOTE: &str =
    "This deletes their folders, including ignored files such as .env and node_modules.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CleanWorktrees {
    pub projects: Vec<CleanProject>,
    pub deletes_branches: bool,
    hidden: Option<usize>,
    checking: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CleanProject {
    pub name: String,
    pub main_folder: PathBuf,
    pub worktrees: Vec<WorktreeEntry>,
}

impl CleanProject {
    pub(super) fn with_worktrees(
        place: &RepositoryPlace,
        worktrees: Vec<WorktreeEntry>,
    ) -> Option<Self> {
        if worktrees.is_empty() {
            return None;
        }
        Some(Self {
            name: place.project.clone(),
            main_folder: place.main_folder.clone(),
            worktrees,
        })
    }
}

impl CleanWorktrees {
    pub(super) fn from_projects(
        projects: Vec<CleanProject>,
        hidden: Option<usize>,
        checking: usize,
    ) -> Option<Self> {
        if projects.is_empty() {
            return None;
        }
        Some(Self {
            projects,
            deletes_branches: false,
            hidden,
            checking,
        })
    }

    pub(in crate::application) fn with_branch_deletion(mut self) -> Self {
        self.deletes_branches = true;
        self
    }

    pub(super) fn len(&self) -> usize {
        self.projects
            .iter()
            .map(|project| project.worktrees.len())
            .sum()
    }

    pub(super) fn question(self) -> Question {
        let total = counted(self.len(), "clean worktree");
        let title = format!("Remove {total}?");
        let notes = self.notes();
        Question {
            notes,
            choice: Some(QuestionChoice::DeleteBranches),
            ..Question::new(QuestionKind::RemoveCleanWorktrees(self), title, ANSWERS)
        }
    }

    fn notes(&self) -> Vec<String> {
        let hidden = self.hidden.map(|hidden| match hidden {
            1 => "1 of them is not shown in the list.".into(),
            count => format!("{count} of them are not shown in the list."),
        });
        let checking = match self.checking {
            0 => None,
            1 => Some("1 worktree is still being checked. It stays.".into()),
            checking => Some(format!(
                "{checking} worktrees are still being checked. They stay."
            )),
        };
        [Some(IGNORED_FILES_NOTE.into()), hidden, checking]
            .into_iter()
            .flatten()
            .collect()
    }
}
