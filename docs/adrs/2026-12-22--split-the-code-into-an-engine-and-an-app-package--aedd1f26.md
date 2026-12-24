# Split the code into an engine and an app package

- **Recorded:** 2026-12-22T14:27:26Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `spikes/prototype/`, `spikes/early-checks/`

## Context
The prototype is one package. The real app adds a GPUI window, which is slow to compile, and several agents will build it in parallel.

## Decision
One repository with two Rust packages:
- `crates/engine`: shells, hidden fish, terminal, splits, settings and agent rules. It must not depend on GPUI.
- `crates/app`: the GPUI window. It depends on the engine, never the other way round.
Shell scripts, agent rules and packaging files live beside them in `shell/`, `agents/` and `packaging/`.

## Alternatives considered
### One package with folders
Every test run would compile GPUI, and nothing would enforce the boundary.
### Many small packages
Too much setup for an app of this size.

## Consequences
### Positive
- Engine tests run without building GPUI.
- A background service could reuse the engine later.
### Negative
- The two packages need a defined set of messages between them.
### Risks
- Drawing concerns could leak into the engine through convenience types.

## Evidence
- The owner chose "Two packages: engine and app".
