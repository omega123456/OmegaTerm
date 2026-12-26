# Offer early text of a further shell only in its command line and never press Enter for it

- **Recorded:** 2026-12-26T12:07:42Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** e289c3f3-95e2-4243-88f7-6bcef508c1ae
- **Turn:** review-security-early-text
- **Base commit:** e5b7324
- **Evidence paths:** `crates/engine/src/command_line/session/early_text.rs`, `crates/engine/src/command_line/session/remote_shell.rs`, `crates/engine/src/command_line/session/typing.rs`, `crates/engine/src/command_line/session/stages.rs`, `crates/engine/tests/integration/engine/text_from_servers.rs`

## Context
A start script sends back what the person typed while it was reading the terminal, in the message `early`. The engine turned this text into held input, as if the person had typed it a moment ago. Held input goes to the command line of the level, but also straight into the terminal when the level has a running program or an open question. Its line breaks became Enter keys.

Whoever controls a server or another user chooses this text. A server could so still make the `ssh` of this computer suspend itself, and could have a command of its own choice submitted without the person's Enter.

## Decision
- For a level above another shell, `early` text is only offered: it is inserted into the command line of that level, and nothing else can be done with it. It has a type of its own that knows only the command line, belongs to its level and ends with it. It never becomes held input.
- Control characters are removed. Line breaks inside the text stay line breaks in the command line and submit nothing.
- The text is taken only while the level is starting. If it can't be inserted when held input is released, it is dropped.
- omegaTerm never presses Enter for this text. If the input that the engine held itself contains Enter, or a shortcut that could submit, the text is dropped and the person's input is delivered as typed. The Enter that omegaTerm presses for the first command of a pane is given up as soon as any command is submitted.
- The first level of a pane keeps its behaviour, because nothing lies below it.

## Alternatives considered
### Dropping the text for every further shell
What people type during a login would always be lost.
### Dropping the held Enter and keeping the text
The person's own input would change, and a command that they finished would not run.
### Holding the text together with other input, marked as foreign
Every place that delivers held input would have to remember the mark.

## Consequences
### Positive
- No text that a server or another user sends back reaches the terminal of a level below, and none runs without an Enter of the person.
### Negative
- A command typed during the login waits in the command line until the person presses Enter.
- If the login ends in the middle of a line that the person finishes with Enter at once, only the second half of the line runs.
- The text is lost if the start files of the shell ask a question that the person answers, or if the command line could not be started.
### Risks
- An Enter that the person presses in the moment in which the text appears submits it before they have read it.

## Relationship to previous decisions
- Refines `2026-12-26--type-text-back-into-the-terminal-only-for-the-first-shell-of-a-pane--5d75b0b0.md` and closes the risk that it names. The text of `early` from a shell with hooks no longer goes to the held input of its level.
- Refines `2026-12-23--bring-the-hooks-to-shells-elsewhere-through-the-terminal--5af8aa56.md` and `2026-12-24--follow-the-person-into-the-shell-of-another-user--7908cfc4.md`.

## Evidence
- Before the change, a stand-in server suspended the `ssh` of this computer with an open question, behind a first command, and with a reported command that never ran.
- The tests in `text_from_servers.rs` cover these ways, a command with a line break, and an Enter that was held for the person or pressed for the first command of a pane.
