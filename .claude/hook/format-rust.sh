#!/usr/bin/env bash
# PostToolUse hook: formats a Rust file with rustfmt after Claude Code edits it, inserts
# the blank lines unclump requires, then reports rustfmt and unclump errors back to
# Claude (exit 2).
set -euo pipefail

file=$(python3 -I -c \
    'import json, sys; print(json.load(sys.stdin).get("tool_input", {}).get("file_path", ""))')
[[ "$file" == *.rs && -f "$file" ]] || exit 0

if ! output=$(rustfmt --edition 2024 -- "$file" 2>&1); then
    echo "$output" >&2
    exit 2
fi

if ! command -v unclump > /dev/null; then
    echo "unclump isn't installed: cargo install --locked unclump --version 0.1.0" >&2
    exit 2
fi

if ! output=$(unclump --fix -- "$file" 2>&1); then
    echo "$output" >&2
    exit 2
fi
