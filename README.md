# omegaTerm

A light, fast, native terminal for macOS and Windows, with a smart command line for the shell you already use and built-in support for AI coding agents.

https://github.com/user-attachments/assets/361e2cd8-798d-4a83-abff-3f981f97b65f

## Features

- **A smart command line in your own shell.** Get suggestions, completions and colours as you type, powered by a bundled [fish](https://fishshell.com). Your commands still run in zsh, bash, PowerShell or cmd, and there is nothing to set up.
- **Tabs and splits.** Tabs sit on the left and take the name of the project you are working in. Split panes any way you like.
- **AI agents at a glance.** See on each tab whether Claude Code, Codex, Gemini CLI, GitHub Copilot, Cursor or another supported agent is working, finished or waiting for you.
- **Agents that come back.** After a restart, your agents start again and continue their conversations. Claude Code needs no setup, and omegaTerm asks once before it adds a small hook to any other agent. Agents that Claude Code starts in the background can open in panes of their own.
- **Git worktrees.** Open a new tab or split in its own worktree, so that several agents can work on one repository without getting in each other's way.
- **SSH, WSL and sudo.** The same command line follows you to servers, into Linux on Windows, and into the shell of another user. It installs nothing on the server. When you split a pane on a server, the new pane logs in to the same server and opens the same folder. The pane menu also has splits that stay on this computer.
- **Layouts and snapshots.** Your tabs and splits return when you reopen the app. Save the arrangements you use often, or go back to an earlier one.
- **Alerts.** Get a notification when an agent needs you or a long command ends in a pane you can't see.
- **Make it yours.** Choose from seven themes, and change the prompt, fonts and keyboard shortcuts in Settings.
- **Private.** What appears in your terminal is never saved to disk or written to a log.

## Installing it

Download the newest version from the [releases page](https://github.com/omega123456/OmegaTerm/releases/latest).

### macOS

Requires macOS 12 or later and a Mac with an Apple chip.

1. Open the `.dmg` file and drag omegaTerm into Applications.
2. Run this command once in Terminal:

   ```sh
   xattr -dr com.apple.quarantine /Applications/omegaTerm.app
   ```

3. Open omegaTerm.

> [!NOTE]
> macOS blocks the app without this command, because omegaTerm is signed with the project's own certificate and not with one from Apple. You don't need to run it again for updates.

### Windows

Requires 64-bit Windows 11 or Windows 10 22H2. You don't need administrator rights.

1. Run the downloaded `setup.exe` file.
2. If Windows shows "Windows protected your PC", click **More info**, then **Run anyway**. The warning appears because the installer has no paid certificate.
3. Open omegaTerm from the Start menu.

### Updates

omegaTerm looks for a new version once a day and tells you when there is one. It installs an update only when you choose to download it.

### Uninstalling

On a Mac, move omegaTerm to the Trash. On Windows, remove it in Settings, Apps. Your settings and history stay in the `.omegaterm` folder in your home folder, so delete that folder too if you don't want to keep them.

## Building from source

You need [rustup](https://rustup.rs), [Node.js](https://nodejs.org) 24 or later and [pnpm](https://pnpm.io). On a Mac, also install Apple's Command Line Tools. On Windows, install the Visual Studio build tools with the Windows SDK.

```sh
rustup toolchain install
pnpm install
pnpm runtime:fetch
pnpm dev
```

Read [CLAUDE.md](CLAUDE.md) before you change the code. It has the project's rules and the commands for checks and tests.

## Licence

omegaTerm is released under the [MIT licence](LICENSE). The programs it ships with have their own licences, listed in [THIRD-PARTY.md](THIRD-PARTY.md).
