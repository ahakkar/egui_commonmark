//! The viewer's options. Each option that moves text renders its fixture in
//! `options/` and compares the layout with a snapshot. The others check the
//! shapes or the options they set.

use std::sync::Arc;

use egui::load::{ImageLoadResult, ImageLoader, ImagePoll, LoadError, SizeHint};
use egui::{Color32, Shape};

use super::rects::{render, text_rects};
use super::snapshots::layout_table;
use crate::{CommonMarkCache, CommonMarkScrollOptions, CommonMarkViewer};

/// Serves `sized:WxH` and `sized://WxH` as a blank image `W` px wide and `H` px
/// high, so that an image has a size without a decoder or a file.
struct SizedImages;

impl ImageLoader for SizedImages {
    fn id(&self) -> &'static str {
        "SizedImages"
    }

    fn load(&self, _: &egui::Context, uri: &str, _: SizeHint) -> ImageLoadResult {
        let Some((w, h)) = uri
            .strip_prefix("sized:")
            .and_then(|size| size.trim_start_matches('/').split_once('x'))
        else {
            return Err(LoadError::NotSupported);
        };

        let size = [w.parse().unwrap(), h.parse().unwrap()];

        Ok(ImagePoll::Ready {
            image: Arc::new(egui::ColorImage::filled(size, Color32::WHITE)),
        })
    }

    fn forget(&self, _: &str) {}

    fn forget_all(&self) {}

    fn byte_size(&self) -> usize {
        0
    }
}

/// The frames `shapes` renders: a tooltip needs three.
const FRAMES: usize = 3;

/// The shapes of `markdown` as `show` renders it in `FRAMES` frames, with
/// `SizedImages` installed after the viewer's own loaders, so that egui asks it
/// first, and `events` sent in the first frame.
fn shapes(
    events: Vec<egui::Event>,
    markdown: &str,
    mut show: impl FnMut(&mut egui::Ui, &mut CommonMarkCache, &str),
) -> Vec<Shape> {
    render(
        |ctx, cache| {
            egui_commonmark_backend::prepare_show(cache, ctx);
            ctx.add_image_loader(Arc::new(SizedImages));
            ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
        },
        events,
        FRAMES,
        |ui, cache| show(ui, cache, markdown),
    )
}

/// The rects of the text in `markdown` as `viewer` shows it.
fn layout(
    viewer: impl Fn() -> CommonMarkViewer<'static>,
    markdown: &str,
) -> Vec<(String, egui::Rect)> {
    text_rects(&shapes(Vec::new(), markdown, |ui, cache, md| {
        viewer().show(ui, cache, md);
    }))
}

/// The Markdown of the fixture `options/{name}.md`.
fn fixture(name: &str) -> String {
    std::fs::read_to_string(fixture_path(name)).unwrap()
}

fn fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/parsers/pulldown/tests/options")
        .join(format!("{name}.md"))
}

/// Compares `layout` of the fixture `name` with its snapshot, `options@{name}.md`,
/// after checking that it differs from `default`, the fixture's layout without
/// the option.
fn assert_option(name: &str, default: &[(String, egui::Rect)], layout: &[(String, egui::Rect)]) {
    assert_ne!(default, layout, "{name} doesn't change the layout");

    insta::with_settings!({
        prepend_module_to_snapshot => false,
        input_file => fixture_path(name),
    }, {
        insta::assert_snapshot!(format!("options@{name}.md"), layout_table(layout));
    });
}

/// Snapshots the fixture `name` as `viewer` shows it, which must differ from the
/// default viewer.
fn assert_viewer_option(name: &str, viewer: impl Fn() -> CommonMarkViewer<'static>) {
    let markdown = fixture(name);
    assert_option(
        name,
        &layout(CommonMarkViewer::new, &markdown),
        &layout(viewer, &markdown),
    );
}

/// Pins #52.
#[test]
fn indentation_spaces() {
    assert_viewer_option("indentation_spaces", || {
        CommonMarkViewer::new().indentation_spaces(8)
    });
}

