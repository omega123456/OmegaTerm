# Separate BusyBox error recovery from permission to send input

- **Recorded:** 2026-12-30T21:46:30Z
- **Status:** Accepted
- **Agent:** Pi
- **Session:** 01a2c8d8-ef54-7272-8fd4-e9b8eeffd1c7
- **Turn:** 0ebb2ffa
- **Base commit:** 5aa8cba
- **Evidence paths:** `shell/remote/busybox.sh`, `crates/engine/src/terminal/messages.rs`, `crates/engine/src/command_line/session/remote_shell.rs`, `crates/engine/tests/integration/engine/text_from_servers.rs`

## Context
Some errors in BusyBox ash return directly to the prompt. They skip the code that reports the result. A quiet program can also run for a long time without a report, so silence cannot distinguish these cases.

## Decision
Before `eval`, ash clears the previous receipt. It sends an authenticated `on-error` message with the current sequence number and a separate random token. If ash skips the report, its prompt prints `aborted` with that token. The matching marker can only discard pending input and leave the same SSH connection open for manual typing. It cannot authorize a write. A normal `expect` report replaces the error marker with the expected receipt.

If the person presses Ctrl+C between command parts, the engine waits for the current part's receipt before it asks ash to discard the partial command. The discard request needs its own `ready` report and receipt. If either exchange times out, the engine sends nothing more automatically.

## Alternatives considered
### Treat a visible prompt as proof that the shell is ready
A program can print the same text while it still reads input.

### Send Ctrl+C immediately between parts
The interrupt can stop the report for the part that ash already received.

## Consequences
### Positive
A shell error can leave a visible manual prompt without a timeout on foreground programs.

### Negative
After an aborted evaluation, the person must log in again to restore fish editing.

### Risks
A program that reproduces the error marker can end integration but cannot release queued commands.

## Relationship to previous decisions
This refines `2026-12-30--require-a-single-use-receipt-before-sending-more-input-to-busybox-over-ssh--4d8d072e.md`. Only an authenticated report and its single-use receipt can release automatic input.

## Evidence
BusyBox 1.25.1 in Docker skipped the report for `. ./missing` and `${x:?}`. The tests `an_aborted_busybox_eval_leaves_a_visible_manual_prompt` and `cancelling_busybox_parts_waits_for_the_receipt_and_discards_the_paste` cover the two recovery paths.
