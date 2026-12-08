# Testing

## Coverage

`cargo cov` measures line coverage with [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov).
Install it once with `cargo install cargo-llvm-cov`, and the LLVM tools with `rustup component add llvm-tools-preview`.

```sh
cargo cov --html
cargo cov --lcov --output-path lcov.info
```

The first writes an HTML report to `target/llvm-cov/html/index.html`, which marks the lines no test runs.
The second writes lcov for an editor to show, and Git ignores `lcov.info`.

### The floor

The `coverage` job in `.github/workflows/rust.yml` runs the same tests and fails when line coverage is below `COVERAGE_FLOOR` or region coverage is below `REGION_FLOOR`, both set in the job's `env`.
A region is a span of code that LLVM counts on its own, such as the early return of a `?`, so region coverage misses an error path that line coverage counts as covered.
The job's summary lists the coverage of each file.

A PR that adds tests raises each floor to the new total, rounded down to a whole percent, until it reaches 90.
`cargo cov` reports the totals in the lines and regions columns of the `TOTAL` row.

### The features

`cargo cov` is an alias in `.cargo/config.toml` for `cargo llvm-cov` with the features CI checks: `pulldown_cmark`, `better_syntax_highlighting`, `macros`, `embedded_image` and `regex`.
The CI job runs the same alias, so the total it reports is the one `cargo cov` reports.

The features change which files count.
A plain `cargo llvm-cov`, with the default features, leaves out `egui_commonmark_backend/src/data_url_loader.rs`, which only `embedded_image` builds, and reports a total higher than CI's.
When CI checks a new feature, add it to the alias as well.

## Layout snapshots

