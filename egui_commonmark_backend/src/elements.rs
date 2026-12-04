use egui::{self, NumExt, RichText, Sense, TextBuffer, TextStyle, Ui, Vec2, epaint};
use egui::{Color32, Pos2, Rect, WidgetText, text::CCursor};
use std::ops::Range;

#[inline]
pub fn rule(ui: &mut Ui, end_line: bool) {
    ui.add(egui::Separator::default().horizontal());

    // This does not add a new line, but instead ends the separator
    if end_line {
        newline(ui);
    }
}

#[inline]
pub fn soft_break(ui: &mut Ui) {
    ui.label(" ");
}

#[inline]
pub fn newline(ui: &mut Ui) {
    ui.label("\n");
}

pub fn bullet_point(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width_body_space(ui) * 4.0, height_body(ui)),
        Sense::hover(),
    );
    ui.painter().circle_filled(
        rect.center(),
        rect.height() / 6.0,
        ui.visuals().strong_text_color(),
    );
}

pub fn bullet_point_hollow(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width_body_space(ui) * 4.0, height_body(ui)),
        Sense::hover(),
    );
    ui.painter().circle(
        rect.center(),
        rect.height() / 6.0,
        egui::Color32::TRANSPARENT,
        egui::Stroke::new(0.6, ui.visuals().strong_text_color()),
    );
}

/// Where the body font puts its text in a row of body text, measured from the top of
/// the row
struct BodyTextMetrics {
    baseline: f32,
    /// The middle of the lowercase letters
    lowercase_middle: f32,
}

/// Measures the body font from the ink of an `x` in a galley of the font, as egui has
/// no x-height metric. The `x` is laid out as a label lays out its text at the start
/// of a row of body text in a wrapping layout with centred rows, since egui centres
/// the text in the row and rounds where its glyphs go to pixels.
fn body_text_metrics(ui: &Ui) -> BodyTextMetrics {
    let format = egui::TextFormat {
        font_id: TextStyle::Body.resolve(ui.style()),
        valign: ui
            .style()
            .override_text_valign
            .unwrap_or(egui::Align::Center),
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::single_section("x".to_owned(), format);
    job.first_row_min_height = height_body(ui);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let row = galley.rows.first();

    match row.and_then(|row| Some((row, row.row.glyphs.first()?))) {
        Some((row, glyph)) => {
            let baseline = row.pos.y + glyph.pos.y;
            let ink = glyph.uv_rect;
            BodyTextMetrics {
                baseline,
                lowercase_middle: baseline + ink.offset.y + ink.size.y / 2.0,
            }
        }
        None => {
            let height = height_body(ui);
            BodyTextMetrics {
                baseline: height,
                lowercase_middle: height / 2.0,
            }
        }
    }
}

/// Like [`bullet_point`] and [`bullet_point_hollow`], but the bullet is centred on the
/// middle of the lowercase letters of body text that starts at the top of its row
pub fn bullet_point_at_text(ui: &mut Ui, filled: bool) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width_body_space(ui) * 4.0, height_body(ui)),
        Sense::hover(),
    );
    let centre = egui::pos2(
        rect.center().x,
        rect.top() + body_text_metrics(ui).lowercase_middle,
    );
    let radius = rect.height() / 6.0;
    let color = ui.visuals().strong_text_color();

    if filled {
        ui.painter().circle_filled(centre, radius, color);
    } else {
        ui.painter().circle(
            centre,
            radius,
            egui::Color32::TRANSPARENT,
            egui::Stroke::new(0.6, color),
        );
    }
}

