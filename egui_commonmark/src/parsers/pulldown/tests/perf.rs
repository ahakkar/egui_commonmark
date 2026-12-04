use egui::Id;

use crate::parsers::pulldown::*;
use crate::{CommonMarkCache, CommonMarkScrollOptions, CommonMarkViewer};

/// Returns the number of full-document renders recorded for `id`
/// since the process started (or since the entry was first created). Each
/// `id` has its own counter, so parallel tests do not interfere.
fn full_render_count_for(id: Id) -> usize {
    *FULL_RENDER_COUNTS.lock().unwrap().get(&id).unwrap_or(&0)
}

fn big_document() -> String {
    let mut text = String::new();

    for i in 1..=1024_usize {
        text +=
            &format!("\n## Section {i}\n\nThis is section {i}.\n\n```rs\nvec.push({i});\n```\n\n");
    }

    text
}

fn windowed_input() -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        ..Default::default()
    }
}

/// Reproduces a bug where clicking "Next/Previous" was pathologically
/// slow even when the target match was already on the currently visible
/// page, because every call to `scroll_to_active_search_match` forced a
/// full document re-render regardless of visibility.
#[test]
fn clicking_next_on_visible_match_is_fast() {
    let source_id_str = "perf_test_next_click";
    let source_id = Id::unique(source_id_str);
    let doc = big_document();

    // Three matches, all near the very top of the document (sections
    // 1-3), so they're all visible in the initial (unscrolled) viewport.
    let ranges: Vec<std::ops::Range<usize>> = [1, 2, 3]
        .iter()
        .map(|i| {
            let query = format!("This is section {i}.");
            let pos = doc.find(&query).expect("expected to find section text");
            pos..pos + query.len()
        })
        .collect();
    let mut cache = CommonMarkCache::default();
    let search_cache = cache.search_cache_mut(&source_id);
    search_cache.set_search_ranges(ranges.clone());
    search_cache.set_active_search_range(ranges.first().cloned());

    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());

    // Frame 0: cold render, populates page_size/split_points. Not timed.
    let output = ctx.run_ui(windowed_input(), |ui| {
        ui.set_min_height(600.0);
        CommonMarkViewer::new().show_scrollable(
            source_id,
            ui,
            &mut cache,
            &CommonMarkScrollOptions::default().viewport_cache(true),
            &doc,
        );
    });
    output.drop_without_applying_deltas();

    // Now simulate repeatedly clicking "Next", cycling among the 3
    // nearby matches. None of these require scrolling far, so each
    // should resolve within the fast viewport-only path.
    let mut worst: std::time::Duration = std::time::Duration::ZERO;

    for i in 0..12 {
        let active = &ranges[i % ranges.len()];
        let search_cache = cache.search_cache_mut(&source_id);
        search_cache.set_active_search_range(Some(active.clone()));
        search_cache.scroll_to_active_search_match();

        let click_start = std::time::Instant::now();
        let output = ctx.run_ui(windowed_input(), |ui| {
            ui.set_min_height(600.0);
            CommonMarkViewer::new().show_scrollable(
                source_id,
                ui,
                &mut cache,
                &CommonMarkScrollOptions::default().viewport_cache(true),
                &doc,
            );
        });

        output.drop_without_applying_deltas();
        worst = worst.max(click_start.elapsed());
    }

    assert!(
        worst < std::time::Duration::from_millis(500),
        "clicking Next/Previous on an on-screen match should be fast, \
         worst frame took {worst:?}"
    );
}

