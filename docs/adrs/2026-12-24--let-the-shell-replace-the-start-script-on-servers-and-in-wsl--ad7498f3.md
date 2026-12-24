# Let the shell replace the start script on servers and in WSL

- **Recorded:** 2026-12-24T16:57:31Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 6d4ad296-4380-4784-b302-a7667c9aa02e
- **Turn:** empty-enter-delay
- **Base commit:** b1a0206
- **Evidence paths:** `shell/remote/receive.sh`, `shell/remote/common.sh`, `shell/remote/answers.bash`, `shell/remote/answers.zsh`, `shell/remote/hooks.sh`, `crates/engine/src/command_line/session/remote_shell.rs`, `crates/engine/tests/integration/engine/remote_shells.rs`, `crates/engine/tests/integration/engine/ssh_sessions.rs`

## Context
A start script brings omegaTerm's hooks to a shell in WSL, on a server, or of another user. The script can wait beside the shell until it ends, or the shell can take its place with `exec`.

The owner saw that Enter on an empty command line took about five seconds to bring the next prompt, only on servers and in WSL. Commit `1172194` answered this with `exec`, but did not record the reason. The work on `sudo` and `su` needed a script that waits, and a merge brought the waiting script back for every shell. This record keeps that from happening again.

## Decision
- In WSL and on servers, the shell replaces the start script with `exec`. No program of omegaTerm stays between the connection and the shell.
- Such a shell removes its private folder and its start file for `sudo` itself when it ends. The script tells it to do so with `OMEGATERM_REMOVES_FOLDER`.
- Only for `sudo` and `su` does the script stay and wait. It has to notice `suspend`, stop itself so that `sudo` or `su` notices it, pass on the exit status, and clean up.
- The engine never depends on the line break that a shell prints after an empty Enter, because Windows can swallow it. For every shell elsewhere, the message that the shell is ready ends an empty Enter, not only in WSL.

## Alternatives considered
### A waiting script for every shell
One way for all shells, and it cleans up even after `kill -9`. The owner rejected it because of the delay in WSL and on servers.
### Replacing the script for `sudo` and `su` as well
`suspend` would freeze the pane, because `sudo` and `su` notice only when their own child is stopped.

## Consequences
### Positive
- An empty Enter brings the prompt back at once, also if its line break is lost on the way.
### Negative
- `suspend` in the first shell on a server or in WSL freezes the pane, because nothing is left there that could wake the shell.
- The private folder stays behind if that shell is killed with `kill -9`, is replaced with `exec`, or gets another `EXIT` trap from the person. It can be read only by its user.
- There are two ways to clean up.
### Risks
- The delay of five seconds was seen by the owner, but not measured in a test. On a Mac, an empty Enter took the same time with both ways to start.

## Relationship to previous decisions
- Refines `2026-12-23--bring-the-hooks-to-shells-elsewhere-through-the-terminal--5af8aa56.md`. It did not say who removes the temporary folder.
- Refines `2026-12-24--follow-the-person-into-the-shell-of-another-user--7908cfc4.md`. The waiting start script is only for other users.

## Evidence
- Over a real `ssh` to Debian 12 in a container, an empty Enter took 7 to 33 ms with both ways to start, and one round trip on a slow network.
- On the same server, with a shell that reports itself ready without a line break, the prompt never came back when the engine's rule covered only WSL. With the rule for every shell elsewhere it came back in 7 ms.
- `the_shell_replaces_the_start_script` fails if the script stays, in bash 3.2, bash 5.2, zsh, dash and sh.
- `an_empty_enter_brings_the_prompt_back_without_a_line_feed` fails if the rule covers only WSL.
