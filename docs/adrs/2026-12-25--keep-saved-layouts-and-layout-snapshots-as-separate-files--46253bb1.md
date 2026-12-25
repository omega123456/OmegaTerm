# Keep saved layouts and layout snapshots as separate files

- **Recorded:** 2026-12-25T14:24:54Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** b0cd2a81-fc94-4283-b112-ecefa9cea209
- **Turn:** step-1
- **Base commit:** 113fe08
- **Evidence paths:** `crates/engine/src/contract/stored_layouts.rs`, `crates/engine/src/workspace/stored/`, `crates/engine/src/workspace/comparing.rs`, `crates/engine/src/workspace/loading.rs`, `crates/engine/src/folders.rs`

## Context
There was only one live layout, in `layout.toml`. People could not keep a setup to come back to, and there was no way back after a mistake.

## Decision
- There are two separate features. **Layouts** are saved by the person under a name and are never removed by the app. **Snapshots** are a safety net: the last 10 daily ones and the last 5 taken by hand.
- Each one is its own file under `~/.omegaterm/layouts` or `~/.omegaterm/snapshots`. A damaged file is set aside and costs one entry, not the list.
- They hold only what `layout.toml` holds. No terminal output is stored.
- The daily snapshot holds the layout from before the first change of a day. It is taken when the app starts or just before the next change is saved, so there is no timer and no background service. A day without changes and the blank first layout make none.
- Loading replaces the tabs but keeps the window and the tab bar. The replaced layout is kept in one more file for going back, and it counts towards no limit.
- Layouts are compared without identifiers and without what is only shown differently, because each restore creates new identifiers.
- The engine reads and writes these files on their own thread and reports them as events, so they never slow the start.

## Alternatives considered
### One list for both, with limits
A layout that someone saved could then disappear by itself. The owner rejected it.
### All of them in one file
One damaged line would lose every layout, and a single layout could not be copied to another computer.
### A daily timer
It needs care around sleep and midnight, and would only store what the last saved layout already holds.

## Consequences
### Positive
- A bad afternoon can't overwrite the layout of the morning.
### Negative
- The folder for layouts can grow without a limit.
### Risks
- Loading a layout stops what is running. The app has to ask first.

## Relationship to previous decisions
This extends `2026-12-22--restore-only-the-layout-and-never-store-terminal-output--3035376a.md` and `2026-12-22--keep-all-user-data-in-a-home-folder--9cd55009.md`. It reverses neither.

## Evidence
- The first design had one list with limits. The owner corrected it: these are two functions, and layouts belong in a separate place without retention.
