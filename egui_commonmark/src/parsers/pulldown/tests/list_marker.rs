use crate::{CommonMarkCache, CommonMarkViewer};
use egui::epaint::TextShape;
use egui::{Pos2, Rect, Shape};

/// What a rendered frame painted that the tests measure.
#[derive(Default)]
struct Frame {
    texts: Vec<TextShape>,
    /// Bullets: their centre and whether they are filled
    bullets: Vec<(Pos2, bool)>,
    /// The boxes of task list checkboxes
    checkboxes: Vec<Rect>,
}

/// How a test renders its markdown
#[derive(Clone, Copy, Debug)]
struct Case {
    /// Whether the body font has a line gap below its text, which makes a body row
    /// taller than the font's own row
    line_gap: bool,
    body_size: f32,
    /// Whether a body row is taller than `interact_size.y`. egui's default
    /// `interact_size.y` is taller than a body row of its default fonts.
    tall_rows: bool,
    /// Whether the monospace font is 1.3 times the body size, which makes a row of
    /// inline code taller than a body row. Otherwise it is egui's default size, whose
    /// row is taller than a body row at egui's default body size only.
    tall_code: bool,
    /// Whether the markdown is shown with `show_mut`, which makes checkboxes
    /// clickable
    mutable: bool,
}

/// Each case to render with: egui's default fonts and a font with a line gap, at
/// several body sizes, with a body row taller and shorter than `interact_size.y`, and
/// with egui's default monospace size and a larger one
fn cases() -> impl Iterator<Item = Case> {
    [false, true].into_iter().flat_map(|line_gap| {
        [12.5, 16.0, 21.0].into_iter().flat_map(move |body_size| {
            [false, true].into_iter().flat_map(move |tall_rows| {
                [false, true].into_iter().map(move |tall_code| Case {
                    line_gap,
                    body_size,
                    tall_rows,
                    tall_code,
                    mutable: false,
                })
            })
        })
    })
}

/// Reads the big-endian `u16` at `at` in `bytes`
fn read_u16(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

/// Reads the big-endian `i16` at `at` in `bytes`
fn read_i16(bytes: &[u8], at: usize) -> i16 {
    i16::from_be_bytes([bytes[at], bytes[at + 1]])
}

/// The offset in `font` of the table `tag`
fn table(font: &[u8], tag: &[u8; 4]) -> usize {
    let tables = usize::from(read_u16(font, 4));
    (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&record| &font[record..record + 4] == tag)
        .map(|record| u32::from_be_bytes(font[record + 8..record + 12].try_into().unwrap()))
        .unwrap_or_else(|| panic!("the font has no {:?} table", std::str::from_utf8(tag)))
        as usize
}

/// egui's default fonts, with a line gap in the proportional font that makes its row
/// 1.5 times its size, as `line-height: 1.5` does in CSS. egui puts the gap below the
/// text.
fn fonts_with_line_gap() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    let name = &fonts.families[&egui::FontFamily::Proportional][0];
    let data = fonts.font_data.get_mut(name).unwrap();
    let mut font = data.bytes().to_vec();

    let units_per_em = f32::from(read_u16(&font, table(&font, b"head") + 18));

    // The line gap in the `hhea` table and the one in the `OS/2` table, whichever of
    // them the font uses, each after the table's ascender and descender
    for (tag, ascender) in [(b"hhea", 4), (b"OS/2", 68)] {
        let at = table(&font, tag) + ascender;
        let text_height = f32::from(read_i16(&font, at)) - f32::from(read_i16(&font, at + 2));
        let gap = (1.5 * units_per_em - text_height).round() as i16;
        font[at + 4..at + 6].copy_from_slice(&gap.to_be_bytes());
    }

    *data = std::sync::Arc::new(egui::FontData::from_owned(font).tweak(data.tweak.clone()));
    fonts
}

