//! `SearchCache`: moving between matches, and the conversions between source byte
//! offsets and virtual y that the split points of the last full render allow.

use super::*;

/// A search cache with a match at each of `starts`, three bytes long.
fn with_matches(starts: &[usize]) -> SearchCache {
    SearchCache {
        search_ranges: starts.iter().map(|&s| s..s + 3).collect(),
        ..Default::default()
    }
}

fn split_point(src_span: Range<usize>, y: f32) -> SplitPoint {
    SplitPoint {
        event_index: 0,
        vstart: Pos2::new(0.0, y),
        vend: Pos2::new(0.0, y + 10.0),
        src_span,
    }
}

/// Three blocks with gaps between them in the source: 10..20, 30..40 and 50..60, at
/// y 100, 200 and 300.
fn split_points() -> Vec<SplitPoint> {
    vec![
        split_point(10..20, 100.0),
        split_point(30..40, 200.0),
        split_point(50..60, 300.0),
    ]
}

// ── go_to_match ──────────────────────────────────────────────────────────────

/// With no matches `go_to_match` changes nothing.
///
/// Pins #62.
#[test]
fn go_to_match_without_matches_does_nothing() {
    let mut cache = SearchCache::default();
    cache.go_to_match(1);
    cache.go_to_match(-1);

    assert_eq!(cache.active_match(), None);
    assert_eq!(cache.active_search_range(), None);
    assert_eq!(cache.search_scroll_protection, 0);
    assert!(!cache.go_to_match_locked);
    assert!(!cache.take_pending_scroll_to_active_match());
}

/// With no active match, Next goes to the first match and Previous to the last.
///
/// Pins #62.
#[test]
fn go_to_match_without_an_active_match_starts_at_an_end() {
    let mut cache = with_matches(&[0, 10, 20]);
    cache.go_to_match(1);

    assert_eq!(cache.active_match(), Some(0));

    let mut cache = with_matches(&[0, 10, 20]);
    cache.go_to_match(-1);

    assert_eq!(cache.active_match(), Some(2));

    let mut cache = with_matches(&[0, 10, 20]);
    cache.go_to_match(0);

    assert_eq!(cache.active_match(), Some(0));
}

/// `go_to_match` moves forward and backward by `delta`.
///
/// Pins #62.
#[test]
fn go_to_match_moves_by_delta() {
    let mut cache = with_matches(&[0, 10, 20, 30]);
    cache.active_match = Some(1);
    cache.go_to_match(2);

    assert_eq!(cache.active_match(), Some(3));

    cache.go_to_match(-1);

    assert_eq!(cache.active_match(), Some(2));
}

/// `go_to_match` wraps past either end, also by more than the number of matches.
///
/// Pins #62.
#[test]
fn go_to_match_wraps() {
    let mut cache = with_matches(&[0, 10, 20]);
    cache.active_match = Some(2);
    cache.go_to_match(1);

    assert_eq!(cache.active_match(), Some(0));

    cache.go_to_match(-1);

    assert_eq!(cache.active_match(), Some(2));

    cache.go_to_match(7);

    assert_eq!(cache.active_match(), Some(0));

    cache.go_to_match(-4);

    assert_eq!(cache.active_match(), Some(2));
}

/// `go_to_match` sets the active range, asks for a scroll to it, and holds the match
/// against the viewport.
///
/// Pins #62.
#[test]
fn go_to_match_sets_the_active_range_and_locks() {
    let mut cache = with_matches(&[0, 10, 20]);
    cache.go_to_match(-1);

    assert_eq!(cache.active_search_range(), Some(&(20..23)));
    assert_eq!(cache.search_scroll_protection, 30);
    assert!(cache.go_to_match_locked);
    assert!(cache.take_pending_scroll_to_active_match());
    assert!(!cache.take_pending_scroll_to_active_match());
}

/// An active match past the end of the ranges leaves the active range empty.
///
/// Pins #62.
#[test]
fn sync_active_search_range_clears_an_out_of_range_match() {
    let mut cache = with_matches(&[0]);
    cache.set_active_search_range(Some(0..3));
    cache.active_match = Some(4);
    cache.sync_active_search_range();

    assert_eq!(cache.active_search_range(), None);
}

