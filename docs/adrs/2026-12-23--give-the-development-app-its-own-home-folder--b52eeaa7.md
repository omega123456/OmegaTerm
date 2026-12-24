# Give the development app its own home folder

- **Recorded:** 2026-12-23T15:20:00Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 2511c30a-662b-451f-9388-5365575b7567
- **Turn:** ?
- **Base commit:** aa79dc4
- **Evidence paths:** `crates/engine/src/folders.rs`, `crates/app/src/application/own_folders.rs`, `README.md`

## Context
The installed app and `pnpm dev` both used `~/.omegaterm`. They shared settings, layout, logs and the lock, so they could not be open together. The owner asked to separate them, logs included.

## Decision
- The installed app keeps `~/.omegaterm`.
- A program started from the repository uses `~/.omegaterm-dev`, with its own logs, crash note, lock and notification identity.
- The program's place on disk decides which one it is. A program that is neither packaged nor inside the repository does not start.
- The development app never installs an update.

## Alternatives considered
### A build flag
A release build made in the repository would use the installed app's folder.
### An environment variable
Easy to forget, and programs started in a pane inherit it.

## Consequences
### Positive
- Both can be open at once, and trying things out never touches the person's real settings.
### Negative
- Settings are not shared. Whoever wants them in both copies the file by hand.
### Risks
- A packaged app that lost its bundled files looks like an unknown program. It stops with a message and touches no folder.

## Relationship to previous decisions
Refines `2026-12-22--keep-all-user-data-in-a-home-folder--9cd55009.md`: everything still lives in one folder in the home folder, but each of the two copies has its own.

## Evidence
- The owner: "we need to separate the dev and prod app local config directory", and about the logs: "that also needs separating to dev and prod".
- `AppCopy::of_program` and its tests in `crates/engine/tests/integration/folders.rs`.
