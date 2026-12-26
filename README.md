# omegaTerm

A light, fast, native terminal for macOS and Windows. A hidden fish shell draws and edits the command line, and your real shell runs the command. Tabs live on the left, panes split freely, and AI agents show their status on their tabs. The picture on a tab spells its shell, such as `zsh`, `PS7` or `cmd`, unless an agent runs there or you picked your own icon. A Linux system in WSL shows its initials under a `WSL` band, and your own icon gets a `WSL` or `SSH` band when the tab isn't running on this computer. Point at the picture to read the full name. A tab takes the name of the project you are working in, unless you name it yourself, and split panes show their project beside their title.



https://github.com/user-attachments/assets/361e2cd8-798d-4a83-abff-3f981f97b65f



## Installing it

Download the newest version from the [releases page](https://github.com/omega123456/OmegaTerm/releases/latest).

### macOS

omegaTerm needs macOS 12 or later and a Mac with an Apple chip.

1. Open the `.dmg` file and drag omegaTerm into Applications.
2. Open Terminal and run this command once:

   ```sh
   xattr -dr com.apple.quarantine /Applications/omegaTerm.app
   ```

3. Open omegaTerm.

Without the command, macOS refuses to open the app. omegaTerm is signed with the project's own certificate, not with a paid one from Apple, so macOS can't check who made it. The command removes the mark that macOS puts on downloaded files. You don't need it again for updates.

### Windows

omegaTerm needs 64-bit Windows 11 or Windows 10 22H2.

1. Run the downloaded `setup.exe` file.
2. If Windows shows "Windows protected your PC", click **More info**, then **Run anyway**. The warning appears because the installer has no paid certificate.
3. Open omegaTerm from the Start menu.

The installer needs no administrator rights and installs omegaTerm for you only.

### Updates

omegaTerm looks for new versions once a day and tells you at the bottom of the tab bar. It installs a new version only if you download it, and only if it is signed with the project's key. You can change how often it looks in Settings, General. If an update stops halfway, the old version is brought back, and omegaTerm tells you at the next start.

### The prompt

omegaTerm draws the prompt itself, and it looks the same in every shell:

```
robin ~/Projects/omegaTerm main* ↑2 exit 127 took 42s
❯
```

It shows your username, the folder, the git branch and what changed in the repository: `*` for files that you haven't committed, `↑2` for two commits to push, and `↓1` for one commit to pull. omegaTerm never fetches, so `↓` counts only what git already knows. After a command it also shows a failure, and the time of a command that ran for 3 seconds or longer. A clock is there too, but it is hidden at first.

In Settings, Prompt, you can hide, move and recolour every part, put everything on one line, and choose another symbol. In a narrow pane, the folder gets shorter first, and then the less important parts disappear.

- **To hide your username,** clear "Username" there. root, other users and servers always show, so that you know where a command runs. root is red and has `#` as its symbol.
- **To see the prompt from your shell's own files instead,** tick "Show my shell's own prompt".

- **Git changes in WSL and on servers:** if an answer from git takes too long there, omegaTerm stops asking in that repository until you open a new shell, so that git never slows down your typing.

The same settings are in the `[prompt]` section of `~/.omegaterm/settings.toml`.

### Layouts and snapshots

A layout is your groups, tabs and splits with their shells and folders. It never contains text from the terminal or running programs.

**Layouts** are the ones you save yourself. Open them with the button next to the tab bar button.

- **Save layout** keeps what is open now under a name. It stays until you delete it.
- **Load** replaces your open tabs. omegaTerm asks first if that stops a running program.
- **Add tabs** opens the layout's tabs next to yours and stops nothing.
- A layout doesn't follow your later changes. If you change something, it is marked "In use, changed". **Save changes** updates it, and **Reload** brings the saved version back.

**Snapshots** are for going back. Open them with the clock button next to Settings.

- omegaTerm takes one each day that you change something, and keeps the last 10. It shows how your layout was before that day's first change.
- **Take snapshot** keeps one at any time. omegaTerm keeps the last 5 of these.
- After you load or restore something, **Go back** at the top of the list returns to the layout you had before.

Programs that were stopped don't start again. If a folder no longer exists, its pane opens in your home folder.

You can set keys for all of this in Settings, Keys. The files are in `layouts` and `snapshots` in `~/.omegaterm`.

### Worktrees

A git worktree is a second folder of the same repository, with its own branch. Several agents can then work at once without changing each other's files. omegaTerm makes the worktree and opens a new shell in it.

- **New worktree** is in the menu next to the plus and in the menu of a tab. Type a branch name, or press Enter to use the suggested one. A new branch starts from the commit that your pane is on. Uncommitted changes stay where they are.
- **Split right in a new worktree** and **Split down in a new worktree** are in the menu of a pane. The new pane runs the same shell as the pane you split.
- **An existing name** works too. For a branch, omegaTerm makes a worktree of that branch. For a worktree, it opens the one you have.
- **Closing** a tab or a pane never deletes its worktree.
- **Close and remove worktree** deletes the folder. omegaTerm asks first and lists the uncommitted files that would be lost. The branch stays, unless you tick the box and git finds that its work is merged.
- **Clean up worktrees**, in the menu next to the plus, lists every worktree of the repository, also those that you or an agent made in another way.

New worktrees go in `~/worktrees`, in a folder for each project. You can change this in Settings, General. A folder without `~` or `/` at the start, such as `.claude/worktrees`, is inside the repository, and omegaTerm keeps it out of `git status`.

A new worktree has no `.env`, `node_modules` or other files that git ignores. omegaTerm copies nothing, but git runs the repository's `post-checkout` hook, which can prepare the folder. This one copies `.env` and installs the packages:

```sh
#!/bin/sh
this_copy="$(git rev-parse --path-format=absolute --git-dir)"
repository="$(git rev-parse --path-format=absolute --git-common-dir)"
[ "$this_copy" = "$repository" ] && exit 0
main_folder="$(dirname "$repository")"
[ -f .env ] || cp "$main_folder/.env" .env
[ -d node_modules ] || pnpm install
```

What to know:

- **Only on this computer.** Worktrees can't be made in WSL, on servers or as another user.
- **Branches on a remote:** omegaTerm never fetches. Make a local branch in a shell first, for example with `git fetch` and `git branch fix-login origin/fix-login`.
- **A worktree that git has locked** stays until you unlock it in a shell with `git worktree unlock`.
- **On Windows**, a program that the hook leaves running in the background stops when the hook ends.

### Agents after a restart

When you start omegaTerm again, each pane starts its agent again, with the login and the conversation it had. The same happens when you reopen a closed tab or pane. omegaTerm remembers the command you started the agent with, such as `claude-personal --model opus`, but never your prompt. To switch this off, clear "Resume agents after a restart" in Settings, General.

Claude Code needs no setup. Every other agent must tell omegaTerm which conversation it has. The first time such an agent runs, omegaTerm asks whether it may add a small hook to that agent's settings. One yes covers every login of that agent. In Settings, General, you can add or remove each hook later. omegaTerm changes only its own entry, and leaves a settings file that it can't read as it is.

What to know:

- **A hook works from the agent's next start.** Codex and Muse may ask you to approve it first.
- **An answer in progress** when omegaTerm quits is cut off. The conversation goes on from its last saved point.
- **Without a known conversation,** the agent starts with a new one. omegaTerm never guesses from the folder.
- **A plain shell opens instead** if the folder is gone, if another pane already continues the same conversation, or if omegaTerm can't tell which login the agent used.
- **Some commands are not remembered:** one that starts with a space, one that contains a key, token or password, and one for a single answer, such as `claude -p`.
- **A login that you choose on an earlier line,** for example with `export CLAUDE_CONFIG_DIR=...`, is not set again after a restart. Put it on the same line as the agent, or in a function or alias.
- **Copies and splits** of a pane start without its agent, because two panes can't share one conversation.
- **Agents on a server or in WSL** are not started again, because omegaTerm can't see their programs.
- **Kiro** needs version 3 of its command line tool for the hook.

### Background agents

Claude Code can start more agents in the background, for example with `claude --bg`. When the Claude Code in one of your panes does that, omegaTerm shows a card with small pictures of your tab and asks where to open them: across the whole tab, next to the agent that started them, or in a new tab. Each one opens under the login it was started with, even if you use several logins.

- **The card never takes the keyboard.** Press `Cmd+I` on a Mac or `Ctrl+Shift+I` on Windows to go to it, then choose with the arrow keys and Enter. While you type in a pane, it shrinks to one line.
- **"Not now" loses nothing.** The agents keep running, and the number beside the bell shows how many wait. Click the bell to open them later, or several projects at once.
- **"Always open this way"** uses the same place from then on. At most 4 agents open by themselves at a time. You can change this in Settings, General.
- **Closing the pane of a background agent** leaves the agent running. It goes back under the bell.

What to know:

- **Only agents that Claude Code starts from a pane** are offered. omegaTerm never guesses who started an agent.
- **omegaTerm must remember the command** that you started Claude Code with. If it doesn't, for example because the command starts with a space, the agents it starts are not offered.
- **If the pane that started an agent is closed,** the agent can only open in a new tab.
- **Agents on a server or in WSL** are not offered, because omegaTerm can't see their programs.
- omegaTerm reads Claude Code's own records to find these agents. If a new version of Claude Code changes the records, the card may stop appearing. Everything else goes on working.

### Alerts

omegaTerm tells you when an agent needs you or finishes, and when a command that ran for 30 seconds or longer ends, such as `cargo has failed after 2m 8s`. You get an alert only for a pane that you can't see: as a popup while omegaTerm is in front, and as a system notification while it is in the background. An alert names only the program, never what you typed after it, because the system keeps its notifications. If the name isn't clear, it says "The command".

In Settings, Alerts, you can change the time, turn the alerts for commands off, and choose a sound. The same settings are in the `[alerts]` section of `~/.omegaterm/settings.toml`.

### WSL and servers

omegaTerm's command line also works in WSL and on servers, if your login shell there is bash, zsh or sh.

- **In WSL**, open a tab for the Linux system from the arrow next to the plus. A pane opens again in its Linux folder after a restart.
- **On a server**, type `ssh` as usual in zsh, bash, PowerShell or a WSL tab. You log in as always, and then the command line follows you. It also follows you from one server to the next. After `exit` or a lost connection, you are back in the shell you came from.

Colours, Tab and the prompt then know the programs, files and git branch of the other side. Tab names, pane titles and the prompt show the server. The prompt names you and the server together, such as `me@web1`, or only `web1` if you hide your username. Every server and every Linux system has its own history, which stays on this computer. omegaTerm opens no connection of its own, and it installs nothing: its files on the other side lie in a private temporary folder, which is deleted when the session ends.

What to know:

- **Other login shells** get a plain terminal, where typing goes straight to the shell. If a device can't run omegaTerm's start script, such as a router, omegaTerm says so and connects again without it. You may have to log in a second time.
- **Without the command line:** in bash and zsh, `command ssh web1` leaves it out once. To switch it off for every server, use "Use the command line over SSH" in Settings, General. Your own function called `ssh` is left alone.
- **Other uses of `ssh`** run untouched, for example a command for the server, a tunnel in the background, or `ssh` in a script.
- **cmd stays plain.** `ssh` typed in cmd opens the server's own shell without omegaTerm's command line.
- **A new Linux system** must be opened once from the Start menu before you use it in omegaTerm. Otherwise its first setup, which creates your user, is skipped.
- **Background jobs on a server** may end when you close their pane. Use a program such as `tmux` for work that must go on.
- **After a restart**, a pane that was on a server opens as a shell on this computer, in its last folder here.
- **Agents** on a server or in WSL show no status on their tabs.
- **The simple sh of Debian, Ubuntu and Alpine** (dash and BusyBox) can do a little less. omegaTerm can't show that shell's own prompt, and your own functions look like unknown commands while you type them. `ssh`, `sudo` and `su` typed there run untouched. If you change `PS1` there, for example with `. /etc/profile`, the command line stops until you open that shell again. BusyBox also keeps some of omegaTerm's own commands in its history file. Where sh is really bash, as on Red Hat, these limits don't apply. On a Mac, sh is an old bash, so only that shell's own prompt can't be shown.
- **`suspend` in the first shell on a server or in WSL** freezes the pane, because no shell is left there that could wake it. Close the pane and connect again. After `sudo` or `su`, `suspend` works as usual.

### Another user: sudo and su

When you open a shell for another user in bash or zsh, the command line follows you there. This works on a Mac, in WSL and on servers. The prompt shows the user, such as `bob`, or `bob@web1` on a server, and colours, Tab, project and branch are those of that user. After `exit`, you are back at your own command line. These calls bring the command line along:

- `sudo -s` and `sudo -i`, also for a named user, such as `sudo -u bob -i`
- `su`, `su -` and `su - bob`
- `sudo su`, `sudo su -` and `sudo su - bob`
- `sudo bash`, `sudo zsh` and `sudo sh`

The options `-E` and `-H` can stand in these calls of `sudo`, for example `sudo -E -s` or `sudo -H -i`.

The real `sudo` or `su` asks for your password, as always. While you are another user, omegaTerm keeps its files in a private temporary folder of that user, and deletes the folder when the shell ends.

What to know:

- **Everything else** runs untouched, for example `sudo apt update`, `su -c`, `sudo` in a script, or a call with an option that omegaTerm doesn't know.
- **Without the command line:** `command sudo -s` leaves it out once. To switch it off, use "Use the command line after sudo and su" in Settings, General. Your own function called `sudo` or `su` is left alone.
- **Exact rules:** some computers allow only one exact command, such as `sudo su - bob`. omegaTerm asks `sudo` first whether its own version of the call is allowed. If it isn't, your call runs as you typed it, and you get a plain terminal.
- **Hidden calls in zsh:** if `eval` or your own function runs `sudo -s`, and an ordinary call such as `sudo ls` stands on the same line, that shell is a plain terminal.
- **Long lines in zsh:** if a line has more than 20 words `sudo` or `su`, a stopped program such as `sudo vim` shows no failure mark after `fg`, even if it failed.
- **A second password:** if `sudo` never remembers your password, the first `sudo su` or `sudo bash` in a shell asks for it twice. If the other user can't run omegaTerm's start script, omegaTerm says so and starts the shell again without it. You may have to type the password again.
- **Login files** run twice after `sudo -i`, `su -` and `sudo su -`. If they print something, you see it twice.
- **`jobs` in newer bash:** a stopped program such as `sudo vim` appears in the list with omegaTerm's own wording, `command "$@"`, instead of the text you typed.
- **`suspend` in zsh:** if you suspend the other user's shell and continue it with `fg`, zsh shows no failure mark after `exit`, even if the last command there failed.
- **Closing a pane:** a root shell that waits for a command closes without a question, like every other shell that does nothing.
- **Other shells**, such as fish, get a plain terminal. omegaTerm says so.

### What omegaTerm can't know on Windows

- **The result of a command in cmd.** cmd doesn't tell omegaTerm whether a command worked. omegaTerm says that the command has ended and never shows the failure mark. The same is true for Git Bash, and for WSL if your login shell there is neither bash, zsh nor sh, unless your own setup makes the shell report it.
- **Some names in cmd.** cmd can't list its aliases, so omegaTerm knows only those that you make with `doskey name=text` at the command line. Aliases from a macro file or from cmd's AutoRun setting run as usual, but look like mistakes while you type them.
- **Modules that you install while omegaTerm is open.** omegaTerm lists the commands of all installed PowerShell modules once, in the background. Commands of a newer module are coloured after you have used the module, or after you restart omegaTerm.
- **How an agent ended in those shells.** omegaTerm asks Windows for the result of the agent's program. If Windows can't tell, the agent shows "Stopped".

### Removing it

If you added hooks to agents, remove them first in Settings, General. A hook that stays behind does nothing. On a Mac, quit omegaTerm and move it to the Trash. On Windows, remove it in Settings, Apps. Your settings, layout and history stay in the `.omegaterm` folder in your home folder. Delete that folder too if you don't want to keep them. omegaTerm's own log is in `.omegaterm/data/logs`. It never contains text from the terminal.

## Building it

You need [rustup](https://rustup.rs), [Node.js](https://nodejs.org) 24 or later and [pnpm](https://pnpm.io). On a Mac, Apple's Command Line Tools are enough for development. A release build needs full Xcode. On Windows, install the Visual Studio build tools with the Windows SDK.

```sh
rustup toolchain install
pnpm install
pnpm runtime:fetch
pnpm dev
```

`pnpm runtime:fetch` downloads the programs that omegaTerm ships with, such as fish, and unpacks them into `runtime/`.

A copy that you build and start from the repository keeps its settings, layout and history in `.omegaterm-dev` in your home folder, and its log in `.omegaterm-dev/data/logs`. It never uses the folder of the installed app, so both can be open at the same time. To start with the settings of the installed app, copy them once.

On a Mac:

```sh
mkdir -p -m 700 ~/.omegaterm-dev && cp ~/.omegaterm/settings.toml ~/.omegaterm-dev/
```

On Windows, in PowerShell:

```powershell
New-Item -ItemType Directory -Force "$HOME\.omegaterm-dev"
Copy-Item "$HOME\.omegaterm\settings.toml" "$HOME\.omegaterm-dev\"
```

## Testing it

The tests need [cargo-nextest](https://nexte.st), [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) and [cargo-deny](https://github.com/EmbarkStudios/cargo-deny). cargo-llvm-cov must be 0.9.1 or newer on Windows, and 0.8.6 or newer on a Mac.

```sh
pnpm check
pnpm test
```

`pnpm check:shells` checks every shell on this computer, and on Windows also the first installed Linux system. To include a real server that lets you in without a question, name it in the variable `OMEGATERM_CHECK_SERVER`. On a Mac:

```sh
OMEGATERM_CHECK_SERVER=me@web1 pnpm check:shells
```

On Windows, in PowerShell:

```powershell
$env:OMEGATERM_CHECK_SERVER = "me@web1"
pnpm check:shells
```

For a server that asks for a password or a code, run `pnpm check:ssh me@web1` in a terminal and answer the questions yourself. It checks whether omegaTerm's messages reach the server unchanged.

## Releasing it

`pnpm release` leads through a release on macOS and Windows:

1. It checks the repository, and asks for the version and the release notes. It drafts the notes from the commits since the last version.
2. It writes the version and the notes, and runs `pnpm check`. It runs no tests. If something fails or you cancel, every file is put back.
3. It shows what will happen. Only after your yes does it commit, tag and push. GitHub then builds, signs and publishes the release.

The questions need a terminal. These commands do the same in separate steps, for example for a coding agent:

| Command | Purpose |
|---|---|
| `pnpm release check` | Show the checks, the possible versions and the commits since the last version |
| `pnpm release prepare --version minor --notes-file notes.md` | Write the version and the notes, and run all checks. `major`, `patch`, `current` or a version such as `0.4.0` work too. Keep the notes file outside the repository |
| `pnpm release publish --confirm 0.4.0` | Commit, tag and push the prepared version |
| `pnpm release cancel` | Put the files of a prepared release back |

If [the GitHub CLI](https://cli.github.com) is installed, the checks also show if GitHub has the secrets that a release needs. `GH_CONFIG_DIR` chooses another login.

`pnpm build`, `pnpm runtime:fetch` and `pnpm package` make the same packages on your own computer, without signatures.

## Changing it

[CLAUDE.md](CLAUDE.md) has the rules for changing the code. The [architectural decision ledger](docs/adrs/) records why the project uses its current design.

## Licence

omegaTerm is released under the [MIT licence](LICENSE). It ships with programs under other licences, listed in [THIRD-PARTY.md](THIRD-PARTY.md).
