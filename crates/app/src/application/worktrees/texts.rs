use omegaterm_engine::contract::worktrees::WorktreeProblem;

pub const fn problem_text(problem: WorktreeProblem) -> &'static str {
    match problem {
        WorktreeProblem::GitMissing => "git isn't installed on this computer.",
        WorktreeProblem::DeveloperToolsMissing => {
            "git needs Apple's developer tools. Run \"xcode-select --install\" in a shell."
        }
        WorktreeProblem::NoAnswer => "git didn't answer.",
        WorktreeProblem::NoCommits => {
            "This repository has no commits yet, so there is nothing to start from."
        }
        WorktreeProblem::NameNotFree => "This name was taken in the meantime. Choose another one.",
        WorktreeProblem::FolderNotMade => {
            "The folder can't be made. Check the worktree folder in Settings."
        }
        WorktreeProblem::Refused | WorktreeProblem::Stopped => "Couldn't create the worktree.",
    }
}
