# Features

This chapter says what the crate offers.
The API docs and the examples have the details: `cargo doc --open -p egui_commonmark --features macros` builds the API docs, and [`egui_commonmark/examples/`](../egui_commonmark/examples) holds the examples, with an overview in their [README](../egui_commonmark/examples/README.md).

## What the crate is

`egui_commonmark` is an [egui](https://github.com/emilk/egui) widget that renders [CommonMark](https://commonmark.org/) Markdown.
`CommonMarkViewer` parses the Markdown with [pulldown-cmark](https://crates.io/crates/pulldown-cmark) while it draws, every frame.
With the `macros` feature, `commonmark!` and `commonmark_str!` parse it at compile time instead and expand to the egui calls that draw it.

This repository is a fork of [`lampsitter/egui_commonmark`](https://github.com/lampsitter/egui_commonmark), maintained with agents.
It adds options and layout fixes of its own and merges upstream's changes in, as [Merging upstream](05-merging-upstream.md) says.

The workspace has three crates:

- `egui_commonmark`, the crate an app depends on.
- `egui_commonmark_backend`, the code that the viewer and the code the macros generate share.
- `egui_commonmark_macros`, the macros, which the app uses through `egui_commonmark`'s `macros` feature.

## Supported Markdown

The viewer renders CommonMark and these extensions:

- Tables.
- Strikethrough.
- Task lists, with checkboxes that the user can toggle when the document is shown with `show_mut`.
- Footnotes.
- Definition lists.
- Heading IDs, written `# Heading {#id}`, when `enable_scroll_to_heading` is on.
- Math, `$inline$` and `$$display$$`, when a math hook is set with `render_math_fn`.

Without the option or the hook, the parser doesn't recognise heading IDs or math, and the text shows as written.
Superscript and subscript aren't supported.

Code blocks get basic syntax highlighting.
The `better_syntax_highlighting` feature highlights them with [syntect](https://crates.io/crates/syntect) instead, with the themes set by `syntax_theme_light` and `syntax_theme_dark`.
`CommonMarkCache` can load more syntaxes and themes, with `add_syntax_from_folder`, `add_syntax_from_str`, `add_syntax_themes_from_folder` and `add_syntax_theme_from_bytes`.
Each code block has a button that copies its text.

## Alerts

A block quote whose first line is an alert marker, such as `> [!NOTE]`, is drawn as an alert: a quote with an accent colour, an icon and a title.
By default the viewer knows GitHub's five alerts: `NOTE`, `TIP`, `IMPORTANT`, `WARNING` and `CAUTION`.

`CommonMarkViewer::alerts` takes an `AlertBundle`, which sets the alerts the viewer knows.
`AlertBundle::from_alerts` builds one from `Alert` values, each with a marker, the title it shows, an icon and an accent colour.
That way an app adds its own alerts or translates the titles, and `AlertBundle::empty` turns alerts off.

## Search

The viewer can find text in a document and highlight the matches, like find-in-page in a browser.
The `regex` feature, on by default, enables it.

The app builds the search bar, and `CommonMarkCache` keeps the search's state for each viewer, keyed by its `egui::Id`:

| Method | What it does |
| --- | --- |
| `search_query_mut` | Gives the query to the app's text field. |
| `search_options_mut` | Gives the `SearchOptions` to the app's toggles. |
| `update_search_matches` | Finds the matches in the document's text, after the query or the options change. |
| `search_ranges`, `active_match` | The matches, and the active one. |
| `search_regex_error` | The error of a regex that doesn't compile. |
| `go_to_match` | Moves to the previous or the next match, wrapping around, and scrolls it into view. |
| `sync_active_match` | After `show_with_id`, makes the match nearest the view active when the user scrolls. |
| `sync_scrollable_active_match` | The same, after `show_scrollable`. |

| `SearchOptions` flag | With it | Without it |
| --- | --- | --- |
| `CASE_SENSITIVE` | Matches case. | Ignores case. |
| `WHOLE_WORD` | Matches whole words only. | Matches inside words too. |
| `REGEX` | Reads the query as a regular expression. | Reads the query as literal text. |

The search matches only the text the viewer draws, so a link's destination or a heading's `{#id}` doesn't match.
A match can cross a change of style within a paragraph.
`search_match_color` and `search_active_match_color` set the background of the matches and of the active one, and by default come from the egui theme.
A new search starts from the match nearest the top of the view with `show_with_id` or `show_scrollable`, and from the top of the document with `show`.

The [`search`](../egui_commonmark/examples/search.rs) example has a complete search bar.

## Images

The viewer installs egui's image loaders the first time it shows a document.

| Images | Feature |
| --- | --- |
| Files on disk | `load-images`, on by default |
| `http://` and `https://` URLs | `fetch` |
| Data URLs, such as `data:image/png;base64,...` | `embedded_image`, not on WASM |
| SVG | `svg` |

The app enables the raster formats it needs, such as PNG and JPEG, in its own dependency on the [image](https://crates.io/crates/image) crate.
A path without a scheme gets `file://` in front of it, `default_implicit_uri_scheme` sets another prefix, and `explicit_image_uri_scheme` turns the prefix off.
`max_image_width` scales down wider images, and `show_alt_text_on_hover`, on by default, shows the alt text under the pointer.

## Render hooks

A hook hands content to the app, which draws it.

| Hook | Gets | Without the hook |
| --- | --- | --- |
| `render_math_fn` | The TeX of each math span, and whether it is inline. | Math isn't parsed. |
| `render_codeblock_fn` | Each code block in a given language, such as `mermaid`. | The block is drawn as code. |
| `render_html_fn` | Each HTML block. Inline HTML is always drawn as text. | The block is drawn as text. |

## Showing a document

`CommonMarkViewer` is a builder: the app sets options on it and calls one of these to show the document.

- `show` draws the document in the current `Ui`.
- `show_with_id` does the same and keeps track of where the document is in the view, for the search.
- `show_scrollable` draws the document in a scroll area.
  `CommonMarkScrollOptions` sets the scroll area's options, and `viewport_cache` draws only the part that is in view, for large documents.
- `show_mut` takes the Markdown as `&mut String` and writes a task list checkbox the user toggles back into it.

The macros draw a document fixed at compile time, from a string with `commonmark!` or from a file with `commonmark_str!`.
[Rendering](03-rendering.md#the-macros) says what they lack.

A link hook catches a click on a link to a given destination, so the app can handle it, for example to open another page of a book, instead of opening the link.
`CommonMarkCache::add_link_hook` adds one and `get_link_hook` says whether its link was clicked when the document was last shown.
The [`link_hooks`](../egui_commonmark/examples/link_hooks.rs) example shows how.

With `enable_scroll_to_heading`, a link to `#id` scrolls to the heading with that ID.
`CommonMarkCache::scroll_to_heading` scrolls to a heading from outside the document, such as from a table of contents the app draws.

## The fork's options

The fork adds these options to `CommonMarkViewer`:

| Option | Default | What it does |
| --- | --- | --- |
| `list_item_spacing` | `0.0` | The gap between a tight list's items, in rows of body text. `0.25` is GitHub's gap. |
| `table_header_fill_light`, `table_header_fill_dark` | No fill | Fills a table's header row in light and dark mode. |
| `table_striped` | On | Stripes a table's body rows. |
| `table_header_strong` | Off | Draws a table's header cells strong. |
| `strong_font_family` | None | Draws strong text and headings 1 to 4 in a font family the app registers, since egui has no bold. |

The CHANGELOG's Unreleased section lists the fork's layout changes to lists, block quotes, tables and inline code.
