# Repeat a login in a new pane only when the person splits it

- **Recorded:** 2026-12-28T15:30:21Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** e8a7844e-2626-45f1-b7da-440b1e6da812
- **Turn:** split-on-server
- **Base commit:** fa226c5
- **Evidence paths:** `.agent/plans/split-on-server.md`, `shell/ssh.sh`, `shell/ssh.ps1`, `crates/engine/src/shells/remote/repeating.rs`, `crates/engine/src/contract/remote.rs`

## Context
A split copies the shell and the folder of its pane, but not its server. On a server, a split opened a shell on this computer, so the person had to type `ssh` and `cd` again. An earlier decision says that there is one connection, the one the person opened, and that omegaTerm opens no second one.

## Decision
- A split that the person asks for types the same `ssh` call into the shell of a new pane. The real `ssh` does the login and asks for passwords and codes again.
- Only such a split logs in. New tabs, duplicated tabs, reopened panes, layouts and restarts never do. Nothing connects in the background.
- omegaTerm repeats a login only if it is certain to be the same. It repeats one plain `ssh` call as the person typed it. For an alias or a longer line it builds a call from the name, the user and the port, but only if the call had no other options. In any doubt the login is not repeated, and the new pane is on this computer.
- What is typed on this computer comes only from the person's own command line and from the authenticated announcement of the function `ssh` in the first shell of the pane. Output of a program or a server never decides it.
- The function `ssh` announces the letters of its options, and never their values.
- The new pane hands the folder of the old one to the first server above its first shell, together with the hooks and before the first prompt. It hands the folder over once, and drops it if that login fails.
- The call and the folder are never logged and never saved with the layout.

## Alternatives considered
### Sharing the first connection
`ssh` on Windows can't share a connection, and the person would have to change the settings of `ssh`.
### Remembering the password
omegaTerm would have to keep a secret that belongs to `ssh`.
### Typing `cd` after the login
The text could reach a password question, or another server if the login fails.
### Sending the whole call from the function `ssh`
The values of its options can come from variables, and values of variables must not travel through the terminal.

## Consequences
### Positive
- A split on a server goes on where the person is. Keys, jump hosts and the settings of `ssh` work as before.
- Nothing has to be stored, and no list of servers is needed.
### Negative
- Passwords and codes are asked again for each split.
- A server behind another server can't be repeated, and neither can a call with variables or an alias with other options.
### Risks
- A repeated call depends on the settings of `ssh` and the start files of the shell. If the person changes them between the login and the split, the new pane can reach another server.
- A repeated call with a forwarded port warns that the port is in use.

## Relationship to previous decisions
- Refines `2026-12-23--bring-the-hooks-to-shells-elsewhere-through-the-terminal--5af8aa56.md`. It said that omegaTerm opens no second connection. omegaTerm still opens none by itself, but a split that the person asks for now starts one more login with the real `ssh`. The rule that omegaTerm keeps no password and reads no ssh file itself stays.

## Evidence
- The owner approved the plan `split-on-server.md` on 28 December 2026. It names the usual splits as the ones that follow the server, and lists the cases that stay on this computer.
