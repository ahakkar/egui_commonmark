use crate::{CommonMarkCache, CommonMarkViewer};

/// The rects of the text in `markdown`, as rendered.
fn layout(markdown: &str) -> Vec<(String, egui::Rect)> {
    layout_with(CommonMarkViewer::new, markdown)
}

/// The rects of the text in `markdown`, as rendered with GitHub's gap of a quarter
/// row between the items of a tight list.
fn spaced_layout(markdown: &str) -> Vec<(String, egui::Rect)> {
    layout_with(
        || CommonMarkViewer::new().list_item_spacing(ITEM_GAP_ROWS),
        markdown,
    )
}

/// The rects of the text in `markdown`, as rendered by the viewer `viewer` makes.
fn layout_with(
    viewer: impl Fn() -> CommonMarkViewer<'static>,
    markdown: &str,
) -> Vec<(String, egui::Rect)> {
    fn collect(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
            egui::Shape::Text(t) => {
                out.push((
                    t.galley.text().to_owned(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                ));
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());
    let mut cache = CommonMarkCache::default();
    let mut texts = Vec::new();

    // The first pass only measures the tables
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 20000.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            viewer().show(ui, &mut cache, markdown);
        });
        texts.clear();
        output
            .shapes
            .iter()
            .for_each(|s| collect(&s.shape, &mut texts));
        output.drop_without_applying_deltas();
    }

    texts
}

fn rect(texts: &[(String, egui::Rect)], text: &str) -> egui::Rect {
    texts
        .iter()
        .find(|(t, _)| t == text)
        .unwrap_or_else(|| panic!("{text:?} was not rendered"))
        .1
}

/// The space between the bottom of `above` and the top of `below`
fn space(texts: &[(String, egui::Rect)], above: &str, below: &str) -> f32 {
    rect(texts, below).top() - rect(texts, above).bottom()
}

fn paragraph_gap() -> f32 {
    let gap = space(&layout("One\n\nTwo\n"), "One", "Two");
    assert!(gap > 0.0);
    gap
}

/// The `list_item_spacing` of `spaced_layout`
const ITEM_GAP_ROWS: f32 = 0.25;

/// The gap between the items of a tight list in `spaced_layout`
fn item_gap() -> f32 {
    rect(&layout("One\n"), "One").height() * ITEM_GAP_ROWS
}

#[track_caller]
fn assert_close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.5, "{a} != {b}");
}

/// Pins #3.
#[test]
fn table_in_loose_list_item_is_spaced_as_at_top_level() {
    let top = layout("Item\n\n| Cell |\n|---|\n| x |\n\nAfter\n");
    let list = layout("- Item\n\n  | Cell |\n  |---|\n  | x |\n\nAfter\n");
    assert_close(space(&list, "Item", "Cell"), space(&top, "Item", "Cell"));
    assert_close(space(&list, "x", "After"), space(&top, "x", "After"));
}

/// Pins #3.
#[test]
fn code_block_in_loose_list_item_is_spaced_as_at_top_level() {
    let top = layout("Item\n\n```\ncode\n```\n\nAfter\n");
    let list = layout("- Item\n\n  ```\n  code\n  ```\n- After\n");
    assert_close(space(&list, "Item", "code"), space(&top, "Item", "code"));
    assert_close(space(&list, "code", "After"), space(&top, "code", "After"));
}

/// Pins #3.
#[test]
fn block_quotes_in_loose_list_item_are_a_gap_apart() {
    let gap = paragraph_gap();
    let list = layout("- Item\n\n  > Quote one\n\n  > Quote two\n- Next\n\nAfter\n");
    assert_close(space(&list, "Item", "Quote one"), gap);
    assert_close(space(&list, "Quote one", "Quote two"), gap);
    assert_close(space(&list, "Quote two", "Next"), gap);
    assert_close(space(&list, "Next", "After"), gap);
}