/// Pins #52.
#[test]
fn table_column_spacing() {
    assert_viewer_option("table_column_spacing", || {
        CommonMarkViewer::new().table_column_spacing(40.0)
    });
}

/// Pins #52.
#[test]
fn max_image_width() {
    assert_viewer_option("max_image_width", || {
        CommonMarkViewer::new().max_image_width(Some(1000))
    });
}

/// Pins #52.
#[test]
fn default_width() {
    assert_viewer_option("default_width", || {
        CommonMarkViewer::new().default_width(Some(1000))
    });
}

/// Pins #52.
#[test]
fn default_implicit_uri_scheme() {
    assert_viewer_option("default_implicit_uri_scheme", || {
        CommonMarkViewer::new().default_implicit_uri_scheme("sized:")
    });
}

/// Pins #52.
#[test]
fn explicit_image_uri_scheme() {
    assert_viewer_option("explicit_image_uri_scheme", || {
        CommonMarkViewer::new().explicit_image_uri_scheme(true)
    });
}

/// The alt text shows on hover only when `show_alt_text_on_hover` is on.
///
/// Pins #52.
#[test]
fn show_alt_text_on_hover() {
    let markdown = fixture("show_alt_text_on_hover");
    let hover = || vec![egui::Event::PointerMoved(egui::pos2(10.0, 50.0))];

    let hovered = |viewer: fn() -> CommonMarkViewer<'static>| {
        text_rects(&shapes(hover(), &markdown, |ui, cache, md| {
            viewer().show(ui, cache, md);
        }))
    };

    let shown = hovered(CommonMarkViewer::new);
    let hidden = hovered(|| CommonMarkViewer::new().show_alt_text_on_hover(false));

    assert!(
        shown.iter().any(|(text, _)| text == "The alt text"),
        "{shown:?}"
    );
    assert_option("show_alt_text_on_hover", &shown, &hidden);
}

fn math(ui: &mut egui::Ui, tex: &str, inline: bool) {
    ui.label(format!("math {tex:?}, inline: {inline}"));
}

/// Pins #52.
#[test]
fn render_math_fn() {
    assert_viewer_option("render_math_fn", || {
        CommonMarkViewer::new().render_math_fn(Some(&math))
    });
}

fn html(ui: &mut egui::Ui, html: &str) {
    ui.label(format!("html {html:?}"));
}

/// Pins #52.
#[test]
fn render_html_fn() {
    assert_viewer_option("render_html_fn", || {
        CommonMarkViewer::new().render_html_fn(Some(&html))
    });
}

fn chart(ui: &mut egui::Ui, code: String) {
    ui.label(format!("chart {code:?}"));
}

/// Pins #52.
#[test]
fn render_codeblock_fn() {
    assert_viewer_option("render_codeblock_fn", || {
        CommonMarkViewer::new().render_codeblock_fn("chart", Some(&chart))
    });
}

/// `None` removes the function set for a language.
///
/// Pins #52.
#[test]
fn render_codeblock_fn_none() {
    let markdown = fixture("render_codeblock_fn");

    let removed = || {
        CommonMarkViewer::new()
            .render_codeblock_fn("chart", Some(&chart))
            .render_codeblock_fn("chart", None)
    };

    assert_eq!(
        layout(removed, &markdown),
        layout(CommonMarkViewer::new, &markdown)
    );
}

/// Pins #52.
#[test]
fn enable_scroll_to_heading() {
    assert_viewer_option("enable_scroll_to_heading", || {
        CommonMarkViewer::new().enable_scroll_to_heading(true)
    });
}

/// The rects of the text in `markdown` as `show_scrollable` shows it with
/// `scroll_options`.
fn scrollable_layout(
    scroll_options: &CommonMarkScrollOptions,
    markdown: &str,
) -> Vec<(String, egui::Rect)> {
    text_rects(&shapes(Vec::new(), markdown, |ui, cache, md| {
        CommonMarkViewer::new().show_scrollable(
            egui::Id::unique("scrollable"),
            ui,
            cache,
            scroll_options,
            md,
        );
    }))
}

