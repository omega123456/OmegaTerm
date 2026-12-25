use omegaterm_engine::contract::worktrees::WorktreeContents;

use crate::application::counted::counted;
use crate::application::questions::{AnswerLabels, Question, QuestionChoice, QuestionKind};

use super::removing::{AgreedRemoval, RemovalTarget};

const FOLDER_NOTE: &str =
    "This deletes the folder, including ignored files such as .env and node_modules.";
const MISSING_FOLDER_NOTE: &str = "Its folder is already gone, so git only forgets it.";
const SUBMODULES_NOTE: &str =
    "It has submodules. Commits that are only in their folders are lost too.";
const LOCKED_NOTE: &str = "git has locked this worktree. Unlock it in a shell first.";
const NO_ANSWER_NOTE: &str =
    "git didn't answer, so omegaTerm can't tell whether it has changes. Nothing was removed.";
const REFUSED_NOTE: &str =
    "git couldn't delete everything. A program may still be using a file in the folder.";

pub struct RemovalQuestion {
    pub target: RemovalTarget,
    pub contents: WorktreeContents,
    pub open_panes: usize,
    pub stopped_text: Option<String>,
}

impl RemovalQuestion {
    pub fn asked(self) -> Question {
        let title = self.title();
        let notes = self.notes();
        let answers = self.answers();
        let choice = self.choice();
        let kind = QuestionKind::RemoveWorktree(AgreedRemoval {
            target: self.target,
            is_forced: self.contents.needs_force(),
            deletes_branch: false,
        });
        Question {
            changed_files: self.contents.changed_files,
            notes,
            choice,
            ..Question::new(kind, title, answers)
        }
    }

    fn title(&self) -> String {
        let name = self.target.worktree.shown_name();
        if let Some(lost) = self.lost_text() {
            return format!("Remove \"{name}\" and lose {lost}?");
        }
        if let Some(stopped) = &self.stopped_text {
            return format!("Remove \"{name}\" and stop {stopped}?");
        }
        format!("Remove \"{name}\"?")
    }

    fn lost_text(&self) -> Option<String> {
        let changed_files = self.contents.changed_files.len();
        if changed_files > 0 {
            return Some(counted(changed_files, "changed file"));
        }
        let commits = self.contents.commits_on_no_branch;
        (commits > 0).then(|| counted(commits, "commit"))
    }

    fn notes(&self) -> Vec<String> {
        let what_is_lost = [
            self.note_about_changes(),
            self.note_about_loose_commits(),
            self.contents.has_submodules.then(|| SUBMODULES_NOTE.into()),
            self.note_about_stopping(),
        ];
        let what_goes = [
            Some(self.note_about_the_folder().into()),
            self.note_about_panes(),
        ];
        [
            joined(what_is_lost),
            joined(what_goes),
            self.note_about_the_branch(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn note_about_changes(&self) -> Option<String> {
        match self.contents.changed_files.len() {
            0 => None,
            1 => Some("This change isn't committed, so nothing can bring it back.".into()),
            _ => Some("These changes aren't committed, so nothing can bring them back.".into()),
        }
    }

    fn note_about_loose_commits(&self) -> Option<String> {
        match self.contents.commits_on_no_branch {
            0 => None,
            1 => Some("1 commit is on no branch, so it is lost.".into()),
            count => Some(format!(
                "{count} commits are on no branch, so they are lost."
            )),
        }
    }

    fn note_about_stopping(&self) -> Option<String> {
        let stopped = self.stopped_text.as_ref()?;
        self.lost_text()
            .map(|_| format!("This also stops {stopped}."))
    }

    const fn note_about_the_folder(&self) -> &'static str {
        match self.target.worktree.is_folder_missing {
            true => MISSING_FOLDER_NOTE,
            false => FOLDER_NOTE,
        }
    }

    fn note_about_panes(&self) -> Option<String> {
        let panes = self.open_panes;
        (panes > 1).then(|| format!("It's open in {panes} panes. All of them close."))
    }

    fn note_about_the_branch(&self) -> Option<String> {
        let branch = self.target.worktree.branch.as_ref()?;
        let main = &self.contents.main_name;
        match self.contents.commits_not_in_main {
            0 => None,
            1 => Some(format!(
                "Branch {branch} has 1 commit that isn't in {main}. The branch is kept, so it stays."
            )),
            count => Some(format!(
                "Branch {branch} has {count} commits that aren't in {main}. The branch is kept, so they stay."
            )),
        }
    }

    fn answers(&self) -> AnswerLabels {
        let stops_programs = self.stopped_text.is_some();
        AnswerLabels {
            cancel: match stops_programs {
                true => "Keep open",
                false => "Keep it",
            },
            other: None,
            confirm: self.confirming_label(stops_programs),
        }
    }

    fn confirming_label(&self, stops_programs: bool) -> &'static str {
        if self.contents.needs_force() {
            return "Force remove";
        }
        match stops_programs {
            true => "Remove and stop",
            false => "Remove worktree",
        }
    }

    fn choice(&self) -> Option<QuestionChoice> {
        let is_branch_safe_to_delete =
            self.contents.commits_not_in_main == 0 && !self.target.worktree.is_folder_missing;
        let branch = self.target.worktree.branch.clone();
        branch
            .filter(|_| is_branch_safe_to_delete)
            .map(QuestionChoice::DeleteBranch)
    }
}

fn joined(notes: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let sentences: Vec<String> = notes.into_iter().flatten().collect();
    (!sentences.is_empty()).then(|| sentences.join(" "))
}

pub struct KeptWorktree {
    target: RemovalTarget,
    verb: &'static str,
    note: &'static str,
    confirm: &'static str,
}

impl KeptWorktree {
    pub const fn locked(target: RemovalTarget) -> Self {
        Self {
            target,
            verb: "remove",
            note: LOCKED_NOTE,
            confirm: "Check again",
        }
    }

    pub const fn unknown(target: RemovalTarget) -> Self {
        Self {
            target,
            verb: "check",
            note: NO_ANSWER_NOTE,
            confirm: "Check again",
        }
    }

    pub const fn refused(target: RemovalTarget) -> Self {
        Self {
            target,
            verb: "remove",
            note: REFUSED_NOTE,
            confirm: "Try again",
        }
    }

    pub fn explained(self) -> Question {
        let name = self.target.worktree.shown_name();
        let title = format!("Can't {} \"{name}\"", self.verb);
        let answers = AnswerLabels {
            cancel: "Keep it",
            other: None,
            confirm: self.confirm,
        };
        let kind = QuestionKind::CheckWorktreeAgain(self.target);
        Question {
            notes: vec![self.note.into()],
            ..Question::new(kind, title, answers)
        }
    }
}
