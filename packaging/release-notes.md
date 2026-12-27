### Features

- Agent overview: filter chips All, Needs you, Working and Finished, each with its count. Rows lead with the task title, then project, branch and time in status. Escape clears the search first.
- Worktree list: filter and group worktrees from the keyboard. Your chosen grouping is remembered. The list shows worktrees from all open local projects, each project in its own group, and it opens before git answers.

### Fixes

- Repositories whose settings name a program or another file are no longer read in the background. This includes WSL, servers and after switching users. The tab bar strip says when a repository is held back.
- omegaTerm no longer starts git in a folder where a file above it leads to another computer, because git could then pick up a different repository.
- On Windows, omegaTerm checks where a .git file leads before touching it, so it contacts no other computer.

### Improvements

- Worktree lists load faster, because several repositories are read at once.
- Removing all clean worktrees asks once first. It names every worktree, including those hidden by search, and checks each one again before removing it. Quitting waits for a removal in progress.
- New worktrees default to ~/.worktrees/<project> instead of ~/worktrees/<project>, so they stay out of sight with other dotfiles.

Install steps for macOS and Windows are in the [README](https://github.com/omega123456/OmegaTerm#installing-it).
