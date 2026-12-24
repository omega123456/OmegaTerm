# Use cargo-packager for installers and updates

- **Recorded:** 2026-12-22T14:27:26Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `~/Projects/axopane/.github/workflows/release.yml`

## Context
The release decision left the updater open, because AxoPane's Tauri updater cannot be used as it is.

## Decision
Build the `.dmg` and the Windows NSIS installer with `cargo-packager`, and update the app with `cargo-packager-updater`. Updates are signed with the project's own minisign key.

## Alternatives considered
### Velopack
It verifies downloads only by checksums from the same feed, expects notarised Mac apps, installs from a `.pkg`, and needs .NET on the build machine.

## Consequences
### Positive
- The same installers and update signing model as AxoPane, all in Rust.
### Negative
- Each update downloads the whole app, including the bundled fish.
### Risks
- The last published releases are more than a year old, although the project is active.

## Relationship to previous decisions
- Completes `2026-12-22--release-publicly-on-github-with-self-signed-mac-app-and-in-app-updates--d3584587.md`, which left the updater undecided. That decision still stands.

## Evidence
- The owner chose "cargo-packager".
- Velopack 1.2.161 source checks SHA-256 or SHA-1 from its feed and has no signature check of its own.