/// Renders `markdown` as `case` says.
fn render(markdown: &str, case: Case) -> Frame {
    fn collect(shape: &Shape, icon_width: f32, frame: &mut Frame) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, icon_width, frame)),
            Shape::Text(t) => frame.texts.push(t.clone()),
            Shape::Circle(c) => frame.bullets.push((c.center, c.fill.a() != 0)),
            // egui's checkbox also paints an empty frame, which is the size of the box
            // when `interact_size.y` is smaller than the box
            Shape::Rect(r)
                if r.rect.size() == egui::Vec2::splat(icon_width)
                    && (r.fill.a() != 0 || !r.stroke.is_empty()) =>
            {
                frame.checkboxes.push(r.rect);
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    ctx.set_fonts(if case.line_gap {
        fonts_with_line_gap()
    } else {
        egui::FontDefinitions::default()
    });
    ctx.all_styles_mut(|style| {
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::proportional(case.body_size),
        );

        if case.tall_code {
            style.text_styles.insert(
                egui::TextStyle::Monospace,
                egui::FontId::monospace(case.body_size * 1.3),
            );
        }

        if case.tall_rows {
            style.spacing.interact_size.y = 10.0;
        }
    });
    let icon_width = ctx.global_style().spacing.icon_width;
    let mut cache = CommonMarkCache::default();
    let mut frame = Frame::default();

    // The first pass only measures tables
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 2000.0))),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            if case.mutable {
                let mut source = markdown.to_owned();
                CommonMarkViewer::new().show_mut(ui, &mut cache, &mut source);
            } else {
                CommonMarkViewer::new().show(ui, &mut cache, markdown);
            }
        });
        frame = Frame::default();
        output
            .shapes
            .iter()
            .for_each(|s| collect(&s.shape, icon_width, &mut frame));
        output.drop_without_applying_deltas();
    }

    frame
}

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
/// its first `x` or `z`. Their tops and bottoms are flat, so their ink doesn't reach
/// past the x-height and the baseline as round letters' does.
fn lowercase_middle(shape: &TextShape) -> f32 {
    let row = &shape.galley.rows[0];
    let glyph = row
        .row
        .glyphs
        .iter()
        .find(|g| "xz".contains(g.chr))
        .expect("the first row has an x or a z");
    let top = shape.pos.y + row.pos.y + glyph.pos.y + glyph.uv_rect.offset.y;
    top + glyph.uv_rect.size.y / 2.0
}

#[track_caller]
fn assert_within(a: f32, b: f32, tolerance: f32, what: &str) {
    assert!(
        (a - b).abs() <= tolerance,
        "{what}: {a} and {b} are more than {tolerance} px apart"
    );
}

const TIGHT: &str = "\
- Alpha box
- `code` Beta box
  - Nested box

1. Delta number
";

const LOOSE: &str = "\
- Alpha box

- `code` Beta box

  - Nested box

    - Nested more box

1. Delta number

2. Echo number
";

const TIGHT_TASKS: &str = "\
- [ ] An open task box
- [x] A done task box
  - [ ] Nested task box
- [ ] `code` Task box
";

const LOOSE_TASKS: &str = "\
- [ ] An open task box

- [x] A done task box

  - [ ] Nested task box

- [ ] `code` Task box
";

/// The text after each checkbox in `TIGHT_TASKS` and `LOOSE_TASKS`
const TASKS: [&str; 4] = [
    "An open task box",
    "A done task box",
    "Nested task box",
    " Task box",
];

/// How far a bullet's centre may be from the middle of the lowercase letters, and a
/// checkbox's bottom edge from the baseline
const TOLERANCE: f32 = 0.5;

/// Checks that each bullet is level with the lowercase letters of its item's first
/// row of text. `items` gives each bullet in order: whether it is filled, and the
/// body text of its item's first row.
#[track_caller]
fn assert_bullets_level(frame: &Frame, items: &[(bool, &str)]) {
    assert_eq!(frame.bullets.len(), items.len(), "the number of bullets");

    for (&(centre, filled), &(should_fill, t)) in frame.bullets.iter().zip(items) {
        assert_eq!(filled, should_fill, "whether the bullet of {t:?} is filled");

        let middle = lowercase_middle(text(frame, t));
        assert_within(
            centre.y,
            middle,
            TOLERANCE,
            &format!("the bullet of {t:?} and its lowercase letters' middle"),
        );
    }
}

/// Checks that each checkbox's bottom edge is on the baseline of the text after it.
/// `items` gives the text after each checkbox in order.
#[track_caller]
fn assert_checkboxes_on_baseline(frame: &Frame, items: &[&str]) {
    assert_eq!(
        frame.checkboxes.len(),
        items.len(),
        "the number of checkboxes"
    );

    for (checkbox, &t) in frame.checkboxes.iter().zip(items) {
        assert_within(
            checkbox.bottom(),
            baseline(text(frame, t)),
            TOLERANCE,
            &format!("the bottom of the checkbox of {t:?} and the text's baseline"),
        );
    }
}

