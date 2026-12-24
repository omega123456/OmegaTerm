# Bundle Microsoft's newer ConPTY on Windows

- **Recorded:** 2026-12-22T15:10:52Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `.agent/plans/2026-12-22_omegaterm_plan.md`, `spikes/early-checks/windows-console-results-1.txt`, `spikes/early-checks/windows-console-results-2.txt`

## Context
omegaTerm's shell hooks send messages through the terminal stream. The engine must see a command's output before the message that says it has finished.

## Decision
Ship `conpty.dll` and `OpenConsole.exe` (Microsoft.Windows.Console.ConPTY 1.25.261218001, MIT) and use them instead of the version built into Windows.

## Alternatives considered
### The console layer built into Windows
On the owner's PC it delivered text up to 15 ms after omegaTerm's messages, in cmd and PowerShell.
### Waiting a fixed time after each message
It would slow every command and still guess.

## Consequences
### Positive
- Text always arrived before the message, and Windows 10 and 11 use the same layer.
### Negative
- About 1.2 MB more to ship and keep up to date.
### Risks
- Ctrl+C failed once with this layer in an early run and could not be repeated. The plan requires an automatic test for it.

## Evidence
- Two test runs on the owner's PC comparing both layers.
