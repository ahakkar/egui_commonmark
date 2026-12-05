# Architecture

This chapter says where each part of the code lives and which code each feature turns on.
How a document is laid out is in [Rendering](03-rendering.md).

## The crates

The workspace has three crates:

- `egui_commonmark` is the crate an app depends on.
  It holds `CommonMarkViewer` and the runtime parser.
- `egui_commonmark_macros` is a proc macro crate.
  It holds `commonmark!` and `commonmark_str!` and the generator behind them.
- `egui_commonmark_backend` holds the code the other two share.

`egui_commonmark` depends on the backend, and on the macros through its `macros` feature.
The macro crate depends on the backend too, and the backend depends on neither.

The backend's code runs in two places.
`egui_commonmark` calls it from the runtime parser, and the code the macros generate calls it from inside the app's crate.
The generated code names the backend by path, such as `egui_commonmark_backend::newline(ui)`.
When the app depends only on `egui_commonmark`, the macros find the backend through a hidden re-export in `egui_commonmark` and add `use egui_commonmark::egui_commonmark_backend;` to the code they generate.

## The backend's API

Code that the macros generate in another crate can call only `pub` items, so the backend's modules and most of their items are `pub`.
Each public module in the backend's `lib.rs` is `#[doc(hidden)]`, and so is the re-export of the items the generated code calls, so they don't show in the API docs.
An app shouldn't use them, and they change without notice.
The backend's own docs show only `CommonMarkCache`, `SearchOptions`, the render hook types and the re-exported `syntect`.

`egui_commonmark` re-exports what an app needs from the backend:

- `CommonMarkCache`.
- `Alert` and `AlertBundle`.
- `SearchOptions`, with the `regex` feature.
- `RenderMathFn`, `RenderCodeBlockFn` and `RenderHtmlFn`, the types of the render hooks.
- `syntect`, with the `better_syntax_highlighting` feature.
- The macros, with the `macros` feature, and the backend itself, hidden, for the code they generate.

A new re-export makes an item part of `egui_commonmark`'s API.
Re-export an item only when an app needs it, so that no implementation detail leaks into the API.

## Two ways to the same widgets

The same Markdown reaches the screen in one of two ways, as <!--raw-typst #ref(<fig-crates>)--> shows:

- The runtime parser, `CommonMarkViewerInternal` in [`egui_commonmark/src/parsers/pulldown.rs`](../egui_commonmark/src/parsers/pulldown.rs), walks pulldown-cmark's events every frame and calls the backend's elements as it goes.
- The macro generator, `CommonMarkViewerInternal` in [`egui_commonmark_macros/src/generator.rs`](../egui_commonmark_macros/src/generator.rs), walks the same events at compile time and emits the calls to the backend's elements as code, which the app's crate compiles.

<!--raw-typst #diagram("crates", [The crates, and the two ways from Markdown to the backend's elements.]) -->

<!--typst-begin-exclude-->
The diagram is [`diagrams/crates.mmd`](diagrams/crates.mmd).
<!--typst-end-exclude-->

Both take their parser options, the grouping of a list item's, a block quote's and a table's events, and the detection of alerts from the backend's `pulldown.rs`.
Each keeps its own state on top of that.
Each has its own `Newline`, which sets the gaps between blocks, and its own `List`, which tracks the levels of nested lists.

