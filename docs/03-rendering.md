# Rendering

This chapter says how the runtime parser turns Markdown into widgets, how it spaces the blocks, and how the viewport cache and the search work on top of that.
[Architecture](02-architecture.md) says where the code lives, and the files named here are in [`egui_commonmark/src/parsers/pulldown.rs`](../egui_commonmark/src/parsers/pulldown.rs) unless the text says otherwise.

## The pipeline

Each frame, the viewer parses the whole document again and draws it as it goes, as <!--raw-typst #ref(<fig-pipeline>)--> shows.

<!--raw-typst #diagram("pipeline", [From Markdown to egui's widgets, every frame.], height: 16cm) -->

<!--typst-begin-exclude-->
The diagram is [`diagrams/pipeline.mmd`](diagrams/pipeline.mmd).
<!--typst-end-exclude-->

`CommonMarkViewerInternal::show` allocates a `Ui` as wide as `max_width`, with a left-to-right layout that wraps, no horizontal spacing between widgets and a row height of one row of body text.
Everything the document draws goes into that `Ui`, one widget after another, and egui wraps them into rows.

pulldown-cmark parses the text with the options from the backend's `parser_options`, plus math when a math hook is set and heading IDs when `enable_scroll_to_heading` is on.
The parser reads its events with their offsets, so each event comes with the bytes of the source it came from.
The search uses those bytes to find the matches in the text it draws.

`process_event` hands each event to `event`, which handles one event at a time:

- A start tag sets the parser's state, and the end tag clears it.
  The inline style, such as emphasis, strong, code or a heading's level, is a `Style` that each piece of text is drawn with.
- A link, an image or a code block collects its text until its end tag, and then draws itself with the backend's `Link`, `Image` or `CodeBlock`.
  A code block whose language has a render hook goes to the hook instead.
- Each run of text is one label, drawn by `event_label`.
  A soft break is a label with a space, and a hard break a label with a line break.
