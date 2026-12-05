//! Headless rendering that returns the rect of each piece of text, shared by the
//! spacing tests and the layout snapshots, and frames that send input, for the
//! input tests.

use crate::{CommonMarkCache, CommonMarkViewer};

/// The rects of the text in `markdown`, as rendered by the viewer `viewer` makes.
pub(super) fn layout_with(
    viewer: impl Fn() -> CommonMarkViewer<'static>,
    markdown: &str,
) -> Vec<(String, egui::Rect)> {
    styled_layout_with(|_| {}, viewer, markdown)
}

/// The rects of the text in `markdown`, as rendered by the viewer `viewer` makes in
/// egui's default style changed by `style`.
pub(super) fn styled_layout_with(
    style: impl FnMut(&mut egui::Style),
    viewer: impl Fn() -> CommonMarkViewer<'static>,
    markdown: &str,
) -> Vec<(String, egui::Rect)> {
    let shapes = render(
        |ctx, _| ctx.all_styles_mut(style),
        Vec::new(),
        2,
        |ui, cache| {
            viewer().show(ui, cache, markdown);
        },
    );

    text_rects(&shapes)
}

/// The shapes of the last of `frames` frames, with each `Shape::Vec` flattened.
///
/// `setup` runs before the first frame, `events` are sent in the first frame, and
/// `show` draws each frame as in [`run`]. The first frame only measures the tables.
/// A tooltip needs a third frame: it shows in the second, but egui doesn't paint it
/// while it measures it.
pub(super) fn render(
    setup: impl FnOnce(&egui::Context, &mut CommonMarkCache),
    events: Vec<egui::Event>,
    frames: usize,
    show: impl FnMut(&mut egui::Ui, &mut CommonMarkCache),
) -> Vec<egui::Shape> {
    let mut inputs = vec![Vec::new(); frames];

    if let Some(first) = inputs.first_mut() {
        *first = events;
    }

    run(setup, inputs, show).pop().unwrap_or_default()
}

/// Runs one frame for each item of `inputs`, sending that item's events in it, and
/// returns the shapes of each frame, with each `Shape::Vec` flattened.
///
/// `setup` runs before the first frame, and `show` draws each frame on an
/// 800 × 20000 screen with a `CommonMarkCache` the frames share. Egui keeps the
/// pointer, the keys held down, the focus and the scroll offsets between frames, as
/// in an app.
pub(super) fn run(
    setup: impl FnOnce(&egui::Context, &mut CommonMarkCache),
    inputs: Vec<Vec<egui::Event>>,
    mut show: impl FnMut(&mut egui::Ui, &mut CommonMarkCache),
) -> Vec<Vec<egui::Shape>> {
    fn flatten(shape: egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.into_iter().for_each(|s| flatten(s, out)),
            shape => out.push(shape),
        }
    }

    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());
    let mut cache = CommonMarkCache::default();
    setup(&ctx, &mut cache);
    let mut frames = Vec::new();

    for events in inputs {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 20000.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| show(ui, &mut cache));
        let mut shapes = Vec::new();
        output
            .shapes
            .drain(..)
            .for_each(|s| flatten(s.shape, &mut shapes));
        output.drop_without_applying_deltas();
        frames.push(shapes);
    }

    frames
}

/// The text of each text shape in `shapes` and its rect, in the order painted.
pub(super) fn text_rects(shapes: &[egui::Shape]) -> Vec<(String, egui::Rect)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(t) => Some((
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect()
}
