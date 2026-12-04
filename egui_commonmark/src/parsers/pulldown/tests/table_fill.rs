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
