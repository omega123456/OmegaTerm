### Features

- Colour themes can be saved to and loaded from fish theme files, so palettes carry over to another computer. One Undo takes an import back.
- Tabs show the shell they run. WSL and SSH tabs are marked when they are not on this computer, and a tooltip names the full place.
- The command line follows sudo and su into the shell of another user, on the Mac, in WSL and on servers. The prompt shows the user, and a setting turns this off.
- sh is a supported shell, including dash and BusyBox.

### Fixes

- After an empty Enter, the prompt comes back at once in WSL and on servers, and the command line is editable again in WSL.
- Closing or restarting the app while it shuts down no longer interrupts the exit.
- The command line stays in step after panes are resized.
- zsh no longer prints exported variables when glob_subst is set.

### Improvements

- The focused tab stands out more, with a raised background and an accent mark.
- On Windows, Ctrl+V pastes clipboard text into the focused pane. If nothing usable is copied, the keystroke goes to the terminal.
- The separate duplicate pane action is removed. Splitting creates every pane, so its shortcut is ignored and it no longer appears in the pane menu or the shortcut settings.

Install steps for macOS and Windows are in the [README](https://github.com/omega123456/OmegaTerm#installing-it).
