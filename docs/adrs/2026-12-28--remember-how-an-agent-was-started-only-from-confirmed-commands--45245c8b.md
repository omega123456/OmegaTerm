# Remember how an agent was started only from commands that omegaTerm or the shell itself confirmed

- **Recorded:** 2026-12-28T20:24:48Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 536306ad-1da1-4803-a71d-c59c05cb1f87
- **Turn:** fish-command-reports
- **Base commit:** 1e54199
- **Evidence paths:** `.agent/plans/2026-12-28_review_high_findings_plan.md`, `shell/hooks.fish`, `crates/engine/src/shells/fish.rs`, `crates/engine/src/command_line/session/facts.rs`, `crates/engine/src/command_line/session/levels.rs`

## Context
omegaTerm remembers the command that started an agent and types it again after a restart. In shells without the hidden fish, it took this command from the standard mark `OSC 133;C`. Any program, file or server can print this mark. Printed text could therefore become a command that runs at the next restart. This was shown in a fish tab: a printed file made omegaTerm save and run a command that the person never typed.

## Decision
- The start of an agent is remembered only from a command that omegaTerm itself submitted, or that the shell of the pane reported in a message with the secret of the pane.
- Standard marks still drive the shown activity and the notices, also for a shell on a server or inside another shell. They never decide what is typed into a shell.
- A fish tab loads one script of omegaTerm, `hooks.fish`, after the person's own files. The script reports each command before it starts, and reports its end. omegaTerm accepts only the messages of this script from fish.
- The secret is in a file that only the person can read. The script reads it for each message. The folder of the file is given to the script on the command line of fish, and never through the environment. A program that `config.fish` starts would otherwise inherit it.
- The person's fish files are never changed.
- Git Bash reports no commands. For an agent there, omegaTerm remembers only the agent's usual command, as before.
- Start commands that older versions saved are trusted and start as before.

## Alternatives considered
### Removing risky parts from the printed command
There is no reliable way to tell a wrapper of the person from a planted program.
### Always using the agent's usual command in fish tabs
The agent would come back with the wrong login when the person starts it through a wrapper.
### Asking before each saved command starts again
It adds a question to every restart, and the person can't easily judge the answer.

## Consequences
### Positive
- Printed text can't become the command that restarts an agent.
- Agents in fish tabs still come back through the person's own wrapper and with their own login.
### Negative
- fish tabs are no longer free of our scripts.
- After `exec fish`, the script is gone. Agents that start later in that tab come back at most with their usual command.
### Risks
- A command that was planted before this change is still saved. It runs at the next restart, and is saved again if an agent then runs, because omegaTerm types it and fish reports it.
- A program that runs as the person can read the file with the secret if it looks for it. The same is true for bash.

## Relationship to previous decisions
- Refines `2026-12-25--resume-agents-by-remembering-how-they-were-started-and-their-conversation--6547ca51.md`. It did not say where the start command may come from.
- Refines `2026-12-22--authenticate-shell-messages-and-open-no-network-port--10ffa8ad.md`. fish tabs now have a secret and authenticated messages too.
- Refines `2026-12-22--isolate-the-fish-input-line-from-the-users-fish-setup--535274a5.md`. A fish tab still has the person's full fish setup, and now loads one script of ours after it.

## Evidence
- The owner chose that fish reports the typed command with the secret of the pane, and that saved commands of older versions are trusted.
- `a_mark_in_a_printed_file_never_becomes_the_command_that_starts_an_agent` and `a_mark_that_an_agent_prints_never_becomes_the_command_that_starts_it` failed before the change, and the planted command ran after the restart.
- `printed_text_never_replaces_the_command_that_the_person_typed` covers a false report with a wrong secret.
