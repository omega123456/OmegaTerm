# Use dot-worktrees as the default worktree folder

- **Recorded:** 2026-12-27T10:17:04Z
- **Status:** Accepted
- **Agent:** Pi
- **Session:** 01a2b6ff-c6a3-75b2-b27f-1d77b1e30345
- **Turn:** default-worktree-folder
- **Base commit:** 33369ef
- **Evidence paths:** `crates/engine/src/contract/worktrees.rs`, `crates/app/src/settings_panel/worktree_folder_field.rs`

## Context
The owner asked for `~/.worktrees` instead of `~/worktrees` as the parent folder for new worktrees.

## Decision
Use `~/.worktrees/$project` as the default for `general.worktree_folder`. Keep explicit settings and leave existing worktrees in place.

## Alternatives considered
### Keep `~/worktrees/$project`
This requires the owner to set the requested path manually.

## Consequences
### Positive
- New worktrees use the requested parent folder by default.
### Negative
- Old and new worktrees can be in different folders.
### Risks
- A saved value of `~/worktrees/$project` still selects the old folder.

## Relationship to previous decisions
This supersedes only the default folder in `2026-12-25--let-git-make-and-remove-worktrees-when-the-person-asks--df646c79.md`.

## Evidence
- The owner explicitly requested `~/.worktrees` rather than `~/worktrees`.
