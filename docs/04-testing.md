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

The `coverage` job in `.github/workflows/rust.yml` runs the same tests and fails when line coverage is below `COVERAGE_FLOOR`, set in the job's `env`.
The job's summary lists the coverage of each file.

A PR that adds tests raises the floor to the new total, rounded down to a whole percent, until it reaches 90.
To see the total, run `cargo cov` and read the lines column of the `TOTAL` row.

### The region floor

The same job also fails when region coverage is below `REGION_FLOOR`.
A region is a span of code that LLVM counts on its own, such as one arm of an `if`, the right side of `&&` or the early return of a `?`.
A line counts as covered when any region on it runs, so `let x = a.ok_or(e)?;` is covered even when no test takes the error path.
Region coverage counts that return as missed.

Branch coverage would be stricter still, but cargo-llvm-cov measures it only on nightly, and the toolchain is stable.
Regions don't count the branch an `if` without an `else` takes when its condition is false, because that branch has no code.

A PR that adds tests raises the region floor as it does the line floor.
To see the total, read the regions column of the `TOTAL` row.

### The features

`cargo cov` is an alias in `.cargo/config.toml` for `cargo llvm-cov` with the features CI checks: `pulldown_cmark`, `better_syntax_highlighting`, `macros`, `embedded_image` and `regex`.
The CI job runs the same alias, so the total it reports is the one `cargo cov` reports.

The features change which files count.
A plain `cargo llvm-cov`, with the default features, leaves out `egui_commonmark_backend/src/data_url_loader.rs`, which only `embedded_image` builds, and reports a total higher than CI's.
When CI checks a new feature, add it to the alias as well.
