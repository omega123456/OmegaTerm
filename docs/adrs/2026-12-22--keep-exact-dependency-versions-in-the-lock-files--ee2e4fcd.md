# Keep exact dependency versions in the lock files

- **Recorded:** 2026-12-22T16:43:21Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 2511c30a-662b-451f-9388-5365575b7567
- **Turn:** ?
- **Base commit:** 63e284e
- **Evidence paths:** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `CLAUDE.md`

## Context
The plan and the GPUI decision asked for exact versions pinned in the manifests. The owner asked for ranges instead while the foundation was built.

## Decision
- Manifests use `~` ranges for every dependency, including GPUI and GPUI Kit, and never `=`.
- `Cargo.lock` and `pnpm-lock.yaml` are committed and hold the exact versions. Checks and tests run with the lock files.
- GPUI, `gpui_platform` and GPUI Kit are still upgraded deliberately and together.

## Alternatives considered
### Exact `=` pins in the manifests
Rejected by the owner.

## Consequences
### Positive
- Patch releases can be taken by updating the lock file only.
### Negative
- The manifest alone no longer shows the exact version in use.
### Risks
- Updating the lock file carelessly could move GPUI and GPUI Kit apart.

## Relationship to previous decisions
- Replaces only the words "with exact versions pinned" in `2026-12-22--build-the-window-with-gpui-and-gpui-kit--daef6bc1.md`. The rest of that decision still stands.

## Evidence
- The owner confirmed the change after Phase 1: "yes i asked for both, keep them as they are".
