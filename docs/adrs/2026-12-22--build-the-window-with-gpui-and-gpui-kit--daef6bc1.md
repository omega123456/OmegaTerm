# Build the window with GPUI and GPUI Kit

- **Recorded:** 2026-12-22T15:10:52Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `.agent/plans/2026-12-22_omegaterm_plan.md`, `spikes/early-checks/`

## Context
omegaTerm needs one light, fast window for macOS and Windows with tabs, splits, menus and settings.

## Decision
Use GPUI 0.3.0 with GPUI Kit (`gpui-component`) 1.1.0, with exact versions pinned, on Rust 1.100.1. Upgrades are deliberate and move both together. Windows releases are built on Windows, because GPUI compiles its shaders there.

## Alternatives considered
### A web view (Tauri with Tailwind)
Rejected by the owner in favour of a native app.
### Slint, iced, egui
Own language and licence terms, more styling work, or meant for simpler tools.

## Consequences
### Positive
- Median key press to drawn frame measured at 3.7 ms on a Mac and 3.2 ms on the owner's PC.
- Side bar, menus, dialogs, settings controls and screen reader support come ready-made.
### Negative
- Needs a recent Rust version. Changing the look needs a rebuild.
### Risks
- GPUI is pre-1.0 and breaks its interface between releases.

## Evidence
- The owner chose the native app, approved the mockup built around it, and approved the plan's phases.
