//! The search's matching: the regex built from the query and its options, and the
//! source ranges `update_search_matches` finds in the rendered text.

// `[0..3]` is the list of ranges with one match in it, not a range to expand.
#![allow(clippy::single_range_in_vec_init)]

use super::*;
use crate::pulldown::{SearchCache, SplitPoint};
use egui::Pos2;

fn id() -> Id {
    Id::unique("search")
}

/// Runs a search for `query` over `content` and returns the cache.
fn search(content: &str, query: &str, options: SearchOptions) -> CommonMarkCache {
    let mut cache = CommonMarkCache::default();
    *cache.search_query_mut(&id()) = query.to_owned();
    *cache.search_options_mut(&id()) = options;
    cache.update_search_matches(&id(), content);
    cache
}

/// The ranges a search for `query` over `content` finds, with the default options.
fn ranges(content: &str, query: &str) -> Vec<Range<usize>> {
    search(content, query, SearchOptions::empty())
        .search_ranges(&id())
        .to_vec()
}

/// The source text of each range.
fn texts<'a>(content: &'a str, ranges: &[Range<usize>]) -> Vec<&'a str> {
    ranges.iter().map(|r| &content[r.clone()]).collect()
}

/// The matches the regex built from `query` and `options` finds in `haystack`.
fn regex_matches<'a>(query: &str, options: SearchOptions, haystack: &'a str) -> Vec<&'a str> {
    let mut search_cache = SearchCache::default();
    search_cache.search_query = query.to_owned();
    search_cache.search_options = options;
    let regex = build_search_regex(&mut search_cache).expect("the query compiles");
    regex
        .find_iter(haystack)
        .map(|m| m.expect("the regex runs").as_str())
        .collect()
}

fn split_point(src_span: Range<usize>, y: f32) -> SplitPoint {
    SplitPoint {
        event_index: 0,
        vstart: Pos2::new(0.0, y),
        vend: Pos2::new(0.0, y + 10.0),
        src_span,
    }
}

// ── build_search_regex ───────────────────────────────────────────────────────

/// An empty query builds no regex and leaves the error as it was.
///
/// Pins #62.
#[test]
fn empty_query_builds_no_regex() {
    let mut search_cache = SearchCache::default();
    search_cache.search_regex_error = Some("earlier".to_owned());

    assert!(build_search_regex(&mut search_cache).is_none());
    assert_eq!(search_cache.search_regex_error.as_deref(), Some("earlier"));
}

/// With no options the query is literal and ignores case.
///
/// Pins #62.
#[test]
fn default_options_match_literally_and_ignore_case() {
    let haystack = "A.b axb a.B";

    assert_eq!(
        regex_matches("a.b", SearchOptions::empty(), haystack),
        ["A.b", "a.B"]
    );
}

/// `CASE_SENSITIVE` matches only the query's case.
///
/// Pins #62.
#[test]
fn case_sensitive_matches_only_the_same_case() {
    let haystack = "Hello hello HELLO";

    assert_eq!(
        regex_matches("hello", SearchOptions::CASE_SENSITIVE, haystack),
        ["hello"]
    );
}

/// `WHOLE_WORD` matches the query only between word boundaries.
///
/// Pins #62.
#[test]
fn whole_word_skips_matches_inside_words() {
    let haystack = "cat concat cats Cat";

    assert_eq!(
        regex_matches("cat", SearchOptions::WHOLE_WORD, haystack),
        ["cat", "Cat"]
    );
}

/// `REGEX` reads the query as a regex.
///
/// Pins #62.
#[test]
fn regex_option_reads_the_query_as_a_regex() {
    let haystack = "cat cot c.t";

    assert_eq!(
        regex_matches("c.t", SearchOptions::REGEX, haystack),
        ["cat", "cot", "c.t"]
    );
}

/// `REGEX` with `WHOLE_WORD` puts the boundaries around the whole alternation.
///
/// Pins #62.
#[test]
fn whole_word_regex_bounds_every_alternative() {
    let options = SearchOptions::REGEX | SearchOptions::WHOLE_WORD;
    let haystack = "cat dog cats hotdog";

    assert_eq!(regex_matches("cat|dog", options, haystack), ["cat", "dog"]);
}

