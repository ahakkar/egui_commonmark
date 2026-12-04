use std::borrow::ToOwned;
use std::iter::Peekable;
use std::ops::Range;

use crate::{CommonMarkCache, CommonMarkOptions};

#[cfg(feature = "regex")]
use egui::RichText;
use egui::{self, Id, Pos2, TextStyle, Ui};

use crate::List;
use egui_commonmark_backend::elements::*;
use egui_commonmark_backend::misc::*;
use egui_commonmark_backend::pulldown::*;
#[cfg(feature = "regex")]
use egui_commonmark_backend::search::search_intervals;
use pulldown_cmark::{CowStr, HeadingLevel};

/// Spacing between blocks, following GitHub's layout: a block has one gap below it
/// and none above it, so two blocks are one gap apart and gaps never stack.
///
/// [`newline`] ends the row when the row has content, and adds an empty row when it
/// does not. A block ends its row before it starts, and asks for a gap when it ends.
/// The gap is only added when the next block or inline content starts, so the last
/// block in a list item or block quote, or in the document, adds no gap.
struct Newline {
    /// Whether nothing has been rendered yet.
    is_document_start: bool,
    /// Whether the current row has content, so that a block has to end it first.
    row_has_content: bool,
    /// Whether the previous block asked for a gap before whatever comes next.
    wants_gap: bool,
    /// Whether a block ends its own row as soon as it ends. False within a list,
    /// where the row ends when the next item starts instead: a newline at the end of
    /// a list item would make the item's `Ui` a row taller.
    should_end_newline: bool,
    /// `should_end_newline` from before each open outermost list or footnote
    /// definition, to restore when it ends: false in a block quote.
    saved_should_end_newline: Vec<bool>,
    /// only false when the widget is the last one.
    should_end_newline_forced: bool,
}

impl Default for Newline {
    fn default() -> Self {
        Self {
            is_document_start: true,
            row_has_content: false,
            wants_gap: false,
            should_end_newline: true,
            saved_should_end_newline: Vec::new(),
            should_end_newline_forced: true,
        }
    }
}

impl Newline {
    /// Ends the current row, if it has content.
    pub fn end_line(&mut self, ui: &mut Ui) {
        if self.row_has_content {
            newline(ui);
            self.row_has_content = false;
        }
    }

    /// Starts a block on a row of its own, a gap below the previous block.
    pub fn start_block(&mut self, ui: &mut Ui) {
        self.end_line(ui);
        if self.wants_gap {
            newline(ui);
            self.wants_gap = false;
        }
    }

    /// Starts a block on a row of its own, `gap` below the previous row, unless the
    /// previous block asked for a full gap.
    pub fn start_block_after(&mut self, ui: &mut Ui, gap: f32) {
        if gap > 0.0 && self.row_has_content && !self.wants_gap {
            // A `"\n"` label can only add whole rows, but ending the row can add
            // any spacing below it.
            let item_spacing = ui.spacing().item_spacing.y;
            ui.spacing_mut().item_spacing.y = gap;
            ui.end_row();
            ui.spacing_mut().item_spacing.y = item_spacing;
            // `end_row` leaves the new row with no height
            ui.set_row_height(ui.text_style_height(&TextStyle::Body));
            self.row_has_content = false;
        }
        self.start_block(ui);
    }

    /// Ends a block.
    pub fn end_block(&mut self, ui: &mut Ui) {
        if self.should_end_newline && self.should_end_newline_forced {
            self.end_line(ui);
        }
        self.wants_gap = true;
    }

    /// Call after adding a block's widget, such as a table, to the current row.
    pub fn added_widget(&mut self) {
        self.row_has_content = true;
    }

    /// Call before adding inline content to the current row.
    pub fn content(&mut self, ui: &mut Ui) {
        if self.wants_gap {
            // Inline content after a block, such as text after a code block in a
            // tight list item.
            self.start_block(ui);
        }
        self.row_has_content = true;
    }

    /// The state to resume rendering in after a top-level block has ended.
    pub fn resume_after_block(&mut self) {
        self.is_document_start = false;
        self.row_has_content = false;
        self.wants_gap = true;
    }
}

#[derive(Default)]
struct DefinitionList {
    is_def_list_def: bool,
}

pub struct CommonMarkViewerInternal {
    curr_table: usize,
    text_style: Style,
    list: List,
    link: Option<Link>,
    image: Option<Image>,
    line: Newline,
    code_block: Option<CodeBlock>,

    /// Only populated if the html_fn option has been set
    html_block: String,
    is_list_item: bool,
    def_list: DefinitionList,
    is_table: bool,
    /// Whether the cells being drawn are in a table's header row and are strong
    /// because of [`CommonMarkOptions::table_header_strong`]. Strong text in them
    /// stays strong after its end tag.
    is_strong_table_head: bool,
    is_blockquote: bool,
    checkbox_events: Vec<CheckboxClickEvent>,
    deferred_scroll_to_heading: Option<String>,
    /// Set during a full render if any image rendered at zero height (texture
    /// still loading). When true, split points are discarded and the full render
    /// repeats next frame until all images have stable heights.
    any_image_loading: bool,
    /// Taken from [`ScrollCache::take_pending_scroll_to_active_match`] at
    /// the start of a render pass. When true, the renderer scrolls to (and
    /// centers) the active search match the moment it is found, then clears
    /// this flag so it only happens once per pass.
    want_scroll_to_active_match: bool,
    /// Screen-space y of the document content origin for this render pass,
    /// captured once at the top of `show()`. Subtracting this from any
    /// widget's screen y gives a scroll-independent virtual y.
    content_origin_y: f32,
    /// `(global_match_index, virtual_y)` pairs accumulated across all
    /// `event_text` calls during this render pass. Flushed into
    /// `SearchCache` [`CommonMarkCache`] at the end of `show()` (non-scrollable path only).
    search_match_ys_scratch: Vec<(usize, f32)>,
}

pub(crate) struct CheckboxClickEvent {
    pub(crate) checked: bool,
    pub(crate) span: Range<usize>,
}

impl CommonMarkViewerInternal {
    pub fn new() -> Self {
        Self {
            curr_table: 0,
            text_style: Style::default(),
            list: List::default(),
            link: None,
            image: None,
            line: Newline::default(),
            is_list_item: false,
            def_list: Default::default(),
            code_block: None,
            html_block: String::new(),
            is_table: false,
            is_strong_table_head: false,
            is_blockquote: false,
            checkbox_events: Vec::new(),
            deferred_scroll_to_heading: None,
            any_image_loading: false,
            want_scroll_to_active_match: false,
            content_origin_y: 0.0,
            search_match_ys_scratch: Vec::new(),
        }
    }
}

fn parser_options_extras(
    is_math_enabled: bool,
    is_scroll_to_heading_enabled: bool,
) -> pulldown_cmark::Options {
    let mut result = parser_options();
    if is_math_enabled {
        result |= pulldown_cmark::Options::ENABLE_MATH;
    }
    if is_scroll_to_heading_enabled {
        result |= pulldown_cmark::Options::ENABLE_HEADING_ATTRIBUTES;
    }
    result
}

/// Tracks how many full-document renders have been performed for each
/// `show_scrollable` source, keyed by `split_points_id`. Only compiled in
/// test builds; used by the perf-regression tests below to assert that the
/// cheap viewport-only path is taken once split points have been populated.
/// Because each source uses its own key, tests that run in parallel do not
/// interfere with each other's counts.
#[cfg(test)]
static FULL_RENDER_COUNTS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<Id, usize>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

