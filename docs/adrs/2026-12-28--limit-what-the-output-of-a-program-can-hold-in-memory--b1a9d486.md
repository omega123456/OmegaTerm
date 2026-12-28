# Limit what the output of a program can hold in memory

- **Recorded:** 2026-12-28T20:44:00Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 536306ad-1da1-4803-a71d-c59c05cb1f87
- **Turn:** reply-limit
- **Base commit:** 67f5e25
- **Evidence paths:** `.agent/plans/2026-12-28_review_high_findings_plan.md`, `crates/engine/src/terminal/messages.rs`, `crates/engine/src/terminal/guarded_screen.rs`, `crates/engine/src/terminal/program_input.rs`

## Context
The scrollback setting limits the lines that a pane keeps. Three things that a program causes were outside this limit, and each could fill the memory without the person doing anything:
- a control sequence that never ends, or a very long one;
- combining characters that are added to one cell again and again;
- replies of the terminal to a program that asks but never reads.

The output can come from a file or from a server, so the person does not have to trust or even start the program.

## Decision
The output of a program can no longer make these grow without a limit. What passes a limit is dropped, and the pane goes on.
- **A message that omegaTerm reads:** 4,000,000 bytes. Only the start of a longer sequence is kept until its end comes, and nothing of it is read or shown.
- **A sequence that goes to the screen:** 8,192 bytes, for example a title or a link. The text of a link that is too long stays.
- **One cell:** 32 combining characters. The Stream-Safe Text Format of Unicode allows 30, so real text stays whole.
- **Replies that wait for a program:** 65,536 bytes for each terminal. Replies that come out of one piece of output are accepted or dropped together, so a reply is never cut. A program that reads again gets new replies.
- **Typed text and pastes have no limit and are never dropped.** Only the person makes them grow. They share one queue with the replies, which keeps the order.
- **The thread that runs a pane never waits for a program to read.** Limits on what is written to a program therefore drop, and never block.
- **`GuardedScreen` is the only way to the emulator.** It passes every call of VTE on and checks only the characters that join a cell. `pnpm check` fails if a new version of VTE adds a call that is not passed on.

## Alternatives considered
### Own copies of VTE and alacritty_terminal with limits
The buffer of VTE for these sequences has no limit when the `std` feature is on, and `alacritty_terminal` has none for a cell. A fork could limit both at the source, but it would have to follow every new version. The scanner and the wrapper need no change in either library.
### A filter for combining characters in front of VTE
It sees the characters but not their cell. A program can move the cursor back to the same cell again and again.
### A queue for the program with a fixed size
A full queue would either block the thread of the pane, which can lock up the pane and the program together, or drop what the person typed.

## Consequences
### Positive
- An endless sequence, one overfilled cell or a program that does not read can no longer fill the memory.
- A pane keeps working for keys, pastes and closing while a program does not read.
### Negative
- Titles and links of more than 8,192 bytes are not shown.
- A program that asks for more than 65,536 bytes of replies before it reads them does not get all of them.
### Risks
- omegaTerm's own messages that come in several parts have a limit for each part, but none for all parts together. They need the secret of the pane, so printed text can't use them.
- The emulator keeps up to 4,096 saved titles. With titles of 8 KB, this is about 32 MB for each pane.
- A program can still fill the scrollback with a different long link in every cell. The scrollback setting limits this, but the limit is high.
- Control sequences of the types DCS, APC, PM and SOS keep nothing in VTE today, and a synchronised update holds at most 2 MiB. A new version of VTE can change this, so check it at each upgrade.

## Evidence
- The owner approved the plan with these limits and without forks.
- `action_osc_put` in VTE 0.15.0 checks for a full buffer only without `std`. `push_zerowidth` in alacritty_terminal 0.26.0 checks nothing. `TITLE_STACK_MAX_DEPTH` is 4,096 and `SYNC_BUFFER_SIZE` is 2 MiB.
- Before the change, a program that asked 200,000 times without reading got 1,200,000 bytes of replies. `a_program_that_asks_without_reading_gets_few_replies_and_all_typed_text` now covers this.
- `typed_text_and_pastes_between_dropped_replies_arrive_complete_and_in_order` covers a paste of 5 MB while replies are dropped.
