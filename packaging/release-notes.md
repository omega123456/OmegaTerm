The first release of omegaTerm, a light, fast, native terminal for macOS and Windows.

### Features

- Type commands with colours, suggestions and completions from a built-in fish command line. Your own shell runs them: zsh or bash on macOS, and PowerShell or cmd on Windows.
- Keep tabs in groups on the left, split panes freely, and get the same layout back at the next start. Terminal output is never saved to disk.
- See on each tab what your AI agents are doing, and get a notification when one needs you.
- Change themes, single colours, fonts, shortcuts, the mouse and alerts in the settings. A zoom makes the whole window larger or smaller.
- Choose how many lines of output each pane keeps, from 1,000 to 100,000.
- Get new versions inside the app. omegaTerm installs one only if you download it and only if it is signed with the project's key.

Install steps for macOS and Windows are in the [README](https://github.com/omega123456/OmegaTerm#installing-it).

## Measured

| Target | Mac |
|---|---|
| Typing: 8 ms or less from key press to drawn frame (median, four panes) | 3.5 ms, off screen |
| Start: first command line within 1 second on a second launch | 0.14 s |
| Idle: no measurable processor use with eight idle panes | 0.01 s or less in 20 s |
| Memory: 150 MB or less with one tab | 113 MB, or 129 MB with its shells |
| Heavy output: a key reaches the program within 50 ms while 100,000 lines are printing | less than 2 ms |
| Download: 50 MB or less | 16.1 MB |

On a Windows PC, typing takes 6.65 ms, measured on the screen.

The Mac is an Apple M5 Pro with 64 GB of memory and macOS 26.6.

- Typing comes from 192 keys in the `typing_and_drawing` benchmark. The Mac's screen was locked, so its window was drawn off screen.
- Start, idle use and memory come from `pnpm app:measure` with the packaged app. That build compiled its shaders at start, which the released app doesn't do. The start counts from the beginning of omegaTerm's own code.
- Heavy output comes from the engine's `heavy_output` test in a development build, repeated ten times. It looks once per millisecond if the key has arrived, and it doesn't include the window.
- The download is the size of a `.dmg` that was packaged on the same Mac.
