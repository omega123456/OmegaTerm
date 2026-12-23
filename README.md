# omegaTerm

A light, fast, native terminal for macOS and Windows. A hidden fish shell draws and edits the command line, and your real shell runs the command. Tabs live on the left, panes split freely, and AI agents show their status on their tabs.

omegaTerm is in early development. There is nothing to install yet.

## Building it

You need [rustup](https://rustup.rs), [Node.js](https://nodejs.org) 24 or later and [pnpm](https://pnpm.io). On a Mac, Apple's Command Line Tools are enough for development. A release build needs full Xcode. On Windows, install the Visual Studio build tools with the Windows SDK.

```sh
rustup toolchain install
pnpm install
pnpm runtime:fetch
pnpm dev
```

`pnpm runtime:fetch` downloads the programs that omegaTerm ships with, such as fish, and unpacks them into `runtime/`.

## Testing it

The tests need [cargo-nextest](https://nexte.st), [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) and [cargo-deny](https://github.com/EmbarkStudios/cargo-deny). cargo-llvm-cov must be 0.9.1 or newer on Windows, and 0.8.6 or newer on a Mac.

```sh
pnpm check
pnpm test
```

[CLAUDE.md](CLAUDE.md) has the rules for changing the code.

## Licence

omegaTerm is released under the [MIT licence](LICENSE). It ships with programs under other licences, listed in [THIRD-PARTY.md](THIRD-PARTY.md).
