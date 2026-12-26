# Follow git files only on this computer or on the share of the pane

- **Recorded:** 2026-12-26T20:03:30Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** session_01AZRpiKtqnpBvesni2XVNVT
- **Turn:** implement-step-3
- **Base commit:** 78eb956
- **Evidence paths:** `crates/engine/src/git_branch.rs`, `crates/engine/src/git.rs`, `crates/engine/src/network_paths.rs`, `crates/engine/src/worktrees/listing.rs`

## Context
A folder can hold files that name where its repository is: a `.git` file, a `commondir` file and the records of worktrees. When such a file names another computer, Windows contacts that computer and signs in to it as the person, as soon as omegaTerm or git follows the file.

## Decision
On Windows, a `.git` file, a `commondir` file and the records of worktrees are followed only if they stay on this computer or on the share that holds them. omegaTerm checks the text before it touches the place, and doesn't start git where git would follow a refused file. git also never fetches missing objects while omegaTerm reads.

## Alternatives considered
### A list of trusted shares in the settings
Rejected, because a drive letter for the share already solves it.

## Consequences
### Positive
- Opening a prepared folder contacts no other computer through these files.

### Negative
- A local worktree of a repository on a network share or in WSL shows no branch, no changes and no worktree dialogs on Windows.

## Relationship to previous decisions
This extends `2026-12-25--run-git-in-the-background-after-each-command--11ec7098.md` and `2026-12-25--let-git-make-and-remove-worktrees-when-the-person-asks--df646c79.md`, and reverses neither.

## Evidence
- The owner approved the plan for this change, including the loss for worktrees across a share.