/// An invalid regex builds no regex and sets the error, and a valid query clears it.
///
/// Pins #62.
#[test]
fn invalid_regex_sets_the_error_until_a_valid_query() {
    let mut search_cache = SearchCache::default();
    search_cache.search_query = "(".to_owned();
    search_cache.search_options = SearchOptions::REGEX;

    assert!(build_search_regex(&mut search_cache).is_none());
    assert!(search_cache.search_regex_error.is_some());

    search_cache.search_query = "()".to_owned();

    assert!(build_search_regex(&mut search_cache).is_some());
    assert_eq!(search_cache.search_regex_error, None);
}

/// Without `REGEX` a query that would be an invalid regex is searched for literally.
///
/// Pins #62.
#[test]
fn literal_query_escapes_regex_syntax() {
    assert_eq!(
        regex_matches("(", SearchOptions::empty(), "a(b("),
        ["(", "("]
    );
}

// ── search_regex_error ───────────────────────────────────────────────────────

/// `search_regex_error` reports the error of an invalid regex and finds no matches.
///
/// Pins #62.
#[test]
fn search_regex_error_reports_an_invalid_regex() {
    let mut cache = search("a (b", "(", SearchOptions::REGEX);

    assert!(cache.search_regex_error(&id()).is_some());
    assert!(cache.search_ranges(&id()).is_empty());

    *cache.search_query_mut(&id()) = "b".to_owned();
    cache.update_search_matches(&id(), "a (b");

    assert_eq!(cache.search_regex_error(&id()), None);
    assert_eq!(cache.search_ranges(&id()), [3..4]);
}

/// A viewer that has run no search has no error.
///
/// Pins #62.
#[test]
fn search_regex_error_is_none_before_a_search() {
    let mut cache = CommonMarkCache::default();

    assert_eq!(cache.search_regex_error(&id()), None);
}

// ── update_search_matches: plain text ────────────────────────────────────────

/// Each match in plain text gets its source range, and the first becomes active.
///
/// Pins #62.
#[test]
fn plain_text_matches_get_their_source_ranges() {
    let content = "foo bar foo";
    let cache = search(content, "foo", SearchOptions::empty());

    assert_eq!(cache.search_ranges(&id()), [0..3, 8..11]);
    assert_eq!(cache.active_match(&id()), Some(0));
}

/// The active range follows the active match, and the search asks for a scroll to it.
///
/// Pins #62.
#[test]
fn a_search_sets_the_active_range_and_scroll_protection() {
    let mut cache = search("foo bar foo", "foo", SearchOptions::empty());
    let search_cache = cache.search_cache_mut(&id());

    assert_eq!(search_cache.active_search_range(), Some(&(0..3)));
    assert_eq!(search_cache.search_scroll_protection, 30);
    assert!(search_cache.take_pending_scroll_to_active_match());
}

/// A search with no match has no active match.
///
/// Pins #62.
#[test]
fn no_match_has_no_active_match() {
    let mut cache = search("foo", "bar", SearchOptions::empty());

    assert!(cache.search_ranges(&id()).is_empty());
    assert_eq!(cache.active_match(&id()), None);
    assert_eq!(cache.search_cache_mut(&id()).active_search_range(), None);
}

/// Emptying the query clears the ranges but keeps the active match.
///
/// Pins #62 and #65.
#[test]
fn empty_query_clears_the_ranges_and_keeps_the_active_match() {
    let mut cache = search("foo foo", "foo", SearchOptions::empty());
    query_and_update(&mut cache, "", "foo foo");

    assert!(cache.search_ranges(&id()).is_empty());
    assert_eq!(cache.active_match(&id()), Some(0));
    assert_eq!(
        cache.search_cache_mut(&id()).active_search_range(),
        Some(&(0..3))
    );
}

/// The viewer's state is kept per id, so a search in one viewer leaves another as it was.
///
/// Pins #62.
#[test]
fn viewers_with_other_ids_have_no_matches() {
    let cache = search("foo", "foo", SearchOptions::empty());

    assert!(cache.search_ranges(&Id::unique("other")).is_empty());
    assert_eq!(cache.active_match(&Id::unique("other")), None);
}

