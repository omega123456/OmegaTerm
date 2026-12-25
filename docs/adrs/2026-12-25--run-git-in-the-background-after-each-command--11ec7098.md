# Run git in the background after each command

- **Recorded:** 2026-12-25T10:55:13Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** a2f1d496-2215-4033-8312-7f63656c194f
- **Turn:** step-2
- **Base commit:** e60635b
- **Evidence paths:** `crates/engine/src/git.rs`, `crates/engine/src/git_changes.rs`, `crates/engine/src/command_line/session/background_reading.rs`, `crates/engine/src/command_line/session/change_reading.rs`, `crates/engine/src/command_line/session/remote_shell.rs`, `shell/remote/common.sh`

## Context
The prompt shows uncommitted files and the commits to push and to pull. Until now, omegaTerm only read the name of the branch from `.git/HEAD` and started git only for completions. The new facts need `git status`, which can take seconds in a large repository.

## Decision
- On this computer, every pane has one thread that runs `git status` after each command. The prompt never waits for it. The last known marks of the same repository stay until the new answer arrives, and only the newest question counts.
- git runs with `--no-optional-locks` and with `core.fsmonitor` switched off, and it is stopped after 5 seconds. omegaTerm never runs `git fetch`.
- Every start of git goes through one module, `git.rs`. On a Mac it doesn't run git while the developer tools are missing, because the system would open an install window.
- In WSL, on servers and after `sudo` or `su`, the shell there answers the question through the existing questions in the terminal. omegaTerm asks only at a listening prompt and only inside a repository. If an answer takes longer than 300 ms, it doesn't ask again in that repository until a new shell is opened, and it shows no marks there.
- git is not run at all while the part is hidden or the shell's own prompt is shown.

## Alternatives considered
### Reading the files of git directly
Comparing the index with the files and counting commits means writing a part of git again.
### A git library
It adds a large dependency, and it can't help on servers.
### Watching the repository for changes
It needs many file watches in large repositories and doesn't work through a terminal.

## Consequences
### Positive
- A slow repository never delays typing on this computer.
- A repository can't start a program through `core.fsmonitor`.
### Negative
- Every pane has one more thread.
- Changes made by another program show only after the next command.
- On a slow connection, the marks appear once and then disappear.
### Risks
- `git status` can still run content filters that a repository names in its own settings, as it does when the person runs it.

## Relationship to previous decisions
- Uses the questions of `2026-12-23--bring-the-hooks-to-shells-elsewhere-through-the-terminal--5af8aa56.md`, and doesn't change it.

## Evidence
- Tests cover a clean, changed, untracked, ahead and behind repository, a folder that git can't read, a missing and a slow git, a refused file watcher, a change of repository, and every remote shell.
