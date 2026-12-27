# Verify Claude worktree reports against the foreground session

- **Recorded:** 2026-12-27T23:00:10Z
- **Status:** Accepted
- **Agent:** Pi
- **Session:** 01a2b9a4-5971-708d-8895-cc2229a4180e
- **Turn:** ?
- **Base commit:** 037dc0c
- **Evidence paths:** `.agent/plans/agent-worktree-indicator.md`, `agents/catalogue.toml`, `crates/engine/src/agents/hooks/reporter.rs`, `crates/engine/src/engine/agent_hooks.rs`, `crates/app/src/window/strip_notice.rs`

## Context
Claude Code keeps its own records for resuming conversations. These records do not tell omegaTerm when a foreground agent switches worktrees. The approved plan calls for the tab and the pane to follow that agent without moving the shell.

## Decision
Offer a separate choice to add a Claude Code hook for the display only. Accept a folder only from an attended session whose process and session IDs match the hook. Ignore subagents. The existing foreground process and start time rules still apply.

Use `SessionStart` for the initial folder. For `CwdChanged`, the new folder must agree with `cwd`. For `PostToolUse`, the destination of a successful `EnterWorktree` or `ExitWorktree` must agree with `cwd`. Reject a report if the required evidence is missing or inconsistent. Keep only the folder and process metadata in the private report. Claude Code's own records remain the source for resuming conversations.

## Alternatives considered
### Infer a switch from worktree creation
A different pane or a subagent can create a worktree. The `WorktreeCreate` hook also replaces Claude Code's own creation step.

### Accept the working folder of any tool
A tool can run in another folder without moving the session.

## Consequences
### Positive
- A person can opt into folder reports without changing how Claude Code resumes.
### Negative
- A version that omits required fields cannot report those changes.
### Risks
- If a switch event carries the previous folder, the display can stay at the last accepted folder until the next valid report.

## Relationship to previous decisions
This supersedes only the exclusion of Claude Code in `2026-12-27--show-the-agent-worktree-without-changing-the-shell--4097109f.md`. It keeps the display separate from the shell, the saved layout and the removal target. It retains the consent and resume rules in `2026-12-25--resume-agents-by-remembering-how-they-were-started-and-their-conversation--6547ca51.md`.

## Evidence
- The owner identified Claude Code as a required part of the approved plan.
- In an isolated macOS profile, Claude Code 2.1.358 sent `SessionStart` and `CwdChanged` with the foreground process ID, matching session ID and `CLAUDE_CODE_SESSION_ATTENDED=1`.
- In a separate offline test, the built-in tools returned `worktreePath` on entry and on a direct switch, and `restoredCwd` on exit. Each matched the next working folder. The local tool interface did not emit `PostToolUse`, so the test did not establish the timing of that event in a model-driven session.
