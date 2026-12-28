### Features

- Agents have their own filter in the command palette, instead of a separate popup.
- An agent is remembered only from a command you actually ran, so text a program merely printed can no longer make omegaTerm restart an agent.

### Fixes

- Pop-ups and menus now draw above the pane dividers, so the dividers no longer cover them.
- Very long control sequences from programs are dropped, and interrupted ones no longer make text disappear from the screen.
- Characters with more than 32 combining marks are cut short, so the screen stays readable.
- Fish no longer shows its hook warnings on the screen, and its secret stays hidden.
- The first command is typed into fish only once fish reports that its first prompt is ready.
- The command list keeps the full commands of very large PowerShell modules.

Install steps for macOS and Windows are in the [README](https://github.com/omega123456/OmegaTerm#installing-it).