The two have drifted apart.
The fork's layout fixes changed only the runtime parser, and the macros take none of the viewer's options.
[#12](https://github.com/ahakkar/egui_commonmark/issues/12) brings the macros up to the parser's layout.
Until then, a change to one of the two may need to be made in the other by hand.

## Features

### egui_commonmark

| Feature | Default | What it turns on |
| --- | --- | --- |
| `load-images` | yes | `egui_extras`'s `image` and `file` loaders, which load images from files on disk. The crate has no code of its own behind it. |
| `pulldown_cmark` | yes | Nothing: it is a no-op. |
| `regex` | yes | The backend's `regex` feature, and the viewer's search options and methods. |
| `better_syntax_highlighting` | no | The backend's `better_syntax_highlighting` feature, the viewer's `syntax_theme_light` and `syntax_theme_dark`, and the re-export of `syntect`. |
| `svg` | no | `egui_extras`'s `svg` loader. |
| `fetch` | no | `egui_extras`'s `http` loader, which loads images from URLs. |
| `embedded_image` | no | The backend's `embedded_image` feature. |
| `macros` | no | The dependency on `egui_commonmark_macros`, the re-export of its macros, and the hidden re-export of the backend. |
| `nightly` | no | `macros`, and the macro crate's `nightly` feature. |
| `dump-macro` | no | The macro crate's `dump-macro` feature. |

The image loaders are installed by the backend's `prepare_show`, which calls `egui_extras::install_image_loaders` the first time a document is shown.
`egui_extras` installs the loaders its features turn on.

### egui_commonmark_backend

An app doesn't set these: `egui_commonmark`'s features of the same name turn them on.

| Feature | What it turns on |
| --- | --- |
| `regex` | The `fancy-regex` and `bitflags` dependencies, `SearchOptions`, `SearchCache`, the search methods of `CommonMarkCache`, and the highlighting of matches in `search.rs`. |
| `better_syntax_highlighting` | The `syntect` dependency, the syntaxes and themes in `CommonMarkCache`, and the highlighting of `CodeBlock` with them. Without it, `CodeBlock` uses its own simple highlighting. |
| `embedded_image` | The `data-url` dependency and `data_url_loader.rs`, whose loader `prepare_show` installs. |

### egui_commonmark_macros

| Feature | What it turns on |
| --- | --- |
| `nightly` | `commonmark_str!` tells the compiler to track the Markdown file, so that a change to it rebuilds the crate. It needs a nightly compiler. |
| `dump-macro` | Prints the code each macro generates while it compiles, for debugging. |

`egui_commonmark` and the macro crate also have an optional `document-features` dependency, which lists the features in the API docs that docs.rs builds.

## Source files

### egui_commonmark

- [`src/lib.rs`](../egui_commonmark/src/lib.rs): `CommonMarkViewer` and its options, `CommonMarkScrollOptions`, the re-exports, and the `List` the runtime parser keeps its list levels in.
- [`src/parsers/mod.rs`](../egui_commonmark/src/parsers/mod.rs): declares the `pulldown` module.
- [`src/parsers/pulldown.rs`](../egui_commonmark/src/parsers/pulldown.rs): the runtime parser, which draws a document from pulldown-cmark's events, with the viewport cache, scrolling, and the search's highlights and positions.
- [`src/parsers/pulldown/tests.rs`](../egui_commonmark/src/parsers/pulldown/tests.rs) and `src/parsers/pulldown/tests/`: the viewer's tests.

### egui_commonmark_backend

- [`src/lib.rs`](../egui_commonmark_backend/src/lib.rs): the modules, the re-exports, and the types of the render hooks.
- [`src/misc.rs`](../egui_commonmark_backend/src/misc.rs): `CommonMarkOptions`, the inline text `Style`, `Link`, `Image`, `CodeBlock` with its highlighting, `CommonMarkCache` with the search's methods, `SearchOptions`, and `prepare_show`.
- [`src/elements.rs`](../egui_commonmark_backend/src/elements.rs): the elements both ways draw with, such as rules, line breaks, bullets and numbers, footnotes, task list checkboxes, block quotes, code blocks with their copy button, and labels with search highlights.
- [`src/alerts.rs`](../egui_commonmark_backend/src/alerts.rs): `Alert`, `AlertBundle`, and how an alert is drawn.
- [`src/search.rs`](../egui_commonmark_backend/src/search.rs): how the search's matches are found in a run of text and painted into its layout.
- [`src/pulldown.rs`](../egui_commonmark_backend/src/pulldown.rs): the parser options and event helpers both ways share, and `ViewerCache` and `SearchCache`, the state the cache keeps for each viewer.
- [`src/data_url_loader.rs`](../egui_commonmark_backend/src/data_url_loader.rs): the egui bytes loader for `data:` URLs, with the `embedded_image` feature.

### egui_commonmark_macros

- [`src/lib.rs`](../egui_commonmark_macros/src/lib.rs): `commonmark!` and `commonmark_str!`, their arguments, and how the generated code finds the backend.
- [`src/generator.rs`](../egui_commonmark_macros/src/generator.rs): the generator, which turns pulldown-cmark's events into the code that draws a document.
- [`tests/`](../egui_commonmark_macros/tests): the macros' tests, with code that must compile in `pass/` and code that must fail in `fail/`.

## CommonMarkCache

The app keeps one `CommonMarkCache` and passes it to every viewer and macro call, each frame.
It keeps:

- The syntaxes and themes for code blocks, with `better_syntax_highlighting`.
- The link hooks, each with whether its link was clicked.
  `prepare_show` clears the clicks at the start of each show.
- Whether the image loaders are installed.
- A `ViewerCache` for each viewer, keyed by its `egui::Id`.

A `ViewerCache` keeps what one document needs from one frame to the next:

- The width it was drawn at and its height, which tell the viewport cache when to draw the whole document again.
- The block boundaries the viewport cache restarts drawing at, and where each heading is.
- A heading to scroll to, and a scroll delta to apply on the next frame.
- The search's state in a `SearchCache`, with `regex`: the query, the options, the matches, the active match, and where the matches and the view are.

`clear_viewer` and `clear_viewers` drop the `ViewerCache`s, and the next frame builds them again.

## Tests

- The viewer's tests are in `egui_commonmark/src/parsers/pulldown/tests/`, among them the layout snapshots.
- The backend's search tests are in `tests.rs` in `egui_commonmark_backend/src/misc/` and `egui_commonmark_backend/src/pulldown/`, and in a `tests` module at the end of `search.rs`.
- The macros' tests are in `egui_commonmark_macros/tests/`, which a test at the end of the macro crate's `lib.rs` runs with `trybuild`.
- The examples in the API docs run as doc tests.

[Testing](04-testing.md) says how to run them and what each kind checks.
