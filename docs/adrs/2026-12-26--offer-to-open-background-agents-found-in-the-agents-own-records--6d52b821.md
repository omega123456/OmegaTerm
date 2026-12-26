# Offer to open background agents found in the agent's own records

- **Recorded:** 2026-12-26T00:24:09Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 005e7f7b-e8ff-4f49-a697-a8e91d58670e
- **Turn:** ?
- **Base commit:** 08704da
- **Evidence paths:** `.agent/plans/2026-12-26_background_agents_plan.md`, `agents/catalogue.toml`, `crates/engine/src/agents/background/`, `crates/engine/src/contract/background_agents.rs`

## Context
A Claude Code session in a pane can start more sessions with `claude --bg`. They run in Claude's own background service, outside every pane, so omegaTerm showed nothing. To see one, a person had to find its ID, use the right account and type `claude attach` by hand.

## Decision
- omegaTerm finds background agents by reading the records that the agent itself keeps in its login folders. What to read and how to attach is data in the agent catalogue.
- An agent is offered only if its own record names the conversation that started it, and that conversation belongs to a pane. The starter is never guessed from the folder, the time or the environment variables.
- Only the fields needed for this are decoded. Prompts, answers and other content in those records are never kept, logged or shown.
- Each agent is opened with the login folder it was found in, never with the account that is active at the moment. The login folder applies to that one command only.
- The pane remembers the attached session and its login folder in `layout.toml`, so that a restart can attach again.
- The person decides where an agent opens. Closing or ignoring the offer never loses an agent without a visible way back. Opening without asking happens only after the person chose a usual place, and never for a large group.
- Closing a pane with an attached agent closes only the view. The agent goes on running.

## Alternatives considered
### Link agents to panes with environment variables
A test showed that they come from the agent's background service and can belong to another pane.
### Use the alias or the active account of the person
Both can change at any time and then point to the wrong account.
### Ask the agent's command for its list
It starts a whole program for each account and each look, and its answer doesn't name the starter.
### Add a hook that reports new agents
It changes the person's settings for something the records already tell.

## Consequences
### Positive
- Works for several accounts side by side, with no change to the person's settings.
- Other agents can be added with data, if they keep such records.
### Negative
- The records are undocumented and can change with a new version of the agent. The offers then stop, and everything else goes on working.
### Risks
- If the default login changes to another account, its running agents move with it. omegaTerm can't prevent that.
- Agents on servers and in WSL are not found.

## Relationship to previous decisions
- Builds on `2026-12-25--resume-agents-by-remembering-how-they-were-started-and-their-conversation--6547ca51.md`: the agent's own records are the reliable source, and nothing is guessed from the folder. A pane now also remembers an attached background session and its login folder.
- Builds on `2026-12-22--recognise-agents-with-herdrs-rules-and-signed-daily-updates--59fc9e56.md`. The status of an agent in a pane still comes from the screen.
- Keeps to `2026-12-22--restore-only-the-layout-and-never-store-terminal-output--3035376a.md`: terminal output never reaches the disk, and omegaTerm runs no background service.

## Evidence
- The owner approved the plan and the mock-up, and asked for it to be built.
- Tests with Claude Code 2.1.358 on macOS: the transcript of a background session names its starter, attaching works only with the right login folder, and closing a view leaves the session running.
