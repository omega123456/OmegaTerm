# Follow the person into the shell of another user

- **Recorded:** 2026-12-24T11:52:47Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 6d4ad296-4380-4784-b302-a7667c9aa02e
- **Turn:** phase-2
- **Base commit:** d8bc4a6
- **Evidence paths:** `.agent/plans/2026-12-24_switched_users_plan.md`, `shell/following.sh`, `shell/switch-user.sh`, `shell/remote/start.sh`, `shell/remote/receive.sh`, `crates/engine/src/shells/remote/connection.rs`, `crates/engine/src/command_line/session/connections.rs`, `crates/engine/src/command_line/session/levels.rs`, `crates/engine/tests/integration/engine/switched_users.rs`

## Context
The command line followed the person to servers and into WSL, but not into a shell that `sudo` or `su` opened. Such a shell runs on the same computer as another user. That user can't read the private files of the first shell, and `sudo` may allow only exact commands.

## Decision
- The shell of another user gets its hooks in the way that `ssh` introduced: a start script announces itself with a one-time number, and omegaTerm types the hooks through the terminal with the echo switched off. The real `sudo` or `su` asks for the password.
- Functions `sudo` and `su` in bash and zsh touch only the calls that open a shell. Every other call and every unknown option reaches the real program unchanged. A setting switches the functions off.
- The start script lies in a file under `/tmp` that everyone can read and only the person can change. It contains no secret. The one-time number, the kind of start and the wanted shell are words of the call.
- For `sudo su` and `sudo` with a named shell, `sudo` is asked first whether the changed call is allowed. If it isn't, the call runs as typed.
- A level of a pane has a place and a user. Another user keeps the place of the level below, so files of this computer stay files of this computer.
- `ssh` and `sudo` share one half for the exchange with omegaTerm. Each kind of shell has its own rules about which exit statuses mean a refused start, a lost connection or a stopped shell.

## Alternatives considered
### Passing the start script as an argument
Rules, logs and the list of processes would show a long text, and `sudo` changes special characters in arguments.
### Handing the private files to the other user
Other users could read the secret of the first shell, or the files would need a change of owner, which needs root.
### Treating another user like another server
Links to files, the saved folder and the history would be lost, although the computer is the same.

## Consequences
### Positive
- Passwords, rules and logs of `sudo` and `su` stay with the real programs.
- Nothing has to be installed for the other user, and nothing stays there after the shell ends.
- Output of the other user can't change the shell of the person who came from below.
### Negative
- `type sudo` shows omegaTerm's function.
- The log of `sudo` shows the start script in place of the typed call.
- If `sudo` never remembers a password, the first `sudo su` asks twice.
### Risks
- Whoever controls the other user can imitate that level, but no level below it.
- If a computer is switched off suddenly, the start file and a private folder can stay behind under `/tmp` until the system cleans up. The start file contains no secret. The private folder can be read only by its user.

## Relationship to previous decisions
- Refines `2026-12-23--bring-the-hooks-to-shells-elsewhere-through-the-terminal--5af8aa56.md`. The way through the terminal now also serves other users on the same computer. "Elsewhere" is no longer the same as "on a server". The rules for `ssh` stay.

## Evidence
- Tests with stand-ins for `sudo` and `su` cover the start, the way back, wrong passwords, exact rules, refused starts, stopped shells, clean-up and imitated messages, from bash 3.2, bash 5.2 and zsh.
- A shared list of calls gives the same decisions in all three shells.
- A test checks that the start file and the typed text contain no secret, and that the log contains no name of a user or server.