impl CommonMarkViewerInternal {
    /// Be aware that this acquires egui::Context internally.
    /// If split Id is provided then split points will be populated
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        text: &str,
        split_points_id: Option<Id>,
    ) -> (egui::InnerResponse<()>, Vec<CheckboxClickEvent>) {
        #[cfg(test)]
        if let Some(sid) = split_points_id {
            *FULL_RENDER_COUNTS.lock().unwrap().entry(sid).or_insert(0) += 1;
        }

        let max_width = options.max_width(ui);

        // Determine the effective id for split-point recording this frame.
        // `show_scrollable`'s full render passes its `source_id` as `split_points_id`
        // and always records.
        // `show_with_id` stores its `source_id` in `CommonMarkOptions` and rebuilds
        // only when the available width changes; stable frames reuse cached split points.
        let record_id: Option<Id> = split_points_id.or_else(|| {
            options.source_id.and_then(|id| {
                let vc = viewer_cache(cache, &id);
                let needs_rebuild =
                    vc.split_points.is_empty() || (vc.available_size.x - max_width).abs() > 0.5;
                if needs_rebuild {
                    vc.split_points.clear();
                    vc.heading_y_positions.clear();
                    vc.available_size.x = max_width;
                    Some(id)
                } else {
                    None // existing split points are still valid; skip re-recording
                }
            })
        });

        self.any_image_loading = false;

        // Take the pending scroll-to-active-match every frame, not only on
        // rebuild frames (when record_id is Some). On steady-state frames
        // record_id is None (split points are cached) but the user may have
        // just pressed Next/Prev, so we must still honour the request.
        #[cfg(feature = "regex")]
        {
            let scroll_source_id = split_points_id.or(options.source_id);
            self.want_scroll_to_active_match = scroll_source_id.is_some_and(|id| {
                viewer_cache(cache, &id)
                    .search_cache
                    .take_pending_scroll_to_active_match()
            });
            self.search_match_ys_scratch.clear();
        }

        let layout = egui::Layout::left_to_right(egui::Align::BOTTOM).with_main_wrap(true);

        let re = ui.allocate_ui_with_layout(egui::vec2(max_width, 0.0), layout, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let height = ui.text_style_height(&TextStyle::Body);
            ui.set_row_height(height);

            // Do a full render
            let content_origin_y = self.full_render(cache, options, text, record_id, max_width, ui);

            {
                let vc = viewer_cache(cache, &options.source_id.unwrap_or(Id::NULL));
                // deferral to make it consistent no matter whether the target is before or after the link
                *vc.scroll_to_id_target_mut() = self.deferred_scroll_to_heading.take();
            }

            if let Some(source_id) = split_points_id {
                if self.any_image_loading {
                    // Images are still loading — split points are unreliable.
                    // Discard and leave page_size = None so the full render repeats
                    // next frame (the image loader triggers the repaint automatically).
                    let vc = viewer_cache(cache, &source_id);
                    vc.split_points.clear();
                    vc.heading_y_positions.clear();
                } else {
                    let final_y = ui.next_widget_position().y;
                    viewer_cache(cache, &source_id).page_size =
                        Some(egui::vec2(max_width, final_y - content_origin_y));
                }
            } else {
                // Non-scrollable show() path: flush the per-match virtual-y positions
                // and the current viewport top so that callers can sync the active
                // match after the user scrolls.
                #[cfg(feature = "regex")]
                {
                    let viewport_top_y = ui.clip_rect().min.y - content_origin_y;
                    let viewport_height = ui.clip_rect().height();
                    let vc = viewer_cache(cache, &options.source_id.unwrap_or(Id::NULL));
                    vc.search_cache.update_show_viewport(
                        self.search_match_ys_scratch.drain(..),
                        viewport_top_y,
                        viewport_height,
                    );
                    // For show_with_id: keep the ViewerCache's viewport position in sync
                    // so that `viewport_start_byte_offset` returns the current scroll location.
                    vc.search_cache.last_viewport_top_y = viewport_top_y;
                }
            }
        });

        (re, std::mem::take(&mut self.checkbox_events))
    }

    /// Perform a full render of the document.
    fn full_render(
        &mut self,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions<'_>,
        text: &str,
        record_id: Option<Id>,
        max_width: f32,
        ui: &mut Ui,
    ) -> f32 {
        let mut events = pulldown_cmark::Parser::new_ext(
            text,
            parser_options_extras(options.math_fn.is_some(), options.enable_scroll_to_heading),
        )
        .into_offset_iter()
        .enumerate()
        .peekable();

        // Screen-space Y of the content origin. Subtracting this from any
        // cursor position gives virtual (content-relative) Y comparable to
        // `viewport.min/max.y` from `show_viewport`.
        let content_origin_y = ui.next_widget_position().y;
        self.content_origin_y = content_origin_y;

        // Cursor at the visual top of the current block, captured at
        // `Start(Block)` so that `vstart` reflects the block top, not its bottom.
        let mut block_start_position: Option<Pos2> = None;
        // Source byte offset paired with block_start_position, so split
        // points can also record each block's source span (used to
        // locate search matches without a fresh full render).
        let mut block_start_src: Option<usize> = None;

        while let Some((index, (e, src_span))) = events.next() {
            let start_position = ui.next_widget_position();

            let is_safe_block_start = !self.list.is_inside_a_list()
                && matches!(
                    e,
                    pulldown_cmark::Event::Start(
                        pulldown_cmark::Tag::Paragraph
                            | pulldown_cmark::Tag::Heading { .. }
                            | pulldown_cmark::Tag::CodeBlock(_)
                    )
                );
            if is_safe_block_start {
                block_start_position = Some(start_position);
                block_start_src = Some(src_span.start);
            }

            // Record virtual Y for each named heading so the viewport path
            // can jump to headings that are outside the rendered slice.
            if let (
                Some(sid),
                pulldown_cmark::Event::Start(pulldown_cmark::Tag::Heading { id: Some(id), .. }),
            ) = (record_id, &e)
            {
                viewer_cache(cache, &sid)
                    .heading_y_positions
                    .insert(id.to_string(), ui.cursor().min.y - content_origin_y);
            }

            // Only record split points at clean, top-level block boundaries
            // where the renderer has no pending state and can restart safely.
            let is_safe_block_end = !self.list.is_inside_a_list()
                && matches!(
                    e,
                    pulldown_cmark::Event::End(
                        pulldown_cmark::TagEnd::Paragraph
                            | pulldown_cmark::TagEnd::Heading { .. }
                            | pulldown_cmark::TagEnd::CodeBlock
                    )
                );

            if events.peek().is_none() {
                self.line.should_end_newline_forced = false;
            }

            let block_end_src = src_span.end;
            self.process_event(ui, &mut events, e, src_span, cache, options, max_width);

            if let Some(source_id) = record_id
                && is_safe_block_end
            {
                let vc = viewer_cache(cache, &source_id);
                let end_position = ui.next_widget_position();

                let split_point_exists = vc.split_points.iter().any(|sp| sp.event_index == index);

                if !split_point_exists {
                    // Use `block_start_position` (`Start` event) not `start_position`
                    // (cursor just before `End`) so that `vstart` is the block top.
                    let raw_vstart = block_start_position.take().unwrap_or(start_position);
                    let vstart = egui::pos2(raw_vstart.x, raw_vstart.y - content_origin_y);
                    let vend = egui::pos2(end_position.x, end_position.y - content_origin_y);
                    let src_span = block_start_src.take().unwrap_or(block_end_src)..block_end_src;
                    vc.split_points.push(SplitPoint {
                        event_index: index,
                        vstart,
                        vend,
                        src_span,
                    });
                }
            }

            if index == 0 {
                self.line.is_document_start = false;
            }
        }
        content_origin_y
    }

    fn create_scroll_area(
        scroll_id: Id,
        scroll_options: &crate::CommonMarkScrollOptions,
    ) -> egui::ScrollArea {
        let mut scroll_area = egui::ScrollArea::new([scroll_options.horizontal_scrolling, true])
            .id_salt(scroll_id)
            // Elements have different widths, so the scroll area cannot try to shrink to the
            // content, as that will mean that the scroll bar will move when loading elements
            // with different widths.
            .auto_shrink([false, true])
            .scroll_source(scroll_options.scroll_source)
            .wheel_scroll_multiplier(scroll_options.wheel_scroll_multiplier);

        if let Some(margin) = scroll_options.content_margin {
            scroll_area = scroll_area.content_margin(margin);
        }

        scroll_area
    }

    pub(crate) fn show_scrollable(
        &mut self,
        source_id: Id,
        ui: &mut egui::Ui,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        scroll_options: &crate::CommonMarkScrollOptions,
        text: &str,
    ) {
        let available_size = ui.available_size();
        let scroll_id = source_id.with("_scroll_area");

        if !scroll_options.use_viewport_cache {
            // Full-document render every frame; egui clips what is off-screen.
            // Split points are maintained for `viewport_start_byte_offset` (search
            // anchoring), rebuilt only on width change — matching egui's own
            // galley-cache invalidation and the `show_with_id` path.
            let needs_rebuild = {
                let vc = viewer_cache(cache, &source_id);
                vc.page_size = None;
                vc.heading_y_positions.clear(); // not used in this path
                let rebuild = vc.split_points.is_empty()
                    || (vc.available_size.x - available_size.x).abs() > 0.5;
                if rebuild {
                    vc.split_points.clear();
                    vc.available_size.x = available_size.x;
                }
                rebuild
            };

            Self::create_scroll_area(scroll_id, scroll_options).show(ui, |ui| {
                // Capture viewport top before content is placed; `clip_rect`
                // already reflects the current scroll position.
                #[cfg(feature = "regex")]
                let viewport_top_y = ui.clip_rect().min.y - ui.next_widget_position().y;
                let vc = viewer_cache(cache, &source_id);
                apply_pending_scroll_delta(vc, ui);
                let sid = if needs_rebuild { Some(source_id) } else { None };

                self.show(ui, cache, options, text, sid);

                if needs_rebuild {
                    // `show()` sets page_size as a side-effect of receiving
                    // `Some(source_id)`; clear it so the next frame still
                    // takes this full-render path, not the viewport-slice one.
                    viewer_cache(cache, &source_id).page_size = None;
                }

                // Keep last_viewport_top_y in sync for viewport_start_byte_offset.
                #[cfg(feature = "regex")]
                {
                    viewer_cache(cache, &source_id)
                        .search_cache
                        .last_viewport_top_y = viewport_top_y;
                }
            });
            return;
        }

        // If the viewer cache is invalidated, force a full render.
        // Extract page_size in a short scope so `cache` is free for the else closure.
        let page_size = viewer_cache(cache, &source_id).page_size;
        let Some(page_size) = page_size else {
            Self::create_scroll_area(scroll_id, scroll_options).show(ui, |ui| {
                apply_pending_scroll_delta(viewer_cache(cache, &source_id), ui);
                self.show(ui, cache, options, text, Some(source_id));
            });

            viewer_cache(cache, &source_id).available_size = available_size;
            return;
        };

        // Try to fulfil a pending scroll-to-active-match directly from the
        // slice we're about to render: if the match is already visible (the
        // common case, e.g. stepping through nearby results), the per-widget
        // rendering code below finds it and scrolls precisely, with no extra
        // cost. If it isn't in the rendered slice, `pending_match_scroll_y`
        // (below) provides a cheap blind scroll toward its approximate
        // position using data already collected by the last full render —
        // this never requires re-rendering the whole document.
        #[cfg(feature = "regex")]
        {
            self.want_scroll_to_active_match = viewer_cache(cache, &source_id)
                .search_cache
                .take_pending_scroll_to_active_match();
        }

        let events = pulldown_cmark::Parser::new_ext(
            text,
            parser_options_extras(options.math_fn.is_some(), options.enable_scroll_to_heading),
        )
        .into_offset_iter()
        .collect::<Vec<_>>();

        let num_rows = events.len();

        // Resolve any pending TOC scroll via the cached heading positions so that
        // navigation works even when the target is outside the rendered slice.
        let pending_scroll_y: Option<f32> = {
            let vc = viewer_cache(cache, &source_id);
            let slug_owned = vc.scroll_to_id_target().map(ToOwned::to_owned);
            slug_owned.as_ref().and_then(|slug| {
                if let Some(&y) = vc.heading_y_positions.get(slug) {
                    vc.scroll_to_id_target_mut().take();
                    Some(y)
                } else {
                    None
                }
            })
        };
        let pending_delta = {
            let vc = viewer_cache(cache, &source_id);
            std::mem::replace(&mut vc.pending_scroll_delta, egui::Vec2::ZERO)
        };

        // Virtual Y of the active match used to decide whether a blind scroll is needed
        // before the slice renders.
        //
        // Prefer the precise per-match Y recorded during the *previous* frame's render
        // (`search_match_virtual_ys`). That value is exact for any match that was on
        // screen last frame — including matches deep inside tall code blocks, where
        // `virtual_y_for_byte_offset` only returns the block-top Y. We avoid using
        // the block-top Y because it triggers a spurious blind scroll to the top of
        // the block followed by a second scroll to the match, producing a distracting
        // animation of scrolling to the previous page then back.
        //
        // Fall back to the block-level split-point approximation only when
        // the match was not rendered last frame (Y stored as NEG_INFINITY).
        // All viewer-cache data needed before the viewport render has been extracted
        // into owned/copied values above. `cache` now has no long-lived borrows, so
        // the closures below can capture it directly and also call viewer_cache()
        // inside short-lived scopes.
        #[cfg(feature = "regex")]
        let pending_match_scroll_y: Option<f32> = if self.want_scroll_to_active_match {
            let vc = viewer_cache(cache, &source_id);
            let search_cache = &vc.search_cache;
            let precise_y = search_cache
                .active_match()
                .and_then(|i| search_cache.search_match_virtual_ys().get(i).copied())
                .filter(|&y| y > 0.0);
            if precise_y.is_some() {
                precise_y
            } else {
                search_cache
                    .active_search_range()
                    .map(|r| r.start)
                    .and_then(|start| {
                        search_cache.virtual_y_for_byte_offset(&vc.split_points, start)
                    })
            }
        } else {
            None
        };

        Self::create_scroll_area(scroll_id, scroll_options).show_viewport(ui, |ui, viewport| {
            if let Some(y) = pending_scroll_y {
                // heading_y_positions stores virtual y (content-relative, 0 = top).
                // Inside show_viewport, next_widget_position().y = screen_top − scroll.
                // scroll_to_rect with Align::TOP sets new_scroll = y. ✓
                let r = egui::Rect::from_min_size(
                    egui::pos2(0.0, ui.next_widget_position().y + y),
                    egui::Vec2::ZERO,
                );
                ui.scroll_to_rect(r, Some(egui::Align::TOP));
            }

            #[cfg(feature = "regex")]
            Self::scroll_with_animation(ui, viewport, pending_match_scroll_y);

            if pending_delta != egui::Vec2::ZERO {
                ui.scroll_with_delta(pending_delta);
            }

            ui.set_height(page_size.y);
            let layout = egui::Layout::left_to_right(egui::Align::BOTTOM).with_main_wrap(true);

            let max_width = options.max_width(ui);
            ui.allocate_ui_with_layout(egui::vec2(max_width, 0.0), layout, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;

                // Compute the slice parameters and release the viewer_cache borrow
                // before the push_id closure so that `cache` is freely accessible
                // inside it.
                let viewport_height = viewport.max.y - viewport.min.y;
                let render_below = viewport.max.y + viewport_height;
                let (skip_height, skip_count, take_count) = {
                    let vc = viewer_cache(cache, &source_id);
                    #[cfg(feature = "regex")]
                    {
                        let search_cache = &mut vc.search_cache;
                        search_cache.last_viewport_top_y = viewport.min.y;
                        search_cache.last_viewport_height = viewport_height;
                    }
                    let preceding_split = vc
                        .split_points
                        .iter()
                        .rfind(|sp| sp.vend.y < viewport.min.y)
                        .cloned();
                    let first_vend = preceding_split.as_ref().map_or(Pos2::ZERO, |sp| sp.vend);
                    let last_event_index = vc
                        .split_points
                        .iter()
                        .find(|sp| sp.vstart.y > render_below)
                        .map_or(num_rows, |sp| sp.event_index);
                    let skip_height = first_vend.y.max(0.0);
                    // When a preceding split was found, its End(Block) is already
                    // accounted for in skip_height — re-processing it would add a
                    // duplicate newline. Start from the next event instead.
                    let (skip_count, take_count) = if let Some(sp) = preceding_split {
                        self.line.resume_after_block();
                        // last_event_index should always be >= event_index because
                        // split-points are ordered, but guard against stale
                        // cache or tiny documents producing an underflow.
                        let take = last_event_index.saturating_sub(sp.event_index);
                        (sp.event_index + 1, take)
                    } else {
                        (0, last_event_index)
                    };
                    (skip_height, skip_count, take_count)
                }; // viewer_cache borrow released here

                // Set `content_origin_y` to the screen Y of virtual-Y = 0 (the
                // document top) for this frame. This makes match Ys recorded
                // by `event_text` comparable with `viewport.min.y` (the virtual
                // scroll offset). Matches in the rendered slice get their
                // exact pixel Y; those outside get the default 0.0 and are
                // treated as not-in-viewport by `sync_scrollable_active_match`.
                self.content_origin_y = ui.clip_rect().min.y - viewport.min.y;
                self.search_match_ys_scratch.clear();

                let mut events = events
                    .into_iter()
                    .enumerate()
                    .skip(skip_count)
                    .take(take_count)
                    .peekable();

                // Give the viewport render a distinct widget parent_id namespace
                // so that egui's warn_if_rect_changes_id check never fires.
                //
                // The check fires when the same screen rect has different widget
                // IDs *and* at least one widget shares a parent_id between
                // consecutive frames.  Widget IDs within this push_id scope are
                // counter-based (sequential from 0 each frame).  The counter
                // resets at the start of each rendered slice, so when skip_count
                // advances by 1 (viewport crosses a split-point boundary), every
                // widget in the visible overlap shifts its ID by 1 — same rect,
                // same parent_id, different ID → warning fires.
                //
                // Fix: bake skip_count into the push_id salt.  Consecutive frames
                // with different skip_count values get different parent_ids, so the
                // parent_id match condition is never met.  When skip_count is
                // stable (viewport moves within a split-point interval), the same
                // slice renders with identical counter values → same IDs → no
                // warning then either.
                //
                // The salt tuple also differs from the full-render path's implicit
                // parent (no push_id), so the transition-frame guard from the
                // full→viewport fix remains intact.
                //
                // IMPORTANT: push_id must be called BEFORE allocate_space so that
                // the cursor is still at (0, 0) — the left edge of a full-width
                // row.  Calling it after allocate_space leaves the cursor at
                // (max_width, …) (right edge), making available_rect_before_wrap()
                // return near-zero width and collapsing all content to a thin strip.
                ui.push_id(("__cm_viewport", skip_count), |ui| {
                    // Skip over off-screen content by reserving its vertical space.
                    // Full width is essential: a narrower allocation would leave
                    // the cursor mid-row, misaligning the first visible block.
                    ui.allocate_space(egui::vec2(max_width, skip_height));

                    // If this pass will be discarded (blind scroll toward an
                    // off-screen search match), skip expensive widget rendering
                    // entirely. The space allocation above is still needed so
                    // that egui has the correct total height for scroll
                    // calculations. `want_scroll_to_active_match` stays true,
                    // so `retry_scroll_to_active_match` below re-arms the flag
                    // for pass 2, which renders normally at the new offset.
                    if !ui.ctx().will_discard() {
                        while let Some((i, (e, src_span))) = events.next() {
                            if events.peek().is_none() {
                                self.line.should_end_newline_forced = false;
                            }
                            self.process_event(
                                ui,
                                &mut events,
                                e,
                                src_span,
                                cache,
                                options,
                                max_width,
                            );
                            if i == 0 {
                                self.line.is_document_start = false;
                            }
                        }

                        // Mirror `show()`'s deferred flush so that clicking a #fragment
                        // link while in the viewport path triggers a scroll next frame.
                        // Borrow vc fresh here: `cache` is free now that the
                        // process_event loop above has finished using it.
                        let vc = viewer_cache(cache, &source_id);
                        *vc.scroll_to_id_target_mut() = self.deferred_scroll_to_heading.take();

                        // Flush the per-match virtual-Y positions collected by
                        // `event_text` into the cache, exactly as the non-scrollable
                        // show() path does. Skipped on discarded frames (blind scroll
                        // toward an off-screen match) since no widgets rendered.
                        #[cfg(feature = "regex")]
                        vc.search_cache.update_show_viewport(
                            self.search_match_ys_scratch.drain(..),
                            viewport.min.y,
                            viewport_height,
                        );
                    }
                });
            });
        });

        // If any image in this render reported zero height, split points are stale.
        // Discard them so the next frame falls back to a full render.
        if self.any_image_loading {
            let vc = viewer_cache(cache, &source_id);
            vc.page_size = None;
            vc.split_points.clear();
            vc.heading_y_positions.clear();
        }

        // The active match wasn't inside the slice we just rendered. Re-arm
        // the request (bounded — see `retry_scroll_to_active_match`); the
        // blind scroll toward its approximate position (recomputed fresh
        // next frame from `pending_match_scroll_y`) should bring it into a
        // rendered slice within a frame or two, entirely within the cheap
        // viewport-only path. We only ever fall back to a full render if
        // there are no split points at all to approximate a position from
        // (e.g. a document with no top-level paragraphs/headings/code
        // blocks), which is the same data a full render would need to
        // populate anyway.
        #[cfg(feature = "regex")]
        if self.want_scroll_to_active_match {
            let vc = viewer_cache(cache, &source_id);
            if vc.search_cache.retry_scroll_to_active_match() && vc.split_points.is_empty() {
                vc.page_size = None;
            }
        }

        // Invalidate the cache when the available *width* changes (e.g. window resize).
        // Height changes — such as the search bar or TOC panel opening/closing —
        // do not affect split points or `page_size`: text wrapping only depends on
        // width, so a height-only change must never force a full render, especially on
        // a large document.
        {
            let vc = viewer_cache(cache, &source_id);
            let width_changed = (available_size.x - vc.available_size.x).abs() > 0.5;
            vc.available_size = available_size; // always keep Y bookkeeping current
            if width_changed {
                vc.page_size = None;
                vc.split_points.clear();
                vc.heading_y_positions.clear();
            }
        }
    }

    #[cfg(feature = "regex")]
    fn scroll_with_animation(ui: &Ui, viewport: egui::Rect, pending_match_scroll_y: Option<f32>) {
        if let Some(y) = pending_match_scroll_y
            && (y < viewport.min.y || y > viewport.max.y)
        {
            // The match's approximate block isn't in view yet.
            // Scroll to its approximate position immediately (no
            // animation) and request a discard so this pass is never
            // shown to the user. In pass 2 the scroll area begins with
            // the offset already committed, so the viewport lands on
            // the target; the per-widget code below then finds the
            // exact match and refines the scroll precisely.
            //
            // Using ScrollAnimation::none() is essential: the
            // animated default takes 0.1–0.3 s, but consecutive
            // passes within the same run_dyn loop share nearly the
            // same timestamp, so the animation would not progress and
            // pass 2's viewport would still be at the old position.
            let r = egui::Rect::from_min_size(
                egui::pos2(0.0, ui.next_widget_position().y + y),
                egui::Vec2::ZERO,
            );
            ui.scroll_to_rect_animation(
                r,
                Some(egui::Align::Center),
                egui::style::ScrollAnimation::none(),
            );
            ui.ctx().request_discard("scroll to active search match");
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn process_event<'e>(
        &mut self,
        ui: &mut Ui,
        events: &mut Peekable<impl Iterator<Item = EventIteratorItem<'e>>>,
        event: pulldown_cmark::Event,
        src_span: Range<usize>,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        max_width: f32,
    ) {
        self.event(ui, event, src_span, cache, options, max_width);

        self.def_list_def_wrapping(events, max_width, cache, options, ui);
        self.item_list_wrapping(events, max_width, cache, options, ui);
        self.table(events, cache, options, ui, max_width);
        self.blockquote(events, max_width, cache, options, ui);
    }

    fn def_list_def_wrapping<'e>(
        &mut self,
        events: &mut Peekable<impl Iterator<Item = EventIteratorItem<'e>>>,
        max_width: f32,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        ui: &mut Ui,
    ) {
        if self.def_list.is_def_list_def {
            self.def_list.is_def_list_def = false;

            let item_events = delayed_events(events, |tag| {
                matches!(tag, pulldown_cmark::TagEnd::DefinitionListDefinition)
            });

            let mut events_iter = item_events.into_iter().enumerate().peekable();

            // The definition starts on the row below its title
            self.line.end_line(ui);

            // Process a single event separately so that we do not insert spaces where we do not
            // want them
            if let Some((_, (e, src_span))) = events_iter.next() {
                self.process_event(ui, &mut events_iter, e, src_span, cache, options, max_width);
            }

            self.line.content(ui);
            ui.label(" ".repeat(options.indentation_spaces));
            let should_end_newline = std::mem::replace(&mut self.line.should_end_newline, false);
            // The content starts at the start of a row of its own `Ui`
            self.line.row_has_content = false;
            // Required to ensure that the content is aligned with the indentation
            ui.horizontal_wrapped(|ui| {
                while let Some((_, (e, src_span))) = events_iter.next() {
                    self.process_event(
                        ui,
                        &mut events_iter,
                        e,
                        src_span,
                        cache,
                        options,
                        max_width,
                    );
                }
            });
            self.line.should_end_newline = should_end_newline;
            self.line.added_widget();
            self.line.end_block(ui);
        }
    }

    fn item_list_wrapping<'e>(
        &mut self,
        events: &mut impl Iterator<Item = EventIteratorItem<'e>>,
        max_width: f32,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        ui: &mut Ui,
    ) {
        if self.is_list_item {
            self.is_list_item = false;

            let item_events = delayed_events_list_item(events);
            // pulldown-cmark wraps the text of a list item in a paragraph only in a
            // loose list
            if matches!(
                item_events.first(),
                Some((
                    pulldown_cmark::Event::Start(pulldown_cmark::Tag::Paragraph),
                    _
                ))
            ) {
                self.list.set_loose();
            }
            let mut events_iter = item_events.into_iter().enumerate().peekable();

            // The content starts at the start of a row of its own `Ui`
            self.line.row_has_content = false;
            // Required to ensure that the content of the list item is aligned with
            // the * or - when wrapping
            ui.horizontal_wrapped(|ui| {
                while let Some((_, (e, src_span))) = events_iter.next() {
                    self.process_event(
                        ui,
                        &mut events_iter,
                        e,
                        src_span,
                        cache,
                        options,
                        max_width,
                    );
                }
            });
            // The item's `Ui` is now in the row. Whether its content asked for a gap
            // carries over to what follows the item.
            self.line.added_widget();
        }
    }

    fn blockquote<'e>(
        &mut self,
        events: &mut Peekable<impl Iterator<Item = EventIteratorItem<'e>>>,
        max_width: f32,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        ui: &mut Ui,
    ) {
        if self.is_blockquote {
            // Cleared first, as a quote nested in this one sets it again
            self.is_blockquote = false;
            let mut collected_events = delayed_events_block_quote(events);
            self.line.start_block(ui);
            // A heading in the quote is not at the start of the document
            self.line.is_document_start = false;
            // The content starts at the start of a row of the quote's own `Ui`
            self.line.row_has_content = false;
            // A block in the quote ends its row when the next block starts, as in a
            // list: if the last block ended its row, the quote's frame would be a row
            // taller. The row ends after the frame instead.
            let should_end_newline = std::mem::replace(&mut self.line.should_end_newline, false);

            // Capture the source byte range of the first Text event *before*
            // `parse_alerts` deletes it.  This is the position of the alert keyword
            // (e.g. `[!NOTE]`) in the source; `update_search_matches` uses the same
            // range as the anchor for title matches, so the renderer can identify
            // them here and apply `label_with_search_highlight` to the title label.
            #[cfg(feature = "regex")]
            let identifier_src_range: Range<usize> = collected_events
                .iter()
                .find(|(e, _)| matches!(e, pulldown_cmark::Event::Text(_)))
                .map(|(_, r)| r.clone())
                .unwrap_or(0..0);

            if let Some(alert) = parse_alerts(&options.alerts, &mut collected_events) {
                #[cfg(feature = "regex")]
                let ident_src = identifier_src_range;

                blockquote(ui, alert.accent_color, |ui| {
                    ui.colored_label(alert.accent_color, alert.icon.to_string());
                    ui.add_space(3.0);

                    // Render the alert title with search highlighting when the active
                    // query matched `identifier_rendered` (e.g. "Note" for `[!NOTE]`).
                    // `update_search_matches` stored the keyword's source bytes as the
                    // match range, so we check overlap with `ident_src` to decide.
                    #[cfg(feature = "regex")]
                    let (has_title_match, is_title_active, title_global_idx) = {
                        let vc = viewer_cache(cache, &options.source_id.unwrap_or(Id::NULL));
                        let search_cache = &vc.search_cache;
                        let ranges = search_cache.search_ranges();
                        let has_match = !ranges.is_empty()
                            && ranges
                                .iter()
                                .any(|r| r.start < ident_src.end && r.end > ident_src.start);
                        let is_active = has_match
                            && search_cache.active_search_range().is_some_and(|a| {
                                a.start < ident_src.end && a.end > ident_src.start
                            });
                        let global_idx = if has_match {
                            ranges
                                .iter()
                                .enumerate()
                                .find(|(_, r)| r.start < ident_src.end && r.end > ident_src.start)
                                .map(|(i, _)| i)
                        } else {
                            None
                        };
                        (has_match, is_active, global_idx)
                    }; // all immutable borrows of cache released here

                    #[cfg(not(feature = "regex"))]
                    let (has_title_match, _is_title_active, _title_global_idx): (
                        bool,
                        bool,
                        Option<usize>,
                    ) = (false, false, None);

                    if has_title_match {
                        #[cfg(feature = "regex")]
                        {
                            let title_len = alert.identifier_rendered.len();
                            let intervals = vec![(0..title_len, is_title_active)];
                            let (_, active_rect, all_rects) = label_with_search_highlight(
                                ui,
                                RichText::new(&alert.identifier_rendered).color(alert.accent_color),
                                &intervals,
                                options.search_match_bg(ui),
                                options.search_active_match_bg(ui),
                            );
                            if let Some(idx) = title_global_idx
                                && let Some(Some(rect)) = all_rects.first()
                            {
                                self.search_match_ys_scratch
                                    .push((idx, rect.min.y - self.content_origin_y));
                            }
                            if self.want_scroll_to_active_match
                                && let Some(rect) = active_rect
                            {
                                ui.scroll_to_rect(rect, Some(egui::Align::Center));
                                self.want_scroll_to_active_match = false;
                            }
                        }
                    } else {
                        ui.colored_label(alert.accent_color, &alert.identifier_rendered);
                    }

                    // The title acts as a block of its own, a gap above the body
                    self.line.row_has_content = true;
                    self.line.wants_gap = true;
                    self.quote_content(ui, collected_events, cache, options, max_width);
                });
            } else {
                blockquote(ui, ui.visuals().weak_text_color(), |ui| {
                    let quote = std::mem::replace(&mut self.text_style.quote, true);
                    self.quote_content(ui, collected_events, cache, options, max_width);
                    self.text_style.quote = quote;
                });
            }

            self.line.should_end_newline = should_end_newline;
            if events.peek().is_none() {
                self.line.should_end_newline_forced = false;
            }

            self.line.added_widget();
            self.line.end_block(ui);
        }
    }

    /// Renders the events of a block quote, ending with its end tag, so that the
    /// tables, lists, definition lists and block quotes in it get their handlers.
    fn quote_content<'e>(
        &mut self,
        ui: &mut Ui,
        events: Vec<(pulldown_cmark::Event<'e>, Range<usize>)>,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        max_width: f32,
    ) {
        // The quote's end tag is the last event, so a block in the quote is never
        // taken for the last block of the document.
        let mut events_iter = events.into_iter().enumerate().peekable();
        while let Some((_, (e, src_span))) = events_iter.next() {
            self.process_event(ui, &mut events_iter, e, src_span, cache, options, max_width);
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn table<'e>(
        &mut self,
        events: &mut Peekable<impl Iterator<Item = EventIteratorItem<'e>>>,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        ui: &mut Ui,
        max_width: f32,
    ) {
        if self.is_table {
            self.line.start_block(ui);

            let id = ui.make_persistent_id(("_table", self.curr_table));
            self.curr_table += 1;

            // egui's `ScrollArea` consumes `scroll_to_rect` calls for BOTH dimensions
            // (see egui source: "We always take both scroll targets regardless of
            // which scroll axes are enabled").  This means `scroll_to_rect` called
            // from `event_text()` inside the table's horizontal scroll area silently
            // discards the vertical component, preventing the outer vertical scroll
            // area from bringing the row into view.  Snapshot the scroll-request
            // state before the table renders; if the table consumed it we re-issue
            // on the outer `ui` afterwards.
            #[cfg(feature = "regex")]
            let want_scroll_before = self.want_scroll_to_active_match;
            #[cfg(feature = "regex")]
            let scratch_start = self.search_match_ys_scratch.len();

            egui::Frame::group(ui.style()).show(ui, |ui| {
                let Table { header, rows } = parse_table(events);

                // A floating scroll bar is drawn on top of the content, so leave room for
                // it below the last row. Otherwise the scroll area makes room for the bar
                // itself when the table needs one.
                if ui.spacing().scroll.floating {
                    ui.spacing_mut().scroll.content_margin.bottom =
                        ui.spacing().scroll.bar_width as i8;
                }

                let header_fill = options.table_header_fill(ui);
                let striped = options.table_striped;

                egui::ScrollArea::horizontal()
                    .id_salt(id.with("_hscroll"))
                    .show(ui, |ui| {
                        egui::Grid::new(id)
                            .spacing(egui::vec2(
                                options.table_column_spacing,
                                ui.spacing().item_spacing.y,
                            ))
                            .with_row_color(move |row, style| {
                                table_row_fill(row, header_fill, striped, style)
                            })
                            .show(ui, |ui| {
                                // `parse_table` drops the end of the header row, so
                                // the header is made strong here rather than on its
                                // tags.
                                if options.table_header_strong {
                                    self.is_strong_table_head = true;
                                    self.text_style.strong = true;
                                }
                                for col in header {
                                    ui.horizontal(|ui| {
                                        for (e, src_span) in col {
                                            self.event(ui, e, src_span, cache, options, max_width);
                                        }
                                    });
                                }
                                if self.is_strong_table_head {
                                    self.is_strong_table_head = false;
                                    self.text_style.strong = false;
                                }

                                ui.end_row();

                                for row in rows {
                                    for col in row {
                                        ui.horizontal(|ui| {
                                            for (e, src_span) in col {
                                                self.event(
                                                    ui, e, src_span, cache, options, max_width,
                                                );
                                            }
                                        });
                                    }

                                    ui.end_row();
                                }
                            });
                    });
            });

            // If the active-match scroll was satisfied inside the table, the
            // `scroll_to_rect` call from `event_text()` was intercepted by the
            // horizontal scroll area (see comment above).  Re-issue it on the
            // outer `ui` using the virtual Y we recorded during the table render
            // so the outer vertical scroll area can bring the row into view.
            #[cfg(feature = "regex")]
            if want_scroll_before
                && !self.want_scroll_to_active_match
                && let Some(active_idx) =
                    viewer_cache(cache, &options.source_id.unwrap_or(Id::NULL))
                        .search_cache
                        .active_match()
            {
                let match_virtual_y = self.search_match_ys_scratch[scratch_start..]
                    .iter()
                    .find(|(gi, _)| *gi == active_idx)
                    .map(|(_, y)| *y);
                if let Some(vy) = match_virtual_y {
                    let screen_y = self.content_origin_y + vy;
                    let line_height = ui.text_style_height(&TextStyle::Body);
                    let target_rect = egui::Rect::from_min_size(
                        egui::pos2(0.0, screen_y),
                        egui::vec2(1.0, line_height),
                    );
                    ui.scroll_to_rect(target_rect, Some(egui::Align::Center));
                }
            }

            self.is_table = false;
            if events.peek().is_none() {
                self.line.should_end_newline_forced = false;
            }

            self.line.added_widget();
            self.line.end_block(ui);
        }
    }

    fn event(
        &mut self,
        ui: &mut Ui,
        event: pulldown_cmark::Event,
        src_span: Range<usize>,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        max_width: f32,
    ) {
        match event {
            pulldown_cmark::Event::Start(tag) => self.start_tag(ui, tag, cache, options),
            pulldown_cmark::Event::End(tag) => self.end_tag(ui, tag, cache, options, max_width),
            pulldown_cmark::Event::Text(text) => {
                self.line.content(ui);
                self.event_text(text, src_span, ui, cache, options);
            }
            pulldown_cmark::Event::Code(text) => {
                self.line.content(ui);
                self.text_style.code = true;
                self.event_text(text, src_span, ui, cache, options);
                self.text_style.code = false;
            }
            pulldown_cmark::Event::InlineHtml(text) => {
                self.line.content(ui);
                self.event_text(text, src_span, ui, cache, options);
            }

            pulldown_cmark::Event::Html(text) => {
                if options.html_fn.is_some() {
                    self.html_block.push_str(&text);
                } else {
                    self.line.content(ui);
                    self.event_text(text, src_span, ui, cache, options);
                }
            }
            pulldown_cmark::Event::FootnoteReference(footnote) => {
                self.line.content(ui);
                footnote_start(ui, &footnote);
            }
            pulldown_cmark::Event::SoftBreak => {
                self.line.content(ui);
                soft_break(ui);
            }
            pulldown_cmark::Event::HardBreak => {
                self.line.content(ui);
                newline(ui);
                self.line.row_has_content = false;
            }
            pulldown_cmark::Event::Rule => {
                self.line.start_block(ui);
                rule(ui, false);
                self.line.added_widget();
                self.line.end_block(ui);
            }
            pulldown_cmark::Event::TaskListMarker(mut checkbox) => {
                self.line.content(ui);
                if options.mutable {
                    if ui
                        .add(egui::Checkbox::without_text(&mut checkbox))
                        .clicked()
                    {
                        self.checkbox_events.push(CheckboxClickEvent {
                            checked: checkbox,
                            span: src_span,
                        });
                    }
                } else {
                    ui.add(ImmutableCheckbox::without_text(&mut checkbox));
                }
            }
            pulldown_cmark::Event::InlineMath(tex) => {
                if let Some(math_fn) = options.math_fn {
                    self.line.content(ui);
                    math_fn(ui, &tex, true);
                }
            }
            pulldown_cmark::Event::DisplayMath(tex) => {
                if let Some(math_fn) = options.math_fn {
                    self.line.content(ui);
                    math_fn(ui, &tex, false);
                }
            }
        }
    }

    #[cfg_attr(not(feature = "regex"), allow(unused_variables))]
    fn event_text(
        &mut self,
        text: CowStr,
        src_span: Range<usize>,
        ui: &mut Ui,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
    ) {
        if let Some(image) = &mut self.image {
            image.push_alt_text(
                self.text_style
                    .to_richtext(ui, &text, options.strong_font_family.as_ref()),
                src_span,
            );
        } else if let Some(block) = &mut self.code_block {
            block.push_text(&text, src_span);
        } else if let Some(link) = &mut self.link {
            link.push_text(
                self.text_style
                    .to_richtext(ui, &text, options.strong_font_family.as_ref()),
                src_span,
            );
        } else {
            self.event_label(text, src_span, ui, cache, options);
        }
    }

    #[cfg(not(feature = "regex"))]
    #[allow(unused_variables)]
    fn event_label(
        &self,
        text: CowStr,
        src_span: Range<usize>,
        ui: &mut Ui,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
    ) {
        let rich_text = self
            .text_style
            .to_richtext(ui, &text, options.strong_font_family.as_ref());
        ui.label(rich_text);
    }

    #[cfg(feature = "regex")]
    fn event_label(
        &mut self,
        text: CowStr,
        src_span: Range<usize>,
        ui: &mut Ui,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
    ) {
        let rich_text = self
            .text_style
            .to_richtext(ui, &text, options.strong_font_family.as_ref());

        let vc = viewer_cache(cache, &options.source_id.unwrap_or(Id::NULL));
        let search_cache = &mut vc.search_cache;
        let ranges = search_cache.search_ranges();
        if ranges.is_empty() {
            ui.label(rich_text);
            return;
        }

        let intervals = search_intervals(
            ranges,
            search_cache.active_search_range(),
            &src_span,
            text.len(),
        );
        let (_, active_rect, all_rects) = label_with_search_highlight(
            ui,
            rich_text,
            &intervals,
            options.search_match_bg(ui),
            options.search_active_match_bg(ui),
        );

        // Record the virtual-y (scroll-independent) position for each
        // global match that falls in this text run. `global_match_indices[j]`
        // corresponds to `intervals[j]` and `all_rects[j]`: both iterate
        // search_ranges in document order with the same filter, so the
        // j-th surviving entry is the same match in both.
        let content_origin_y = self.content_origin_y;
        let global_match_indices: Vec<usize> = search_cache
            .search_ranges()
            .iter()
            .enumerate()
            .filter(|(_, r)| r.start < r.end && r.start < src_span.end && r.end > src_span.start)
            .map(|(i, _)| i)
            .collect();

        for (global_idx, maybe_rect) in global_match_indices.iter().zip(all_rects.iter()) {
            if let Some(rect) = maybe_rect {
                self.search_match_ys_scratch
                    .push((*global_idx, rect.min.y - content_origin_y));
            }
        }

        if self.want_scroll_to_active_match
            && let Some(rect) = active_rect
        {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
            self.want_scroll_to_active_match = false;
        }
    }

    fn start_tag(
        &mut self,
        ui: &mut Ui,
        tag: pulldown_cmark::Tag,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
    ) {
        let vc = viewer_cache(cache, &options.source_id.unwrap_or(Id::NULL));
        match tag {
            pulldown_cmark::Tag::Paragraph => {
                self.line.start_block(ui);
            }
            pulldown_cmark::Tag::Heading { level, id, .. } => {
                if let Some(scroll_target) = vc.scroll_to_id_target()
                    && let Some(id) = id
                    && id.into_string() == scroll_target
                {
                    ui.scroll_to_cursor(Some(egui::Align::TOP));
                    vc.scroll_to_id_target_mut().take();
                }

                // A heading at the start of the document has an empty row above it.
                if self.line.is_document_start {
                    newline(ui);
                }
                self.line.start_block(ui);
                self.text_style.heading = Some(match level {
                    HeadingLevel::H1 => 0,
                    HeadingLevel::H2 => 1,
                    HeadingLevel::H3 => 2,
                    HeadingLevel::H4 => 3,
                    HeadingLevel::H5 => 4,
                    HeadingLevel::H6 => 5,
                });
            }

            // deliberately not using the built in alerts from pulldown-cmark as
            // the markdown itself cannot be localized :( e.g: [!TIP]
            pulldown_cmark::Tag::BlockQuote(_) => {
                self.is_blockquote = true;
            }
            pulldown_cmark::Tag::CodeBlock(c) => {
                match c {
                    pulldown_cmark::CodeBlockKind::Fenced(lang) => {
                        self.code_block = Some(crate::CodeBlock {
                            lang: Some(lang.to_string()),
                            content: "".to_string(),
                            chunks: Vec::new(),
                        });
                    }
                    pulldown_cmark::CodeBlockKind::Indented => {
                        self.code_block = Some(crate::CodeBlock {
                            lang: None,
                            content: "".to_string(),
                            chunks: Vec::new(),
                        });
                    }
                }
                self.line.start_block(ui);
            }

            pulldown_cmark::Tag::List(point) => {
                // The items of a nested list start in `Tag::Item`
                if !self.list.is_inside_a_list() {
                    self.line.start_block(ui);
                    self.line
                        .saved_should_end_newline
                        .push(self.line.should_end_newline);
                }

                if let Some(number) = point {
                    self.list.start_level_with_number(number);
                } else {
                    self.list.start_level_without_number();
                }
                self.line.should_end_newline = false;
            }

            pulldown_cmark::Tag::Item => {
                self.is_list_item = true;
                // Items of a loose list are a gap apart, also after a nested list.
                // Items of a tight list are a fraction of a row apart, as on GitHub.
                if self.list.is_loose() {
                    self.line.wants_gap = true;
                    self.line.start_block(ui);
                } else if self.list.has_items() {
                    let gap = options.list_item_spacing * ui.text_style_height(&TextStyle::Body);
                    self.line.start_block_after(ui, gap);
                } else {
                    self.line.start_block(ui);
                }
                self.list.start_item(ui, options);
                self.line.added_widget();
            }

            pulldown_cmark::Tag::FootnoteDefinition(note) => {
                self.line.start_block(ui);

                self.line
                    .saved_should_end_newline
                    .push(self.line.should_end_newline);
                self.line.should_end_newline = false;
                // The marker is not counted as content, so that the paragraph that
                // follows starts on the marker's row.
                footnote(ui, &note);
            }
            pulldown_cmark::Tag::Table(_) => {
                self.is_table = true;
            }
            pulldown_cmark::Tag::TableHead => {}
            pulldown_cmark::Tag::TableRow => {}
            pulldown_cmark::Tag::TableCell => {}
            pulldown_cmark::Tag::Emphasis => {
                self.text_style.emphasis = true;
            }
            pulldown_cmark::Tag::Strong => {
                self.text_style.strong = true;
            }
            pulldown_cmark::Tag::Strikethrough => {
                self.text_style.strikethrough = true;
            }
            pulldown_cmark::Tag::Link { dest_url, .. } => {
                self.link = Some(crate::Link {
                    destination: dest_url.to_string(),
                    ..Default::default()
                });
            }
            pulldown_cmark::Tag::Image { dest_url, .. } => {
                self.image = Some(crate::Image::new(&dest_url, options));
            }
            pulldown_cmark::Tag::HtmlBlock => {
                self.line.start_block(ui);
            }
            pulldown_cmark::Tag::MetadataBlock(_) => {}

            pulldown_cmark::Tag::DefinitionList | pulldown_cmark::Tag::DefinitionListTitle => {
                self.line.start_block(ui);
            }
            pulldown_cmark::Tag::DefinitionListDefinition => {
                self.def_list.is_def_list_def = true;
            }
            // Not yet supported
            pulldown_cmark::Tag::Superscript | pulldown_cmark::Tag::Subscript => {}
        }
    }

    fn end_tag(
        &mut self,
        ui: &mut Ui,
        tag: pulldown_cmark::TagEnd,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        max_width: f32,
    ) {
        match tag {
            pulldown_cmark::TagEnd::Paragraph => {
                self.line.end_block(ui);
            }
            pulldown_cmark::TagEnd::Heading { .. } => {
                self.line.end_block(ui);
                self.text_style.heading = None;
            }
            pulldown_cmark::TagEnd::BlockQuote(_) => {}
            pulldown_cmark::TagEnd::CodeBlock => {
                self.end_code_block(ui, cache, options, max_width);
            }

            pulldown_cmark::TagEnd::List(_) => {
                self.list.end_level();

                if !self.list.is_inside_a_list() {
                    self.line.should_end_newline =
                        self.line.saved_should_end_newline.pop().unwrap_or(true);
                    self.line.end_block(ui);
                    // Reset all the state and make it ready for the next list that occurs
                    self.list = List::default();
                }
            }
            pulldown_cmark::TagEnd::Item => {}
            pulldown_cmark::TagEnd::FootnoteDefinition => {
                self.line.should_end_newline =
                    self.line.saved_should_end_newline.pop().unwrap_or(true);
                self.line.end_block(ui);
            }
            pulldown_cmark::TagEnd::Table => {}
            pulldown_cmark::TagEnd::TableHead => {}
            pulldown_cmark::TagEnd::TableRow => {}
            pulldown_cmark::TagEnd::TableCell => {
                // Ensure space between cells
                ui.label("  ");
            }
            pulldown_cmark::TagEnd::Emphasis => {
                self.text_style.emphasis = false;
            }
            pulldown_cmark::TagEnd::Strong => {
                self.text_style.strong = self.is_strong_table_head;
            }
            pulldown_cmark::TagEnd::Strikethrough => {
                self.text_style.strikethrough = false;
            }
            pulldown_cmark::TagEnd::Link => {
                self.line.content(ui);
                if let Some(link) = self.link.take() {
                    let (scrolled, match_ys) = link.end(
                        ui,
                        cache,
                        options,
                        &mut self.deferred_scroll_to_heading,
                        self.want_scroll_to_active_match,
                        self.content_origin_y,
                    );
                    if scrolled {
                        self.want_scroll_to_active_match = false;
                    }
                    self.search_match_ys_scratch.extend(match_ys);
                }
            }
            pulldown_cmark::TagEnd::Image => {
                self.line.content(ui);
                if let Some(image) = self.image.take() {
                    let (height, scrolled, match_ys) = image.end(
                        ui,
                        cache,
                        options,
                        self.want_scroll_to_active_match,
                        self.content_origin_y,
                    );
                    if height < 1.0 {
                        self.any_image_loading = true;
                    }
                    if scrolled {
                        self.want_scroll_to_active_match = false;
                    }
                    self.search_match_ys_scratch.extend(match_ys);
                }
            }
            pulldown_cmark::TagEnd::HtmlBlock => {
                if let Some(html_fn) = options.html_fn {
                    self.line.content(ui);
                    html_fn(ui, &self.html_block);
                    self.html_block.clear();
                }
            }

            pulldown_cmark::TagEnd::MetadataBlock(_) => {}

            pulldown_cmark::TagEnd::DefinitionList => self.line.end_block(ui),
            pulldown_cmark::TagEnd::DefinitionListTitle
            | pulldown_cmark::TagEnd::DefinitionListDefinition => {}
            pulldown_cmark::TagEnd::Superscript | pulldown_cmark::TagEnd::Subscript => {}
        }
    }

    fn end_code_block(
        &mut self,
        ui: &mut Ui,
        cache: &mut CommonMarkCache,
        options: &CommonMarkOptions,
        max_width: f32,
    ) {
        if let Some(block) = self.code_block.take() {
            if let Some(ref lang) = block.lang
                && let Some(func) = options.codeblock_fns.get(lang)
            {
                func(ui, block.content);
            } else {
                let (scrolled, match_ys) = block.end(
                    ui,
                    cache,
                    options,
                    max_width,
                    self.want_scroll_to_active_match,
                    self.content_origin_y,
                );

                #[cfg(feature = "regex")]
                {
                    if scrolled {
                        self.want_scroll_to_active_match = false;
                    }
                    self.search_match_ys_scratch.extend(match_ys);
                }
            }

            self.line.added_widget();
            self.line.end_block(ui);
        }
    }
}