/// Jumping to a match far outside the current viewport (e.g. near the
/// end of a 1024-section document) must converge via cheap blind-scroll
/// nudges over a few frames, never by forcing a full document re-render.
#[test]
fn jumping_to_offscreen_match_does_not_force_full_render() {
    let source_id_str = "offscreen_match";
    let source_id = Id::unique(source_id_str);
    let doc = big_document();
    let query = "This is section 1000.";
    let pos = doc.find(query).expect("expected to find section text");
    let target = pos..pos + query.len();

    let mut cache = CommonMarkCache::default();
    let search_cache = cache.search_cache_mut(&source_id);
    search_cache.set_search_ranges(vec![target.clone()]);

    // Real fonts, not `FontDefinitions::empty()`: with empty fonts, text
    // rows collapse to a few pixels tall, packing far more pulldown-cmark
    // events into any given viewport-height window than would ever
    // happen with real font metrics, which would make the per-frame
    // timing assertion below meaningless.
    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());

    // The viewer uses its own cache entry (distinct from the search setup
    // above) so this test exercises viewport caching independently.
    let viewer_id = Id::unique("perf_test_offscreen_jump");

    // Frame 0: cold render at the top of the document, populates
    // page_size/split_points.
    let output = ctx.run_ui(windowed_input(), |ui| {
        ui.set_min_height(600.0);
        CommonMarkViewer::new().show_scrollable(
            viewer_id,
            ui,
            &mut cache,
            &CommonMarkScrollOptions::default().viewport_cache(true),
            &doc,
        );
    });
    output.drop_without_applying_deltas();

    let search_cache = cache.search_cache_mut(&source_id);
    search_cache.set_active_search_range(Some(target));
    search_cache.scroll_to_active_search_match();

    let before = full_render_count_for(viewer_id);
    let mut worst = std::time::Duration::ZERO;

    for _ in 0..10 {
        let frame_start = std::time::Instant::now();
        let output = ctx.run_ui(windowed_input(), |ui| {
            ui.set_min_height(600.0);
            CommonMarkViewer::new().show_scrollable(
                viewer_id,
                ui,
                &mut cache,
                &CommonMarkScrollOptions::default().viewport_cache(true),
                &doc,
            );
        });

        output.drop_without_applying_deltas();
        worst = worst.max(frame_start.elapsed());
    }

    let delta = full_render_count_for(viewer_id) - before;

    assert_eq!(
        delta, 0,
        "jumping to an off-screen match must not force a full re-render"
    );
    assert!(
        worst < std::time::Duration::from_millis(250),
        "every frame while converging on an off-screen match should stay cheap, \
         worst frame took {worst:?}"
    );
}

#[test]
fn steady_state_search_does_not_force_full_render_every_frame() {
    let source_id_str = "steady_state_search";
    let source_id = Id::unique(source_id_str);
    let doc = big_document();

    // A handful of matches, similar to a real search with few hits.
    let query = "push(123)";
    let mut ranges = Vec::new();
    let mut start = 0;

    while let Some(pos) = doc[start..].find(query) {
        let s = start + pos;
        ranges.push(s..s + query.len());
        start = s + query.len();
    }

    assert!(
        !ranges.is_empty(),
        "test setup: expected at least one match"
    );

    let mut cache = CommonMarkCache::default();
    let search_cache = cache.search_cache_mut(&source_id);
    search_cache.set_search_ranges(ranges.clone());
    search_cache.set_active_search_range(ranges.first().cloned());

    // Note: `scroll_to_active_search_match()` is deliberately NOT called here;
    // we're testing the steady state where matches exist but no scroll/jump
    // has been requested (e.g. the user has merely typed a query).

    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::empty());

    // Each test uses its own `source_id`, so `full_render_count_for()` is
    // keyed per source and cannot be polluted by other tests running in
    // parallel.
    let viewer_id = Id::unique("perf_test_doc");
    let before = full_render_count_for(viewer_id);
    const FRAMES: usize = 5;

    for _ in 0..FRAMES {
        let output = ctx.run_ui(windowed_input(), |ui| {
            ui.set_min_height(600.0);
            CommonMarkViewer::new().show_scrollable(
                viewer_id,
                ui,
                &mut cache,
                &CommonMarkScrollOptions::default().viewport_cache(true),
                &doc,
            );
        });
        output.drop_without_applying_deltas();
    }

    let delta = full_render_count_for(viewer_id) - before;
    assert!(
        delta <= 1,
        "expected at most 1 full render across {FRAMES} steady-state frames, got {delta}"
    );
}
