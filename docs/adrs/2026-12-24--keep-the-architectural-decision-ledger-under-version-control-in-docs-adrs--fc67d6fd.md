# Keep the architectural decision ledger under version control in docs/adrs

- **Recorded:** 2026-12-24T10:34:17Z
- **Status:** Accepted
- **Agent:** Pi
- **Session:** 01a2a79a-e7c8-73a5-b051-6b4dbeb1bad0
- **Turn:** ?
- **Base commit:** 0b2b3ae
- **Evidence paths:** `docs/adrs/ADR_POLICY.md`, `.claude/settings.json`, `.claude/hooks/capture_adr.py`, `.gitignore`

## Context
The decision ledger and its policy lived in the Git-ignored `.agent/` directory. The user asked to match the `code-map` setup.

## Decision
Keep the ADRs and `ADR_POLICY.md` under version control in `docs/adrs/`. Use the project-level Claude Code hook `.claude/hooks/capture_adr.py` for `SessionStart` and `Stop`. Keep `.agent/` ignored. Move the existing decisions without changing their filenames or contents.

## Alternatives considered
### Keep the ledger in `.agent/adr/`
This leaves the decisions outside version control and relies on a user-level hook.

## Consequences
### Positive
- Contributors can read the decisions in the same repository as the code.
### Negative
- User-level hooks that only look in `.agent/adr/` no longer find the ledger.
### Risks
- Anyone who can read the repository can read its ADRs once they are committed and shared.

## Evidence
- The user asked for the same directory name and project hook setup as `code-map`.