/// The fill of row `row` of a table's grid, where row 0 is the header.
///
/// Without a header fill, the stripes are on the odd rows, as with
/// [`egui::Grid::striped`]. With one, they are on the even body rows, so that the
/// first stripe doesn't touch the header, as on GitHub.
fn table_row_fill(
    row: usize,
    header_fill: Option<egui::Color32>,
    striped: bool,
    style: &egui::Style,
) -> Option<egui::Color32> {
    if row == 0 {
        return header_fill;
    }
    let striped_parity = usize::from(header_fill.is_none());
    (striped && row % 2 == striped_parity).then(|| style.visuals.grid_stripe_fill())
}

fn apply_pending_scroll_delta(vc: &mut ViewerCache, ui: &Ui) {
    let delta = std::mem::replace(&mut vc.pending_scroll_delta, egui::Vec2::ZERO);
    if delta != egui::Vec2::ZERO {
        ui.scroll_with_delta(delta);
    }
}

#[cfg(all(test, feature = "regex"))]
mod perf_tests {
    use egui::Id;

    use super::*;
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
            text += &format!(
                "\n## Section {i}\n\nThis is section {i}.\n\n```rs\nvec.push({i});\n```\n\n"
            );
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
}

#[cfg(test)]
mod spacing_tests {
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

