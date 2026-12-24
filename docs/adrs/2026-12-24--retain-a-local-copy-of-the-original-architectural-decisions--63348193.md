# Retain a local copy of the original architectural decisions

- **Recorded:** 2026-12-24T10:34:48Z
- **Status:** Accepted
- **Agent:** Pi
- **Session:** 01a2a79a-e7c8-73a5-b051-6b4dbeb1bad0
- **Turn:** ?
- **Base commit:** 0b2b3ae
- **Evidence paths:** `.agent/adr/`, `docs/adrs/`

## Context
The migration moved the original ADRs out of `.agent/adr/`. The user asked to keep them there too.

## Decision
Keep a byte-for-byte copy of each original ADR in `.agent/adr/`. The policy and project hook use `docs/adrs/`. Record new decisions only in `docs/adrs/`.

## Relationship to previous decisions
This supersedes the move-only part of `2026-12-24--keep-the-architectural-decision-ledger-under-version-control-in-docs-adrs--fc67d6fd.md`. It does not change the policy location or the project hook.

## Alternatives considered
### Leave the old directory empty
This does not keep the local copies that the user requested.

## Consequences
### Positive
- The original ADRs are still available at their old paths.
### Negative
- The local copies do not include later decisions.

## Evidence
- The user asked to copy the ADRs instead of moving them.
