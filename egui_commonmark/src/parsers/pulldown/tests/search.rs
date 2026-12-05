//! Search highlighting: the background of each match in the rendered text, and the
//! active match in its own colour.
//!
//! The layout snapshots hold only text rects, so these tests read the sections of
//! the painted galleys.

use egui::epaint::text::ByteRangeExt;
use egui::{Color32, Id, Shape};

use super::rects::render;
use crate::{CommonMarkCache, CommonMarkViewer};

const MATCH: Color32 = Color32::from_rgb(250, 200, 0);
const ACTIVE: Color32 = Color32::from_rgb(250, 100, 0);

/// The shapes of `markdown` rendered by a viewer with the match colours set, after
/// a search for `query` and `next` steps forward from the first match.
fn render_search(markdown: &'static str, query: &str, next: isize) -> Vec<Shape> {
    render(
        |_, cache| search(cache, markdown, query, next),
        Vec::new(),
        2,
        move |ui, cache| {
            CommonMarkViewer::new()
                .search_match_color(MATCH)
                .search_active_match_color(ACTIVE)
                .show(ui, cache, markdown);
        },
    )
}

/// Searches `markdown` for `query`, which makes the first match the active one, and
/// steps `next` matches forward.
///
/// `show` uses no id, so the search is the one stored for `Id::NULL`.
fn search(cache: &mut CommonMarkCache, markdown: &str, query: &str, next: isize) {
    *cache.search_query_mut(&Id::NULL) = query.to_owned();
    cache.update_search_matches(&Id::NULL, markdown);

    if next != 0 {
        cache.go_to_match(&Id::NULL, next);
    }
}

/// The text of each galley section in `shapes` with a background, and that
/// background, in the order painted.
fn highlights(shapes: &[Shape]) -> Vec<(String, Color32)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(t) => Some(&t.galley.job),
            _ => None,
        })
        .flat_map(|job| {
            job.sections
                .iter()
                .filter(|s| s.format.background != Color32::TRANSPARENT)
                .map(|s| {
                    (
                        job.text[s.byte_range.as_usize()].to_owned(),
                        s.format.background,
                    )
                })
        })
        .collect()
}

/// The text of each galley in `shapes` that has a section with a background.
fn highlighted_galleys(shapes: &[Shape]) -> Vec<String> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(t)
                if t.galley
                    .job
                    .sections
                    .iter()
                    .any(|s| s.format.background != Color32::TRANSPARENT) =>
            {
                Some(t.galley.text().to_owned())
            }
            _ => None,
        })
        .collect()
}

/// Two matches of `text`, the first with the active background and the second with
/// the match background.
fn active_then_match(text: &str) -> Vec<(String, Color32)> {
    vec![(text.to_owned(), ACTIVE), (text.to_owned(), MATCH)]
}

/// Each match in a paragraph has the match background, and the active one the
/// active background, with the text around them left as it was.
///
/// Pins #63.
#[test]
fn paragraph() {
    let shapes = render_search("Find the needle and the needle again.\n", "needle", 0);

    assert_eq!(highlights(&shapes), active_then_match("needle"));
    assert_eq!(
        highlighted_galleys(&shapes),
        ["Find the needle and the needle again."]
    );
}

/// After `go_to_match`, the second match has the active background and the first
/// the match background.
///
/// Pins #63.
#[test]
fn next_match_is_active() {
    let shapes = render_search("Find the needle and the needle again.\n", "needle", 1);

    assert_eq!(
        highlights(&shapes),
        [("needle".to_owned(), MATCH), ("needle".to_owned(), ACTIVE)]
    );
}