    #[test]
    fn table_in_loose_list_item_is_spaced_as_at_top_level() {
        let top = layout("Item\n\n| Cell |\n|---|\n| x |\n\nAfter\n");
        let list = layout("- Item\n\n  | Cell |\n  |---|\n  | x |\n\nAfter\n");
        assert_close(space(&list, "Item", "Cell"), space(&top, "Item", "Cell"));
        assert_close(space(&list, "x", "After"), space(&top, "x", "After"));
    }

    #[test]
    fn code_block_in_loose_list_item_is_spaced_as_at_top_level() {
        let top = layout("Item\n\n```\ncode\n```\n\nAfter\n");
        let list = layout("- Item\n\n  ```\n  code\n  ```\n- After\n");
        assert_close(space(&list, "Item", "code"), space(&top, "Item", "code"));
        assert_close(space(&list, "code", "After"), space(&top, "code", "After"));
    }

    #[test]
    fn block_quotes_in_loose_list_item_are_a_gap_apart() {
        let gap = paragraph_gap();
        let list = layout("- Item\n\n  > Quote one\n\n  > Quote two\n- Next\n\nAfter\n");
        assert_close(space(&list, "Item", "Quote one"), gap);
        assert_close(space(&list, "Quote one", "Quote two"), gap);
        assert_close(space(&list, "Quote two", "Next"), gap);
        assert_close(space(&list, "Next", "After"), gap);
    }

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

