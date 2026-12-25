# Programs and files from other projects

omegaTerm starts these programs as separate processes. None of them is linked into it. [packaging/runtime/manifest.toml](packaging/runtime/manifest.toml) has the exact version, download address and checksum of each one, and the address of its source.

| Program | Used on | Licence |
|---|---|---|
| [fish](https://fishshell.com) | macOS and Windows | GPL-2.0-only |
| [MSYS2 runtime](https://github.com/msys2/msys2-runtime), with [our patch](packaging/runtime/wake-on-key-press.patch) | Windows | LGPL-3.0-or-later |
| GNU coreutils, sed, gawk and grep | Windows | GPL-3.0-or-later |
| GNU readline | Windows | GPL-3.0-or-later |
| GCC runtime libraries | Windows | GPL-3.0-or-later with the GCC runtime exception |
| GMP, MPFR, libintl and libiconv | Windows | LGPL |
| PCRE2 | Windows | BSD-3-Clause |
| ncurses | Windows | MIT |
| [Microsoft ConPTY](https://github.com/microsoft/terminal) | Windows | MIT |

The patched MSYS2 runtime is built from the source of version 3.6.12 with [build-runtime.sh](packaging/runtime/build-runtime.sh).

The texts of these licences are in [packaging/licences](packaging/licences) and in every installed copy. Every release has an archive with the exact source of these programs, together with our patch and its build script.

omegaTerm also contains these files:

| Files | Licence |
|---|---|
| Rules that recognise AI agents, from [herdr](https://github.com/herdrdev/herdr), in `agents/rules/`, and facts about their names and hooks, in `agents/catalogue.toml`. [agents/NOTICE](agents/NOTICE) says which version | [Apache-2.0](agents/LICENSE) |
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), in `assets/fonts/` | [OFL-1.1](assets/fonts/OFL.txt) |
| [Hack](https://github.com/source-foundry/Hack), in `assets/fonts/` | [MIT and Bitstream Vera](packaging/licences/Hack.txt) |
| Icons in the style of [Lucide](https://lucide.dev), in `assets/icons/` | [ISC](assets/icons/LICENSE) |

The alert sounds in `assets/sounds/` are our own. [make-alert-sounds.mjs](scripts/make-alert-sounds.mjs) makes them.

The Rust libraries that are linked into omegaTerm are listed in `Cargo.lock`. [deny.toml](deny.toml) has the licences they may use. Their licence texts are in the file `Rust-libraries.txt` of every installed copy and every release.