/// Pins #3.
#[test]
fn blocks_in_tight_list_item_start_below_its_text() {
    let gap = paragraph_gap();

    for block in ["```\n  Block\n  ```", "> Block", "| Block |\n  |---|"] {
        let tight = layout(&format!("- Item\n  {block}\n- Next\n"));
        let loose = layout(&format!("- Item\n\n  {block}\n- Next\n"));
        assert_close(
            space(&loose, "Item", "Block"),
            space(&tight, "Item", "Block") + gap,
        );
        assert_close(
            space(&tight, "Block", "Next"),
            space(&loose, "Block", "Next"),
        );
    }
}

/// Pins #3 and #5.
#[test]
fn loose_list_items_are_a_gap_apart() {
    let gap = paragraph_gap();
    let tight = spaced_layout("- One\n- Two\n\nAfter\n");
    let loose = spaced_layout("- One\n\n- Two\n\nAfter\n");
    assert_close(space(&tight, "One", "Two"), item_gap());
    assert_close(space(&loose, "One", "Two"), gap);
    assert_close(space(&tight, "Two", "After"), gap);
    assert_close(space(&loose, "Two", "After"), gap);
}

/// Pins #3 and #5.
#[test]
fn loose_list_items_are_a_gap_apart_after_a_nested_list() {
    let gap = paragraph_gap();
    let list = spaced_layout("1. One\n\n   - a\n   - b\n\n2. Two\n");
    assert_close(space(&list, "One", "a"), gap);
    assert_close(space(&list, "a", "b"), item_gap());
    assert_close(space(&list, "b", "Two"), gap);
}

/// Pins #5.
#[test]
fn tight_list_items_are_a_fraction_of_a_row_apart() {
    let gap = paragraph_gap();
    let item_gap = item_gap();
    assert!(item_gap > 0.0);

    for list in ["- One\n- Two\n- Three\n", "1. One\n2. Two\n3. Three\n"] {
        let list = spaced_layout(&format!("Before\n\n{list}\nAfter\n"));
        assert_close(space(&list, "Before", "One"), gap);
        assert_close(space(&list, "One", "Two"), item_gap);
        assert_close(space(&list, "Two", "Three"), item_gap);
        assert_close(space(&list, "Three", "After"), gap);
    }
}

/// Pins #5.
#[test]
fn tight_list_items_in_block_quote_are_a_fraction_of_a_row_apart() {
    let item_gap = item_gap();

    for quote in ["> - One\n> - Two\n", "> [!NOTE]\n> - One\n> - Two\n"] {
        let list = spaced_layout(quote);
        assert_close(space(&list, "One", "Two"), item_gap);
    }
}

/// Pins #5.
#[test]
fn tight_list_items_are_a_fraction_of_a_row_apart_when_they_wrap() {
    let long = "word ".repeat(200);
    let long = long.trim_end();
    let list = spaced_layout(&format!("- {long}\n- Two\n- {long}\n- Four\n"));
    let one = list.iter().find(|(t, _)| t == long).unwrap().1;
    assert!(
        one.height() > 3.0 * rect(&list, "Two").height(),
        "does not wrap"
    );
    assert_close(rect(&list, "Two").top() - one.bottom(), item_gap());
    let three = list.iter().rfind(|(t, _)| t == long).unwrap().1;
    assert_close(three.top() - rect(&list, "Two").bottom(), item_gap());
    assert_close(
        space(&list, "Two", "Four") - three.height(),
        2.0 * item_gap(),
    );
}

/// Pins #5.
#[test]
fn nested_tight_list_starts_below_its_parent_item() {
    let item_gap = item_gap();
    let list = spaced_layout("- One\n  - a\n  - b\n- Two\n  1. c\n");
    assert_close(space(&list, "One", "a"), 0.0);
    assert_close(space(&list, "a", "b"), item_gap);
    assert_close(space(&list, "b", "Two"), item_gap);
    assert_close(space(&list, "Two", "c"), 0.0);
}

/// Pins #5 and #7.
#[test]
fn tight_list_items_have_no_gap_by_default() {
    let list = layout("- One\n- Two\n  - a\n  - b\n- Three\n");
    assert_close(space(&list, "One", "Two"), 0.0);
    assert_close(space(&list, "a", "b"), 0.0);
    assert_close(space(&list, "b", "Three"), 0.0);
}

