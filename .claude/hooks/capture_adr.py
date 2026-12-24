#!/usr/bin/env python3
import datetime
import json
import os
import subprocess
import sys

LEDGER_FOLDER = "docs/adrs"
POLICY_FILE_NAME = "ADR_POLICY.md"
POLICY_PATH = f"{LEDGER_FOLDER}/{POLICY_FILE_NAME}"
LISTED_DECISIONS_LIMIT = 30
TITLE_PREFIX = "# "
PORCELAIN_STATUS_WIDTH = 3
RENAME_SEPARATOR = " -> "
PI_HOOKS_ENV_VAR = "PI_CLAUDE_HOOKS"
PI_AGENT_NAME = "pi"
CLAUDE_AGENT_NAME = "claude"
STOP_EVENT_NAME = "Stop"

INSTRUCTION = (
    "This repository maintains an append-only architectural decision ledger in "
    f"`{LEDGER_FOLDER}/`. The decisions listed below are BINDING. Before changing an "
    "area one of them governs, read the relevant ADR in full. Do NOT reverse, "
    "weaken, or contradict an accepted decision without first recording a "
    f"superseding ADR per `{POLICY_PATH}` (never edit or delete an existing "
    "ADR). If a task would conflict with a decision below, flag the conflict "
    "instead of silently diverging."
)


def run_git(folder, *arguments):
    return subprocess.run(
        ["git", "-C", folder, *arguments], capture_output=True, text=True
    )


def repository_root(working_folder):
    lookup = run_git(working_folder or os.getcwd(), "rev-parse", "--show-toplevel")
    if lookup.returncode != 0:
        return None
    return lookup.stdout.strip()


def opted_in_root(hook_input):
    root = repository_root(hook_input.get("cwd"))
    if root and os.path.isfile(os.path.join(root, POLICY_PATH)):
        return root
    return None


def changed_path(status_line):
    path = status_line[PORCELAIN_STATUS_WIDTH:]
    destination = path.split(RENAME_SEPARATOR, 1)[-1]
    return destination.strip().strip('"')


def changed_paths(root):
    status_lines = run_git(root, "status", "--porcelain").stdout.splitlines()
    return [changed_path(status_line) for status_line in status_lines]


def has_changes_outside_ledger(root):
    return any(
        not path.startswith(f"{LEDGER_FOLDER}/") for path in changed_paths(root)
    )


def running_in_pi():
    return os.environ.get(PI_HOOKS_ENV_VAR) == "1"


def current_agent_name():
    if running_in_pi():
        return PI_AGENT_NAME
    return CLAUDE_AGENT_NAME


def decision_check_request(hook_input):
    today = datetime.date.today().isoformat()
    session_id = hook_input.get("session_id", "?")
    turn_id = hook_input.get("turn_id", "?")
    return (
        f"Architectural-decision check. Read `{POLICY_PATH}` and apply it "
        "EXACTLY to the current changes -- above all the append-only rule: NEVER "
        f"modify, rename, or delete an existing ADR in `{LEDGER_FOLDER}/`; only ever "
        f"create new ones. First list `{LEDGER_FOLDER}/` and read any existing ADRs "
        "relevant to these changes, so you do not duplicate a decision and can "
        "reference by exact filename any decision you supersede. If a durable "
        "architectural decision was made this turn at high confidence, create one "
        f"new ADR file per decision in `{LEDGER_FOLDER}/` following the policy's "
        "filename and body format. If not, do nothing and stop -- do not narrate. "
        f"Agent: {current_agent_name()}. Date: {today}. Session: {session_id} Turn: {turn_id}.\n\n"
        "Check the changed files with the `git status` command."
    )


def stop_context(hook_input):
    if hook_input.get("stop_hook_active"):
        return None
    root = opted_in_root(hook_input)
    if root and has_changes_outside_ledger(root):
        return decision_check_request(hook_input)
    return None


def decision_title(decision_path):
    with open(decision_path, encoding="utf-8") as decision_file:
        for line in decision_file:
            if line.startswith(TITLE_PREFIX):
                return line.removeprefix(TITLE_PREFIX).strip()
    return os.path.basename(decision_path)


def decision_file_names(root):
    file_names = os.listdir(os.path.join(root, LEDGER_FOLDER))
    decisions = [
        file_name
        for file_name in file_names
        if file_name.endswith(".md") and file_name != POLICY_FILE_NAME
    ]
    return sorted(decisions, reverse=True)


def decision_entry(root, file_name):
    title = decision_title(os.path.join(root, LEDGER_FOLDER, file_name))
    return f"- {file_name} — {title}"


def session_start_context(hook_input):
    root = opted_in_root(hook_input)
    if not root:
        return None
    file_names = decision_file_names(root)
    if not file_names:
        return None
    entries = [
        decision_entry(root, file_name)
        for file_name in file_names[:LISTED_DECISIONS_LIMIT]
    ]
    older_count = len(file_names) - LISTED_DECISIONS_LIMIT
    if older_count > 0:
        entries.append(f"- …and {older_count} older, see `{LEDGER_FOLDER}/`")
    return INSTRUCTION + "\n\nRecorded decisions (newest first):\n" + "\n".join(entries)


CONTEXT_BUILDERS = {
    "SessionStart": session_start_context,
    "Stop": stop_context,
}


def format_hook_output(event_name, context):
    needs_block_decision = event_name == STOP_EVENT_NAME and running_in_pi()
    if needs_block_decision:
        return {"decision": "block", "reason": context}
    return {
        "hookSpecificOutput": {
            "hookEventName": event_name,
            "additionalContext": context,
        }
    }


def main():
    try:
        hook_input = json.load(sys.stdin)
        event_name = hook_input.get("hook_event_name", STOP_EVENT_NAME)
        context = CONTEXT_BUILDERS[event_name](hook_input)
        if context is None:
            return
        print(json.dumps(format_hook_output(event_name, context)))
    except Exception:
        # A failing hook must never block or error the user's turn.
        return


if __name__ == "__main__":
    main()
