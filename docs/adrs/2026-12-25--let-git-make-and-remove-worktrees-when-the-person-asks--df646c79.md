# Let git make and remove worktrees when the person asks

- **Recorded:** 2026-12-25T14:58:23Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 0b32689b-9143-47cf-9f2b-9d4ec93f1550
- **Turn:** implement-step-2
- **Base commit:** 83a86a7
- **Evidence paths:** `crates/engine/src/contract/worktrees.rs`, `crates/engine/src/git.rs`, `crates/engine/src/worktrees/`

## Context
Several agents in one repository get in each other's way. A git worktree gives each of them its own folder and branch. Until now, omegaTerm ran git only to read a repository, and every call ended after 5 seconds.

## Decision
- omegaTerm may change a repository, but only when the person asks for a worktree to be made or removed. It still never runs `git fetch`.
- Worktrees are the person's files. They live outside the app's own folder, in `~/worktrees/$project` unless the setting `general.worktree_folder` says otherwise. Closing a tab or pane never deletes one.
- Making a worktree has no time limit and can be cancelled. Cancelling removes only what that call made.
- Making a worktree runs the hooks of the repository, with the `PATH` of the shell in the pane. omegaTerm copies no files into a worktree. That is the work of a hook.
- git's exit code alone never decides whether a worktree was made, because git also reports the failure of a hook. omegaTerm looks at the list of worktrees.
- Uncommitted changes are deleted only after the person has seen the files and chosen to force it. A branch is deleted only with `git branch -d`. A worktree that git has locked is never removed.
- When the setting names a folder inside the repository, omegaTerm adds it to `.git/info/exclude`.
- The text that git and its hooks print is thrown away. It is neither shown nor logged.
- This works for folders on this computer only, not in WSL, on servers or after `sudo` and `su`.

## Alternatives considered
### Worktrees inside the repository
Editors would index every copy, and git would show the folder as untracked.
### Worktrees inside `~/.omegaterm`
They hold the person's work, not the app's data. Deleting the app's folder must not delete them.
### Removing a clean worktree when its tab closes
git calls a worktree clean although it holds ignored files, such as `.env`. They would vanish silently.
### Copying files such as `.env` into a new worktree
It would be a second way to do what git hooks already do.
### Typing git commands into a shell elsewhere
It is a new use of the terminal and needs its own design.

## Consequences
### Positive
- An agent gets its own copy of a repository with one menu item.
### Negative
- Closed worktrees pile up until the person removes them.
- A repository without a hook starts without `.env` and `node_modules`.
### Risks
- A hook runs the code of the repository, as it does when the person runs git.
- If the app is stopped by force while git makes a worktree, an unfinished one stays behind.

## Relationship to previous decisions
- Extends `2026-12-25--run-git-in-the-background-after-each-command--11ec7098.md`. Reading keeps its limit of 5 seconds, its options and its single module.
- Stays within `2026-12-22--keep-all-user-data-in-a-home-folder--9cd55009.md`, because worktrees are not data of the app.

## Evidence
- The owner chose the folder, the setting, the Force button and git hooks for setup.
- Tried with git 2.50: a failing hook gives an error although the worktree is ready, a stopped `git worktree add` leaves a locked worktree behind, and git deletes ignored files without a question.
