use crate::{CommonMarkCache, CommonMarkViewer};
use egui::epaint::RectShape;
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
    fn collect(shape: &Shape, texts: &mut Vec<(String, Rect)>, fills: &mut Vec<(Rect, Color32)>) {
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

/// Pins #14.
#[test]
fn default_table_is_striped_without_a_header_fill() {
    for theme in [Theme::Light, Theme::Dark] {
        let (fills, stripe) = row_fills(theme, CommonMarkViewer::new);
        assert_eq!(fills, [None, Some(stripe), None, Some(stripe), None]);
    }
}

/// Pins #14.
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

/// Pins #14.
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

/// Pins #14.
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

/// The shapes that a header fill's geometry is checked against.
struct Rendered {
    /// The rect shapes with a stroke and no fill: the borders of the tables.
    frames: Vec<RectShape>,
    /// The rect shapes filled with `LIGHT` or `DARK`.
    header_fills: Vec<RectShape>,
    /// Each text and its rect.
    texts: Vec<(String, Rect)>,
}

/// Renders `markdown` with a header fill set for both themes, `passes` times, on
/// a screen `width` wide, and collects the shapes of the last pass. Each pass is
/// one frame: egui doesn't run a discarded pass again.
fn render(markdown: &str, theme: Theme, width: f32, passes: usize) -> Rendered {
    fn collect(shape: &Shape, out: &mut Rendered) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
            Shape::Text(t) => out.texts.push((
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            Shape::Rect(r) if r.fill == LIGHT || r.fill == DARK => out.header_fills.push(r.clone()),
            Shape::Rect(r) if r.fill == Color32::TRANSPARENT && r.stroke.width > 0.0 => {
                out.frames.push(r.clone());
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());
    ctx.set_theme(theme);
    ctx.options_mut(|o| o.max_passes = std::num::NonZeroUsize::MIN);
    let mut cache = CommonMarkCache::default();
    let mut out = Rendered {
        frames: Vec::new(),
        header_fills: Vec::new(),
        texts: Vec::new(),
    };

    for _ in 0..passes {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 2000.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            CommonMarkViewer::new()
                .table_header_fill_light(LIGHT)
                .table_header_fill_dark(DARK)
                .show(ui, &mut cache, markdown);
        });
        out.frames.clear();
        out.header_fills.clear();
        out.texts.clear();
        output
            .shapes
            .iter()
            .for_each(|s| collect(&s.shape, &mut out));
        output.drop_without_applying_deltas();
    }

    out
}

impl Rendered {
    /// The only table border and the only header fill.
    fn frame_and_fill(&self) -> (&RectShape, &RectShape) {
        assert_eq!(self.frames.len(), 1, "table borders: {:?}", self.frames);
        assert_eq!(
            self.header_fills.len(),
            1,
            "header fills: {:?}",
            self.header_fills
        );
        (&self.frames[0], &self.header_fills[0])
    }

    fn text(&self, text: &str) -> Rect {
        self.texts
            .iter()
            .find(|(t, _)| t == text)
            .unwrap_or_else(|| panic!("{text:?} was not rendered"))
            .1
    }
}

/// Checks that `fill` reaches the inside of `frame`'s stroke on the top, left and
/// right, with the frame's top corners less the stroke width and square bottom
/// corners.
fn assert_fill_reaches_border(frame: &RectShape, fill: &RectShape) {
    let stroke = frame.stroke.width;
    let inside = frame.rect.shrink(stroke);
    assert_eq!(
        fill.rect.min, inside.min,
        "fill {fill:?} in frame {frame:?}"
    );
    assert_eq!(
        fill.rect.max.x, inside.max.x,
        "fill {fill:?} in frame {frame:?}"
    );

    let radius = |r: u8| (f32::from(r) - stroke).max(0.0).round() as u8;
    let expected = egui::CornerRadius {
        nw: radius(frame.corner_radius.nw),
        ne: radius(frame.corner_radius.ne),
        sw: 0,
        se: 0,
    };
    assert_eq!(fill.corner_radius, expected);
}

/// Checks that `fill` ends halfway between the `header` and `body` cells.
fn assert_fill_ends_between(fill: &RectShape, header: Rect, body: Rect) {
    let halfway = 0.5 * (header.max.y + body.min.y);
    assert!(
        (fill.rect.max.y - halfway).abs() <= 0.5,
        "fill ends at {}, halfway is {halfway}",
        fill.rect.max.y
    );
}

/// Pins #20.
#[test]
fn header_fill_reaches_the_border() {
    for theme in [Theme::Light, Theme::Dark] {
        let rendered = render("| Name | Age |\n|---|---|\n| Ann | 30 |\n", theme, 800.0, 2);
        let (frame, fill) = rendered.frame_and_fill();
        assert_fill_reaches_border(frame, fill);
        assert_fill_ends_between(fill, rendered.text("Name"), rendered.text("Ann"));
    }
}

/// Pins #20.
#[test]
fn header_fill_of_a_narrow_table_stays_inside_the_border() {
    // `B` is narrower than the grid's `min_col_width`
    let rendered = render("| A | B |\n|---|---|\n| 1 | 2 |\n", Theme::Light, 800.0, 2);
    let (frame, fill) = rendered.frame_and_fill();
    assert_fill_reaches_border(frame, fill);
    assert_fill_ends_between(fill, rendered.text("A"), rendered.text("1"));
}

/// Pins #20.
#[test]
fn header_fill_of_a_table_in_a_block_quote_reaches_the_border() {
    let rendered = render(
        "> | A | B |\n> |---|---|\n> | 1 | 2 |\n",
        Theme::Light,
        800.0,
        2,
    );
    let (frame, fill) = rendered.frame_and_fill();
    assert_fill_reaches_border(frame, fill);
    assert_fill_ends_between(fill, rendered.text("A"), rendered.text("1"));
}

/// Pins #20.
#[test]
fn header_fill_of_a_scrolling_table_reaches_the_border() {
    let wide = "word ".repeat(40);
    let markdown = format!("| A | {wide} |\n|---|---|\n| 1 | 2 |\n");
    let width = 300.0;
    let rendered = render(&markdown, Theme::Light, width, 2);
    let (frame, fill) = rendered.frame_and_fill();
    assert!(
        frame.rect.max.x <= width,
        "the table doesn't scroll: {frame:?}"
    );
    assert!(
        rendered.text(wide.trim_end()).max.x > width,
        "the table doesn't scroll"
    );
    assert_fill_reaches_border(frame, fill);
    assert_fill_ends_between(fill, rendered.text("A"), rendered.text("1"));
}

/// Pins #20.
#[test]
fn header_is_filled_on_the_first_frame() {
    // On the first frame the grid hasn't recorded its row heights yet
    let rendered = render(TABLE, Theme::Light, 800.0, 1);
    let (frame, fill) = rendered.frame_and_fill();
    assert_fill_reaches_border(frame, fill);
    assert!(fill.rect.height() > 0.0, "empty fill: {fill:?}");
}
