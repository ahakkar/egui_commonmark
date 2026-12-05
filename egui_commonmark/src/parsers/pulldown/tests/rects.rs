//! Headless rendering that returns the rect of each piece of text, shared by the
//! spacing tests and the layout snapshots.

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
    ctx.all_styles_mut(style);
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
