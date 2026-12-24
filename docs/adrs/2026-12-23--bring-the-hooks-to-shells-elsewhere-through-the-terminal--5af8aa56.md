# Bring the hooks to shells elsewhere through the terminal

- **Recorded:** 2026-12-23T22:40:28Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 6308a404-a90d-4529-acd5-fa1a251d0d2f
- **Turn:** phase-3
- **Base commit:** d2e628b
- **Evidence paths:** `.agent/plans/2026-12-23_remote_shells_plan.md`, `shell/ssh.sh`, `shell/ssh.ps1`, `shell/remote/`, `crates/engine/src/shells/remote/`, `crates/engine/src/command_line/session/servers.rs`, `crates/engine/tests/integration/engine/privacy.rs`

## Context
The hidden fish and its command line only worked for shells on this computer. After `ssh`, or in a WSL distribution, the pane was a plain terminal. A shell elsewhere can't read files that omegaTerm writes here, and nothing may have to be installed on a server first.

## Decision
- A shell elsewhere gets its hooks through the terminal it already has. A short start command announces itself, and omegaTerm then types the hooks with the echo switched off. They live in a temporary folder that only the user can read, and that is removed when the shell ends.
- There is one connection: the one the person opened. omegaTerm opens no second one, keeps no password and reads no ssh file itself.
- A function `ssh` in the shell decides with `ssh -G` whether a call opens a login with a terminal. All other calls reach the real `ssh` unchanged. A setting switches the function off.
- The function announces each login with a random number that is good for one announcement. The shell elsewhere makes its own secret and sends it once, with that number.
- Each level of a pane (this computer, a server, a server behind it) has its own secret. A level ends only through a message with the secret of a level below it.
- Values of variables never travel. A shell elsewhere sends names, folders and exit statuses only.
- A device that can't run the start command gets the usual `ssh` after one line of explanation, and is remembered until the shell ends.

## Alternatives considered
### A second connection for private data
On Windows, passwords and codes would be asked twice, in a dialog that would have to be built.
### A built-in SSH client (`russh`)
Jump hosts, `Include` and `Match` rules and hardware keys would have to be rebuilt, and it needs an async runtime.
### Rewriting the typed text in the engine
Aliases would be missed, and the shell's history would fill with long commands.
### A bundled helper program
It would be another signed program, and couldn't run on servers.

## Consequences
### Positive
- Password questions, keys, jump hosts and the settings of `ssh` work as before, because the real `ssh` does the login.
- Nothing has to be installed on a server, and nothing stays there after the shell ends.
- Output of a server can't change the shell on this computer.
### Negative
- The check of the options exists twice, for bash and zsh and for PowerShell. A shared list of cases keeps them in step.
- `type ssh` shows omegaTerm's function.
- After a failed start on a device that can't run the script, the person may have to log in twice.
### Risks
- The secret of a level elsewhere passes through that computer. Whoever controls the server can imitate that level, but no level below it.
- If a server is switched off suddenly, its temporary folder can stay behind.

## Relationship to previous decisions
- Refines `2026-12-22--authenticate-shell-messages-and-open-no-network-port--10ffa8ad.md`. There is a secret for each level instead of each pane, and a shell elsewhere makes its own. omegaTerm's own random secret is part of every message, as before. The rule that secrets never travel through the terminal stream is about the person's secrets and the values of variables, and it stays. No network port is opened.
- Refines `2026-12-22--isolate-the-fish-input-line-from-the-users-fish-setup--535274a5.md`. fish keeps a history of its own for each server and each distribution. Its configuration stays isolated.

## Evidence
- The owner's trial on the Mac with the real `ssh` passed: 16 lines with 10752 characters and a question with 453 characters arrived unchanged, and nothing was echoed.
- Tests with a stand-in for `ssh` cover the login, the end, a lost connection, a router, a second server, a suspended connection and faked messages, from bash 3.2, bash 5.2 and zsh.
- A test checks that neither secret is ever typed to a server or logged, and that no value of a variable appears in the stream.
