# Keep the everyday tests few and check the other shells separately

- **Recorded:** 2026-12-25T17:26:06Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** d2c29c21-ff3b-4d6f-88c9-6f8aaf3102e4
- **Turn:** ?
- **Base commit:** 3f41e65
- **Evidence paths:** `CLAUDE.md`, `.config/nextest.toml`, `scripts/check-shells.mjs`, `scripts/release/prepared-release.mjs`, `crates/engine/tests/integration/scripts_to_run.rs`, `crates/engine/tests/integration/shell_checks.rs`, `crates/engine/tests/integration/engine/remote_shells.rs`, `crates/app/tests/screenshots/scene.rs`

## Context
`pnpm test` ran 2,413 tests in 92 seconds, and the owner found that too many and too slow. Tests that start real shells took 52 of about 80 seconds without coverage. They wrote new fake programs each time, and macOS scans every new program for about 200 ms, one at a time. The same checks ran once per shell, and 145 tests passed without checking anything, because the Mac had no newer bash and no test server. Most of the 133 screenshots showed the whole window, so one change could alter dozens of them.

## Decision
- A check of a shell runs in full in one shell: zsh for this computer, bash for servers and WSL. Other shells get only the checks that depend on the shell.
- The live checks and the checks of a newer bash run with `pnpm check:shells`, not with `pnpm test`. `pnpm release` always runs both `pnpm check` and `pnpm check:shells`.
- Each component has at most one screenshot scene, cut to the component, in a dark theme and, where colours matter, a light one. At most two scenes show the whole window. Other states are ordinary tests.
- Fake programs of tests are kept once under `target/tmp` and linked into each test.

## Alternatives considered
### Run more tests at once
macOS scans one program at a time, so a higher limit saved only about six seconds.
### Only remove tests
Leaving out 332 tests without the links to kept programs saved about nine of 52 seconds.
### Keep every check in every shell
The engine's coverage was the same without the repeated checks.

## Consequences
### Positive
- `pnpm test` takes about 31 seconds, and the engine's line coverage stays at 97.3%.
- One change to the window alters few screenshots.
- `pnpm check:shells` names what it left out, instead of passing silently.
### Negative
- `pnpm test` no longer covers bash 5.2, nor the live checks of cmd, PowerShell and WSL on Windows.
### Risks
- A fault in only one of the other shells can stay unnoticed until `pnpm check:shells` runs.
- That command checks a newer bash only on a computer that has one.

## Relationship to previous decisions
No earlier decision is reversed. These records name tests as evidence, and where those tests run has changed:
- `2026-12-23--bring-the-hooks-to-shells-elsewhere-through-the-terminal--5af8aa56.md` and `2026-12-24--follow-the-person-into-the-shell-of-another-user--7908cfc4.md`: the full lists run from zsh, a shorter list runs from bash 3.2, and bash 5.2 runs only with `pnpm check:shells`.
- `2026-12-24--let-the-shell-replace-the-start-script-on-servers-and-in-wsl--ad7498f3.md`: `the_shell_replaces_the_start_script` still runs in bash 3.2, zsh, dash and sh with `pnpm test`, and in bash 5.2 with `pnpm check:shells`.

## Evidence
- The owner asked for a review of the tests because there were "way too many" and they took too long, pointed to the screenshot rules of AxoPane, and approved the plan with "yes".
- Starting a new script took about 210 ms, and starting a link to a known one about 3 ms.