/// A match in a paragraph has the theme's default colours when the viewer sets
/// none.
///
/// Pins #63.
#[test]
fn default_colours() {
    let markdown = "Find the needle and the needle again.\n";
    let mut visuals = None;
    let shapes = render(
        |ctx, cache| {
            visuals = Some(ctx.global_style().visuals.clone());
            search(cache, markdown, "needle", 0);
        },
        Vec::new(),
        2,
        |ui, cache| {
            CommonMarkViewer::new().show(ui, cache, markdown);
        },
    );
    let visuals = visuals.unwrap();
    let active = egui_commonmark_backend::search::default_active_match_bg(&visuals);
    let passive = egui_commonmark_backend::search::default_match_bg(&visuals);

    assert_ne!(active, passive);
    assert_eq!(
        highlights(&shapes),
        [
            ("needle".to_owned(), active),
            ("needle".to_owned(), passive)
        ]
    );
}

/// Each match in a link's text has the match background, and the active one the
/// active background, across the link's emphasis.
///
/// Pins #63.
#[test]
fn link() {
    let shapes = render_search(
        "[a needle *and a needle*](https://example.com)\n",
        "needle",
        0,
    );

    assert_eq!(highlights(&shapes), active_then_match("needle"));
    assert_eq!(highlighted_galleys(&shapes), ["a needle and a needle"]);
}

/// A match in an image's alt text paints a stroke around the image, in the opaque
/// active colour 2 points wide for the active match, and in the opaque match colour
/// 1.5 points wide for the others. The alt text is not painted, so no galley has a
/// background.
///
/// Pins #63.
#[test]
fn image() {
    let shapes = render_search(
        "![a needle](https://example.com/a.png)\n\n![another needle](https://example.com/b.png)\n",
        "needle",
        0,
    );

    assert_eq!(match_strokes(&shapes), [(ACTIVE, 2.0), (MATCH, 1.5)]);
    assert_eq!(highlights(&shapes), []);
}

/// An image with a match outside the clip rect has no stroke.
///
/// Pins #63.
#[test]
fn image_outside_clip() {
    let markdown = "Above.\n\n![a needle](https://example.com/a.png)\n";
    let shapes = render(
        |_, cache| search(cache, markdown, "needle", 0),
        Vec::new(),
        2,
        |ui, cache| {
            ui.set_clip_rect(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 1.0),
            ));
            CommonMarkViewer::new()
                .search_match_color(MATCH)
                .search_active_match_color(ACTIVE)
                .show(ui, cache, markdown);
        },
    );

    assert_eq!(match_strokes(&shapes), []);
}

/// The colour and width of each rect in `shapes` stroked in a match colour.
fn match_strokes(shapes: &[Shape]) -> Vec<(Color32, f32)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(r) if [MATCH, ACTIVE].contains(&r.stroke.color) => {
                Some((r.stroke.color, r.stroke.width))
            }
            _ => None,
        })
        .collect()
}

/// Each match in a code block has the match background, and the active one the
/// active background, in a block with a language and one without.
///
/// Pins #63.
#[test]
fn code_block() {
    let shapes = render_search(
        "```\nlet needle = 1;\n```\n\n```rs\nlet needle = 2;\n```\n",
        "needle",
        0,
    );

    assert_eq!(highlights(&shapes), active_then_match("needle"));
    assert_eq!(
        highlighted_galleys(&shapes),
        ["let needle = 1;", "let needle = 2;"]
    );
}

/// A match on an alert's title highlights the whole title, and a match in its body
/// only the match.
///
/// Pins #63.
#[test]
fn alert_title() {
    let shapes = render_search("> [!NOTE]\n> Take note.\n", "note", 0);

    assert_eq!(
        highlights(&shapes),
        [("Note".to_owned(), ACTIVE), ("note".to_owned(), MATCH)]
    );
    assert_eq!(highlighted_galleys(&shapes), ["Note", "Take note."]);
}

/// The alert title has the match background when the active match is in the body.
///
/// Pins #63.
#[test]
fn alert_title_not_active() {
    let shapes = render_search("> [!NOTE]\n> Take note.\n", "note", 1);

    assert_eq!(
        highlights(&shapes),
        [("Note".to_owned(), MATCH), ("note".to_owned(), ACTIVE)]
    );
}