`snapshots.rs` in `egui_commonmark/src/parsers/pulldown/tests/` renders Markdown files with the default viewer and compares the layout with a snapshot, using [insta](https://insta.rs).
The fork's other layout tests check single gaps and rects, so a change that no test checks shows up here, whether it comes from a fix or from an upstream merge.

### What a snapshot holds

A snapshot is a text table with one line per piece of text, in the order it was painted:

```text
      x       y       w      h  text
    0.0     0.0   435.9   15.0  "Pins #7: the copy icon is painted, and tight list items have no gap by default."
    0.0     0.0     0.0   30.0  "\n"
```

The columns are the text's rect in points, rounded to 0.1.
The viewer draws each line break as a label of its own, so `"\n"` rows are part of the layout too.
Only text is in the table: bullets, borders, fills and the copy icon of a code block don't have a row.
No image loaders are installed, so images render as placeholders.

egui's default fonts are bundled with the crate, so a snapshot is the same on every machine and with or without `better_syntax_highlighting`.

The snapshots are in `tests/snapshots/`, named after the test and the input, such as `examples@lists.md.snap` and `fixtures@issue-08-block-quotes.md.snap`.

### Inputs

- `examples`: each `.md` file in `egui_commonmark/examples/markdown/`.
- `fixtures`: each `.md` file in `tests/layout/`, one per fork issue, named after the issue, such as `issue-08-block-quotes.md`.

A new `.md` file in either directory gets a snapshot with no new code.
A fixture has a paragraph, first or last, that names the issue it pins and what it shows, such as `Pins #8: block quotes and alerts are spaced like paragraphs.`, so `grep -rn '#8\b'` finds it.
A new fixture also adds its issue to the `Pins` line of the `fixtures` test.

### Option tests

`options.rs` in the same directory checks the viewer's options.
An option that moves text renders a fixture in `tests/options/`, named after the option, such as `indentation_spaces.md`, with the option set.
The test checks that the layout differs from the default viewer's and compares it with a snapshot named after the fixture, such as `options@indentation_spaces.md.snap`.
A new option adds its fixture and a test that names it.

An option that moves no text, such as a colour, has a test that reads the colours of the painted text or checks the value the builder set.

The image fixtures use URIs such as `sized://1000x100`, which a loader in `options.rs` serves as a blank image of that size, so that an image has a size without a decoder or a file.

### Alert tests

`alerts.rs` in the same directory checks the alerts.
It renders a custom `AlertBundle` and an empty one, checks that `into_alerts` returns the alerts a bundle was built from, and renders an alert with `commonmark!`, which draws it with `alert_ui`.
The macro test runs only with the `macros` feature.

### Input tests

`input.rs` in the same directory sends clicks, key presses and mouse wheel events to the viewer.
It checks the link hooks, `scroll_to_heading`, `handle_keyboard_scrolling`, `apply_pending_scroll_delta`, `clear_viewer` and `clear_viewers`.

`run` in `rects.rs` runs one frame for each item of a list of events, sends that item's events in it, and returns the shapes of each frame.
The frames share the `CommonMarkCache` and egui's state, so a press in one frame and a release in the next make a click, and a key pressed in one frame scrolls the frames after it:

```rust
let [press, release] = click(pos, PointerButton::Primary);
let frames = run(setup, vec![Vec::new(), press, release, Vec::new()], show);
```

The first frame sends no events, because egui finds the widget under the pointer from the frame before.
A scrolling test runs the two frames egui takes to paint a scroll, as [Rendering](03-rendering.md#the-first-frame) says, before it reads the offset.
The scrolling tests turn the scroll animation off and read the offset from how far a piece of text moved from where an unscrolled render paints it.

### Running and reviewing

Install [cargo-insta](https://crates.io/crates/cargo-insta) with `cargo install --locked cargo-insta --version 1.49.0`.

```sh
cargo insta test --features macros
cargo insta review
```

The first runs the tests and saves each snapshot that changed, or that is new, as a `.snap.new` file next to it.
The second shows each change as a diff and asks whether to accept it.
An accepted snapshot replaces the old one, and the PR shows its diff.

`cargo test --features macros` runs the same tests and fails on a changed snapshot, but saves the new one only outside CI.
Git ignores the `.snap.new` files.

Accept a change only when the layout should change.
When it shouldn't, the diff shows which text moved and by how much.

## Search tests

The search tests build only with the `regex` feature, which `egui_commonmark` enables by default, so `cargo test --features macros` runs them.

The backend's search has unit tests that run without a viewer.
`tests.rs` in `egui_commonmark_backend/src/misc/` checks the regex built from the query and its `SearchOptions`, and the source ranges `update_search_matches` finds in plain text, across inline formatting, and in block quotes and alerts.
`tests.rs` in `egui_commonmark_backend/src/pulldown/` checks how `SearchCache` moves between matches and converts between byte offsets and virtual y.
Each is a child module of the file it tests, so it can call private functions such as `build_search_regex`.
The tests in the backend's `search.rs` check how a match is highlighted in a run of text.

`search.rs` in `egui_commonmark/src/parsers/pulldown/tests/` renders a search with the viewer and reads the painted galleys, because the layout snapshots hold only text rects.
It checks the background of each match and of the active match in a paragraph, a link, a code block and an alert title, the theme's default colours, and the stroke around an image whose alt text has a match.

The scrolling tests are in the same `search.rs`.
They use `run` from `rects.rs` to show a search with `show_with_id` in a scroll area and with `show_scrollable`, with and without the viewport cache, and to send keys that scroll.
They check that `go_to_match` scrolls the active match to the middle of the viewport, also when the match is below the part the viewport cache has rendered.
They check that `sync_active_match` and `sync_scrollable_active_match` keep the active match when the query changes and move it to the viewport when the user scrolls it out of view.
They also check how many times the viewer asks again to scroll to an active match it doesn't find before it drops the request.

## Dependency checks

[cargo-deny](https://github.com/EmbarkStudios/cargo-deny) checks the dependency graph with the settings in `deny.toml`.
Install it with `cargo install --locked cargo-deny --version 0.22.3`, the version CI pins.

```sh
cargo deny check
```

It checks the graph with the features CI checks, and `cargo deny check bans` runs one check alone:

| Check | Fails when | Runs in CI |
| --- | --- | --- |
| `advisories` | A crate in `Cargo.lock` has a RustSec advisory or is yanked. | `advisories.yml`, on a change to `Cargo.lock`, a `Cargo.toml` or `deny.toml`, and every Monday |
| `bans` | The graph has two versions of `fancy-regex`. Other duplicates only warn. | The `deny` job in `rust.yml`, on every PR |
| `licenses` | A crate's license isn't in the `allow` list. | The `deny` job |
| `sources` | A crate doesn't come from crates.io. | The `deny` job |

When an advisory fails, update the crate with `cargo update -p <crate>` if a fixed version exists.
Otherwise open an issue, and add the advisory's ID to `ignore` in `[advisories]` with a comment that links the issue.

## The Rust version

`rust-version` in `Cargo.toml` is the oldest Rust the crates build with.
It follows egui's `rust-version`, so it goes up when an egui bump raises egui's.
`rust-toolchain` pins the Rust that CI and local builds use, which can be newer.

The `msrv` job in `.github/workflows/rust.yml` reads `rust-version` with `cargo metadata`, installs that version and runs `cargo msrv`.
`msrv` is an alias in `.cargo/config.toml` for `cargo check` of the libraries with the features CI checks.
It leaves out the tests, the examples and the dev-dependencies, because users of the crates don't build them.
The job fails when the libraries use a feature or an API from a newer Rust than `rust-version`.

To run the check locally, give `cargo` the version in `rust-version`, here 1.95:

```sh
cargo +1.95 msrv
```

## CodeQL

`.github/workflows/codeql.yml` runs [CodeQL](https://codeql.github.com) with its default queries on the Rust code and on the GitHub Actions workflows, and GitHub shows the alerts under the repository's code scanning.
The workflow replaces CodeQL's default setup, which is turned off in the repository settings, because GitHub doesn't take an analysis from a workflow while default setup is on.

| Analysis | Runs on a PR that changes | Also runs |
| --- | --- | --- |
| Rust | A `.rs` file, a `Cargo.toml`, `Cargo.lock` or `codeql.yml` | On every push to `master`, every Monday and when run by hand |
| Actions | A file in `.github/workflows/` | The same |

The `changes` job lists the files a PR changes and picks the analyses to run.
A PR that changes neither, such as one that changes only the docs, runs none.
CodeQL isn't a required check, so a PR that skips an analysis can still be merged.
If it becomes one, a skipped analysis needs a job that reports success in its place, because a PR waits for a required check that never runs.
