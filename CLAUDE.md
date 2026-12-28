# CLAUDE.md

Rules for people and agents who work in this repository. Read them before changing anything.

## Project

omegaTerm is a light, fast, native terminal for macOS and Windows. A hidden fish shell draws and edits the command line, and the person's real shell runs the command.

- `crates/engine` (`omegaterm-engine`) runs shells and holds terminals, settings, layout and agent logic. It never depends on GPUI. `pnpm check:engine-dependencies` enforces this.
- `crates/app` (`omegaterm-app`) draws the window with GPUI and GPUI Kit, and turns input into engine requests. It depends on the engine, never the other way round.
- `crates/engine/src/contract/` defines everything the two packages say to each other: requests, events, snapshots, settings and layout data.
- The installed app keeps everything in `~/.omegaterm`. A program started from the repository uses `~/.omegaterm-dev`, and never the other folder.
- `shell/`, `agents/`, `assets/` and `packaging/` hold scripts, agent rules, fonts and icons, and the bundled programs.

## Critical rules

- **Every change works on both macOS and Windows.** Never fix one system by breaking or ignoring the other. Something that exists on one system only must degrade gracefully on the other.
- **The contract only grows.** Add to the file for your own area. Never change or remove a type that is already there.
- **Never link or copy GPL or AGPL code.** The licences that linked code may use are in `deny.toml`. Bundled GPL programs stay separate programs.
- **Terminal output never reaches the disk or the log.** That includes error messages and crash notes that could quote it.
- **Secrets and variable values never travel through the terminal stream.**
- **No network port is ever opened.**
- **Use `pnpm` only**, never npm or yarn.
- **Dependencies use `~` ranges**, never `=`. `Cargo.lock` and `pnpm-lock.yaml` hold the exact versions, and every check runs with the lock files. GPUI, `gpui_platform` and GPUI Kit must be upgraded together.

## Readability

Readability is the top priority and outranks every other rule here. Someone glancing over the code should follow it straight through, line by line. When a rule below makes code harder to read, restructure until it reads easily. Prefer plain, explicit code with one idea per line over compact tricks.

### Comments

The code explains itself, so there are no comments. When something seems to need one, change the code instead: rename it, extract a named function or variable, or express the intent in a type. This also covers section dividers, doc comments that repeat a signature, TODO notes and commented-out code.

About one comment in a hundred is acceptable: one line that records a fact about the outside world, such as a bug in a library, or a required directive. It says why, never what.

### Control flow

- No `else`, `else if` or `elif`. Use guard clauses, a named function that returns the result, a lookup table, or separate implementations of a trait. `let ... else` is allowed. `pnpm check:else` enforces this for Rust.
- At most one level of nested control blocks in a function. Anything deeper becomes a named function or an early return.
- Branching on a key, command or kind is a `match` or a lookup table, not a chain of conditions.
- A condition with more than one operator becomes a named predicate or a named variable.

### Structure

- Functions take at most three parameters, `self` included, and have at most 60 lines. Values that travel together become one named type.
- Fields that are set, reset or read together belong in one named type. Model "present or absent" as an `Option` of that type.
- Several values returned together become a named type, never a tuple.
- Non-trivial state changes live in a named type whose methods return the next state. Views and other glue stay thin.
- Search for existing code before writing new code. Share common behaviour instead of copying it.

### Names and values

- Names say what the value holds or does. No single letters and no shorthand such as `tmp`, `res`, `cfg`, `idx` or `prev`. `cx` is the one exception, because GPUI uses it everywhere.
- Meaningful literals get a named constant. Zero, one, empty collections, names defined by an outside interface, and log messages stay inline.
- When a call labels one argument, it labels all of them. Never mix shorthand and spelled-out keys.
- Avoid casts. Get the value in the right type at its source. `as` is refused by the lints.

## Lints

Lints are clean everywhere, with no warnings and no suppressions. This includes problems that were there before. Never raise a threshold in `clippy.toml` or allow a lint to get a change through.

## Tests

- Tests live only in the `tests/` folders. No `#[cfg(test)]` and no `#[test]` in `src/`.
- Each package has one test program, `tests/integration/main.rs`. Its folders mirror `src/`. Add files to the folder of your area. Never add another `tests/*.rs` file, because each one is linked separately. The only other test program is `crates/app/tests/screenshots`, which runs on the Mac.
- Never exclude code from coverage and never lower a limit. The engine needs 90% of lines, 90% of functions and 80% of regions. `cfg(coverage)`, exclusion lists and similar tricks are forbidden.
- Each test takes less than two seconds. Wait for a condition, never for a fixed time.
- Tests never touch the person's real shell files, settings or notifications, or anything else that belongs to the whole computer. Use a temporary home folder with `PersonalFolders::in_home`.
- Name test files and tests after the behaviour they check.
- **Write a program for a test only with `write_program`** from `scripts_to_run.rs`, and keep its text free of temporary paths. macOS scans every new program for about 200 ms, one at a time, which once took most of the test time.
- A check of a shell runs in full in one shell: zsh for this computer, bash for servers and WSL. Other shells get only the checks that depend on the shell, listed once in `checks_that_depend_on_the_shell`. Checks of a newer bash and the live checks run with `pnpm check:shells`, not with `pnpm test`.
- **Keep screenshots few and small.** They are for looks only, and everything else is an ordinary test:
  - Each component has at most one scene, in a dark theme and, where colours matter, a light one. At most two scenes show the whole window.
  - Every other scene is cut to its component with the `area` of `Scene`.
  - A new state joins the existing scene of its component. If it can't, check it with an ordinary test. This includes other zoom steps, pointed at, pressed, empty and refused states.
- **Look at every new or changed screenshot** before accepting it. Never raise the allowed difference to get a test through.

## Checks run locally

The GitHub build only compiles the release app on both systems, which keeps the build cache warm for releases. It runs no tests, lints or licence checks. Run `pnpm check` and `pnpm test` on your own computer before every push, and say which system you ran them on. Run `pnpm check:shells` as well after a change to `shell/` or to how the engine talks to shells. A release always runs it. A green GitHub build shows only that the code compiles there.

## Commands

| Command | Purpose |
|---|---|
| `pnpm dev` | Run the app, with its own folder `~/.omegaterm-dev` |
| `pnpm runtime:fetch` | Download the bundled programs into `runtime/` |
| `pnpm runtime:check` | Check that the bundled fish runs on its own |
| `pnpm check` | Formatting, lints, the `else` rule, engine dependencies and licences |
| `pnpm test` | All tests, with the engine's coverage limits |
| `pnpm test:engine`, `pnpm test:app` | The tests of one package |
| `pnpm test:fast` | All tests without coverage |
| `pnpm check:shells` | Live checks against every shell on this computer, and the checks of a newer bash, listed by name |
| `pnpm screenshots:accept` | Replace the accepted screenshots with new ones |
| `pnpm format:fix` | Format the Rust code |
| `pnpm build` | Release build. On a Mac it needs full Xcode |
| `pnpm run clean:rust-target` | Remove the Rust build files. |
| `pnpm release` | Check, prepare and publish a release, with questions. `pnpm release --help` lists the separate steps |

The scripts find the pinned Rust version through `rustup`, so `cargo` does not need to be on the `PATH`.

Development builds compile GPUI's Mac shaders at start, through the `runtime-shaders` feature that is on by default. Release builds switch it off with `--no-default-features`.
