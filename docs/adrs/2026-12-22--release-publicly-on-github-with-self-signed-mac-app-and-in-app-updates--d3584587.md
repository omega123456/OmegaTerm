# Release publicly on GitHub with a self-signed Mac app and in-app updates

- **Recorded:** 2026-12-22T13:31:32Z
- **Status:** Accepted
- **Agent:** Claude Code
- **Session:** 19872b40-c5f3-40e1-ac92-c82fe9030e72
- **Turn:** ?
- **Base commit:** none (no commits yet)
- **Evidence paths:** `~/Projects/axopane/.github/workflows/release.yml`, `spikes/windows-fish/build-package.sh`

## Context
omegaTerm will be free and public. The owner does not want to pay for an Apple Developer account or a Windows certificate, and already releases AxoPane this way. omegaTerm also bundles fish and other GPL programs, plus a patched MSYS2 library.

## Decision
- Release through GitHub Releases from a public repository, built by GitHub Actions on macOS and Windows runners.
- Sign the Mac app with one stable self-signed certificate. Do not notarise it. Users clear the quarantine flag once.
- Ship the Windows installer unsigned.
- Install updates from inside the app, taken from GitHub Releases and verified with the project's own update key.
- Attach the source and licence texts of the bundled GPL and LGPL programs to each release, including the MSYS2 patch.

## Alternatives considered
### Apple Developer ID with notarisation, and a paid Windows certificate
Rejected by the owner because of the yearly cost.
### Manual updates only
Rejected. Users would have to reinstall by hand, and Mac users would have to clear the quarantine flag each time.
### Private builds only
Rejected. The owner wants the app to be public.

## Consequences
### Positive
- No running cost, and a process the owner already knows.
- Folder permissions granted to the Mac app survive updates, because the certificate stays the same.
- GPUI's Windows shaders are compiled on a Windows runner, as GPUI expects.
### Negative
- First launch shows a Gatekeeper or SmartScreen warning.
- The certificate and the update key must be kept safe and backed up.
- AxoPane's Tauri updater cannot be reused as it is. The replacement is not chosen yet.
### Risks
- Mac notifications from a self-signed app are not confirmed yet.

## Evidence
- The owner asked for a free public GitHub release with a self-signed certificate, similar to AxoPane, then chose "Yes, with in-app updates".