    #[test]
    fn loose_list_items_are_a_gap_apart_after_a_nested_list() {
        let gap = paragraph_gap();
        let list = spaced_layout("1. One\n\n   - a\n   - b\n\n2. Two\n");
        assert_close(space(&list, "One", "a"), gap);
        assert_close(space(&list, "a", "b"), item_gap());
        assert_close(space(&list, "b", "Two"), gap);
    }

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

    #[test]
    fn tight_list_items_in_block_quote_are_a_fraction_of_a_row_apart() {
        let item_gap = item_gap();
        for quote in ["> - One\n> - Two\n", "> [!NOTE]\n> - One\n> - Two\n"] {
            let list = spaced_layout(quote);
            assert_close(space(&list, "One", "Two"), item_gap);
        }
    }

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

    #[test]
    fn nested_tight_list_starts_below_its_parent_item() {
        let item_gap = item_gap();
        let list = spaced_layout("- One\n  - a\n  - b\n- Two\n  1. c\n");
        assert_close(space(&list, "One", "a"), 0.0);
        assert_close(space(&list, "a", "b"), item_gap);
        assert_close(space(&list, "b", "Two"), item_gap);
        assert_close(space(&list, "Two", "c"), 0.0);
    }

    #[test]
    fn tight_list_items_have_no_gap_by_default() {
        let list = layout("- One\n- Two\n  - a\n  - b\n- Three\n");
        assert_close(space(&list, "One", "Two"), 0.0);
        assert_close(space(&list, "a", "b"), 0.0);
        assert_close(space(&list, "b", "Three"), 0.0);
    }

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

