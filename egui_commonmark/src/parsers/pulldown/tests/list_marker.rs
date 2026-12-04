use crate::{CommonMarkCache, CommonMarkViewer};
use egui::epaint::TextShape;
use egui::{Pos2, Rect, Shape};

/// What a rendered frame painted that the tests measure.
#[derive(Default)]
struct Frame {
    texts: Vec<TextShape>,
    /// Bullets: their centre and whether they are filled
    bullets: Vec<(Pos2, bool)>,
}

/// Renders `markdown` with egui's default fonts, its style changed by `style`.
fn render(markdown: &str, style: impl Fn(&mut egui::Style)) -> Frame {
    fn collect(shape: &Shape, frame: &mut Frame) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, frame)),
            Shape::Text(t) => frame.texts.push(t.clone()),
            Shape::Circle(c) => frame.bullets.push((c.center, c.fill.a() != 0)),
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());
    ctx.all_styles_mut(style);
    let mut cache = CommonMarkCache::default();
    let mut frame = Frame::default();

    // The first pass only measures tables
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 2000.0))),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            CommonMarkViewer::new().show(ui, &mut cache, markdown);
        });
        frame = Frame::default();
        output
            .shapes
            .iter()
            .for_each(|s| collect(&s.shape, &mut frame));
        output.drop_without_applying_deltas();
    }

    frame
}

/// A body row taller than `interact_size.y`
fn tall_rows(style: &mut egui::Style) {
    style.spacing.interact_size.y = 10.0;
}

/// egui's defaults, where a body row is shorter than `interact_size.y`
fn short_rows(_: &mut egui::Style) {}

fn text<'a>(frame: &'a Frame, text: &str) -> &'a TextShape {
    let mut found = frame.texts.iter().filter(|t| t.galley.text() == text);
    let shape = found.next().unwrap_or_else(|| {
        let texts: Vec<_> = frame.texts.iter().map(|t| t.galley.text()).collect();
        panic!("{text:?} was not rendered: {texts:?}")
    });
    assert!(
        found.next().is_none(),
        "{text:?} was rendered several times"
    );
    shape
}

/// The baseline of the first row of `shape`
fn baseline(shape: &TextShape) -> f32 {
    let row = &shape.galley.rows[0];
    let glyph = row.row.glyphs.first().expect("the first row has glyphs");
    shape.pos.y + row.pos.y + glyph.pos.y
}

/// The middle of the lowercase letters in the first row of `shape`, from the ink of
/// its first letter that has neither an ascender nor a descender
fn lowercase_middle(shape: &TextShape) -> f32 {
    let row = &shape.galley.rows[0];
    let glyph = row
        .row
        .glyphs
        .iter()
        .find(|g| "acemnorsuvwxz".contains(g.chr))
        .expect("the first row has a lowercase letter without ascender or descender");
    let top = shape.pos.y + row.pos.y + glyph.pos.y + glyph.uv_rect.offset.y;
    top + glyph.uv_rect.size.y / 2.0
}

#[track_caller]
fn assert_within_a_pixel(a: f32, b: f32, what: &str) {
    assert!(
        (a - b).abs() <= 1.0,
        "{what}: {a} and {b} are more than 1 px apart"
    );
}

const TIGHT: &str = "\
- Alpha item
- `code` Beta
  - Nested gamma

1. Delta number
";

const LOOSE: &str = "\
- Alpha item

- `code` Beta

  - Nested gamma

    - Nested more

1. Delta number

2. Echo number
";

/// How far a bullet's centre may be from the middle of the lowercase letters. With
/// egui's default font a body row is 15 px with lowercase letters at 5–12 px, so a
/// bullet in the middle of the row is about 1 px above their middle.
const BULLET_TOLERANCE: f32 = 1.5;

/// Checks that each bullet is level with the lowercase letters of its item's first
/// row of text. `items` gives each bullet in order: whether it is filled, and the
/// texts of its item's first row.
#[track_caller]
fn assert_bullets_level(frame: &Frame, items: &[(bool, &[&str])]) {
    assert_eq!(frame.bullets.len(), items.len(), "the number of bullets");

    for (&(centre, filled), &(should_fill, texts)) in frame.bullets.iter().zip(items) {
        assert_eq!(
            filled, should_fill,
            "whether the bullet of {texts:?} is filled"
        );

        for &t in texts {
            let middle = lowercase_middle(text(frame, t));
            assert!(
                (centre.y - middle).abs() <= BULLET_TOLERANCE,
                "the bullet of {t:?} is at {}, its lowercase letters' middle at {middle}",
                centre.y,
            );
        }
    }
}

#[track_caller]
fn assert_number_level(frame: &Frame, number: &str, item: &str) {
    assert_within_a_pixel(
        baseline(text(frame, number)),
        baseline(text(frame, item)),
        &format!("the baselines of {number:?} and {item:?}"),
    );
}

/// Changes the style that a test renders with
type StyleFn = fn(&mut egui::Style);

fn styles() -> [(&'static str, StyleFn); 2] {
    [("tall rows", tall_rows), ("short rows", short_rows)]
}

#[test]
fn tight_list_markers_are_level_with_their_text() {
    for (name, style) in styles() {
        let frame = render(TIGHT, style);
        println!("{name}");
        assert_bullets_level(
            &frame,
            &[
                (true, &["Alpha item"]),
                (true, &["code", " Beta"]),
                (false, &["Nested gamma"]),
            ],
        );
        assert_number_level(&frame, "1.", "Delta number");
    }
}

#[test]
fn loose_list_markers_are_level_with_their_text() {
    for (name, style) in styles() {
        let frame = render(LOOSE, style);
        println!("{name}");
        assert_bullets_level(
            &frame,
            &[
                (true, &["Alpha item"]),
                (true, &["code", " Beta"]),
                (false, &["Nested gamma"]),
                (false, &["Nested more"]),
            ],
        );
        assert_number_level(&frame, "1.", "Delta number");
        assert_number_level(&frame, "2.", "Echo number");
    }
}

#[test]
fn definition_text_stays_on_one_baseline() {
    for (name, style) in styles() {
        let frame = render("Term\n: Plain *emph* tail\n", style);
        println!("{name}");
        let plain = baseline(text(&frame, "Plain "));

        for t in ["emph", " tail"] {
            assert_within_a_pixel(
                baseline(text(&frame, t)),
                plain,
                &format!("the baselines of {t:?} and \"Plain \""),
            );
        }
    }
}
