# Notes for agents

## CHANGELOG entries

State what changed, not why. Leave explanations, background and how-to-use notes
to the docs, the issue and the PR. An entry can be longer when the change needs it,
but most need only a sentence or two.

## Formatting

- Blank lines: [unclump](https://crates.io/crates/unclump) requires blank lines around
  multi-line statements that end with a block and before section comments.
  `unclump --fix` inserts them and `unclump` only checks. Run it after `cargo fmt`.
  Install it with `cargo install --locked unclump --version 0.1.0`, the version pinned
  in CI.
- `.claude/hook/format-rust.sh` runs rustfmt and `unclump --fix` on a `.rs` file after
  Claude Code edits it. `.githook/pre-commit` does the same to staged `.rs` files and
  stages the result. Enable it once per clone with
  `git config core.hooksPath .githook`.
- CI runs `unclump` on every tracked `.rs` file and fails on missing blank lines.
- `.git-blame-ignore-revs` lists commits that only insert blank lines or reformat.
  Add such a commit's full hash to it after the commit is on `master`.
