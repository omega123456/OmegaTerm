# Show the agent worktree without changing the shell

- **Recorded:** 2026-12-27T19:57:13Z
- **Status:** Accepted
- **Agent:** Pi
- **Session:** 01a2b8fb-dc53-708d-8895-cb6b10af0937
- **Turn:** ?
- **Base commit:** 037dc0c
- **Evidence paths:** `agents/catalogue.toml`, `agents/hooks/pi.ts`, `crates/engine/src/agents/conversations/hook_reports.rs`, `crates/engine/src/agents/worktree_display.rs`, `crates/engine/src/contract/events.rs`, `crates/engine/src/engine/agent_watch.rs`, `crates/app/src/tab_bar/rows.rs`, `crates/app/src/window/menus/worktree_items.rs`

## Context

A foreground agent can switch Git worktrees without returning to the shell prompt. The tab then shows the shell's original worktree, even though the agent is working somewhere else. The shell's folder still matters because omegaTerm uses it to restore the pane and to choose which worktree to remove.

## Decision

- A hook that the person approves can add the agent's current folder to the existing private report. The report keeps the latest metadata, not the hook input or terminal output. Reports without a folder are still valid for resuming the agent.
- The engine matches the report to the foreground agent by agent ID, process ID, and process start time. It reads repository files off the window thread and makes sure that the process, report, and pane still match before it sends the result. It applies the existing path restrictions before reading files and does not run Git or watch repositories for this feature.
- The engine sends a separate event for the tab display. A linked worktree supplies its name and project. The main checkout or a folder outside a repository shows no worktree badge. If there is no usable report, or the agent exits, the tab falls back to the shell. A custom tab name stays in place.
- The reported folder never replaces the shell's folder or repository. It does not change the saved layout, how the agent resumes, or the worktree that removal targets. If the tab shows a different location, the removal menu names the shell worktree.

## Alternatives considered

### Replace the shell's repository with the agent's repository

This keeps one location for the pane, but it can change what a saved layout restores or what a removal command deletes.

### Keep following only the shell

This needs no folder report, but the tab stays out of date until the agent returns to the shell.

## Consequences

### Positive

The person can see where the foreground agent works without changing the pane's saved location or removal target.

### Negative

The tab follows agents only when their hooks can report a usable folder. Pi is the first supported agent. Claude Code is not enabled because the isolated test could not make sure that its worktree switches report the correct folder and process.

### Risks

An agent version can change when it reports its folder. If omegaTerm cannot use the report, the tab shows the shell location instead.

## Relationship to previous decisions

- Extends `2026-12-25--resume-agents-by-remembering-how-they-were-started-and-their-conversation--6547ca51.md` with optional folder metadata in the same private report. Consent and the source of conversation IDs stay unchanged.
- Keeps shell-based layout and removal under `2026-12-22--restore-only-the-layout-and-never-store-terminal-output--3035376a.md`, `2026-12-25--keep-saved-layouts-and-layout-snapshots-as-separate-files--46253bb1.md`, and `2026-12-25--let-git-make-and-remove-worktrees-when-the-person-asks--df646c79.md`.
- Keeps the path restrictions from `2026-12-26--follow-git-files-only-on-this-computer-or-on-the-share-of-the-pane--d0023262.md`. It does not change agent status detection or the discovery of background agents.

## Evidence

- The implementation plan asks for the foreground agent's worktree in the tab without changes to the shell folder, layout, resume behavior, or removal target.
- The macOS probe with Pi 1.12.0 reported the main checkout, two linked worktrees, and the main checkout again from one foreground process. A canceled switch kept the prior report, and Pi without the hook sent no report.
- The engine tests cover process ID reuse, two panes in one repository, and a folder lookup that returns after a switch. The app tests make sure that the display can change without a layout save and that removal still targets the shell worktree.