/// Snapshots the fixture `name` as `show_scrollable` shows it with
/// `scroll_options`, which must differ from the default scroll options.
fn assert_scroll_option(name: &str, scroll_options: &CommonMarkScrollOptions) {
    let markdown = fixture(name);
    assert_option(
        name,
        &scrollable_layout(&CommonMarkScrollOptions::default(), &markdown),
        &scrollable_layout(scroll_options, &markdown),
    );
}

/// Pins #52.
#[test]
fn content_margin() {
    assert_scroll_option(
        "content_margin",
        &CommonMarkScrollOptions::default().content_margin(egui::Margin::same(24)),
    );
}

/// `horizontal_scrolling`, `wheel_scroll_multiplier` and `scroll_source` change
/// how input scrolls and no text rect, as egui's scroll area still fits its
/// content to its width, so this checks that they are set.
///
/// Pins #52.
#[test]
fn scroll_input_options() {
    let multiplier = egui::vec2(2.0, 3.0);
    let source = egui::scroll_area::ScrollSource::MOUSE_WHEEL;
    let options = CommonMarkScrollOptions::default()
        .horizontal_scrolling(true)
        .wheel_scroll_multiplier(multiplier)
        .scroll_source(source);

    assert!(options.horizontal_scrolling);
    assert_eq!(options.wheel_scroll_multiplier, multiplier);
    assert_eq!(options.scroll_source, source);
}

/// The colour of each piece of text in `markdown` as `viewer` shows it with
/// `visuals`.
#[cfg(feature = "better_syntax_highlighting")]
fn text_colors(
    visuals: egui::Visuals,
    viewer: impl Fn() -> CommonMarkViewer<'static>,
    markdown: &str,
) -> Vec<Color32> {
    let shapes = shapes(Vec::new(), markdown, |ui, cache, md| {
        ui.style_mut().visuals = visuals.clone();
        viewer().show(ui, cache, md);
    });

    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(t) => Some(t.galley.job.sections.iter().map(|s| s.format.color)),
            _ => None,
        })
        .flatten()
        .collect()
}

#[cfg(feature = "better_syntax_highlighting")]
const RUST: &str = "```rust\nfn main() { let x = 1; }\n```\n";

/// `syntax_theme_light` colours a code block in light mode only.
///
/// Pins #52.
#[cfg(feature = "better_syntax_highlighting")]
#[test]
fn syntax_theme_light() {
    let themed = || CommonMarkViewer::new().syntax_theme_light("Solarized (light)");
    let light = egui::Visuals::light;
    let dark = egui::Visuals::dark;

    assert_ne!(
        text_colors(light(), themed, RUST),
        text_colors(light(), CommonMarkViewer::new, RUST)
    );
    assert_eq!(
        text_colors(dark(), themed, RUST),
        text_colors(dark(), CommonMarkViewer::new, RUST)
    );
}

/// `syntax_theme_dark` colours a code block in dark mode only.
///
/// Pins #52.
#[cfg(feature = "better_syntax_highlighting")]
#[test]
fn syntax_theme_dark() {
    let themed = || CommonMarkViewer::new().syntax_theme_dark("Solarized (dark)");
    let light = egui::Visuals::light;
    let dark = egui::Visuals::dark;

    assert_ne!(
        text_colors(dark(), themed, RUST),
        text_colors(dark(), CommonMarkViewer::new, RUST)
    );
    assert_eq!(
        text_colors(light(), themed, RUST),
        text_colors(light(), CommonMarkViewer::new, RUST)
    );
}

