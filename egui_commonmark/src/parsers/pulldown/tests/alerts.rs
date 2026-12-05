//! Alerts: a custom `AlertBundle`, an empty one, and the alerts the macros render.

use egui::{Color32, Shape};

use super::rects::{layout_with, render};
use crate::{Alert, AlertBundle, CommonMarkViewer};

const ACCENT: Color32 = Color32::from_rgb(10, 200, 120);

/// An alert for `[!CUSTOM]` with its own icon, title and colour.
fn custom() -> Alert {
    Alert {
        accent_color: ACCENT,
        icon: '★',
        identifier: "CUSTOM".to_owned(),
        identifier_rendered: "Custom title".to_owned(),
    }
}

/// Each piece of text in `shapes`, its colour and its rect, in the order painted.
fn colored_text(shapes: &[Shape]) -> Vec<(String, Color32, egui::Rect)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(t) => Some((
                t.galley.text().to_owned(),
                t.galley.job.sections[0].format.color,
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect()
}

/// The text `text` in `texts`, its colour and its rect.
fn find(texts: &[(String, Color32, egui::Rect)], text: &str) -> (Color32, egui::Rect) {
    texts
        .iter()
        .find(|(t, ..)| t == text)
        .map(|(_, color, rect)| (*color, *rect))
        .unwrap_or_else(|| panic!("{text:?} was not rendered: {texts:?}"))
}

/// Checks that `texts` holds the icon and title of `alert` in its colour, the title
/// on the icon's row and ending to its right, and `body` below them, with no `[!…]`
/// marker.
///
/// A label in a wrapped row starts its rect at the row's start, so the title's rect
/// starts where the icon's does.
fn assert_alert(texts: &[(String, Color32, egui::Rect)], alert: &Alert, body: &str) {
    let (icon_color, icon) = find(texts, &alert.icon.to_string());
    let (title_color, title) = find(texts, &alert.identifier_rendered);
    let (_, body) = find(texts, body);

    assert_eq!(icon_color, alert.accent_color);
    assert_eq!(title_color, alert.accent_color);
    assert!(title.right() > icon.right(), "{icon:?} {title:?}");
    assert_eq!(title.top(), icon.top());
    assert!(body.top() >= title.bottom(), "{title:?} {body:?}");
    assert!(
        !texts.iter().any(|(t, ..)| t.contains("[!")),
        "the marker was rendered: {texts:?}"
    );
}

/// `alerts` with a custom bundle renders its alert with its icon and title in its
/// colour.
///
/// Pins #53.
#[test]
fn custom_alert() {
    let shapes = render(
        |_, _| {},
        Vec::new(),
        2,
        |ui, cache| {
            CommonMarkViewer::new()
                .alerts(AlertBundle::from_alerts(vec![custom()]))
                .show(ui, cache, "> [!CUSTOM]\n> Body\n");
        },
    );

    assert_alert(&colored_text(&shapes), &custom(), "Body");
}

/// An empty bundle renders `[!NOTE]` as the text of a plain block quote.
///
/// Pins #53.
#[test]
fn empty_bundle() {
    let markdown = "> [!NOTE]\n> Body\n";
    let empty = layout_with(
        || CommonMarkViewer::new().alerts(AlertBundle::empty()),
        markdown,
    );
    let text: String = empty.iter().map(|(t, _)| t.as_str()).collect();

    assert!(AlertBundle::empty().is_empty());
    assert!(text.contains("[!NOTE]"), "{empty:?}");
    assert!(!text.contains("Note"), "{empty:?}");
    assert_ne!(empty, layout_with(CommonMarkViewer::new, markdown));
}

/// `into_alerts` returns the alerts the bundle was built from.
///
/// Pins #53.
#[test]
fn into_alerts() {
    let tip = Alert {
        identifier: "TIP".to_owned(),
        ..custom()
    };
    let mut alerts = AlertBundle::from_alerts(vec![custom(), tip]).into_alerts();
    alerts.sort_by(|a, b| a.identifier.cmp(&b.identifier));
    let summary: Vec<_> = alerts
        .iter()
        .map(|a| {
            (
                a.accent_color,
                a.icon,
                a.identifier.as_str(),
                a.identifier_rendered.as_str(),
            )
        })
        .collect();

    assert_eq!(
        summary,
        [
            (ACCENT, '★', "CUSTOM", "Custom title"),
            (ACCENT, '★', "TIP", "Custom title"),
        ]
    );
}

/// `commonmark!` renders an alert with `alert_ui`: the icon and title in the
/// alert's colour, on one row, and the body below them.
///
/// Pins #53.
#[cfg(feature = "macros")]
#[test]
fn macro_alert() {
    let shapes = render(
        |_, _| {},
        Vec::new(),
        2,
        |ui, cache| {
            crate::commonmark!(ui, cache, "> [!NOTE]\n> Body\n");
        },
    );
    let note = AlertBundle::gfm()
        .into_alerts()
        .into_iter()
        .find(|a| a.identifier == "NOTE")
        .unwrap();

    assert_alert(&colored_text(&shapes), &note, "Body");
}
