//! Search highlighting: the background of each match in the rendered text, and the
//! active match in its own colour. Scrolling: the viewer scrolls to the active
//! match, and the active match follows the query and the viewport.
//!
//! The layout snapshots hold only text rects, so these tests read the sections of
//! the painted galleys.

use egui::epaint::text::ByteRangeExt;
use egui::{Color32, Event, Id, Key, Modifiers, Rect, Shape};

use super::input::{SETTLE, press};
use super::rects::{render, run};
use crate::{CommonMarkCache, CommonMarkScrollOptions, CommonMarkViewer};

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

// Scrolling to the active match

/// The height of the `Ui` the scrolling tests show the viewer in.
const VIEW: f32 = 200.0;

/// The lines of [`haystack`] that end in a match, in order.
const NEEDLES: [usize; 4] = [3, 4, 40, 60];

/// Lines 0 to 79 as paragraphs, those in [`NEEDLES`] ending in `needle`.
fn haystack() -> String {
    (0..80)
        .map(|n| {
            if NEEDLES.contains(&n) {
                format!("Line {n} needle\n\n")
            } else {
                format!("Line {n}\n\n")
            }
        })
        .collect()
}

/// How the scrolling tests show the viewer.
#[derive(Clone, Copy, Debug)]
enum Viewer {
    /// `show_with_id` in a scroll area, synced with `sync_active_match`.
    WithId,
    /// `show_scrollable`, synced with `sync_scrollable_active_match`.
    Scrollable { viewport_cache: bool },
}

const VIEWERS: [Viewer; 3] = [
    Viewer::WithId,
    Viewer::Scrollable {
        viewport_cache: false,
    },
    Viewer::Scrollable {
        viewport_cache: true,
    },
];

/// What [`scroll_frames`] saw.
struct Frames {
    /// The shapes of each frame.
    shapes: Vec<Vec<Shape>>,
    /// The active match after each frame.
    active: Vec<Option<usize>>,
    /// The top of the `Ui` the viewer is in, on the screen.
    top: f32,
}

/// The id of the viewer in the scrolling tests.
fn scroll_id() -> Id {
    Id::unique("search scroll")
}

/// Runs [`scroll_frames_with_id`] with [`scroll_id`].
fn scroll_frames(
    viewer: Viewer,
    markdown: &str,
    inputs: Vec<Vec<Event>>,
    before: impl FnMut(usize, &mut CommonMarkCache),
) -> Frames {
    scroll_frames_with_id(scroll_id(), viewer, markdown, inputs, before)
}

/// Runs a frame for each of `inputs` with `markdown` in `viewer`, in a `Ui`
/// [`VIEW`] tall, with scroll animations off.
///
/// Each frame calls `before` with the frame's index, then
/// `handle_keyboard_scrolling`, shows the viewer and syncs the active match, as the
/// examples do. A frame that egui discards and runs again calls `before` once.
fn scroll_frames_with_id(
    id: Id,
    viewer: Viewer,
    markdown: &str,
    inputs: Vec<Vec<Event>>,
    mut before: impl FnMut(usize, &mut CommonMarkCache),
) -> Frames {
    let mut active = vec![None; inputs.len()];
    let mut top = f32::NAN;
    let shapes = run(
        |ctx, _| {
            ctx.all_styles_mut(|style| {
                style.scroll_animation = egui::style::ScrollAnimation::none();
            });
        },
        inputs,
        |ui, cache| {
            let frame = usize::try_from(ui.ctx().cumulative_frame_nr()).unwrap();

            if ui.ctx().current_pass_index() == 0 {
                before(frame, cache);
            }

            ui.allocate_ui(egui::vec2(800.0, VIEW), |ui| {
                top = ui.max_rect().top();
                let scrolled = cache.handle_keyboard_scrolling(&id, ui);
                let commonmark = CommonMarkViewer::new()
                    .search_match_color(MATCH)
                    .search_active_match_color(ACTIVE);

                match viewer {
                    Viewer::WithId => {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            cache.apply_pending_scroll_delta(&id, ui);
                            commonmark.show_with_id(id, ui, cache, markdown);
                        });
                        cache.sync_active_match(&id, scrolled);
                    }
                    Viewer::Scrollable { viewport_cache } => {
                        let options =
                            CommonMarkScrollOptions::default().viewport_cache(viewport_cache);
                        commonmark.show_scrollable(id, ui, cache, &options, markdown);
                        cache.sync_scrollable_active_match(&id, viewport_cache, scrolled);
                    }
                }
            });
            active[frame] = cache.active_match(&id);
        },
    );

    Frames {
        shapes,
        active,
        top,
    }
}

/// Searches the viewer [`scroll_id`] shows for `query` in `markdown`.
fn search_viewer(cache: &mut CommonMarkCache, markdown: &str, query: &str) {
    *cache.search_query_mut(&scroll_id()) = query.to_owned();
    cache.update_search_matches(&scroll_id(), markdown);
}

