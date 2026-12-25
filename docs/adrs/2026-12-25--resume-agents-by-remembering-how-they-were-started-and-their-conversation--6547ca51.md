# Resume agents by remembering how they were started and their conversation

- **Recorded:** 2026-12-25T14:20:11Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 267ec79e-d2e9-45ef-a84d-c18747ad6504
- **Turn:** ?
- **Base commit:** 113fe08
- **Evidence paths:** `.agent/plans/2026-12-25_resume_agents_plan.md`, `crates/engine/src/contract/layout.rs`, `crates/engine/src/agents/`, `agents/catalogue.toml`

## Context
Every agent ends when omegaTerm quits, and only the shell and folder of its pane come back. Starting the agent's own "continue" command is no answer, because several agents can run in one folder and people often start an agent through a wrapper for one of their logins.

## Decision
- Each pane in `layout.toml` also remembers its agent, the command that started it without the prompt, and the ID of its conversation.
- A restored or reopened pane starts a fresh shell, then runs that command with the agent's own option to resume that conversation. A setting, on by default, turns this off.
- The conversation comes only from a reliable source: the agent's own record of its running programs, or a small hook that reports it. It is never guessed from the folder.
- A hook is added to an agent's settings only after the person agreed once for that agent. omegaTerm changes and removes only its own entry.
- Hooks report through files in a private folder inside omegaTerm's home folder. No port or service is opened.
- When it is unclear how the agent was started or which login it used, the pane opens a plain shell.

## Alternatives considered
### Continue the newest conversation in the folder
It mixes up agents that share a folder.
### Keep agents running in a background service
Still too much, as decided before.
### Save the whole typed command
It can contain the prompt, which must not reach the disk.

## Consequences
### Positive
- Each pane gets its own conversation and login back after a restart.
### Negative
- Every agent needs its own data for resuming and for its hook, and these can change with new versions of the agent.
### Risks
- An answer in progress when the app quits is cut off.
- Agents on servers and in WSL are not resumed, because their programs can't be seen.

## Relationship to previous decisions
- Supersedes one part of `2026-12-22--restore-only-the-layout-and-never-store-terminal-output--3035376a.md`: a pane no longer always starts with only a fresh shell, and the layout now also holds the pane's agent. Still valid: terminal output never reaches the disk, there is no background service, and the app warns before quitting while something is running.
- Builds on `2026-12-22--recognise-agents-with-herdrs-rules-and-signed-daily-updates--59fc9e56.md`, which left room for hooks in agents on top of reading the screen. Agent status still comes from the screen.

## Evidence
- The owner chose automatic resuming with a setting, all 22 agents, resuming for reopened tabs and panes, and one question per agent before a hook is added.
