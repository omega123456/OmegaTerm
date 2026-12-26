# Run git in the background only where the repository names no program

- **Recorded:** 2026-12-26T20:14:14Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** session_01AZRpiKtqnpBvesni2XVNVT
- **Turn:** implement-step-5
- **Base commit:** 6160224
- **Evidence paths:** `crates/engine/src/repository_settings.rs`, `crates/engine/src/git_changes.rs`, `crates/engine/src/git.rs`

## Context
omegaTerm runs `git status` in the background. The config of a repository can name a program or another file, and git runs that program without the person typing anything.

## Decision
Before a background `git status`, omegaTerm reads the repository's own config. If it has a filter or an include, git doesn't start, no change marks are shown, and a notice says why. The same rule holds in WSL, on servers, and after `sudo` or `su`. The person's own git settings are not checked.

git also uses no other repository than the one that was checked: it looks no higher than the folder of the repository, and omegaTerm checks the folder itself as a possible repository too.

## Alternatives considered
### Asking the person once whether they trust a repository
Rejected, because it needs stored trust and a way to take it back.

## Consequences
### Positive
- Entering a prepared folder runs no program that its config names.

### Negative
- Repositories with git-crypt or a local git-lfs setup show no change marks.

## Relationship to previous decisions
This removes the risk about content filters that `2026-12-25--run-git-in-the-background-after-each-command--11ec7098.md` lists. The rest of that decision stays.

## Evidence
- The owner approved the plan for this change, including the loss of the marks for repositories with their own filters.