    #[test]
    fn alerts_in_list_items_have_a_gap_below_the_title() {
        let gap = paragraph_gap();
        let list = layout("- Item\n\n  > [!NOTE]\n  > Body\n- Next\n");
        assert_close(space(&list, "Item", "Note"), gap);
        assert_close(space(&list, "Note", "Body"), gap);
        assert_close(space(&list, "Body", "Next"), gap);
    }

    #[test]
    fn blocks_in_top_level_block_quote_are_a_gap_apart() {
        let gap = paragraph_gap();
        let doc = layout("> One\n>\n> Two\n>\n> - a\n> - b\n>\n> Three\n\nAfter\n");
        assert_close(space(&doc, "One", "Two"), gap);
        assert_close(space(&doc, "Two", "a"), gap);
        assert_close(space(&doc, "b", "Three"), gap);
        assert_close(space(&doc, "Three", "After"), gap);
    }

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

    #[test]
    fn block_quote_at_the_start_of_the_document_starts_at_the_top() {
        let paragraph = layout("Text\n");
        let quote = layout("> Text\n");
        assert_close(rect(&quote, "Text").top(), rect(&paragraph, "Text").top());
    }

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
        let indent =
            rect(&layout("> Text\n"), "Text").left() - rect(&layout("Text\n"), "Text").left();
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
}