/// Link destinations and heading attributes are not rendered, so they don't match.
///
/// Pins #62.
#[test]
fn unrendered_syntax_does_not_match() {
    let content = "# Section 500 {#section-500}\n\nSee [Section 500](#section-500).";

    assert_eq!(texts(content, &ranges(content, "500")), ["500", "500"]);
}

// ── update_search_matches: the active match after a new query ────────────────

/// A new query makes the first match at or after the active match's start active.
///
/// Pins #62.
#[test]
fn a_new_query_stays_at_the_active_match() {
    let content = "foo foo foo";
    let mut cache = search(content, "foo", SearchOptions::empty());
    cache.go_to_match(&id(), 2);
    query_and_update(&mut cache, "fo", content);

    assert_eq!(cache.active_match(&id()), Some(2));
}

/// With no active match, a search starts from the block at the top of the viewport.
///
/// Pins #62.
#[test]
fn a_fresh_search_starts_at_the_viewport() {
    let content = "foo\n\nfoo\n\nfoo";
    let mut cache = CommonMarkCache::default();
    let vc = viewer_cache(&mut cache, &id());
    vc.split_points = vec![
        split_point(0..3, 0.0),
        split_point(5..8, 20.0),
        split_point(10..13, 40.0),
    ];
    vc.search_cache.last_viewport_top_y = 25.0;
    query_and_update(&mut cache, "foo", content);

    assert_eq!(cache.active_match(&id()), Some(1));
}

/// When no match is at or after the anchor, the first match becomes active.
///
/// Pins #62.
#[test]
fn a_search_past_the_last_match_wraps_to_the_first() {
    let content = "foo\n\nbar";
    let mut cache = CommonMarkCache::default();
    let vc = viewer_cache(&mut cache, &id());
    vc.split_points = vec![split_point(0..3, 0.0), split_point(5..8, 20.0)];
    vc.search_cache.last_viewport_top_y = 20.0;
    query_and_update(&mut cache, "foo", content);

    assert_eq!(cache.active_match(&id()), Some(0));
}

// ── update_search_matches: text split over several events ────────────────────

/// A soft break reads as a space, so a match can span it.
///
/// Pins #62.
#[test]
fn a_match_spans_a_soft_break() {
    let content = "foo\nbar";

    assert_eq!(ranges(content, "foo bar"), [0..7]);
}

/// Text that pulldown-cmark splits into several events is searched as one string.
///
/// Pins #62.
#[test]
fn a_match_spans_text_events() {
    let content = "a &amp; b";
    let found = ranges(content, "a & b");

    assert_eq!(texts(content, &found), ["a &amp; b"]);
}

/// A hard break ends the run, so a match can't span it.
///
/// Pins #62.
#[test]
fn a_hard_break_ends_the_run() {
    assert!(ranges("foo\\\nbar", "foo bar").is_empty());
    assert!(ranges("foo  \nbar", "foo bar").is_empty());
}

/// A paragraph or heading ends the run.
///
/// Pins #62.
#[test]
fn a_block_ends_the_run() {
    assert!(ranges("foo\n\nbar", "foo bar").is_empty());
    assert!(ranges("# foo\nbar", "foo bar").is_empty());
}

// ── update_search_matches: inline formatting ─────────────────────────────────

/// A match spans emphasis, strong and strikethrough markers.
///
/// Pins #62.
#[test]
fn a_match_spans_inline_formatting() {
    let content = "with *one* **two** ~~three~~ four";
    let found = ranges(content, "with one two three four");

    assert_eq!(texts(content, &found), [content]);
}

/// A match spans a link, and the range of inline code counts from its opening
/// backtick.
///
/// Pins #62 and #67.
#[test]
fn a_match_spans_a_link_with_inline_code() {
    let content = "with [`syntect`](url) here";

    // "with " is 0..5 and the code event is 6..15, "`syntect`". The end is 6 plus the
    // seven bytes of "syntect", so it falls on the "t" before the closing backtick.
    assert_eq!(ranges(content, "with syntect"), [0..13]);
}

