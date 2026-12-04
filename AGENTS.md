# Notes for agents

## CHANGELOG entries

State what changed, not why. Leave explanations, background and how-to-use notes
to the docs, the issue and the PR. An entry can be longer when the change needs it,
but most need only a sentence or two.

## Blank lines

`.claude/hook/unclump-changed.py` runs after each edit to a `.rs` file and inserts the
blank lines [unclump](https://crates.io/crates/unclump) requires, but only in code the
fork changed since the merge base with `upstream/master`, so upstream's code stays as
it is. Run it by hand with `.claude/hook/unclump-changed.py [--base REF] FILE...`.
