# Notes for agents

## Docs

The chapters in `docs/`. Read the one the task needs.

- [Testing](docs/04-testing.md): how to measure coverage, and the floor CI checks.
- [Merging upstream](docs/05-merging-upstream.md): how to merge `upstream/master`
  and keep the fork's changes.

The chapters have one sentence per line, so a diff shows the sentences that changed.
[rumdl](https://github.com/rvben/rumdl) checks the Markdown in `docs/` only, with the
settings in `.rumdl.toml`: `rumdl check` checks and `rumdl fmt` fixes what it can.
It reports a line with more than one sentence but doesn't split it, so split those
by hand. Install it with `cargo install --locked rumdl --version 0.3.10`, the version
pinned in CI, which runs `rumdl check`.

## CHANGELOG entries

State what changed, not why. Leave explanations, background and how-to-use notes
to the docs, the issue and the PR. An entry can be longer when the change needs it,
but most need only a sentence or two.

## Tests

- A new test gets a doc comment line that names the issue it pins, at the end of its
  doc comment: `/// Pins #22.`, or `/// Pins #3 and #22.` for a test that pins
  several. A change that makes an existing test check its new behaviour adds its
  issue to that test's line.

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