/// A match inside inline code is offset from the event's start, which is the backtick.
///
/// Pins #62 and #67.
#[test]
fn a_match_in_inline_code_counts_from_the_backtick() {
    let content = "`book` example";

    assert_eq!(ranges(content, "ook"), [1..4]);
    assert_eq!(ranges(content, "book example"), [0..14]);
}

// ── update_search_matches: block quotes and alerts ───────────────────────────

/// An alert's keyword matches as its rendered title, with the keyword's source range.
///
/// Pins #62.
#[test]
fn an_alert_keyword_matches_its_rendered_title() {
    let content = "> [!NOTE]\n> a note";
    let found = ranges(content, "note");

    assert_eq!(texts(content, &found), ["[!NOTE]", "note"]);
}

/// The keyword's source text isn't rendered, so it doesn't match.
///
/// Pins #62.
#[test]
fn an_alert_keyword_does_not_match_its_source() {
    let content = "> [!NOTE]\n> body";

    assert!(ranges(content, "[!note]").is_empty());
}

/// An alert whose title is followed by a blank line decides at the paragraph's end.
///
/// Pins #62.
#[test]
fn an_alert_with_a_blank_line_matches_its_title() {
    let content = "> [!TIP]\n>\n> a tip";
    let found = ranges(content, "tip");

    assert_eq!(texts(content, &found), ["[!TIP]", "tip"]);
}

/// A hard break after the keyword ends the title, as a soft break does.
///
/// Pins #62.
#[test]
fn an_alert_with_a_hard_break_matches_its_title() {
    let content = "> [!WARNING]\\\n> a warning";
    let found = ranges(content, "warning");

    assert_eq!(texts(content, &found), ["[!WARNING]", "warning"]);
}

/// A keyword the bundle doesn't know is plain text and matches where it is.
///
/// Pins #62.
#[test]
fn an_unknown_keyword_matches_as_text() {
    let content = "> [!FOO]\n> foo";
    let found = ranges(content, "foo");

    assert_eq!(texts(content, &found), ["FOO", "foo"]);
}

/// With an empty bundle, a GFM keyword is plain text.
///
/// Pins #62.
#[test]
fn a_keyword_outside_the_bundle_matches_as_text() {
    let content = "> [!NOTE]\n> body";
    let mut cache = CommonMarkCache::default();
    cache.search_cache_mut(&id()).alerts = AlertBundle::empty();
    query_and_update(&mut cache, "note", content);

    assert_eq!(texts(content, cache.search_ranges(&id())), ["NOTE"]);
}

/// The first line of a block quote that is not an alert matches as plain text.
///
/// Pins #62.
#[test]
fn a_block_quote_first_line_matches_as_text() {
    let content = "> foo bar\n> foo";
    let found = ranges(content, "foo");

    assert_eq!(texts(content, &found), ["foo", "foo"]);
    assert_eq!(found, [2..5, 12..15]);
}

/// In the first line of a block quote, each text event is searched on its own, so a
/// match doesn't span inline formatting there.
///
/// Pins #62 and #66.
#[test]
fn a_block_quote_first_line_does_not_join_events() {
    assert!(ranges("> foo *bar*", "foo bar").is_empty());
    assert_eq!(ranges("foo *bar*", "foo bar"), [0..8]);
}

/// A block quote nested in another decides its own alert.
///
/// Pins #62.
#[test]
fn a_nested_block_quote_matches_its_alert() {
    let content = "> outer\n>\n> > [!CAUTION]\n> > inner caution";
    let found = ranges(content, "caution");

    assert_eq!(texts(content, &found), ["[!CAUTION]", "caution"]);
}

/// Text after a block quote starts a run of its own.
///
/// Pins #62.
#[test]
fn text_after_a_block_quote_starts_a_new_run() {
    let content = "foo\n> bar\n\nbaz";

    assert!(ranges(content, "foo bar").is_empty());
    assert!(ranges(content, "bar baz").is_empty());
    assert_eq!(texts(content, &ranges(content, "ba")), ["ba", "ba"]);
}

/// Sets the query and runs the search again.
fn query_and_update(cache: &mut CommonMarkCache, query: &str, content: &str) {
    *cache.search_query_mut(&id()) = query.to_owned();
    cache.update_search_matches(&id(), content);
}
