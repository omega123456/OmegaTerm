# Alert about long commands and name only their program

- **Recorded:** 2026-12-25T14:25:32Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** e19e339d-0f6d-458f-a9e2-9f33a844a255
- **Turn:** command-alerts
- **Base commit:** 113fe08
- **Evidence paths:** `crates/engine/src/contract/notices.rs`, `crates/engine/src/contract/settings.rs`, `crates/engine/src/agents/command_name.rs`, `crates/engine/src/agents/tracker.rs`, `crates/engine/src/engine/agent_watch.rs`, `crates/app/src/alerts/shown_notice.rs`

## Context
Notices only covered agents, so a long build that ended in a hidden pane said nothing. A notice about a command can become a system notification. macOS and Windows keep notifications in their own history and can show them on the lock screen, and a command line can hold a password or a token.

## Decision
- The engine decides which commands get a notice, with the same rules about hidden panes and read notices as for agents. By default, these are commands that ran for 30 seconds or longer. The person can change the time or switch these alerts off.
- A notice about a command carries the name of the program, the exit status, the time it ran and its place. It never carries the arguments or the full command.
- If the name isn't clear, or the command starts with a space, the notice has no name.
- A command in which an agent ran gets no command notice, because the notices of the agent cover it.
- The contract has a separate type for these notices, `CommandNotice`, beside `Notice`, which always belongs to an agent.

## Alternatives considered
### The full command in every alert
It tells the most, but a secret typed as an argument would end up in the history of the system.
### The full command inside the app and only the name in system notifications
It was offered. The person chose one short text with the name and the result.
### An alert that is asked for on a single command
It was left out for now. The time limit decides.
### An optional agent in the existing notice type
It would change a type of the contract that is already there.

## Consequences
### Positive
- Arguments never reach the notification history of the system.
- Popups, the list, the count, sounds and system notifications work the same way for agents and commands.
### Negative
- Two runs of the same program look alike in the alerts.
- A command with a quoted path or value has no name in its alert.
### Risks
- The event about a finished command still brings its full text to the app, for screen readers. Code that builds a notification from that event would go around this rule.

## Relationship to previous decisions
- Follows the same concern as `2026-12-22--restore-only-the-layout-and-never-store-terminal-output--3035376a.md`, and doesn't change it.

## Evidence
- The person approved the plan with the name and result as the text, a limit of 30 seconds, and no alerts for single commands.
- Tests check that a notice contains no arguments, also with a real shell, and that unclear commands have no name.
