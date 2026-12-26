# Ask once before removing several clean worktrees

- Recorded: 2026-12-26T21:23:42Z
- Status: Accepted
- Agent: Pi
- Session: 01a2b413-4731-75ed-9e67-a88c9fd75bfd
- Turn: implement-worktrees-at-scale
- Base commit: 971fe88
- Evidence paths: `crates/app/src/application/worktrees/clean_up.rs`, `crates/app/src/application/worktrees/clean_up_question.rs`, `crates/engine/src/worktrees/removing.rs`

## Context

Agents can leave many worktrees behind. Removing them one at a time requires a separate question for each worktree, even when their work is already in main.

## Decision

- The cleanup dialog lists only local repositories with an open pane. It does not search folders for more repositories or store a list of projects.
- A worktree counts as clean if it needs no force and has no commits that main lacks. Main includes the primary checkout and the known remote default branch, as in the existing worktree status.
- One question can cover several clean worktrees across those repositories. It names all the worktrees that can go, even when the search hides some of them. It warns that ignored files in their folders also go.
- The app leaves out open, locked, missing, and unchecked worktrees. It makes sure that no pane uses a worktree just before its turn. The engine reads that worktree again and calls git without `--force` only if the worktree still qualifies.
- The app removes one worktree at a time. It asks git to delete branches only if the person ticks the checkbox, and it uses only `git branch -d` for this.
- If the person closes the dialog after agreeing, removal continues. If the person quits, the app finishes the current removal and does not start another.

## Alternatives considered

Asking once per worktree keeps the same protections, but the person must answer the same question many times. Removing worktrees in parallel can save time, but git processes can compete for branch files in the same repository.

## Consequences

The person can remove worktrees from several projects with one answer. A worktree that changes before its turn stays, and the app reports it as kept instead of asking to force it. A clean folder may still contain ignored files, which the question names as a risk before removal.

## Relationship to previous decisions

This extends `2026-12-25--let-git-make-and-remove-worktrees-when-the-person-asks--df646c79.md`. The rules that protect changed files, locked worktrees, and unmerged branches still apply.

## Evidence

The owner approved the scope, the definition of clean, and the checkbox that starts unticked. The tests cover a fresh refusal, a worktree opened before its turn, and a batch that continues after the dialog closes.
