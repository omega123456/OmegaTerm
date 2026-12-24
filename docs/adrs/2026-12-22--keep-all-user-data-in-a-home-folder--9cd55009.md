# Keep all user data in one home folder, with a hand-editable settings file

- **Recorded:** 2026-12-22T15:10:52Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `.agent/plans/2026-12-22_omegaterm_plan.md`, `design/ui-proposal/js/settings.js`

## Context
Settings must be changeable in a panel and in a text file. Layout, history and logs also need a home.

## Decision
- Everything lives in `~/.omegaterm` on both systems.
- `settings.toml` holds app-wide settings. The settings panel and the file stay in step, and the panel keeps the file's comments and order.
- The app does not show the file. A button opens it in the system's default editor.
- `layout.toml` holds groups, tabs, splits and their own colours.
- A wrong line keeps its last working value and is reported with its line number.

## Alternatives considered
### A file page inside the settings panel
Rejected by the owner after trying it in the mockup.
### The systems' own application data folders
Harder to find and edit by hand.

## Consequences
### Positive
- One folder to find, edit and back up.
### Negative
- Does not follow each system's usual location for application data.
### Risks
- Two programs can write the file at once. The app replaces it in one step and rereads changes.

## Evidence
- The owner asked for a file in the home folder that opens in the default editor, and approved the updated mockup.