/// The rect of the galley in `shapes` with the active background.
fn active_rect(shapes: &[Shape]) -> Option<Rect> {
    shapes.iter().find_map(|shape| match shape {
        Shape::Text(t)
            if t.galley
                .job
                .sections
                .iter()
                .any(|s| s.format.background == ACTIVE) =>
        {
            Some(t.galley.rect.translate(t.pos.to_vec2()))
        }
        _ => None,
    })
}

/// The active match after each frame of a search for `needle` in [`haystack`] in
/// frame 1, with `events` sent in frame [`SENT`].
fn active_after_keys(viewer: Viewer, events: &[Vec<Event>]) -> Vec<Option<usize>> {
    let markdown = haystack();
    let mut inputs = vec![Vec::new(); SENT];
    inputs.extend(events.iter().cloned());
    inputs.extend(vec![Vec::new(); SETTLE]);

    scroll_frames(viewer, &markdown, inputs, |frame, cache| {
        if frame == 1 {
            search_viewer(cache, &markdown, "needle");
        }
    })
    .active
}

/// The frame the key tests send their first key in, once the search has scrolled.
const SENT: usize = 1 + SETTLE;

/// `go_to_match` scrolls the active match to the middle of the viewport. With the
/// viewport cache on, the match is below the part of the document rendered so far,
/// and the viewer scrolls to where the last full render put its paragraph before
/// it scrolls to the match.
///
/// Pins #64.
#[test]
fn go_to_match_scrolls_to_match() {
    let markdown = haystack();

    for viewer in VIEWERS {
        let frames = scroll_frames(
            viewer,
            &markdown,
            vec![Vec::new(); 3 + 2 * SETTLE],
            |frame, cache| match frame {
                1 => search_viewer(cache, &markdown, "needle"),
                2 => cache.go_to_match(&scroll_id(), 2),
                _ => {}
            },
        );
        let middle = frames.top + VIEW / 2.0;
        let rect = active_rect(frames.shapes.last().unwrap())
            .unwrap_or_else(|| panic!("{viewer:?}: the active match was not painted"));

        assert!(
            (rect.center().y - middle).abs() < 1.0,
            "{viewer:?}: the active match is at {rect:?}, the viewport's middle at {middle}"
        );
        assert_eq!(frames.active.last(), Some(&Some(2)), "{viewer:?}");
    }
}

/// [`haystack`] with line 40 replaced by a table whose second body row ends in
/// `needle`, so the second match is in the table.
fn table_haystack() -> String {
    haystack().replace(
        "Line 40 needle\n\n",
        "| Column |\n| --- |\n| Row 0 |\n| Row 1 needle |\n\n",
    )
}

/// `go_to_match` scrolls an active match in a table row to the middle of the
/// viewport. The table's horizontal scroll area takes the scroll to the match, so
/// the table asks the outer `Ui` to scroll to the match's row. With the viewport
/// cache on, the match ends up 3 px below the middle (#75).
///
/// Pins #74.
#[test]
fn go_to_match_scrolls_to_match_in_table() {
    let markdown = table_haystack();

    for (viewer, offset) in VIEWERS.into_iter().zip([0.0, 0.0, 3.0]) {
        let frames = scroll_frames(
            viewer,
            &markdown,
            vec![Vec::new(); 3 + 2 * SETTLE],
            |frame, cache| match frame {
                1 => search_viewer(cache, &markdown, "needle"),
                2 => cache.go_to_match(&scroll_id(), 2),
                _ => {}
            },
        );
        let expected = frames.top + VIEW / 2.0 + offset;
        let rect = active_rect(frames.shapes.last().unwrap())
            .unwrap_or_else(|| panic!("{viewer:?}: the active match was not painted"));

        assert!(
            (rect.center().y - expected).abs() < 1.0,
            "{viewer:?}: the active match is at {rect:?}, expected its centre at {expected}"
        );
        assert_eq!(frames.active.last(), Some(&Some(2)), "{viewer:?}");
    }
}

/// When the user scrolls the active match out of view, the active match moves to
/// the viewport: without the viewport cache to the first match at or below its top,
/// and with it to the last match that starts above its top.
///
/// Pins #64.
#[test]
fn user_scroll_moves_active_match() {
    for (viewer, expected) in VIEWERS.into_iter().zip([2, 2, 1]) {
        let active = active_after_keys(viewer, &[press(Key::PageDown, Modifiers::NONE)]);

        assert_eq!(active[SENT - 1], Some(0), "{viewer:?}: {active:?}");
        assert_eq!(
            active.last(),
            Some(&Some(expected)),
            "{viewer:?}: {active:?}"
        );
    }
}

