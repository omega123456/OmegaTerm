### Features

- Agent overview: a new button and shortcut show all open agents in one list. The shortcut is Cmd+Shift+J on a Mac and Ctrl+Shift+J on Windows.

### Fixes

- On a Mac, an update that needs administrator rights keeps the old app when it cannot tell that the installed one is whole. It checks the new app before replacing the old one, and installs only the version that was downloaded.
- On Windows, omegaTerm no longer looks up network folders that you point at, or that WSL and servers report. This keeps the start quick and stops sending a hash of your login to the network folder.
- On Windows, cmd shows omegaTerm only its prompt, so programs running in cmd cannot read omegaTerm's secret.
- On Windows, a listing of PowerShell's module commands stops after one minute, and it stops its programs too.
- Text that a server or another shell offers to type into the terminal appears only in the command line. Enter is never pressed for it.
- A launcher whose names or values hold a secret is not remembered. A plain shell opens instead.

### Improvements

- Output stays fast while the find bar is open, and search matches no longer stay marked after the text has moved away.
- Many messages that arrive together are handled as quickly as single ones.
- While the window is busy, each pane keeps only its newest waiting screen.

Install steps for macOS and Windows are in the [README](https://github.com/omega123456/OmegaTerm#installing-it).