/// Pins #5.
#[test]
fn list_item_spacing_sets_the_gap_between_tight_list_items() {
    let row = rect(&layout("One\n"), "One").height();
    let markdown = "- One\n- Two\n  - a\n  - b\n- Three\n\nAfter\n";
    let default = layout(markdown);

    for rows in [0.0, 0.5, 1.0] {
        let list = layout_with(|| CommonMarkViewer::new().list_item_spacing(rows), markdown);
        assert_close(space(&list, "One", "Two"), rows * row);
        assert_close(space(&list, "Two", "a"), 0.0);
        assert_close(space(&list, "a", "b"), rows * row);
        assert_close(space(&list, "b", "Three"), rows * row);
        assert_close(
            space(&list, "Three", "After"),
            space(&default, "Three", "After"),
        );
    }
}

/// The bars of the block quotes in `markdown`, as rendered.
fn quote_bars(markdown: &str) -> Vec<egui::Rect> {
    fn collect(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
            egui::Shape::LineSegment { points, .. } => {
                out.push(egui::Rect::from_two_pos(points[0], points[1]));
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());
    let mut cache = CommonMarkCache::default();
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        CommonMarkViewer::new().show(ui, &mut cache, markdown);
    });
    let mut bars = Vec::new();
    output
        .shapes
        .iter()
        .for_each(|s| collect(&s.shape, &mut bars));
    output.drop_without_applying_deltas();
    bars
}

/// Pins #8.
#[test]
fn top_level_block_quotes_are_a_gap_from_the_blocks_around_them() {
    let gap = paragraph_gap();
    let doc = layout("Before\n\n> Quote\n\nAfter\n\n> First quote\n\n> Second quote\n\nEnd\n");
    assert_close(space(&doc, "Before", "Quote"), gap);
    assert_close(space(&doc, "Quote", "After"), gap);
    assert_close(space(&doc, "After", "First quote"), gap);
    assert_close(space(&doc, "First quote", "Second quote"), gap);
    assert_close(space(&doc, "Second quote", "End"), gap);
}

/// Pins #8.
#[test]
fn top_level_alerts_are_a_gap_from_the_blocks_around_them() {
    let gap = paragraph_gap();
    let doc = layout("Before\n\n> [!NOTE]\n> Body\n\nAfter\n\n> [!TIP]\n> Tip body\n");
    assert_close(space(&doc, "Before", "Note"), gap);
    assert_close(space(&doc, "Note", "Body"), gap);
    assert_close(space(&doc, "Body", "After"), gap);
    assert_close(space(&doc, "After", "Tip"), gap);
    assert_close(space(&doc, "Tip", "Tip body"), gap);
}

/// Pins #8.
#[test]
fn alerts_in_list_items_have_a_gap_below_the_title() {
    let gap = paragraph_gap();
    let list = layout("- Item\n\n  > [!NOTE]\n  > Body\n- Next\n");
    assert_close(space(&list, "Item", "Note"), gap);
    assert_close(space(&list, "Note", "Body"), gap);
    assert_close(space(&list, "Body", "Next"), gap);
}

/// Pins #8.
#[test]
fn blocks_in_top_level_block_quote_are_a_gap_apart() {
    let gap = paragraph_gap();
    let doc = layout("> One\n>\n> Two\n>\n> - a\n> - b\n>\n> Three\n\nAfter\n");
    assert_close(space(&doc, "One", "Two"), gap);
    assert_close(space(&doc, "Two", "a"), gap);
    assert_close(space(&doc, "b", "Three"), gap);
    assert_close(space(&doc, "Three", "After"), gap);
}

/// Pins #8.
#[test]
fn nested_block_quotes_are_a_gap_from_the_blocks_around_them() {
    let gap = paragraph_gap();
    let doc = layout(
        "Before\n\n> > Inner\n\nMiddle\n\n> Outer\n>\n> > Nested\n>\n> Outer two\n\nAfter\n",
    );
    assert_close(space(&doc, "Before", "Inner"), gap);
    assert_close(space(&doc, "Inner", "Middle"), gap);
    assert_close(space(&doc, "Middle", "Outer"), gap);
    assert_close(space(&doc, "Outer", "Nested"), gap);
    assert_close(space(&doc, "Nested", "Outer two"), gap);
    assert_close(space(&doc, "Outer two", "After"), gap);
}

