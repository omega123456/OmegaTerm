"""Added by omegaTerm, so that it can continue this conversation after a restart.

It runs: omegaterm report-conversation hermes <conversation>
"""

import os
import subprocess

PROGRAM = {{program}}
PLATFORMS_IN_A_TERMINAL = ("cli", "tui")
LONGEST_TIME_IN_SECONDS = 5


def report(conversation):
    if not os.environ.get("OMEGATERM_CONVERSATIONS"):
        return
    try:
        subprocess.run(
            [PROGRAM, "report-conversation", "hermes", conversation],
            check=False,
            timeout=LONGEST_TIME_IN_SECONDS,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
    except (OSError, subprocess.SubprocessError):
        pass


def conversation_used(session_id="", platform="", **_more):
    if session_id and platform in PLATFORMS_IN_A_TERMINAL:
        report(session_id)


def conversation_left(platform="", **_more):
    if platform in PLATFORMS_IN_A_TERMINAL:
        report("")


def register(ctx):
    ctx.register_hook("on_session_reset", conversation_left)
    ctx.register_hook("pre_llm_call", conversation_used)
