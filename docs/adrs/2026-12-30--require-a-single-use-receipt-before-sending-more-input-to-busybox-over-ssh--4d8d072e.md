# Require a single-use receipt before sending more input to BusyBox over SSH

- **Recorded:** 2026-12-30T19:47:15Z
- **Status:** Accepted
- **Agent:** Pi
- **Session:** 01a2c7fc-c35b-7272-8fd4-e89c287dec98
- **Turn:** ?
- **Base commit:** 5aa8cba
- **Evidence paths:** `.agent/plans/busybox-ssh.md`, `shell/remote/busybox.sh`, `crates/engine/src/shells/remote/simple_shell.rs`, `crates/engine/src/command_line/session/remote_shell.rs`, `crates/engine/src/terminal/messages.rs`, `crates/engine/tests/integration/engine/text_from_servers.rs`, `crates/engine/tests/integration/terminal/messages.rs`

## Context
The ASUS RT-BE86U runs BusyBox 1.25.1. Its shell prints commands in the prompt literally, so the usual hook cannot report when the shell is ready. Ctrl+C can skip a report after a command. An interrupt handler can report before the shell is ready to read again.

## Decision
- For the opt-in BusyBox SSH integration, require two signals before omegaTerm sends more automatic input. The shell first sends an `expect` message with its session secret, the sequence number, a fresh random token and the result. The engine accepts one report for the operation it expects.
- The shell puts only the single-use token in a `receipt` message in its prompt. The terminal scanner accepts that exact receipt once and delivers the pending result to the session that announced it. The token cannot authorize other messages. The shell clears the prompt before it runs user code.
- Apply this exchange at startup, after each command or command part, and after a question. Neither Ctrl+C nor elapsed time proves that the shell is ready. A quiet foreground program can keep running.
- If a required reply or receipt times out, discard pending automatic input and keep the same SSH connection open for manual typing. Do not replay the command or reconnect automatically.

## Alternatives considered
### A fixed prompt marker
The shell printed the marker when the person ran `set`. That output could look like a new prompt.

### A report from the interrupt handler alone
The handler runs before the shell returns to its input loop. Sending the next command then can give it to the wrong program.

## Consequences
### Positive
- Local fish editing can work without prompt expansion or new software on the server.
- A stale receipt cannot release the next part of a paste.

### Negative
- Long commands require a round trip for each part. If the exchange fails, the person can lose unsent text and must log in again to restore fish.

### Risks
- Whoever controls the server can still imitate its own shell. The official Docker image differs from the ASUS build, so automatic activation remains off pending a firmware trial.

## Relationship to previous decisions
- Refines `2026-12-22--authenticate-shell-messages-and-open-no-network-port--10ffa8ad.md` and `2026-12-23--bring-the-hooks-to-shells-elsewhere-through-the-terminal--5af8aa56.md`. Only the receipt uses a one-time token instead of the level secret. The report that authorizes it still requires that secret.
- Preserves `2026-12-24--let-the-shell-replace-the-start-script-on-servers-and-in-wsl--ad7498f3.md`. The interactive shell replaces the start script.
- Narrows `2026-12-28--limit-what-the-output-of-a-program-can-hold-in-memory--b1a9d486.md` for a lost BusyBox exchange. The session abandons unsent command parts rather than send them to an unknown reader. The terminal queue still does not drop typed bytes to enforce a memory limit.

## Evidence
- The owner approved plain SSH on the same connection if the shell stops reporting readiness.
- BusyBox 1.25.1 in Docker returned status 130 after Ctrl+C and returned to the prompt after `vi`. The ASUS firmware was not tested.
- `a_receipt_confirms_only_one_prompt_of_the_shell_that_announced_it` covers forgery, cancellation, replay and disconnection. `losing_a_busybox_receipt_drops_the_remaining_paste_and_keeps_ssh_open` covers manual input after a missing receipt.
