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

omegaTerm also contains these files:

| Files | Licence |
|---|---|
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), in `assets/fonts/` | [OFL-1.1](assets/fonts/OFL.txt) |
| Icons in the style of [Lucide](https://lucide.dev), in `assets/icons/` | [ISC](assets/icons/LICENSE) |

The alert sounds in `assets/sounds/` are our own. [make-alert-sounds.mjs](scripts/make-alert-sounds.mjs) makes them.

The Rust libraries that are linked into omegaTerm are listed in `Cargo.lock`. [deny.toml](deny.toml) has the licences they may use.