/// The background of each search match in `markdown`, which matches `match`
/// twice, as `viewer` shows it, in the order painted.
#[cfg(feature = "regex")]
fn match_backgrounds(viewer: impl Fn() -> CommonMarkViewer<'static>) -> Vec<Color32> {
    let markdown = "The first match and the second match.";
    let shapes = shapes(Vec::new(), markdown, |ui, cache, md| {
        if cache.search_ranges(&egui::Id::NULL).is_empty() {
            *cache.search_query_mut(&egui::Id::NULL) = "match".to_owned();
            cache.update_search_matches(&egui::Id::NULL, md);
        }

        viewer().show(ui, cache, md);
    });

    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(t) => Some(t.galley.job.sections.iter().map(|s| s.format.background)),
            _ => None,
        })
        .flatten()
        .filter(|&background| background != Color32::TRANSPARENT)
        .collect()
}

/// `search_match_color` sets the background of the matches that aren't active.
///
/// Pins #52.
#[cfg(feature = "regex")]
#[test]
fn search_match_color() {
    let default = match_backgrounds(CommonMarkViewer::new);
    let set = match_backgrounds(|| CommonMarkViewer::new().search_match_color(Color32::RED));

    assert_eq!(default.len(), 2);
    assert_ne!(default[1], Color32::RED);
    assert_eq!(set, [default[0], Color32::RED]);
}

/// `search_active_match_color` sets the background of the active match.
///
/// Pins #52.
#[cfg(feature = "regex")]
#[test]
fn search_active_match_color() {
    let default = match_backgrounds(CommonMarkViewer::new);
    let set =
        match_backgrounds(|| CommonMarkViewer::new().search_active_match_color(Color32::BLUE));

    assert_eq!(default.len(), 2);
    assert_ne!(default[0], Color32::BLUE);
    assert_eq!(set, [Color32::BLUE, default[1]]);
}

/// The text rects of `markdown` as `show` draws it, and whether the cache has
/// state under `id` after the last frame.
fn layout_and_state(
    id: egui::Id,
    markdown: &str,
    show: impl Fn(&mut egui::Ui, &mut CommonMarkCache, &str),
) -> (Vec<(String, egui::Rect)>, bool) {
    let mut has_state = false;
    let mut frames = 0;
    let shapes = shapes(Vec::new(), markdown, |ui, cache, md| {
        show(ui, cache, md);
        frames += 1;

        if frames == FRAMES {
            has_state = cache.clear_viewer(&id);
        }
    });

    (text_rects(&shapes), has_state)
}

/// `show_with_id` renders as `show` does, and keeps its state under its id.
///
/// Pins #52.
#[test]
fn show_with_id() {
    let id = egui::Id::unique("viewer");
    let markdown = fixture("content_margin");
    let (shown, shown_state) = layout_and_state(id, &markdown, |ui, cache, md| {
        CommonMarkViewer::new().show(ui, cache, md);
    });
    let (with_id, with_id_state) = layout_and_state(id, &markdown, |ui, cache, md| {
        CommonMarkViewer::new().show_with_id(id, ui, cache, md);
    });

    assert_eq!(with_id, shown);
    assert!(with_id_state);
    assert!(!shown_state);
}

/// The `Debug` output of the options holds the values the builder set.
///
/// Pins #52.
#[test]
fn options_debug() {
    let viewer = CommonMarkViewer::new()
        .indentation_spaces(7)
        .default_implicit_uri_scheme("sized:");
    #[cfg(feature = "better_syntax_highlighting")]
    let viewer = viewer.syntax_theme_light("Solarized (light)");
    #[cfg(feature = "regex")]
    let viewer = viewer.search_match_color(Color32::RED);
    let debug = format!("{viewer:?}");

    assert!(debug.contains("indentation_spaces: 7"), "{debug}");
    assert!(
        debug.contains(r#"default_implicit_uri_scheme: "sized:""#),
        "{debug}"
    );
    #[cfg(feature = "better_syntax_highlighting")]
    assert!(
        debug.contains(r#"theme_light: "Solarized (light)""#),
        "{debug}"
    );
    #[cfg(feature = "regex")]
    assert!(
        debug.contains(&format!("search_match_bg: Some({:?})", Color32::RED)),
        "{debug}"
    );
}
