# Detect compatible BusyBox shells automatically over SSH

- **Recorded:** 2026-12-30T19:58:09Z
- **Status:** Accepted
- **Agent:** Pi
- **Session:** 01a2c7fc-c35b-7272-8fd4-e89c287dec98
- **Turn:** ?
- **Base commit:** 5aa8cba
- **Evidence paths:** `crates/engine/src/shells/remote/start.rs`, `shell/remote/busybox-start.sh`, `crates/engine/src/command_line/session/connections.rs`, `crates/engine/tests/integration/shells/remote.rs`

## Context
The Docker image and the ASUS router both run BusyBox 1.25.1 but support different shell features. The owner tried the integration on the router, reported that it worked and asked to remove the trial switch.

## Decision
When SSH command-line integration is on, try the usual tools first. If they are missing, test the capabilities of the remote shell without requiring `OMEGATERM_BUSYBOX_TRIAL`. Use the BusyBox protocol only if the probe succeeds. Keep plain SSH for unsupported devices. Do not enable this path for WSL or a switch to another user.

## Alternatives considered
### Keep the environment switch
The switch required a special launch even after the owner tested the router. The capability probe already decides whether the shell can start the integration.

## Consequences
### Positive
- A compatible router gets local fish editing through the usual SSH command.

### Negative
- The SSH start command includes the probe even on hosts that have the usual tools.

### Risks
- Other firmware builds can differ from the tested router. The existing receipt and fallback rules still apply.

## Relationship to previous decisions
Supersedes only the opt-in requirement of `2026-12-30--require-a-single-use-receipt-before-sending-more-input-to-busybox-over-ssh--4d8d072e.md`. The single-use receipt, authentication and recovery rules remain in force.

## Evidence
- The owner reported that the trial worked on the ASUS router and requested permanent activation.
- The BusyBox startup script tests for the usual tools before it tries the alternate path.
