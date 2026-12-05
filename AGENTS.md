# Notes for agents

## Docs

The chapters in `docs/`. Read the one the task needs.

- [Features](docs/01-features.md): what the crate offers, from the Markdown it
  supports to search, images, the render hooks and the fork's own options.
- [Architecture](docs/02-architecture.md): the crates and how they depend on each
  other, the runtime parser and the macro generator, the features and the code each
  turns on, what each source file holds, and what `CommonMarkCache` keeps.
- [Rendering](docs/03-rendering.md): how the parser turns Markdown into widgets,
  the spacing model, why a table takes two passes, the viewport cache, the search
  across frames, and where the macros' layout differs.
- [Testing](docs/04-testing.md): how to measure coverage, the floor CI checks, the
  layout snapshots, and the dependency checks with cargo-deny.
- [Merging upstream](docs/05-merging-upstream.md): how to merge `upstream/master`,
  keep the fork's changes, record what a merge cost, and handle egui bumps and
  Dependabot's PRs.

The chapters have one sentence per line, so a diff shows the sentences that changed.
[rumdl](https://github.com/rvben/rumdl) checks the Markdown in `docs/` only, with the
settings in `.rumdl.toml`: `rumdl check` checks and `rumdl fmt` fixes what it can.
It reports a line with more than one sentence but doesn't split it, so split those
by hand. Install it with `cargo install --locked rumdl --version 0.3.10`, the version
pinned in CI, which runs `rumdl check`.

`docs/reviews/` isn't a chapter. It holds two prompts and the reviews made with
them: `review-prompt.md` has a fresh session review the chapters against the code
and write its findings to `docs-review-<yyyy-mm>.md`, and `findings-prompt.md` has
a session work through a findings file with the user. A finding's `Decision` and
`Status` lines track it in the findings file itself.

### The PDF

[Typst](https://typst.app) builds the chapters into one PDF. Build it only when
asked, from the repository root:

```sh
typst compile --root . docs/egui_commonmark.typ docs/egui_commonmark.pdf
```

Git ignores `docs/*.pdf`. Typst can't list a directory, so `docs/egui_commonmark.typ`
names each chapter in order, and a new chapter adds its line there. A diagram is a
Mermaid file such as `docs/diagrams/pipeline.mmd`, which a chapter draws with
`<!--raw-typst #diagram("pipeline", [Caption.]) -->` and refers to with
`<!--raw-typst #ref(<fig-pipeline>)-->`. `#diagram` also takes a `height:`, which
sets how large a tall diagram is drawn, and `wide: true`, which lets a wide one,
such as a sequence diagram, run into the side margins.

## Workflow

- The spec is in `docs/`, in the chapters before 04. When planned work doesn't
  match it, change the spec first. In a PR that does both, the spec change is its
  own commit and the implementation comes in later commits.
- Keep the existing tooling (cargo, rustfmt, clippy, unclump, rumdl,
  cargo-llvm-cov, GitHub Actions) unless the user agrees to a change.
- Don't add crates or install tools yourself. When work needs one, ask the user to
  add it and say in a sentence why.
- Issues and PRs go through `gh`. Each change has an issue. Work on a branch named
  `issue-<n>-<slug>` off `master`, and open the PR with `--reviewer ahakkar`.
  ahakkar approves and merges it.
- PRs are squash-merged. A PR that merges `upstream/master` is merged with a merge
  commit, so Git keeps track of the upstream commits it brings in.
- Don't force push and don't run `git clean`.
- Before opening a PR, run what CI runs:

  ```sh
  cargo fmt --check
  git ls-files -z '*.rs' | xargs -0 --no-run-if-empty unclump
  cargo clippy --all-targets -- -Dwarnings
  cargo lint -- -Dwarnings
  cargo test --features macros
  cargo deny check
  rumdl check
  ```

  `cargo lint` is an alias in `.cargo/config.toml` for clippy with the features CI
  checks, the same set as `cargo cov`.
- A question to the user asks something and ends in a question mark. Text that
  asks nothing isn't called a question.

## CHANGELOG entries

State what changed, not why. Leave explanations, background and how-to-use notes
to the docs, the issue and the PR. An entry can be longer when the change needs it,
but most need only a sentence or two.

## Tests

- A new test gets a doc comment line that names the issue it pins, at the end of its
  doc comment: `/// Pins #22.`, or `/// Pins #3 and #22.` for a test that pins
  several. A change that makes an existing test check its new behaviour adds its
  issue to that test's line.
- Layout snapshots: [Testing](docs/04-testing.md#layout-snapshots) says how to
  run and review them, what a snapshot holds and how to add an input.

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