#[cfg(test)]
mod table_fill_tests {
    use crate::{CommonMarkCache, CommonMarkViewer};
    use egui::{Color32, Rect, Shape, Theme};

    const TABLE: &str = "| Head |\n|---|\n| one |\n| two |\n| three |\n| four |\n";
    const CELLS: [&str; 5] = ["Head", "one", "two", "three", "four"];
    const LIGHT: Color32 = Color32::from_rgb(0xf6, 0xf8, 0xfa);
    const DARK: Color32 = Color32::from_rgb(0x15, 0x1b, 0x23);

    /// The fill behind each row of `TABLE`, header first, as rendered by `viewer`
    /// in `theme`, and egui's grid stripe colour in that theme.
    fn row_fills(
        theme: Theme,
        viewer: impl Fn() -> CommonMarkViewer<'static>,
    ) -> (Vec<Option<Color32>>, Color32) {
        fn collect(
            shape: &Shape,
            texts: &mut Vec<(String, Rect)>,
            fills: &mut Vec<(Rect, Color32)>,
        ) {
            match shape {
                Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, texts, fills)),
                Shape::Text(t) => {
                    texts.push((
                        t.galley.text().to_owned(),
                        t.galley.rect.translate(t.pos.to_vec2()),
                    ));
                }
                Shape::Rect(r) if r.fill != Color32::TRANSPARENT => fills.push((r.rect, r.fill)),
                _ => {}
            }
        }

        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        ctx.set_theme(theme);
        let mut cache = CommonMarkCache::default();
        let mut texts = Vec::new();
        let mut fills = Vec::new();
        // The first pass only measures the table
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 2000.0),
                )),
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                viewer().show(ui, &mut cache, TABLE);
            });
            texts.clear();
            fills.clear();
            output
                .shapes
                .iter()
                .for_each(|s| collect(&s.shape, &mut texts, &mut fills));
            output.drop_without_applying_deltas();
        }

        let row_fills = CELLS
            .iter()
            .map(|cell| {
                let center = texts
                    .iter()
                    .find(|(t, _)| t == cell)
                    .unwrap_or_else(|| panic!("{cell:?} was not rendered"))
                    .1
                    .center();
                let mut behind = fills.iter().filter(|(r, _)| r.contains(center));
                let fill = behind.next().map(|(_, fill)| *fill);
                assert!(behind.next().is_none(), "{cell:?} has several fills");
                fill
            })
            .collect();
        (row_fills, ctx.global_style().visuals.grid_stripe_fill())
    }

    #[test]
    fn default_table_is_striped_without_a_header_fill() {
        for theme in [Theme::Light, Theme::Dark] {
            let (fills, stripe) = row_fills(theme, CommonMarkViewer::new);
            assert_eq!(fills, [None, Some(stripe), None, Some(stripe), None]);
        }
    }

    #[test]
    fn header_fill_follows_the_theme_and_moves_the_stripes_down() {
        let viewer = || {
            CommonMarkViewer::new()
                .table_header_fill_light(LIGHT)
                .table_header_fill_dark(DARK)
        };
        for (theme, header) in [(Theme::Light, LIGHT), (Theme::Dark, DARK)] {
            let (fills, stripe) = row_fills(theme, viewer);
            assert_eq!(
                fills,
                [Some(header), None, Some(stripe), None, Some(stripe)]
            );
        }
    }

    #[test]
    fn header_fill_of_the_other_theme_is_not_used() {
        let (fills, stripe) = row_fills(Theme::Dark, || {
            CommonMarkViewer::new().table_header_fill_light(LIGHT)
        });
        assert_eq!(fills, [None, Some(stripe), None, Some(stripe), None]);

        let (fills, stripe) = row_fills(Theme::Light, || {
            CommonMarkViewer::new().table_header_fill_dark(DARK)
        });
        assert_eq!(fills, [None, Some(stripe), None, Some(stripe), None]);
    }

    #[test]
    fn unstriped_table_has_no_body_fill() {
        let (fills, _) = row_fills(Theme::Light, || {
            CommonMarkViewer::new().table_striped(false)
        });
        assert_eq!(fills, [None; 5]);

        let (fills, _) = row_fills(Theme::Light, || {
            CommonMarkViewer::new()
                .table_striped(false)
                .table_header_fill_light(LIGHT)
        });
        assert_eq!(fills, [Some(LIGHT), None, None, None, None]);
    }
}

