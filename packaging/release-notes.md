### Features

- Work in git worktrees. "New worktree" in the new-tab and tab menus, and in the pane menu for splits, asks for a branch name and opens a shell in a new worktree. Set the folder for new worktrees in Settings, General.
- A tab or pane in a worktree shows its branch. "Clean up worktrees" lists all of them and removes the ones you pick. Uncommitted files need "Force remove". Closing a tab keeps its worktree on disk.
- Agents resume after a restart. Each pane remembers how its agent was started and which conversation it had, so a restart or a reopened tab or pane starts the agent again with that conversation. Prompts, secrets and commands for a single answer are never remembered. A setting switches this off.
- For Codex, OpenCode, Pi, Grok and Antigravity, Settings can add a small hook to the agent's own settings, so omegaTerm learns its conversation. One yes covers every login of that agent.
- Layouts open from the left of the title bar and are kept until you delete them. Snapshots open from the right, keep the last ten days and the last five taken by hand. Loading or restoring asks first and can be undone.
- An alert tells you when a long command ends in a pane you cannot see.

### Improvements

- A notice above the tab bar says when a git hook failed, and when a pane opened in ~ because its folder is gone.
- Notices no longer repeat a branch that the tab's name already shows.
- The menu item and shortcut that started Claude Code are gone. Older settings files still load.

### Fixes

- The highlight of a question's checkbox fits the checkbox. It no longer stretches across the dialog.

Install steps for macOS and Windows are in the [README](https://github.com/omega123456/OmegaTerm#installing-it).
