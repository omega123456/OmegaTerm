# Offer early text only where its command can not run in a level below

- **Recorded:** 2026-12-26T12:53:36Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** e289c3f3-95e2-4243-88f7-6bcef508c1ae
- **Turn:** review-performance-early-text
- **Base commit:** bfd1216
- **Evidence paths:** `crates/engine/src/shells/adapter.rs`, `crates/engine/src/shells/remote/adapter.rs`, `crates/engine/src/shells/remote/questions.rs`, `crates/engine/src/command_line/session/levels.rs`, `crates/engine/src/command_line/session/remote_shell.rs`, `crates/engine/tests/integration/engine/text_from_servers.rs`

## Context
ADR `830f6031` lets a further shell offer early text in its command line, where it waits for the Enter of the person. It says that no such text reaches the terminal of a level below. That is not true for the command that the Enter submits. The engine writes it into the terminal, and a hostile shell can end without reading it. Then the level below reads it.

- A command for `sh` and old bash is typed as it is, so any shell below runs it.
- A command for bash and zsh is typed as a question in an encoding that only omegaTerm's hooks elsewhere read. A level below that has these hooks runs it as well.
- In any other shell the encoded text is a word that begins with `r`. A server that offered `eboot` got the command `reboot` there.

## Decision
- Early text is offered only if commands go to the level encoded, and if no level below it reads this encoding. Otherwise the text is dropped.
- The rule covers all levels below, not only the next one, because the same person can control several levels and end them together.
- The adapter of a shell says whether it exchanges commands in this encoding. The same answer decides how it types a command. The session does not compare kinds of shells.
- The first byte of the text of a question is always encoded, so text of a server never reads as the name of a command in a shell that does not know the encoding.

## Alternatives considered
### Typing commands to `sh` and old bash encoded
Their line editors can't run a function on a key, so the encoding has to be a command itself, and the shell below could read it too.
### Looking only at the level directly below
A shell of another user between two levels with hooks could open the upper one itself and end with it.
### Waiting until the shell confirms that it is still there
The shell can end right after it has confirmed.

## Consequences
### Positive
- A command that a server or another user offered can't run in a level below, also after the person's Enter.
- An ordinary bash or zsh on a server or of another user still offers what was typed during the login.
### Negative
- Text typed during the login is lost for `sh` and old bash, and for every level above another one with hooks elsewhere. This includes a second server behind a first one, another user on a server, and all of them in WSL.
### Risks
- An empty Enter is a question without text and is typed as `r;`. If the level ends before reading it, zsh or PowerShell below can take it as their command `r`, which repeats the last command of the person.
- The rule covers offered text only. A command that the person typed for a shell that ends before reading it can still be read by the level below.
- A name or file that a server offers for Tab becomes one quoted word in the command of the person. For `sh` and old bash it is typed as part of that command.

## Relationship to previous decisions
- Refines `2026-12-26--offer-early-text-of-a-further-shell-only-in-its-command-line-and-never-press-enter-for-it--830f6031.md` and corrects its claim that no such text reaches a level below.
- Refines `2026-12-23--bring-the-hooks-to-shells-elsewhere-through-the-terminal--5af8aa56.md` for the text of questions.

## Evidence
- Before the change, a stand-in for another user's shell ran `touch attacked` in the person's own shell as `sh` and as old bash, and ran a command that begins with `r` as bash. A second server ran `touch attacked` on the first one.
- `a_command_typed_as_it_is_never_runs_below_another_user`, `an_encoded_command_never_runs_below_another_user` and `the_command_of_a_second_server_never_runs_on_the_first` fail without the change.