/// Adds the checkbox of a task list item, as `add_checkbox` adds it, with the bottom
/// edge of its box on the baseline of body text that starts at the top of its row.
///
/// The checkbox takes the width it would take on its own and a row of body text, so
/// the text next to it stays where it is. `add_checkbox` gets a `Ui` the size of the
/// checkbox, which isn't allocated in `ui`.
pub fn task_list_checkbox(
    ui: &mut Ui,
    add_checkbox: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    let spacing = ui.spacing();
    let icon_width = spacing.icon_width;

    // The size of `egui::Checkbox` and `ImmutableCheckbox` without text
    let size = Vec2::splat(spacing.interact_size.y).at_least(egui::vec2(icon_width, icon_width));
    let (slot, _) = ui.allocate_exact_size(egui::vec2(size.x, height_body(ui)), Sense::hover());

    // Both centre the box in the widget
    let baseline = slot.top() + body_text_metrics(ui).baseline;
    let rect = Rect::from_center_size(
        egui::pos2(slot.center().x, baseline - icon_width / 2.0),
        size,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    add_checkbox(&mut child)
}

pub fn number_point(ui: &mut Ui, number: &str) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width_body_space(ui) * 4.0, height_body(ui)),
        Sense::hover(),
    );
    ui.painter().text(
        rect.right_center(),
        egui::Align2::RIGHT_CENTER,
        format!("{number}."),
        TextStyle::Body.resolve(ui.style()),
        ui.visuals().strong_text_color(),
    );
}

#[inline]
pub fn footnote_start(ui: &mut Ui, note: &str) {
    ui.label(RichText::new(note).raised().strong().small());
}

pub fn footnote(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width_body_space(ui) * 4.0, height_body(ui)),
        Sense::hover(),
    );
    ui.painter().text(
        rect.right_top(),
        egui::Align2::RIGHT_TOP,
        format!("{text}."),
        TextStyle::Small.resolve(ui.style()),
        ui.visuals().strong_text_color(),
    );
}

fn height_body(ui: &Ui) -> f32 {
    ui.text_style_height(&TextStyle::Body)
}

fn width_body_space(ui: &Ui) -> f32 {
    let id = TextStyle::Body.resolve(ui.style());
    ui.fonts_mut(|f| f.glyph_width(&id, ' '))
}

/// Render a run of text as a single label, optionally painting search-match
/// backgrounds behind some of its characters.
///
/// This always creates exactly one widget, regardless of how many (if any)
/// `intervals` are supplied, so that toggling or changing search matches
/// never shifts egui's auto-generated widget IDs for subsequent widgets.
///
/// Returns the widget's response, the on-screen rect of the active match
/// (if `intervals` contains one), and a `Vec` with one `Option<Rect>` per
/// interval (in the same order as `intervals`): `Some(rect)` for each
/// match whose byte range is non-empty, `None` otherwise. All rects are
/// computed unconditionally even when the label is outside the clip rect,
/// so callers can use them to track match positions during scrolling.
pub fn label_with_search_highlight(
    ui: &mut Ui,
    text: RichText,
    intervals: &[(Range<usize>, bool)],
    match_bg: Color32,
    active_bg: Color32,
) -> (egui::Response, Option<Rect>, Vec<Option<Rect>>) {
    let widget_text: WidgetText = if intervals.is_empty() {
        text.into()
    } else {
        let valign = ui.text_valign();
        let job_arc: std::sync::Arc<egui::text::LayoutJob> = WidgetText::from(text)
            .into_layout_job(ui.style(), egui::FontSelection::Default, valign);
        let mut job = std::sync::Arc::unwrap_or_clone(job_arc);
        crate::search::apply_search_highlights(&mut job, intervals, match_bg, active_bg);
        job.into()
    };

    let (pos, galley, response) = egui::Label::new(widget_text).layout_in_ui(ui);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), galley.text())
    });

    // Compute rects for all intervals unconditionally: `pos` and `galley` hold
    // valid screen-coordinate data even when the label is outside the clip
    // rect. The active-match rect is used to scroll it into view; the full
    // set is returned so callers can track every match's position during
    // scrolling. Only the *painting* step below stays inside `is_rect_visible`.
    let all_rects: Vec<Option<Rect>> = intervals
        .iter()
        .map(|(range, _)| highlight_rect_for_byte_range(&galley, pos, range.clone()))
        .collect();
    let active_rect = intervals
        .iter()
        .enumerate()
        .find(|(_, (_, active))| *active)
        .and_then(|(i, _)| all_rects[i]);

    if ui.is_rect_visible(response.rect) {
        let response_color = ui.style().visuals.text_color();
        let selectable = ui.style().interaction.selectable_labels;

        if selectable {
            egui::text_selection::LabelSelectionState::label_text_selection(
                ui,
                &response,
                pos,
                galley,
                response_color,
                egui::Stroke::NONE,
            );
        } else {
            ui.painter()
                .add(epaint::TextShape::new(pos, galley, response_color));
        }
    }

    (response, active_rect, all_rects)
}