/// Pins #8.
#[test]
fn last_block_in_top_level_block_quote_is_spaced_as_at_top_level() {
    for block in [
        "```\nBlock\n```",
        "# Block",
        "Block\n\n---",
        "Text[^1]\n\n[^1]: Block",
    ] {
        let quoted: String = block.lines().map(|l| format!("> {l}\n")).collect();
        let top = layout(&format!("{block}\n\nAfter\n"));
        let quote = layout(&format!("{quoted}\nAfter\n"));

        let bottom = |doc: &[(String, egui::Rect)]| {
            doc.iter()
                .filter(|(t, _)| t != "After")
                .map(|(_, r)| r.bottom())
                .fold(f32::MIN, f32::max)
        };

        assert_close(
            rect(&quote, "After").top() - bottom(&quote),
            rect(&top, "After").top() - bottom(&top),
        );
    }
}

/// Pins #8.
#[test]
fn block_quote_at_the_start_of_the_document_starts_at_the_top() {
    let paragraph = layout("Text\n");
    let quote = layout("> Text\n");
    assert_close(rect(&quote, "Text").top(), rect(&paragraph, "Text").top());
}

/// Pins #8.
#[test]
fn block_quote_bar_covers_its_text() {
    for (markdown, first, last) in [
        ("Before\n\n> One\n>\n> Two\n\nAfter\n", "One", "Two"),
        ("> One\n", "One", "One"),
        ("> [!NOTE]\n> Body\n", "Note", "Body"),
    ] {
        let doc = layout(markdown);
        let bars = quote_bars(markdown);
        assert_eq!(bars.len(), 1, "{markdown:?}");
        assert_close(bars[0].top(), rect(&doc, first).top());
        assert_close(bars[0].bottom(), rect(&doc, last).bottom());
    }
}

/// Pins #11.
#[test]
fn nested_block_quote_has_a_bar_of_its_own_inside_its_parent() {
    let markdown = "> Outer\n>\n> > Nested\n>\n> Outer two\n\nAfter\n";
    let doc = layout(markdown);
    let mut bars = quote_bars(markdown);
    bars.sort_by(|a, b| a.left().total_cmp(&b.left()));
    assert_eq!(bars.len(), 2);
    assert_close(bars[0].top(), rect(&doc, "Outer").top());
    assert_close(bars[0].bottom(), rect(&doc, "Outer two").bottom());
    assert!(bars[1].left() > bars[0].left());
    assert_close(bars[1].top(), rect(&doc, "Nested").top());
    assert_close(bars[1].bottom(), rect(&doc, "Nested").bottom());
    assert!(rect(&doc, "Nested").left() > rect(&doc, "Outer").left());
    assert_close(rect(&doc, "Outer two").left(), rect(&doc, "Outer").left());
}

/// Pins #8.
#[test]
fn viewport_cache_renders_block_quotes_as_a_full_render_does() {
    use crate::CommonMarkScrollOptions;
    use egui_commonmark_backend::misc::viewer_cache;

    let mut doc = String::new();

    for i in 0..60 {
        doc += &format!("Before {i}\n\n> Quote {i}\n\nAfter {i}\n\n> [!NOTE]\n> Alert {i}\n\n");
    }

    // The numbered texts on the screen, scrolled 5000 px down, with and without
    // the viewport cache
    let scrolled = |use_viewport_cache: bool| {
        let id = egui::Id::unique("viewport_cache_quotes");
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let mut cache = CommonMarkCache::default();
        let mut texts = Vec::new();

        // The first frame renders the whole document and records its split points
        for frame in 0..4 {
            if frame == 1 {
                viewer_cache(&mut cache, &id).set_scroll_delta(egui::vec2(0.0, -5000.0));
            }

            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                CommonMarkViewer::new().show_scrollable(
                    id,
                    ui,
                    &mut cache,
                    &CommonMarkScrollOptions::default().viewport_cache(use_viewport_cache),
                    &doc,
                );
            });
            texts.clear();

            for s in &output.shapes {
                if let egui::Shape::Text(t) = &s.shape
                    && t.galley.text().contains(char::is_numeric)
                {
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    texts.push((t.galley.text().to_owned(), rect));
                }
            }

            output.drop_without_applying_deltas();
        }

        texts
    };

    let full = scrolled(false);
    let viewport = scrolled(true);
    assert!(
        full.iter().all(|(t, _)| t != "Before 0"),
        "not scrolled past the first block"
    );
    let mut compared = 0;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));

    for (text, rect_in_full) in full.iter().filter(|(_, r)| screen.contains_rect(*r)) {
        assert_close(rect(&viewport, text).top(), rect_in_full.top());
        compared += 1;
    }

    assert!(compared > 10, "only {compared} texts were compared");
}

