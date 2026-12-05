use std::fmt::Write as _;
use std::path::Path;

use super::rects::layout_with;
use crate::CommonMarkViewer;

/// The rect of each piece of text in the Markdown file at `path`, as rendered by
/// the default viewer.
fn rect_table(path: &Path) -> String {
    let markdown = std::fs::read_to_string(path).unwrap();
    layout_table(&layout_with(CommonMarkViewer::new, &markdown))
}

/// `layout` as a table with one line per rect, in the order they were painted,
/// rounded to 0.1 px.
pub(super) fn layout_table(layout: &[(String, egui::Rect)]) -> String {
    let mut table = String::from("      x       y       w      h  text\n");

    for (text, rect) in layout {
        // `+ 0.0` turns -0.0 into 0.0, so that a rect at the edge isn't printed as -0.0
        writeln!(
            table,
            "{:>7.1} {:>7.1} {:>7.1} {:>6.1}  {text:?}",
            rect.min.x + 0.0,
            rect.min.y + 0.0,
            rect.width(),
            rect.height(),
        )
        .unwrap();
    }

    table
}

/// Compares the layout of the Markdown file at `path` with its snapshot, named
/// after `name` and the file, as in `examples@lists.md.snap`.
fn assert_layout(name: &str, path: &Path) {
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!(name, rect_table(path));
    });
}

/// Snapshots the layout of each example in `examples/markdown`.
///
/// Images render as placeholders, as no image loaders are installed.
#[test]
fn examples() {
    insta::glob!("../../../../examples/markdown", "*.md", |path| {
        assert_layout("examples", path);
    });
}

/// Snapshots the layout of each fixture in `layout/`, one per fork issue, named
/// after the issue.
///
/// Images render as placeholders, as no image loaders are installed.
///
/// Pins #1, #3, #5, #7, #8, #11, #14, #15, #20, #22, #24 and #25.
#[test]
fn fixtures() {
    insta::glob!("layout", "*.md", |path| {
        assert_layout("fixtures", path);
    });
}