/// When the user scrolls past the last match, it becomes the active one.
///
/// Pins #64.
#[test]
fn user_scroll_past_last_match() {
    for viewer in VIEWERS {
        let active = active_after_keys(viewer, &[press(Key::End, Modifiers::NONE)]);

        assert_eq!(
            active.last(),
            Some(&Some(NEEDLES.len() - 1)),
            "{viewer:?}: {active:?}"
        );
    }
}

/// When the user scrolls and the active match is still in view, it stays active,
/// although a match above it is the first in view.
///
/// Pins #64.
#[test]
fn user_scroll_keeps_active_match_in_view() {
    let markdown = haystack();
    let down = press(Key::ArrowDown, Modifiers::NONE);
    let mut inputs = vec![Vec::new(); SENT];
    inputs.extend([down.clone(), down]);
    inputs.extend(vec![Vec::new(); SETTLE]);

    for viewer in VIEWERS {
        let frames = scroll_frames(
            viewer,
            &markdown,
            inputs.clone(),
            |frame, cache| match frame {
                1 => search_viewer(cache, &markdown, "needle"),
                2 => cache.go_to_match(&scroll_id(), 1),
                _ => {}
            },
        );

        assert_eq!(frames.active[SENT..], [Some(1); 2 + SETTLE], "{viewer:?}");
    }
}

/// When the query changes, the active match stays the one at the same place, also
/// after the scroll protection of the search runs out.
///
/// Pins #64.
#[test]
fn query_change_keeps_active_match() {
    let markdown = haystack();
    let changed = 2 + SETTLE;

    for viewer in VIEWERS {
        let frames = scroll_frames(
            viewer,
            &markdown,
            vec![Vec::new(); changed + 40],
            |frame, cache| match frame {
                1 => search_viewer(cache, &markdown, "needle"),
                2 => cache.go_to_match(&scroll_id(), 2),
                f if f == changed => search_viewer(cache, &markdown, "needl"),
                _ => {}
            },
        );

        assert!(
            frames.active[2..].iter().all(|a| *a == Some(2)),
            "{viewer:?}: {:?}",
            frames.active
        );
    }
}

/// Makes the destination of the link `[A link](needle)` in `markdown` the active
/// match and asks the viewer to scroll to it. The viewer doesn't paint a link's
/// destination, so it never finds the match.
fn unpainted_match(cache: &mut CommonMarkCache, id: Id, markdown: &str) {
    let start = markdown.find("(needle)").unwrap() + 1;
    let search = cache.search_cache_mut(&id);
    let range = start..start + "needle".len();
    search.set_search_ranges(std::iter::once(range).collect());
    search.active_match = Some(0);
    search.sync_active_search_range();
    search.scroll_to_active_search_match();
}

/// With the viewport cache on, the viewer asks again to scroll to an active match it
/// doesn't find in the part it renders, 8 times, and then drops the request. The
/// first frame runs twice, because it scrolls toward the link's paragraph and egui
/// discards it, so the request is pending after frame 7 and gone after frame 8.
///
/// Pins #64.
#[test]
fn scroll_request_dropped_after_retries() {
    let markdown = format!("{}[A link](needle)\n", haystack());
    let viewer = Viewer::Scrollable {
        viewport_cache: true,
    };

    for (checked, expected) in [(8, true), (9, false)] {
        let mut pending = None;
        scroll_frames(
            viewer,
            &markdown,
            vec![Vec::new(); checked + 1],
            |frame, cache| {
                if frame == 1 {
                    unpainted_match(cache, scroll_id(), &markdown);
                }

                if frame == checked {
                    pending = Some(
                        cache
                            .search_cache_mut(&scroll_id())
                            .take_pending_scroll_to_active_match(),
                    );
                }
            },
        );

        assert_eq!(pending, Some(expected), "before frame {checked}");
    }
}

/// With the viewport cache on and a document with no paragraph, heading or code
/// block outside a list, a request to scroll to an active match the viewer doesn't
/// find makes the next frame a full render, which drops the request.
///
/// Pins #64.
#[test]
fn scroll_request_without_split_points() {
    let id = Id::unique("search scroll without split points");
    let markdown = "- Line 0\n- [A link](needle)\n";
    let mut counts = Vec::new();
    let mut pending = None;
    scroll_frames_with_id(
        id,
        Viewer::Scrollable {
            viewport_cache: true,
        },
        markdown,
        vec![Vec::new(); 5],
        |frame, cache| {
            counts.push(full_render_count(id));

            if frame == 1 {
                unpainted_match(cache, id, markdown);
            }

            if frame == 4 {
                pending = Some(
                    cache
                        .search_cache_mut(&id)
                        .take_pending_scroll_to_active_match(),
                );
            }
        },
    );

    assert_eq!(counts, [0, 1, 1, 2, 2]);
    assert_eq!(pending, Some(false));
}

/// The number of full renders of the viewer `id` so far.
fn full_render_count(id: Id) -> usize {
    super::super::FULL_RENDER_COUNTS
        .lock()
        .unwrap()
        .get(&id)
        .copied()
        .unwrap_or(0)
}
