### Features

- Connecting to a server with `ssh` gives the pane the same command line as on your computer. When you disconnect, the pane returns to your own command line. A new setting in the panel turns this on or off. Tabs, rows and headers show which server a pane is on.
- On Windows, bash and zsh in WSL get the same command line, and their Linux folders are kept.
- Tabs and panes show logos for the agents Antigravity, Claude, Codex, Gemini and Pi.

### Fixes

- Pi no longer types each key twice on macOS.
- On Windows, a WSL shell starts again after it was stopped.
- If the command line's hooks cannot be read, the pane falls back to a plain terminal instead of failing.
- When a connection to a server is lost while a full-screen program runs, the screen and the mouse are left in a normal state.

### Improvements

- The new-tab menu shows no note beside Linux systems.

Install steps for macOS and Windows are in the [README](https://github.com/omega123456/OmegaTerm#installing-it).
