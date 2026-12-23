# omegaTerm

A light, fast, native terminal for macOS and Windows. A hidden fish shell draws and edits the command line, and your real shell runs the command. Tabs live on the left, panes split freely, and AI agents show their status on their tabs. A tab takes the name of the project you are working in, unless you name it yourself, and split panes show their project beside their title.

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

### What omegaTerm can't know on Windows

- **The result of a command in cmd.** cmd doesn't tell omegaTerm whether a command worked. omegaTerm says that the command has ended and never shows the failure mark. The same is true for Git Bash and WSL, unless your own setup makes the shell report it.
- **Some names in cmd.** cmd can't list its aliases, so omegaTerm knows only those that you make with `doskey name=text` at the command line. Aliases from a macro file or from cmd's AutoRun setting run as usual, but look like mistakes while you type them.
- **Modules that you install while omegaTerm is open.** omegaTerm lists the commands of all installed PowerShell modules once, in the background. Commands of a newer module are coloured after you have used the module, or after you restart omegaTerm.
- **How an agent ended in those shells.** omegaTerm asks Windows for the result of the agent's program. If Windows can't tell, the agent shows "Stopped".

### Removing it

On a Mac, quit omegaTerm and move it to the Trash. On Windows, remove it in Settings, Apps. Your settings, layout and history stay in the `.omegaterm` folder in your home folder. Delete that folder too if you don't want to keep them. omegaTerm's own log is in `.omegaterm/data/logs`. It never contains text from the terminal.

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

## Releasing it

`pnpm release` leads through a release on macOS and Windows:

1. It checks the repository, and asks for the version and the release notes. It drafts the notes from the commits since the last version.
2. It writes the version and the notes, and runs `pnpm check` and `pnpm test`. If something fails or you cancel, every file is put back.
3. It shows what will happen. Only after your yes does it commit, tag and push. GitHub then builds, signs and publishes the release.

The questions need a terminal. These commands do the same in separate steps, for example for a coding agent:

| Command | Purpose |
|---|---|
| `pnpm release check` | Show the checks, the possible versions and the commits since the last version |
| `pnpm release prepare --version minor --notes-file notes.md` | Write the version and the notes, and run all checks. `major`, `patch`, `current` or a version such as `0.4.0` work too. Keep the notes file outside the repository |
| `pnpm release publish --confirm 0.4.0` | Commit, tag and push the prepared version |
| `pnpm release cancel` | Put the files of a prepared release back |

If [the GitHub CLI](https://cli.github.com) is installed, the checks also show if GitHub has built the commit and has the secrets that a release needs. `GH_CONFIG_DIR` chooses another login.

`pnpm build`, `pnpm runtime:fetch` and `pnpm package` make the same packages on your own computer, without signatures.

## Changing it

[CLAUDE.md](CLAUDE.md) has the rules for changing the code.

## Licence

omegaTerm is released under the [MIT licence](LICENSE). It ships with programs under other licences, listed in [THIRD-PARTY.md](THIRD-PARTY.md).