#[track_caller]
fn assert_number_level(frame: &Frame, number: &str, item: &str) {
    assert_within(
        baseline(text(frame, number)),
        baseline(text(frame, item)),
        1.0,
        &format!("the baselines of {number:?} and {item:?}"),
    );
}

/// Pins #22, #24 and #25.
#[test]
fn tight_list_markers_are_level_with_their_text() {
    for case in cases() {
        println!("{case:?}");
        let frame = render(TIGHT, case);
        assert_bullets_level(
            &frame,
            &[
                (true, "Alpha box"),
                (true, " Beta box"),
                (false, "Nested box"),
            ],
        );
        assert_number_level(&frame, "1.", "Delta number");
    }
}

/// Pins #22, #24 and #25.
#[test]
fn loose_list_markers_are_level_with_their_text() {
    for case in cases() {
        println!("{case:?}");
        let frame = render(LOOSE, case);
        assert_bullets_level(
            &frame,
            &[
                (true, "Alpha box"),
                (true, " Beta box"),
                (false, "Nested box"),
                (false, "Nested more box"),
            ],
        );
        assert_number_level(&frame, "1.", "Delta number");
        assert_number_level(&frame, "2.", "Echo number");
    }
}

/// Pins #24 and #25.
#[test]
fn task_list_checkboxes_sit_on_the_baseline() {
    for case in cases() {
        for mutable in [false, true] {
            let case = Case { mutable, ..case };

            for markdown in [TIGHT_TASKS, LOOSE_TASKS] {
                println!("{case:?}\n{markdown}");
                let frame = render(markdown, case);
                assert_checkboxes_on_baseline(&frame, &TASKS);
                assert_bullets_level(
                    &frame,
                    &[
                        (true, TASKS[0]),
                        (true, TASKS[1]),
                        (false, TASKS[2]),
                        (true, TASKS[3]),
                    ],
                );
            }
        }
    }
}

/// Pins #24.
#[test]
fn line_gap_is_below_the_text() {
    let case = Case {
        line_gap: false,
        body_size: 16.0,
        tall_rows: false,
        tall_code: false,
        mutable: false,
    };
    let without = render("Alpha", case);
    let with = render(
        "Alpha",
        Case {
            line_gap: true,
            ..case
        },
    );
    let without = text(&without, "Alpha");
    let with = text(&with, "Alpha");
    assert_within(with.galley.size().y, 24.0, 0.5, "the height of a body row");
    assert_within(baseline(with), baseline(without), 0.0, "the baselines");
}

/// Pins #22.
#[test]
fn definition_text_stays_on_one_baseline() {
    for case in cases() {
        println!("{case:?}");
        let frame = render("Term\n: Plain *emph* tail\n", case);
        let plain = baseline(text(&frame, "Plain "));

        for t in ["emph", " tail"] {
            assert_within(
                baseline(text(&frame, t)),
                plain,
                1.0,
                &format!("the baselines of {t:?} and \"Plain \""),
            );
        }
    }
}

/// Whether the font of `code` in `frame` has a taller row than the font of `t`, so
/// that the tests can check that they render the code taller where they mean to
fn code_is_taller(frame: &Frame, t: &str) -> bool {
    fn font_height(shape: &TextShape) -> f32 {
        shape.galley.rows[0].row.glyphs[0].font_height
    }

    font_height(text(frame, "code")) > font_height(text(frame, t))
}

/// Pins #25.
#[test]
fn text_after_inline_code_stays_on_the_baseline() {
    for case in cases() {
        println!("{case:?}");
        let frame = render("Before `code` after\n", case);
        assert_eq!(
            code_is_taller(&frame, "Before "),
            case.tall_code || (case.body_size == 12.5 && !case.line_gap),
            "whether the code's row is taller than a body row"
        );
        assert_within(
            baseline(text(&frame, " after")),
            baseline(text(&frame, "Before ")),
            TOLERANCE,
            "the baselines of \" after\" and \"Before \"",
        );
    }
}

/// The text after inline code at the start of a list item is as far below its bullet
/// as the text of an item without inline code
/// Pins #25.
#[test]
fn list_item_text_after_inline_code_is_where_it_is_without_code() {
    for case in cases() {
        println!("{case:?}");
        let frame = render(TIGHT, case);
        let below_bullet = |i: usize, t: &str| baseline(text(&frame, t)) - frame.bullets[i].0.y;
        assert_within(
            below_bullet(1, " Beta box"),
            below_bullet(0, "Alpha box"),
            TOLERANCE,
            "how far below their bullets \" Beta box\" and \"Alpha box\" are",
        );
    }
}