/// Pins #11.
#[test]
fn table_in_block_quote_is_rendered_as_at_top_level() {
    let top = layout("| Cell |\n|---|\n| x |\n\nAfter\n");
    let quote = layout("> | Cell |\n> |---|\n> | x |\n\nAfter\n");
    assert_close(space(&quote, "Cell", "x"), space(&top, "Cell", "x"));
    assert_close(
        rect(&quote, "x").left() - rect(&quote, "Cell").left(),
        rect(&top, "x").left() - rect(&top, "Cell").left(),
    );
    assert_close(space(&quote, "x", "After"), space(&top, "x", "After"));
}

/// Pins #11.
#[test]
fn definition_list_in_block_quote_is_rendered_as_at_top_level() {
    let top = layout("Term\n: Definition\n\nAfter\n");
    let quote = layout("> Term\n> : Definition\n\nAfter\n");
    assert_close(
        space(&quote, "Term", "Definition"),
        space(&top, "Term", "Definition"),
    );
    assert_close(
        rect(&quote, "Definition").left() - rect(&quote, "Term").left(),
        rect(&top, "Definition").left() - rect(&top, "Term").left(),
    );

    // The block after the quote is a gap from it, as after any block quote
    assert_close(space(&quote, "Definition", "After"), paragraph_gap());
}

/// Pins #11.
#[test]
fn list_item_in_block_quote_wraps_as_at_top_level() {
    /// The left edges of the rows of `text` in `markdown`, as rendered
    fn row_lefts(markdown: &str, text: &str) -> Vec<f32> {
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        let mut cache = CommonMarkCache::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 20000.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            CommonMarkViewer::new().show(ui, &mut cache, markdown);
        });

        fn collect(shape: &egui::Shape, text: &str, out: &mut Vec<f32>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, text, out)),
                egui::Shape::Text(t) if t.galley.text() == text => {
                    out.extend(t.galley.rows.iter().map(|r| t.pos.x + r.pos.x));
                }
                _ => {}
            }
        }

        let mut lefts = Vec::new();
        output
            .shapes
            .iter()
            .for_each(|s| collect(&s.shape, text, &mut lefts));
        output.drop_without_applying_deltas();
        lefts
    }

    // How far the text of a block quote is from the left edge
    let indent = rect(&layout("> Text\n"), "Text").left() - rect(&layout("Text\n"), "Text").left();
    assert!(indent > 0.0);

    let long = "word ".repeat(200);
    let long = long.trim_end();

    for list in [format!("- {long}\n"), format!("1. {long}\n")] {
        let quoted: String = list.lines().map(|l| format!("> {l}\n")).collect();
        let top = row_lefts(&list, long);
        assert!(top.len() > 3, "does not wrap: {list:?}");

        // The rows line up with the item's text, to the right of its marker
        for left in &top[1..] {
            assert_close(*left, top[0]);
        }

        let quote = row_lefts(&quoted, long);
        assert_eq!(quote.len(), top.len(), "{quoted:?}");

        for left in &quote {
            assert_close(*left, top[0] + indent);
        }
    }
}

/// Pins #5.
#[test]
fn list_item_spacing_does_not_change_loose_lists() {
    let markdown = "- One\n\n- Two\n\nAfter\n";
    let default = layout(markdown);
    let spaced = layout_with(|| CommonMarkViewer::new().list_item_spacing(1.0), markdown);
    assert_close(space(&spaced, "One", "Two"), space(&default, "One", "Two"));
    assert_close(
        space(&spaced, "Two", "After"),
        space(&default, "Two", "After"),
    );
}
