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
fn render(viewer: impl Fn() -> CommonMarkViewer<'static>, markdown: &str) -> (Vec<Piece>, Color32) {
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

/// Pins #15.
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

/// Pins #15.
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

/// Pins #15.
#[test]
fn strong_table_header_without_a_family() {
    let (pieces, strong) = render(|| CommonMarkViewer::new().table_header_strong(true), TABLE);

    for text in ["Head", "Strong", "after", "in body"] {
        assert_eq!(piece(&pieces, text).color, strong, "{text:?}");
        assert_eq!(family(&pieces, text), FontFamily::Proportional, "{text:?}");
    }

    assert_ne!(piece(&pieces, "body").color, strong);
}

/// Pins #15.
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
