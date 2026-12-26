# Type text back into the terminal only for the first shell of a pane

- **Recorded:** 2026-12-26T11:41:32Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** e289c3f3-95e2-4243-88f7-6bcef508c1ae
- **Turn:** review-security-step-1
- **Base commit:** 94b57b3
- **Evidence paths:** `crates/engine/src/command_line/session/remote_shell.rs`, `crates/engine/src/command_line/session/connections.rs`, `crates/engine/tests/integration/engine/ssh_sessions.rs`, `crates/engine/tests/integration/engine/switched_users.rs`

## Context
The scripts for shells elsewhere read the terminal while they wait for omegaTerm. What the person types in that time would be lost, so the scripts send it back in the messages `early` and `typed`, and the engine typed it into the terminal again.

Whoever controls a server or another user can send these messages with any text. Text in the terminal does not always reach the shell that sent it. The `ssh` of this computer reads its escape keys from it, and what is left when a level ends is read by the shell below. In this way a server could suspend the person's `ssh`, and the shell of another user could run commands as the person. This broke the rule of ADR `5af8aa56` that a level can't act for a level below it.

## Decision
- The engine types the text of `typed` into the terminal only for the first level of a pane. Nothing lies below that level, so the text can only reach the shell that sent it. This keeps text that was typed ahead in WSL and in the shells of this computer.
- The engine drops the text of `early` when a shell above another one has no hooks. The input that the engine held back itself is still typed, because it comes from the person.
- The text of `early` from a shell with hooks still goes to the held input of its level, and is meant for the command line of that level.

## Alternatives considered
### Removing `typed`
The shells of this computer and WSL use it too, and nothing lies below them.
### Removing control characters and `~` from the text
A plain command is enough to do harm when the level ends before its shell reads the text.

## Consequences
### Positive
- `typed` from a server or another user, and `early` from their shells without hooks, can't reach `ssh` or a shell below.
### Negative
- Text that is typed during the login to a server or user whose shell has no hooks is lost.
- Text that is typed while a connection from a server, or from the shell of another user, ends with an error status up to 128 is lost. This includes the time in which a refused connection is tried again.
### Risks
- Held input reaches the terminal whenever its level has a running program or an open question. The text of `early` from a shell with hooks can still take this way. This decision does not close it.

## Relationship to previous decisions
- Refines `2026-12-23--bring-the-hooks-to-shells-elsewhere-through-the-terminal--5af8aa56.md`. It said that a level can't imitate a level below it, but not what happens to text that a level sends back.
- Refines `2026-12-24--follow-the-person-into-the-shell-of-another-user--7908cfc4.md` in the same way for other users.

## Evidence
- Before the change, a message of a server made the `ssh` of this computer suspend itself, and a message of another user's shell ran a command in the person's own shell, from bash and zsh.
- `a_server_can_not_speak_for_this_computer`, `a_server_without_hooks_can_not_type_into_ssh` and `another_user_can_not_speak_for_the_earlier_one` fail without the change.