- The list's levels are in `List`, in `egui_commonmark/src/lib.rs`, which draws each item's bullet or number.
- `Newline` keeps track of rows and gaps, as [Spacing](#spacing) says.

A list item, a definition, a block quote and a table are containers.
Their start tag sets a flag, and once `event` returns, `process_event` takes the container's events from the iterator, up to its end tag, and draws them in a `Ui` of the container's own:

- A list item's content goes in a `Ui` next to its marker, which `wrapped_from_row_top` starts a row of body text tall, so that the first row of text is level with the marker.
- A definition goes in the same kind of `Ui`, indented, on the row below its title.
- A block quote goes in the backend's `blockquote` frame, with the bar on its left, and an alert puts its icon and title above the content.
- A table goes in a frame, with a horizontal scroll area and an egui `Grid` in it.

The container's events go through `process_event` again, so containers nest.

## Spacing

`Newline` follows GitHub's layout, as its doc comment says.
A gap is one empty row of body text, which the backend's `newline` adds as a label with a line break.

- A block has one gap below it and none above it.
- Two blocks are one gap apart, and gaps don't stack.
- A block ends its row before it starts, so it never starts on a row that has content.
- A block asks for a gap when it ends.
  The gap is added only when the next block or inline content starts, so the last block in a list item, a block quote or the document adds no gap.
- Within a list, a block doesn't end its row when it ends.
  The row ends when the next item starts instead, because a line break at the end of an item would make the item's `Ui` a row taller.
- Within a block quote the rows end the same way, and the row ends after the quote's frame.

`Newline` keeps three things for that:

- `row_has_content`: whether the current row has content, so that a block has to end it first.
- `wants_gap`: whether the previous block asked for a gap.
- `should_end_newline`: whether a block ends its own row when it ends.
  It is false in a list, a footnote definition and a block quote, and the value from before each comes back when it ends.

A block calls `start_block` when it starts and `end_block` when it ends.
A widget that a container adds to the row, such as a table or a quote, calls `added_widget`, and text calls `content` before it is drawn.

Some blocks follow rules of their own:

- The items of a loose list are a full gap apart.
- The items of a tight list are `list_item_spacing` of a row apart, which `start_block_after` adds by ending the row with that much spacing.
- A heading at the start of the document has an empty row above it.
- An alert's title acts as a block of its own, a gap above the alert's content.
- The last event of the document doesn't end its row, so the document doesn't end with an empty row.

The spacing stays in text, without a diagram, because a diagram draws rows and gaps poorly.
The layout snapshots pin the result, as [Testing](04-testing.md#layout-snapshots) says, and the issues that changed the spacing, such as [#3](https://github.com/ahakkar/egui_commonmark/issues/3) and [#8](https://github.com/ahakkar/egui_commonmark/issues/8), say why each rule is there.

## The first frame

A table is laid out in two passes.
egui's `Grid` doesn't know its column widths the first time it is shown, so in that pass it only measures its cells, draws nothing, and asks egui to discard the pass.
egui then runs the frame's UI again at once, and the grid lays the table out with the widths it measured.
egui runs a frame at most `max_passes` times, which is 2 by default, so the app sees only the second pass.

With `max_passes` set to 1, egui shows the first pass, so the table is empty in the first frame and the blocks below it move in the second.
The tests that read the layout run two frames, so that they read a laid-out table whatever `max_passes` is.
`table_fill.rs` sets `max_passes` to 1, and one of its tests checks the first frame on its own.

Other things also settle over more than one frame:

- An image is 0 px tall until its texture has loaded, and the image loader asks for a repaint when it has.
- egui applies a scroll a frame or two after the frame that asks for it, as [Testing](04-testing.md) says.

## show_scrollable and the viewport cache

`show_scrollable` draws the document in an egui `ScrollArea`.
Without the viewport cache, it draws the whole document every frame and egui clips what is out of view.
With it, it draws only the blocks near the view, as <!--raw-typst #ref(<fig-viewport>)--> shows.

<!--raw-typst #diagram("viewport", [A frame of show_scrollable, with and without the viewport cache.], height: 22cm) -->

<!--typst-begin-exclude-->
The diagram is [`diagrams/viewport.mmd`](diagrams/viewport.mmd).
<!--typst-end-exclude-->

### The full render

When the viewer's `ViewerCache` has no page size, the frame draws the whole document and records:

- A `SplitPoint` at the end of each paragraph, heading and code block that isn't in a list, a block quote or a table.
  It holds the index of the block's end event, the block's top and bottom, and the block's bytes in the source.
- The position of each heading with an ID, so that a link to it scrolls there even when the heading isn't drawn.
- The page size: the width and the height of the whole document.

The positions are virtual: they are measured from the top of the document, so they don't change when the view scrolls.

If an image was still loading, its height is 0 and every position below it is wrong.
The frame then drops what it recorded, and the next frame does a full render again.
A frame that draws only the visible blocks does the same when an image in them is still loading.

### The visible blocks

Once the page size is known, a frame draws only part of the document:

1. It parses the whole document again, but keeps the events in a list instead of drawing them.
2. It sets the height of the scroll area's content to the page height, so that the scroll bar stays right.
3. It finds the last split point that ends above the view, and the first one that starts more than a view's height below the bottom of the view.
4. It reserves empty space as tall as the blocks above the first split point.
5. It draws the events from just after the first split point's end event to the end of the second split point's block.
   Without a split point above the view, it draws from the start of the document.
   After a split point, `Newline` starts as it would after a block, with a gap.

The drawn part sits in a `push_id` scope named after the first event it draws, so that egui doesn't see the same rect with a new widget ID when the view moves past a split point.

A list, a block quote or a table has no split points inside it, so when part of one is in view, the frame draws all of it.

### When the cache is rebuilt

The frame compares the available width with the width of the frame before.
When it changed by more than half a pixel, the frame drops the split points, the heading positions and the page size, and the next frame does a full render.
A change in height keeps them, because text wraps by width only.
`CommonMarkCache::clear_viewer` drops them too.

Without the viewport cache, `show_scrollable` still records split points when the width changes, and `show_with_id` does the same.
The search uses them to find the part of the source at the top of the view.

## Search

The search runs in the app's code, in the cache and in the viewer, over several frames, as <!--raw-typst #ref(<fig-search>)--> shows.
The search bugs, such as [#65](https://github.com/ahakkar/egui_commonmark/issues/65), [#66](https://github.com/ahakkar/egui_commonmark/issues/66), [#67](https://github.com/ahakkar/egui_commonmark/issues/67), [#73](https://github.com/ahakkar/egui_commonmark/issues/73) and [#75](https://github.com/ahakkar/egui_commonmark/issues/75), can be checked against it.

<!--raw-typst #diagram("search", [A search across frames, with and without the viewport cache.], height: 14.5cm, wide: true) -->

<!--typst-begin-exclude-->
The diagram is [`diagrams/search.mmd`](diagrams/search.mmd).
<!--typst-end-exclude-->

### Finding the matches

The app sets the query with `search_query_mut` and the options with `search_options_mut`, and calls `update_search_matches` with the document's text.
`update_search_matches`, in the backend's `misc.rs`, parses the text with the viewer's options and searches only the text the viewer draws.
It joins the text and inline code of a paragraph into one run, with a soft break as a space, so that a match can cross a change of style.
Each match becomes a range of bytes in the source.
The marker of an alert, such as `[!NOTE]`, is searched as the title the viewer draws instead.

It then makes the first match at or after an anchor the active one, and asks for a scroll to it.
The anchor is the start of the match that was active, so that typing on in the query stays at the same place.
Without an active match, it is the source at the top of the view, which the split points give, and without split points it is the start of the document.

### Highlighting

Every label the viewer draws checks the match ranges against its own bytes in the source.
`search_intervals`, in the backend's `search.rs`, cuts each match down to the part inside the label, so a match across two labels highlights its part in each.
`label_with_search_highlight`, in `elements.rs`, sets the background of those parts of the label's text, with the colour for the active match on the active one.
It always adds one widget, whether the label has matches or not, so that a new search doesn't change the IDs of the widgets after it.
Links, images, code blocks and alert titles highlight their text the same way.

As it draws, the viewer records how far down the document each match is.
At the end of the frame, it stores those positions and the view's top and height in the `SearchCache`, and a match that wasn't drawn gets negative infinity.
A frame of `show_scrollable` that does a full render to record split points doesn't store them.

### Scrolling to the active match

`go_to_match` makes the next or the previous match active, wrapping around, and asks for a scroll to it.
The request waits in the `SearchCache`, and the next frame takes it before it draws anything.

When the whole document is drawn, the label that draws the active match scrolls it to the middle of the view, and the request is done.
A table's horizontal scroll area takes that scroll for itself and drops its vertical part, so the table asks the outer `Ui` to scroll to the row instead.

With the viewport cache, the active match may be outside the part the frame draws, so the frame first checks where the match is.
If it is outside the view, the frame scrolls, without animation, to where the match was in the frame before, or, if it wasn't drawn then, to the top of its block from the split points.
It asks egui to discard the pass and draws nothing, and egui runs the pass again at the new scroll offset, where the label finds the match and scrolls to it exactly.
If the match still isn't drawn, the frame asks again, up to 8 times, and then drops the request.

### Following the user's scrolling

Each frame, after it shows the document, the app calls `sync_active_match` after `show_with_id`, or `sync_scrollable_active_match` after `show_scrollable`, with whether the user scrolled.
While the active match is still in view, neither changes it.

- `sync_active_match` makes the first match at or below the top of the view the active one, from the positions the frame stored.
- `sync_scrollable_active_match` with the viewport cache works from the source instead.
  When the block at the top of the view changes, it makes the last match that starts before that block the active one.
  Without the viewport cache, it calls `sync_active_match`.

For 30 frames after a search scrolls, they leave the active match as it is, so that the scroll's animation doesn't move it.
After `go_to_match`, they leave it until the user scrolls.

## The macros

The macro generator walks the same events at compile time and emits calls to the same elements, but its layout differs from the runtime parser's:

- Its `Newline` is the older model: a block adds a line break before it and one after it, with flags that turn them off, such as in a list.
  It has no rows with content and no gaps that wait for the next block.
- It doesn't have the fork's layout fixes, such as the spacing of lists and block quotes, `list_item_spacing`, list item text level with its marker, or the table header fill.
- It draws the whole document, with no viewport cache and no search.

[#12](https://github.com/ahakkar/egui_commonmark/issues/12) lists each difference and brings the macros up to the runtime parser's layout.