/// The rect (in screen coordinates) spanned by the given byte range within
/// `galley`'s text, or `None` if the range is empty. Used to scroll the
/// active search match into view and to record per-match virtual-Y positions.
pub fn highlight_rect_for_byte_range(
    galley: &std::sync::Arc<egui::Galley>,
    pos: Pos2,
    local_byte_range: Range<usize>,
) -> Option<Rect> {
    let text = &galley.job.text;

    if local_byte_range.start >= local_byte_range.end {
        return None;
    }

    let char_count_up_to = |byte_idx: usize| -> usize {
        text.get(..byte_idx.min(text.len()))
            .map_or_else(|| text.chars().count(), |s| s.chars().count())
    };

    let start_char = char_count_up_to(local_byte_range.start);
    let end_char = char_count_up_to(local_byte_range.end);

    let start_rect = galley.pos_from_cursor(CCursor::new(start_char));
    let end_rect = galley.pos_from_cursor(CCursor::new(end_char));

    Some(Rect::from_two_pos(start_rect.min, end_rect.max).translate(pos.to_vec2()))
}

/// Enhanced/specialized version of egui's code blocks. This one features copy button and borders.
/// Returns `(galley_pos, galley)` so the caller can compute per-match virtual-Y positions via
/// [`highlight_rect_for_byte_range`] without a second layout pass.
pub fn code_block<'t>(
    ui: &mut Ui,
    max_width: f32,
    text: &str,
    layouter: &'t mut dyn FnMut(&Ui, &dyn TextBuffer, f32) -> std::sync::Arc<egui::Galley>,
    scroll_to_active_match: Option<Range<usize>>,
) -> (egui::Pos2, std::sync::Arc<egui::Galley>) {
    let mut text = text.strip_suffix('\n').unwrap_or(text);

    // To manually add background color to the code block, we imitate what
    // TextEdit does internally
    let where_to_put_background = ui.painter().add(egui::Shape::Noop);

    // We use a `TextEdit` to make the text selectable.
    // Note that we take a `&mut` to a non-`mut` `&str`, which is
    // the how to tell `egui` that the text is not editable.
    let output = egui::TextEdit::multiline(&mut text)
        .layouter(layouter)
        .desired_width(max_width)
        // prevent trailing lines
        .desired_rows(1)
        .show(ui);

    if let Some(range) = scroll_to_active_match
        && let Some(rect) = highlight_rect_for_byte_range(&output.galley, output.galley_pos, range)
    {
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
    }

    // Background color + frame (This is lost when TextEdit it not editable)
    let frame_rect = output.response.rect;
    ui.painter().set(
        where_to_put_background,
        epaint::RectShape::new(
            frame_rect,
            ui.style().noninteractive().corner_radius,
            ui.visuals().extreme_bg_color,
            ui.visuals().widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Outside,
        ),
    );

    // Copy icon area
    let button_area = frame_rect.shrink2(ui.style().spacing.button_padding);

    // Check if we should show the check mark instead of the copy icon if the text was copied
    // and the mouse is hovered
    let persistent_id = ui.make_persistent_id(output.response.id);
    let copied_icon = ui.memory_mut(|m| *m.data.get_temp_mut_or_default::<bool>(persistent_id));

    let copy_button = copy_button(
        &mut ui.new_child(
            egui::UiBuilder::new()
                .max_rect(button_area)
                .layout(egui::Layout::right_to_left(egui::Align::Min)),
        ),
        copied_icon,
    )
    // workaround for a regression after egui 0.27 where the edit cursor was shown even when
    // hovering over the button. We try interact_cursor first to allow the cursor to be
    // overridden
    .on_hover_cursor(
        ui.visuals()
            .interact_cursor
            .unwrap_or(egui::CursorIcon::Default),
    );

    // Update icon state in persistent memory
    if copied_icon && !copy_button.hovered() {
        ui.memory_mut(|m| *m.data.get_temp_mut_or_default(persistent_id) = false);
    }

    if !copied_icon && copy_button.clicked() {
        ui.memory_mut(|m| *m.data.get_temp_mut_or_default(persistent_id) = true);
    }

    if copy_button.clicked() {
        use egui::TextBuffer as _;

        let copy_text = if let Some(cursor) = output.cursor_range {
            let selected_chars = cursor.as_sorted_char_range();
            let selected_text = text.char_range(selected_chars);

            if selected_text.is_empty() {
                text.to_owned()
            } else {
                selected_text.to_owned()
            }
        } else {
            text.to_owned()
        };

        ui.copy_text(copy_text);
    }

    (output.galley_pos, output.galley)
}

