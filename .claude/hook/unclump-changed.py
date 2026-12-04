#!/usr/bin/env python3
"""Inserts the blank lines unclump requires, but only where the fork changed the code.

Upstream's own code stays as it is, so merging upstream doesn't conflict over blank
lines. A violation counts when its line, or the line above it, differs from the base:
the merge base of HEAD and upstream/master unless --base names another ref. A file
that isn't tracked counts as changed throughout.

As a Claude Code PostToolUse hook it reads the edited file from the tool call on stdin.
From the command line it takes the files as arguments:

    .claude/hook/unclump-changed.py [--base REF] FILE...
"""

import json
import os
import re
import shutil
import subprocess
import sys

HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@")
VIOLATION = re.compile(r"^(.*):(\d+): missing blank line")


def git(root, *args):
    return subprocess.run(
        ["git", "-C", root, *args], capture_output=True, text=True, check=False
    )


def changed_lines(root, base, path):
    """Line numbers in the working copy that differ from base, or None for all of them."""
    if git(root, "ls-files", "--error-unmatch", "--", path).returncode != 0:
        return None

    diff = git(root, "diff", "-U0", "--no-color", "--no-ext-diff", base, "--", path)
    lines = set()

    for line in diff.stdout.splitlines():
        match = HUNK.match(line)

        if match:
            start, count = int(match[1]), int(match[2] or 1)
            lines.update(range(start, start + count))

    return lines


def fix(root, base, path):
    """Returns the number of blank lines inserted into path, relative to root."""
    changed = changed_lines(root, base, path)
    check = subprocess.run(
        ["unclump", "--", path], cwd=root, capture_output=True, text=True, check=False
    )

    if check.returncode == 2:
        sys.exit(f"unclump failed on {path}: {check.stderr.strip()}")

    targets = set()

    for line in check.stdout.splitlines():
        match = VIOLATION.match(line)

        if match:
            number = int(match[2])

            if changed is None or number in changed or number - 1 in changed:
                targets.add(number)

    if not targets:
        return 0

    full = os.path.join(root, path)

    with open(full, encoding="utf-8", newline="") as f:
        text = f.readlines()

    newline = "\r\n" if text and text[0].endswith("\r\n") else "\n"

    for number in sorted(targets, reverse=True):
        text.insert(number - 1, newline)

    with open(full, "w", encoding="utf-8", newline="") as f:
        f.writelines(text)

    return len(targets)


def main():
    args = sys.argv[1:]
    base_ref = "upstream/master"

    if args[:1] == ["--base"]:
        base_ref, args = args[1], args[2:]

    hook = not args

    if hook:
        payload = json.load(sys.stdin)
        args = [payload.get("tool_input", {}).get("file_path", "")]

    if not shutil.which("unclump"):
        sys.exit("unclump isn't installed: cargo install --locked unclump")

    for file in args:
        if not file.endswith(".rs") or not os.path.isfile(file):
            continue

        file = os.path.abspath(file)
        root = git(os.path.dirname(file), "rev-parse", "--show-toplevel").stdout.strip()

        if not root:
            continue

        base = git(root, "merge-base", "HEAD", base_ref).stdout.strip()

        if not base:
            if hook:
                return

            sys.exit(f"no merge base with {base_ref}: add the upstream remote and fetch it")

        count = fix(root, base, os.path.relpath(file, root))

        if count and not hook:
            print(f"{os.path.relpath(file)}: inserted {count} blank lines")


if __name__ == "__main__":
    main()
