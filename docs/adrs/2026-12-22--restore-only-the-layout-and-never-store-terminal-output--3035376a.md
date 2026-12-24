# Restore only the layout and never store terminal output

- **Recorded:** 2026-12-22T14:27:26Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `design/ui-proposal/js/state.js`

## Context
Users create groups, names, icons, colours and splits by hand, so these must survive a restart. Terminal output can contain secrets.

## Decision
- Save and restore groups, tabs, names, icons, colours, splits and each pane's folder. Every pane starts a fresh shell.
- Never write terminal output to disk.
- Shells and agents end when the app quits. There is no background service. The app warns before quitting while something is running.

## Alternatives considered
### Also save the old screen text
It would store printed secrets on disk.
### Keep programs running in a background service
It needs a second program and a protocol between the two, which is too much for the first release.

## Consequences
### Positive
- No terminal contents at rest, and a much smaller design.
### Negative
- Long agent runs end when the app closes.
### Risks
- Users coming from tmux may expect sessions to survive.

## Evidence
- The owner chose "The layout".
