# Recognise agents with herdr's rules and signed daily updates

- **Recorded:** 2026-12-22T15:10:52Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `.agent/plans/2026-12-22_omegaterm_plan.md`, `design/ui-proposal/index.html`

## Context
omegaTerm shows what each AI agent is doing. Agents change their screens often.

## Decision
- Find the agent by its running program and read its screen with herdr's rule files (Apache-2.0, 22 agents), using our own rule engine.
- Download new rules daily from the project's GitHub repository, signed with the project's update key. People can switch this off or add their own rule files.
- Agent status over SSH is not in the first release.

## Alternatives considered
### Hooks in each agent only
Covers few agents and needs setup by the user. It may be added later on top.
### Rules that change only with app releases
A redesigned agent screen would stay unread until the next release.
### Separate screen signatures to recognise agents over SSH
Rejected by the owner, to avoid separate code for single agents.

## Consequences
### Positive
- One rule engine covers every agent, with nothing to install.
### Negative
- Rules need regular merging from herdr.
### Risks
- Ten of the 22 rule sets cannot recognise idle, so an unknown screen there shows as idle.

## Evidence
- The owner chose any agent by reading the screen, and asked to leave SSH out of the first version.