// ── virtual_y_for_byte_offset ────────────────────────────────────────────────

/// With no split points there is no y.
///
/// Pins #62.
#[test]
fn virtual_y_without_split_points_is_none() {
    let cache = SearchCache::default();

    assert_eq!(cache.virtual_y_for_byte_offset(&[], 0), None);
}

/// An offset in a block has the block's top.
///
/// Pins #62.
#[test]
fn virtual_y_in_a_block_is_its_top() {
    let cache = SearchCache::default();
    let points = split_points();

    assert_eq!(cache.virtual_y_for_byte_offset(&points, 10), Some(100.0));
    assert_eq!(cache.virtual_y_for_byte_offset(&points, 35), Some(200.0));
    assert_eq!(cache.virtual_y_for_byte_offset(&points, 59), Some(300.0));
}

/// An offset between blocks, or after the last, has the top of the block before it.
///
/// Pins #62.
#[test]
fn virtual_y_between_blocks_is_the_previous_top() {
    let cache = SearchCache::default();
    let points = split_points();

    assert_eq!(cache.virtual_y_for_byte_offset(&points, 20), Some(100.0));
    assert_eq!(cache.virtual_y_for_byte_offset(&points, 45), Some(200.0));
    assert_eq!(cache.virtual_y_for_byte_offset(&points, 1000), Some(300.0));
}

/// An offset before the first block has the first block's top.
///
/// Pins #62.
#[test]
fn virtual_y_before_the_first_block_is_its_top() {
    let cache = SearchCache::default();

    assert_eq!(
        cache.virtual_y_for_byte_offset(&split_points(), 5),
        Some(100.0)
    );
}

// ── byte_offset_for_virtual_y ────────────────────────────────────────────────

/// With no split points there is no offset.
///
/// Pins #62.
#[test]
fn byte_offset_without_split_points_is_none() {
    let cache = SearchCache::default();

    assert_eq!(cache.byte_offset_for_virtual_y(&[], 0.0), None);
}

/// A y at or below a block's top has the start of the last such block.
///
/// Pins #62.
#[test]
fn byte_offset_is_the_start_of_the_block_above() {
    let cache = SearchCache::default();
    let points = split_points();

    assert_eq!(cache.byte_offset_for_virtual_y(&points, 100.0), Some(10));
    assert_eq!(cache.byte_offset_for_virtual_y(&points, 199.9), Some(10));
    assert_eq!(cache.byte_offset_for_virtual_y(&points, 200.0), Some(30));
    assert_eq!(cache.byte_offset_for_virtual_y(&points, 5000.0), Some(50));
}

/// A y above the first block has the first block's start.
///
/// Pins #62.
#[test]
fn byte_offset_above_the_first_block_is_its_start() {
    let cache = SearchCache::default();

    assert_eq!(
        cache.byte_offset_for_virtual_y(&split_points(), 0.0),
        Some(10)
    );
}

/// The two conversions agree on each block's start and top.
///
/// Pins #62.
#[test]
fn the_conversions_round_trip_at_block_starts() {
    let cache = SearchCache::default();
    let points = split_points();

    for sp in &points {
        let y = cache.virtual_y_for_byte_offset(&points, sp.src_span.start);

        assert_eq!(y, Some(sp.vstart.y));
        assert_eq!(
            cache.byte_offset_for_virtual_y(&points, sp.vstart.y),
            Some(sp.src_span.start)
        );
    }
}

/// The viewport's start is the offset at its recorded top.
///
/// Pins #62.
#[test]
fn viewport_start_is_the_offset_at_its_top() {
    let cache = SearchCache {
        last_viewport_top_y: 250.0,
        ..Default::default()
    };

    assert_eq!(cache.viewport_start_byte_offset(&split_points()), Some(30));
    assert_eq!(cache.viewport_start_byte_offset(&[]), None);
}
