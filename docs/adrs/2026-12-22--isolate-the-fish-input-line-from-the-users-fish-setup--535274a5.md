# Isolate the fish input line from the user's own fish setup

- **Recorded:** 2026-12-22T14:27:26Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `spikes/early-checks/shells/`, `spikes/prototype/assets/input-box.fish`

## Context
A hidden fish edits the command, and the user's real shell runs it. If fish loaded `~/.config/fish`, the user's fish functions would look valid but fail in zsh or PowerShell, and a setting could break Enter or Tab.

## Decision
- The input line uses its own fish configuration, data and history folders.
- Existing fish, zsh and PowerShell history is copied in once.
- The real shell loads the user's normal startup files. It passes its alias and function names, exported variables and `PATH` to fish.
- An `input.fish` file in omegaTerm's settings folder holds the user's own bindings, abbreviations and completions.
- On the Mac, a tab can run fish itself as the shell, with the user's full fish setup.

## Alternatives considered
### Use `~/.config/fish` everywhere
Commands could look valid and then fail, and user bindings could break the input line.
### An isolated setup that starts empty
Suggestions would be poor until new history builds up.

## Consequences
### Positive
- Predictable keys and colours, and the user's fish setup is never changed.
### Negative
- Fish customisation for the input line lives in a second place.
### Risks
- Names passed from the shell can be out of date until the next prompt.

## Evidence
- The owner chose "Its own setup, plus fish tabs".
- Checks on the Mac: fish recognised a passed-on function, variable and extra program folder. Collecting them from the owner's zsh took 5 ms.
