# Merging upstream

This fork's changes stay in the fork: upstream doesn't accept them.
Each merge of upstream's `master` has to keep them.
This chapter says how to merge and what to watch for.

## Remotes and branch

`origin` is this fork, `ahakkar/egui_commonmark`.
`upstream` is `lampsitter/egui_commonmark`.
A clone that lacks `upstream` adds it once:

```sh
git remote add upstream https://github.com/lampsitter/egui_commonmark.git
```

The merge goes on a branch of its own and through a PR, like any other change:

```sh
git fetch upstream
git switch master
git pull
git switch -c merge-upstream
git merge upstream/master
```

Name the branch after what it brings in when that is a release, for example `merge-upstream-0.28`.

Merge the PR with a merge commit, not a squash merge like the fork's other PRs.
A squash merge leaves out upstream's commits from `master`'s history, so the next merge of `upstream/master` conflicts again on every change already merged.

## The fork's changes

- The CHANGELOG lists every change users of the crate see.
  An entry is a fork change when it links an issue in this repo:

  ```sh
  grep -n 'ahakkar/egui_commonmark' CHANGELOG.md
  ```

- Each of the fork's tests names the issue it pins in its doc comment (`/// Pins #22.`).
  This finds the tests behind an entry:

  ```sh
  grep -rnE 'Pins .*#22\b' --include='*.rs' .
  ```

## Fork changes without a CHANGELOG entry

These change no behaviour, so the CHANGELOG doesn't list them, but they conflict in a merge.

- #18 moved the tests out of `egui_commonmark/src/parsers/pulldown.rs` into `egui_commonmark/src/parsers/pulldown/tests/`.
  Upstream's `perf_tests` module at the end of `pulldown.rs` is now `pulldown/tests/perf.rs`.
  When upstream changes that module, the merge conflicts on it or puts it back in `pulldown.rs`.
  Apply the change to `perf.rs` by hand and keep the module out of `pulldown.rs`.

- #27 and PR #26 inserted the blank lines `unclump` requires all through upstream's code.
  Where upstream changes lines next to one, take upstream's change, then run `cargo fmt` and `unclump --fix` again:

  ```sh
  cargo fmt
  git ls-files -z '*.rs' | xargs -0 --no-run-if-empty unclump --fix
  ```

  The blank line commits are in `.git-blame-ignore-revs`.

- #91 replaced the body of `ARCHITECTURE.md` with a link to [Architecture](02-architecture.md).
  When upstream changes `ARCHITECTURE.md`, the merge conflicts on it.
  Keep the link, and add what upstream's change says to the chapter.

## egui versions

egui bumps come from upstream merges.
The fork bumps egui itself only when upstream lags behind an egui release the fork needs.

Dependabot (`.github/dependabot.yml`) waits 30 days after an egui release before it opens a PR for `egui`, `egui_extras` and `eframe`, in one group.
If an upstream merge brings the bump in by then, no PR appears.
The wait is the cooldown all crates get, described in [Dependabot's PRs](#dependabots-prs).
When the bot's egui PR conflicts with an upstream merge that is still open, close the bot's PR and finish the merge.

## Dependabot's PRs

Dependabot opens PRs every Monday for the `cargo` dependencies and the GitHub Actions.
`.github/CODEOWNERS` requests a review on each.
A PR whose CI passes is squash-merged like any other.
A major bump that needs code changes gets an issue, and the change goes on that issue's branch.

Dependabot proposes a crate version 30 days after it's published, and a GitHub Action release after 7 days.
A bad or compromised release can be yanked in that time.
One cooldown covers all crates, because one entry in `dependabot.yml` can't give egui and the other crates different days.
Security updates for an advisory don't wait.

Dependabot bumps only the direct dependencies.
`rust-toolchain` is bumped by hand, since it matches `rust-version`.

## The macros

Until #12 is done, the `commonmark!` and `commonmark_str!` macros (`egui_commonmark_macros/src/generator.rs`) lag behind the runtime parser (`egui_commonmark/src/parsers/pulldown.rs`): the fork's layout fixes changed only the runtime parser.
Upstream keeps the two in step, so an upstream change to one of them may need to be ported to the other by hand, against the fork's version of it.

## After the merge

Run what CI runs:

```sh
cargo fmt --check
git ls-files -z '*.rs' | xargs -0 --no-run-if-empty unclump
cargo clippy --all-targets -- -Dwarnings
cargo lint -- -Dwarnings
cargo test --features macros
cargo deny check
rumdl check
```

A failing fork test means upstream changed something the fork pins.
Keep the fork's behaviour unless the issue the test pins says otherwise, and say in the PR which tests failed and how they were fixed.

## The CHANGELOG

Upstream's entries and the fork's stay side by side in `CHANGELOG.md`.
Upstream collects its entries under `## Unreleased` and renames that section to the version when it releases, so both merges below conflict at the top of the file.

- The fork doesn't publish releases.
  Its entries stay in `## Unreleased`, at the top of the file, above upstream's newest version.
- Upstream's Unreleased entries go into the fork's `## Unreleased`, under the same headings (Added, Changed, Fixed).
  Their links tell them apart.
- When upstream releases a version, its section goes right below `## Unreleased`, as upstream wrote it.
  Remove from `## Unreleased` the upstream entries that the release's section now lists, and leave the fork's.
- A fork entry stays when upstream changes the same code, unless upstream's change makes it wrong.
  Then fix the entry, or remove it if upstream now does the same.

## Recording the merge's cost

#47 asks whether the fork should stop merging upstream, and the answer depends on what the merges cost.
After each upstream merge, comment on #47 with:

- how long the merge took,
- which files conflicted, and whether the conflicts were in code the fork changed,
- which of upstream's changes the fork needs, such as an egui bump, and which it doesn't.

Then check the signs #47 lists, and say in the comment whether any of them holds.