#[cfg(test)]
mod strong_font_tests {
    use crate::{CommonMarkCache, CommonMarkViewer};
    use egui::{Color32, FontFamily, Rect, Shape};

    fn bold() -> FontFamily {
        FontFamily::Name("bold".into())
    }

    /// A laid-out piece of text with its font family and colour.
    #[derive(Debug)]
    struct Piece {
        text: String,
        family: FontFamily,
        color: Color32,
    }

    /// Renders `markdown` and returns its pieces of text, together with the strong
    /// text colour. The `bold` family is registered with egui's proportional fonts,
    /// so that it can draw text but is told apart from `Proportional`.
    fn render(
        viewer: impl Fn() -> CommonMarkViewer<'static>,
        markdown: &str,
    ) -> (Vec<Piece>, Color32) {
        fn collect(shape: &Shape, pieces: &mut Vec<Piece>) {
            match shape {
                Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, pieces)),
                Shape::Text(t) => {
                    let job = &t.galley.job;
                    for section in &job.sections {
                        let range = section.byte_range.start.0..section.byte_range.end.0;
                        let text = job.text[range].trim();
                        if !text.is_empty() {
                            pieces.push(Piece {
                                text: text.to_owned(),
                                family: section.format.font_id.family.clone(),
                                color: section.format.color,
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let proportional = fonts.families[&FontFamily::Proportional].clone();
        fonts.families.insert(bold(), proportional);
        ctx.set_fonts(fonts);
        ctx.set_theme(egui::Theme::Light);
        let mut cache = CommonMarkCache::default();
        let mut pieces = Vec::new();
        // The first pass only measures tables
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 2000.0),
                )),
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                viewer().show(ui, &mut cache, markdown);
            });
            pieces.clear();
            output
                .shapes
                .iter()
                .for_each(|s| collect(&s.shape, &mut pieces));
            output.drop_without_applying_deltas();
        }
        (pieces, ctx.global_style().visuals.strong_text_color())
    }

    fn piece<'a>(pieces: &'a [Piece], text: &str) -> &'a Piece {
        let mut found = pieces.iter().filter(|p| p.text == text);
        let piece = found
            .next()
            .unwrap_or_else(|| panic!("{text:?} was not rendered: {pieces:#?}"));
        assert!(
            found.next().is_none(),
            "{text:?} was rendered several times"
        );
        piece
    }

    fn family(pieces: &[Piece], text: &str) -> FontFamily {
        piece(pieces, text).family.clone()
    }

    const DOCUMENT: &str = "\
# Heading one

## Heading two

### Heading three

#### Heading four

##### Heading five

###### Heading six

Plain **in paragraph** and **`strong code`** and `code`.

- **in list**

> **in quote**

| Head | **Strong head** |
|---|---|
| **in table** | body |
";

    const STRONG: [&str; 8] = [
        "Heading one",
        "Heading two",
        "Heading three",
        "Heading four",
        "in paragraph",
        "in list",
        "in quote",
        "in table",
    ];

    #[test]
    fn default_viewer_keeps_the_family_of_strong_text() {
        let (pieces, strong) = render(CommonMarkViewer::new, DOCUMENT);
        for text in STRONG {
            assert_eq!(family(&pieces, text), FontFamily::Proportional, "{text:?}");
            assert_eq!(piece(&pieces, text).color, strong, "{text:?}");
        }
        assert_eq!(family(&pieces, "strong code"), FontFamily::Monospace);
        assert_eq!(family(&pieces, "Head"), FontFamily::Proportional);
        assert_ne!(piece(&pieces, "Head").color, strong);
    }

    #[test]
    fn strong_text_uses_the_strong_family() {
        let (pieces, strong) = render(
            || CommonMarkViewer::new().strong_font_family(bold()),
            DOCUMENT,
        );
        for text in STRONG {
            assert_eq!(family(&pieces, text), bold(), "{text:?}");
            assert_eq!(piece(&pieces, text).color, strong, "{text:?}");
        }
        for text in ["Heading five", "Heading six", "Plain", "body", "Head"] {
            assert_eq!(family(&pieces, text), FontFamily::Proportional, "{text:?}");
        }
        assert_eq!(family(&pieces, "Strong head"), bold());
        assert_eq!(family(&pieces, "strong code"), FontFamily::Monospace);
        assert_eq!(piece(&pieces, "strong code").color, strong);
        assert_eq!(family(&pieces, "code"), FontFamily::Monospace);
    }

    const TABLE: &str = "| Head | **Strong** after |\n|---|---|\n| body | **in body** |\n";

    #[test]
    fn strong_table_header_without_a_family() {
        let (pieces, strong) = render(|| CommonMarkViewer::new().table_header_strong(true), TABLE);
        for text in ["Head", "Strong", "after", "in body"] {
            assert_eq!(piece(&pieces, text).color, strong, "{text:?}");
            assert_eq!(family(&pieces, text), FontFamily::Proportional, "{text:?}");
        }
        assert_ne!(piece(&pieces, "body").color, strong);
    }

    #[test]
    fn strong_table_header_uses_the_strong_family() {
        let (pieces, strong) = render(
            || {
                CommonMarkViewer::new()
                    .table_header_strong(true)
                    .strong_font_family(bold())
            },
            TABLE,
        );
        // Text after strong text in a header cell stays strong.
        for text in ["Head", "Strong", "after", "in body"] {
            assert_eq!(piece(&pieces, text).color, strong, "{text:?}");
            assert_eq!(family(&pieces, text), bold(), "{text:?}");
        }
        assert_ne!(piece(&pieces, "body").color, strong);
        assert_eq!(family(&pieces, "body"), FontFamily::Proportional);
    }
}