/// The copy button of a code block: two overlapping squares, or a check mark once
/// `copied`. The icon is painted rather than drawn with a glyph, as fonts such as
/// Inter have neither glyph.
fn copy_button(ui: &mut Ui, copied: bool) -> egui::Response {
    let size = ui.text_style_height(&TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            ui.is_enabled(),
            if copied { "Copied" } else { "Copy" },
        )
    });

    if ui.is_rect_visible(rect) {
        let stroke = ui.style().interact(&response).fg_stroke;
        let icon = rect.shrink(size * 0.15);
        let painter = ui.painter();

        if copied {
            let point = |x: f32, y: f32| icon.lerp_inside(egui::vec2(x, y));
            painter.line(
                vec![point(0.1, 0.55), point(0.4, 0.85), point(0.9, 0.2)],
                stroke,
            );
        } else {
            let side = icon.width() * 0.7;
            let radius = side * 0.2;
            let back =
                Rect::from_min_size(icon.right_top() - egui::vec2(side, 0.0), Vec2::splat(side));
            let front = Rect::from_min_size(
                icon.left_bottom() - egui::vec2(0.0, side),
                Vec2::splat(side),
            );
            painter.rect_stroke(back, radius, stroke, egui::StrokeKind::Middle);

            // Fill the front square to hide the part of the back square under it
            painter.rect(
                front,
                radius,
                ui.visuals().extreme_bg_color,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
    }

    response
}

// Stripped down version of egui's Checkbox. The only difference is that this
// creates a noninteractive checkbox. ui.add_enabled could have been used instead,
// but it makes the checkbox too grey.
pub struct ImmutableCheckbox<'a> {
    checked: &'a mut bool,
}

impl<'a> ImmutableCheckbox<'a> {
    pub fn without_text(checked: &'a mut bool) -> Self {
        ImmutableCheckbox { checked }
    }
}

impl egui::Widget for ImmutableCheckbox<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let ImmutableCheckbox { checked } = self;

        let spacing = &ui.spacing();
        let icon_width = spacing.icon_width;

        let mut desired_size = egui::vec2(icon_width, 0.0);
        desired_size = desired_size.at_least(Vec2::splat(spacing.interact_size.y));
        desired_size.y = desired_size.y.max(icon_width);
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

        if ui.is_rect_visible(rect) {
            let visuals = ui.style().visuals.noninteractive();
            let (small_icon_rect, big_icon_rect) = ui.spacing().icon_rectangles(rect);
            ui.painter().add(epaint::RectShape::new(
                big_icon_rect.expand(visuals.expansion),
                visuals.corner_radius,
                visuals.bg_fill,
                visuals.bg_stroke,
                egui::StrokeKind::Inside,
            ));

            if *checked {
                // Check mark:
                ui.painter().add(egui::Shape::line(
                    vec![
                        egui::pos2(small_icon_rect.left(), small_icon_rect.center().y),
                        egui::pos2(small_icon_rect.center().x, small_icon_rect.bottom()),
                        egui::pos2(small_icon_rect.right(), small_icon_rect.top()),
                    ],
                    visuals.fg_stroke,
                ));
            }
        }

        response
    }
}

pub fn blockquote(ui: &mut Ui, accent: egui::Color32, add_contents: impl FnOnce(&mut Ui)) {
    let start = ui.painter().add(egui::Shape::Noop);
    let response = egui::Frame::new()
        // offset the frame so that we can use the space for the horizontal line and other stuff
        // By not using a separator we have better control
        .outer_margin(egui::Margin {
            left: 10,
            ..Default::default()
        })
        .show(ui, add_contents)
        .response;

    // FIXME: Add some rounding

    // The bar covers the quote's content from top to bottom
    ui.painter().set(
        start,
        egui::epaint::Shape::line_segment(
            [response.rect.left_top(), response.rect.left_bottom()],
            egui::Stroke::new(3.0, accent),
        ),
    );
}
