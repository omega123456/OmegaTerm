# Authenticate shell messages and open no network port

- **Recorded:** 2026-12-22T15:10:52Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `.agent/plans/2026-12-22_omegaterm_plan.md`, `spikes/early-checks/shells/`, `spikes/early-checks/gpui/src/pipe_check.rs`

## Context
Shells and the hidden fish tell omegaTerm when they are ready, what to run and which folder they are in. In the prototype, any program could fake these messages, and PowerShell connected through an open local network port.

## Decision
- Messages are `OSC 9278` escape sequences that carry a random secret per pane. Messages without it are dropped. Hooks remove the secret from the environment before the first prompt.
- PowerShell talks to omegaTerm over a named pipe that only the current user can open and that refuses remote clients.
- Variable values never travel through the terminal stream. They go through the pipe or a file only the user can read.
- omegaTerm opens no network port.

## Alternatives considered
### A local network port with a password
Still reachable by other users of the computer.
### Unauthenticated messages
Any printed text could change omegaTerm's state.

## Consequences
### Positive
- Printed text cannot pose as the shell.
### Negative
- More work in each shell's hooks.
### Risks
- cmd keeps the secret in `PROMPT`, where programs it starts can read it. The engine accepts its messages only while a command runs and only with an existing folder.

## Evidence
- A faked message was ignored in all zsh and bash checks. PowerShell 5.1 answered over the restricted pipe in 0.01 ms.
