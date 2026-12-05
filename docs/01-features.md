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
The `regex` feature, on by default, enables it, and without the feature the search API isn't there.

The app builds the search bar: a text field for the query, toggles for the options and buttons for the previous and next match.
`CommonMarkCache` keeps the search state for each viewer, keyed by the viewer's `egui::Id`:

- The query, which `search_query_mut` gives to the text field.
- The options, which `search_options_mut` gives to the toggles.
- The ranges of the matches, from `search_ranges`, and the active match, from `active_match`.
- The error of a regex that doesn't compile, from `search_regex_error`.

After the query or the options change, the app calls `update_search_matches` with the document's text.
`go_to_match` moves to the previous or the next match and scrolls it into view.
`sync_active_match` and `sync_scrollable_active_match` make the match nearest the view the active one after the user scrolls.

`SearchOptions` has three flags:

- `CASE_SENSITIVE` matches case; without it, the search ignores case.
- `WHOLE_WORD` matches whole words only.
- `REGEX` reads the query as a regular expression; without it, the query is literal text.

The search looks only at the text the viewer draws, not at the Markdown syntax around it, so a link's destination or a heading's `{#id}` doesn't match.
It highlights matches in body text, headings, link text, inline code, code blocks, alert titles and image alt text.
A match can run across a change of style, such as from inline code to plain text, within the same paragraph.
Every match gets a background colour, and the active one gets another.
`search_match_color` and `search_active_match_color` set the two colours, which by default come from the egui theme.

A new search starts from the match nearest the top of the view when the document is shown with `show_with_id` or `show_scrollable`.
With `show`, it starts from the top of the document.

The [`search`](../egui_commonmark/examples/search.rs) example has a complete search bar.

## Images

The viewer loads images through egui's image loaders, which it installs the first time it shows a document.

- Files on disk load by default, through the `load-images` feature.
- URLs, `http://` and `https://`, load with the `fetch` feature.
- Data URLs, such as `data:image/png;base64,...`, load with the `embedded_image` feature, which doesn't work on WASM.
- SVG images load with the `svg` feature.

Raster formats such as PNG and JPEG are decoded by the [image](https://crates.io/crates/image) crate, and the app enables the formats it needs in its own dependency on `image`.

An image path without a scheme, such as `images/logo.png`, gets `file://` in front of it.
`default_implicit_uri_scheme` sets another prefix, such as a base URL, and `explicit_image_uri_scheme` turns the prefix off so that every path is used as written.
`max_image_width` scales down wider images, and `show_alt_text_on_hover` shows an image's alt text when the pointer is over it, which it does by default.

## Render hooks

Three hooks hand content to the app to draw:

- `render_math_fn` gets the TeX of each math span and whether it is inline.
- `render_codeblock_fn` gets the text of each code block of a given language, such as `mermaid`.
- `render_html_fn` gets each HTML block.

The crate doesn't render math, diagrams or HTML itself: the app draws what the hook gets, for example as an image from a library of its choice.
Without a hook, math isn't parsed, a code block is drawn as code, and HTML is drawn as text.
Inline HTML is always drawn as text.

## Showing a document

`CommonMarkViewer` is a builder: the app sets options on it and calls one of these to show the document.

- `show` draws the document in the current `Ui`.
- `show_with_id` does the same and keeps track of where the document is in the view, so that a new search starts from what is on screen.
- `show_scrollable` draws the document in a scroll area.
  `CommonMarkScrollOptions` sets the scroll area's options, and `viewport_cache` draws only the part that is in view, for large documents.
- `show_mut` takes the Markdown as `&mut String` and writes a task list checkbox the user toggles back into it.

The macros draw a document fixed at compile time, from a string with `commonmark!` or from a file with `commonmark_str!`.
They take none of the viewer's options and have no search and no render hooks.

A link hook catches a click on a link to a given destination, so the app can handle it, for example to open another page of a book, instead of opening the link.
`CommonMarkCache::add_link_hook` adds one and `get_link_hook` says whether its link was clicked when the document was last shown.
The [`link_hooks`](../egui_commonmark/examples/link_hooks.rs) example shows how.

With `enable_scroll_to_heading`, a link to `#id` scrolls to the heading with that ID.
`CommonMarkCache::scroll_to_heading` scrolls to a heading from outside the document, such as from a table of contents the app draws.

## The fork's options

The fork adds these options to `CommonMarkViewer`.
They work in the viewer only, not in the macros.

- `list_item_spacing` sets the gap between the items of a tight list, as a fraction of a row of body text.
  It is `0.0` by default, and `0.25` gives GitHub's gap.
- `table_header_fill_light` and `table_header_fill_dark` fill a table's header row in light and dark mode.
  By default the header row has no fill.
- `table_striped` turns the stripes on a table's body rows off and on, and they are on by default.
- `strong_font_family` draws strong text and headings 1 to 4 in a font family the app registers, such as a bold font.
  egui has no bold of its own, so strong text otherwise differs from body text only in colour.
- `table_header_strong` draws a table's header cells strong, and is off by default.

The fork also changes the layout of lists, block quotes, tables and inline code to match GitHub more closely.
The CHANGELOG's Unreleased section lists these changes.
