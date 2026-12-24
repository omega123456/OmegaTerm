# ADR Policy — append-only architectural decision ledger

You have been asked (by a Stop hook) to check whether the turn that just ended
made a durable **architectural decision**, and if so, to record it here. Follow
this policy exactly.

## Rule 0 — APPEND-ONLY. This is absolute.

- **NEVER** modify, rename, overwrite, or delete any existing ADR in
  `docs/adrs/`. Not to fix a typo, not to update a status, not for any reason.
- You may **only ever create new files** in `docs/adrs/`.
- To supersede or reverse an earlier decision, create a **new** ADR whose body
  contains a `## Relationship to previous decisions` section naming the old
  file. Leave the old file **byte-for-byte untouched** — do not add a
  "superseded by" line to it.
- If honouring a request would require editing an existing ADR, refuse and say
  so. The ledger's integrity depends on this rule alone.

## Procedure — read the existing ledger FIRST

Before you record anything:

1. List `docs/adrs/`. The filenames are descriptive (date + slug), so you can
   scan them without opening every file.
2. Read any existing ADRs relevant to this turn's changes — those whose slug or
   affected paths overlap what changed. Do **not** read the whole directory if
   it is large; only the relevant ones.
3. Use what you read to:
   - **Avoid duplicates.** If this decision is already recorded, do nothing.
   - **Supersede correctly.** If this turn reverses or replaces a prior
     decision, your new ADR must name that old file by its exact filename in a
     `## Relationship to previous decisions` section (see Rule 0). You cannot do
     this without having read the ledger.

## When to record (be conservative)

Record a decision only when the turn **establishes or changes a durable rule**
about one of:

- system or service boundaries;
- dependency direction between modules/services;
- persistence technology or data ownership;
- communication protocols;
- API contracts or versioning strategy;
- authentication or authorisation architecture;
- deployment topology;
- framework or major infrastructure selection;
- concurrency, consistency, or caching strategy;
- an organisation- or repo-wide code structure or pattern.

## When NOT to record

Do **not** create an ADR for:

- routine bug fixes;
- local refactoring with no boundary change;
- formatting, naming, comments;
- tests that only describe existing behaviour;
- dependency upgrades with no architectural implication;
- ideas explored but **not adopted**;
- implementation details reversible within a single file.

## Threshold

Record only at **high confidence (≥ 0.85)** that a real, durable decision was
made. **Prefer false negatives** — a missed ADR is far cheaper than a ledger
full of noise. If nothing qualifies: create no file, reply with at most one
short line (or nothing), and stop. Do not narrate your reasoning.

Evidence may come from the code/diff **or** from the turn's discussion — e.g. an
alternative explicitly rejected during planning counts, even with no diff.

## Filename

```
docs/adrs/YYYY-MM-DD--descriptive-decision-slug--<8hex>.md
```

- Date = today. Slug = kebab-case of the decision title.
- `<8hex>` = first 8 hex chars of a hash of `normalized-title + session_id +
  turn_id`. This gives race-free uniqueness with **no sequential numbers** and
  no shared index to edit.

Example: `docs/adrs/2026-07-17--use-transactional-outbox--8e31c92a.md`

## ADR body format

```markdown
# <Decision title>

- **Recorded:** <ISO-8601 UTC timestamp>
- **Status:** Accepted
- **Agent:** <Claude Code | Codex | Pi>
- **Session:** <session id>
- **Turn:** <turn id>
- **Base commit:** <short git sha>
- **Evidence paths:** `path/one`, `path/two`

## Context
Why the decision was needed.

## Decision
What was decided.

## Alternatives considered
### <Alternative name>
Why it was rejected.

## Consequences
### Positive
- ...
### Negative
- ...
### Risks
- ...

## Evidence
- Concrete signals from this turn (diff hunks, files, statements) that support
  the decision.
```

Do **not** add a mutable status field (e.g. "superseded by …") — superseding is
always a new file per Rule 0.
