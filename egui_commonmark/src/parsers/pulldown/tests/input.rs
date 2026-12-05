//! Input: link hooks, scrolling to a heading, keyboard scrolling and the viewer
//! state, driven by the clicks and keys a test sends.

use std::collections::HashMap;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect};

use super::rects::{render, run, text_rects};
use crate::{CommonMarkCache, CommonMarkScrollOptions, CommonMarkViewer};

/// The height of the scroll area in the scrolling tests.
const VIEW: f32 = 200.0;

/// The id of the viewer in the scrolling tests.
fn id() -> egui::Id {
    egui::Id::unique("input")
}

/// The rect of `text` in `shapes`.
fn rect_of(shapes: &[egui::Shape], text: &str) -> Rect {
    let rects = text_rects(shapes);
    rects
        .iter()
        .find(|(t, _)| t == text)
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("{text:?} was not painted: {rects:?}"))
}

/// The events of a click with `button` at `pos`: the press in one frame and the
/// release in the next.
fn click(pos: Pos2, button: PointerButton) -> [Vec<Event>; 2] {
    let event = |pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::default(),
    };

    [
        vec![Event::PointerMoved(pos), event(true)],
        vec![event(false)],
    ]
}

/// The event of pressing `key` with `modifiers` held, after the event that sets them.
pub(super) fn press(key: Key, modifiers: Modifiers) -> Vec<Event> {
    vec![
        Event::ModifiersChanged(modifiers),
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        },
    ]
}

/// A link to the heading `Middle {#middle}`, and lines 0 to 79 as paragraphs with
/// the heading after line 39.
fn long_document() -> String {
    let mut markdown = String::from("[To the middle](#middle)\n\n");

    for n in 0..80 {
        if n == 40 {
            markdown.push_str("## Middle {#middle}\n\n");
        }

        markdown.push_str(&format!("Line {n}\n\n"));
    }

    markdown
}

/// Runs a frame for each of `inputs` with [`long_document`] in a `show_scrollable`
/// viewer [`VIEW`] tall, with scroll animations off.
///
/// `setup` runs before the first frame, and `before` runs in each frame before the
/// viewer, in the scroll area's parent, with the frame's index.
fn scroll_run(
    setup: impl FnOnce(&mut CommonMarkCache),
    inputs: Vec<Vec<Event>>,
    mut before: impl FnMut(usize, &mut egui::Ui, &mut CommonMarkCache),
) -> Vec<Vec<egui::Shape>> {
    let markdown = long_document();
    let mut frame = 0;

    run(
        |ctx, cache| {
            ctx.all_styles_mut(|style| {
                style.scroll_animation = egui::style::ScrollAnimation::none();
            });
            setup(cache);
        },
        inputs,
        |ui, cache| {
            ui.allocate_ui(egui::vec2(800.0, VIEW), |ui| {
                before(frame, ui, cache);
                CommonMarkViewer::new()
                    .enable_scroll_to_heading(true)
                    .show_scrollable(
                        id(),
                        ui,
                        cache,
                        &CommonMarkScrollOptions::default(),
                        &markdown,
                    );
            });
            frame += 1;
        },
    )
}

/// The top of each piece of text in [`long_document`] with nothing scrolled, in a
/// scroll area tall enough to show all of it.
fn unscrolled_tops() -> HashMap<String, f32> {
    let markdown = long_document();
    let shapes = render(
        |_, _| {},
        Vec::new(),
        1,
        |ui, cache| {
            CommonMarkViewer::new()
                .enable_scroll_to_heading(true)
                .show_scrollable(
                    id(),
                    ui,
                    cache,
                    &CommonMarkScrollOptions::default(),
                    &markdown,
                );
        },
    );

    text_rects(&shapes)
        .into_iter()
        .filter(|(text, _)| text != "\n")
        .map(|(text, rect)| (text, rect.top()))
        .collect()
}

/// How far `shapes` is scrolled down: how far above its unscrolled top in `tops` a
/// piece of text that `shapes` paints is.
fn offset(tops: &HashMap<String, f32>, shapes: &[egui::Shape]) -> f32 {
    text_rects(shapes)
        .iter()
        .find_map(|(text, rect)| tops.get(text).map(|top| top - rect.top()))
        .expect("no text was painted")
}

/// The body text's row height, which an arrow key scrolls by.
fn line_height() -> f32 {
    let mut height = 0.0;
    run(
        |_, _| {},
        vec![Vec::new()],
        |ui, _| {
            height = ui.text_style_height(&egui::TextStyle::Body);
        },
    );
    height
}

/// Links to `hook` and to `https://example.com`, each on a line of its own.
const LINKS: &str = "[Hooked](hook)\n\n[Plain](https://example.com)\n";

/// The value of the hook `hook` after each frame of `inputs`, with [`LINKS`] shown
/// and `hook` added before the first frame.
fn hook_after_each_frame(inputs: Vec<Vec<Event>>) -> Vec<Option<bool>> {
    let mut hooks = Vec::new();
    run(
        |_, cache| cache.add_link_hook("hook"),
        inputs,
        |ui, cache| {
            CommonMarkViewer::new().show(ui, cache, LINKS);
            hooks.push(cache.get_link_hook("hook"));
        },
    );
    hooks
}

/// A primary or middle click on a hooked link sets its hook, and the next `show`
/// resets it.
///
/// Pins #54.
#[test]
fn click_sets_link_hook() {
    let shapes = render(
        |_, cache| cache.add_link_hook("hook"),
        Vec::new(),
        1,
        |ui, cache| {
            CommonMarkViewer::new().show(ui, cache, LINKS);
        },
    );
    let hooked = rect_of(&shapes, "Hooked").center();
    let plain = rect_of(&shapes, "Plain").center();

    for button in [PointerButton::Primary, PointerButton::Middle] {
        let [press, release] = click(hooked, button);
        let hooks = hook_after_each_frame(vec![Vec::new(), press, release, Vec::new()]);
        assert_eq!(
            hooks,
            [Some(false), Some(false), Some(true), Some(false)],
            "{button:?}"
        );
    }

    let [press, release] = click(plain, PointerButton::Primary);
    let hooks = hook_after_each_frame(vec![Vec::new(), press, release]);
    assert_eq!(hooks, [Some(false); 3]);
}

/// A hooked link shows no URL on hover, where a plain link shows its URL when
/// `url_in_tooltip` is on.
///
/// Pins #54.
#[test]
fn hooked_link_shows_no_url() {
    let hover = |hook: bool| {
        let shapes = render(
            |ctx, cache| {
                ctx.all_styles_mut(|style| {
                    style.url_in_tooltip = true;
                    style.interaction.tooltip_delay = 0.0;
                });

                if hook {
                    cache.add_link_hook("https://example.com");
                }
            },
            vec![Event::PointerMoved(egui::pos2(10.0, 10.0))],
            3,
            |ui, cache| {
                CommonMarkViewer::new().show(ui, cache, "[Link](https://example.com)\n");
            },
        );

        text_rects(&shapes)
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>()
    };

    let plain = hover(false);
    assert!(
        plain.iter().any(|t| t == "https://example.com"),
        "the plain link showed no URL: {plain:?}"
    );

    let hooked = hover(true);
    assert!(
        !hooked.iter().any(|t| t.contains("example.com")),
        "the hooked link showed its URL: {hooked:?}"
    );
}

/// `remove_link_hook`, `get_link_hook`, `link_hooks`, `link_hooks_mut` and
/// `link_hooks_clear` return and change the hooks `add_link_hook` added.
///
/// Pins #54.
#[test]
fn link_hook_accessors() {
    let mut cache = CommonMarkCache::default();
    assert_eq!(cache.get_link_hook("a"), None);

    cache.add_link_hook("a");
    cache.add_link_hook(String::from("b"));
    assert_eq!(cache.get_link_hook("a"), Some(false));
    assert_eq!(cache.link_hooks().len(), 2);

    cache.link_hooks_mut().insert("a".to_owned(), true);
    assert_eq!(cache.get_link_hook("a"), Some(true));
    assert_eq!(cache.remove_link_hook("a"), Some(true));
    assert_eq!(cache.remove_link_hook("a"), None);
    assert_eq!(cache.get_link_hook("a"), None);
    assert_eq!(cache.get_link_hook("b"), Some(false));

    cache.link_hooks_clear();
    assert!(cache.link_hooks().is_empty());
    assert_eq!(cache.get_link_hook("b"), None);
}

/// Frames the scrolling tests run: egui paints a scroll two frames after the frame
/// that asks for it.
pub(super) const SETTLE: usize = 2;

/// Runs [`scroll_run`] and returns the scroll offset of each frame.
fn offsets(
    setup: impl FnOnce(&mut CommonMarkCache),
    inputs: Vec<Vec<Event>>,
    before: impl FnMut(usize, &mut egui::Ui, &mut CommonMarkCache),
) -> Vec<f32> {
    let tops = unscrolled_tops();
    let result = scroll_run(setup, inputs, before);
    result.iter().map(|f| offset(&tops, f)).collect()
}

/// `scroll_to_heading` with `show_scrollable` moves the heading to the top of the
/// viewport, and `None` cancels a pending scroll.
///
/// Pins #54.
#[test]
fn scroll_to_heading() {
    let line = line_height();
    let mut top = f32::NAN;
    let result = scroll_run(
        |_| {},
        vec![Vec::new(); 2 + SETTLE],
        |frame, ui, cache| {
            top = ui.max_rect().top();

            if frame == 1 {
                cache.scroll_to_heading(&id(), Some("middle".to_owned()));
            }
        },
    );
    let heading = rect_of(&result[1 + SETTLE], "Middle");
    assert!(
        (top..top + line).contains(&heading.top()),
        "the heading is at {heading:?}, the viewport's top at {top}"
    );

    let cancelled = offsets(
        |_| {},
        vec![Vec::new(); 2 + SETTLE],
        |frame, _, cache| {
            if frame == 1 {
                cache.scroll_to_heading(&id(), Some("middle".to_owned()));
                cache.scroll_to_heading(&id(), None);
            }
        },
    );
    assert_eq!(cancelled, [0.0; 2 + SETTLE]);
}

/// A click on a link to a heading's id scrolls to the heading as `scroll_to_heading`
/// does, when `enable_scroll_to_heading` is on.
///
/// Pins #54.
#[test]
fn heading_link_scrolls_to_heading() {
    let frames = 3 + 2 * SETTLE;
    let to_heading = offsets(
        |cache| cache.scroll_to_heading(&id(), Some("middle".to_owned())),
        vec![Vec::new(); frames],
        |_, _, _| {},
    );

    let first = scroll_run(|_| {}, vec![Vec::new()], |_, _, _| {});
    let link = rect_of(&first[0], "To the middle").center();
    let [press, release] = click(link, PointerButton::Primary);
    let mut inputs = vec![Vec::new(), press, release];
    inputs.resize(frames, Vec::new());
    let clicked = offsets(|_| {}, inputs, |_, _, _| {});

    assert!(to_heading[frames - 1] > 0.0, "{to_heading:?}");
    assert_eq!(clicked[frames - 1], to_heading[frames - 1], "{clicked:?}");
}

/// The scroll offset of [`long_document`] in the frame that sends `events`, once the
/// viewer has scrolled to the middle heading, and once `events` have scrolled it,
/// and what `handle_keyboard_scrolling` returned in the frame that sent them.
///
/// Each frame calls `handle_keyboard_scrolling` with the `Ui` the viewer is in, and
/// then `before`.
fn key_scroll(
    events: Vec<Event>,
    mut before: impl FnMut(usize, &mut egui::Ui),
) -> (f32, f32, bool) {
    let mut scrolled = Vec::new();
    let sent = SETTLE;
    let mut inputs = vec![Vec::new(); sent + 1 + SETTLE];
    inputs[sent] = events;
    let offsets = offsets(
        |cache| cache.scroll_to_heading(&id(), Some("middle".to_owned())),
        inputs,
        |frame, ui, cache| {
            scrolled.push(cache.handle_keyboard_scrolling(&id(), ui));
            before(frame, ui);
        },
    );

    (offsets[sent], offsets[sent + SETTLE], scrolled[sent])
}

/// Each key `handle_keyboard_scrolling` handles moves the scroll offset: an arrow by
/// a line, a page key by the height of the `Ui` it is given, and Home, End and an
/// arrow with the command modifier to the top or the bottom. It returns whether a
/// key or the mouse wheel scrolled.
///
/// Pins #54.
#[test]
fn keyboard_scrolling() {
    let line = line_height();
    let tops = unscrolled_tops();
    let bottom = tops["Line 79"] + line - VIEW;
    let cases = [
        (Key::ArrowDown, Modifiers::NONE, Some(line)),
        (Key::ArrowUp, Modifiers::NONE, Some(-line)),
        (Key::PageDown, Modifiers::NONE, Some(VIEW)),
        (Key::PageUp, Modifiers::NONE, Some(-VIEW)),
        (Key::Home, Modifiers::NONE, None),
        (Key::ArrowUp, Modifiers::COMMAND, None),
        (Key::End, Modifiers::NONE, None),
        (Key::ArrowDown, Modifiers::COMMAND, None),
    ];

    for (key, modifiers, by) in cases {
        let (start, end, scrolled) = key_scroll(press(key, modifiers), |_, _| {});

        let expected = match (key, by) {
            (_, Some(by)) => start + by,
            (Key::Home | Key::ArrowUp, None) => 0.0,
            _ => bottom,
        };

        assert!(
            (end - expected).abs() < 0.5,
            "{key:?} {modifiers:?} scrolled from {start} to {end}, not to {expected}"
        );
        assert!(scrolled, "{key:?} {modifiers:?}");
    }

    let (start, end, scrolled) = key_scroll(press(Key::A, Modifiers::NONE), |_, _| {});
    assert_eq!((end, scrolled), (start, false));

    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -10.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    };
    let (_, _, scrolled) = key_scroll(vec![wheel], |_, _| {});
    assert!(scrolled);
}

/// No key moves the scroll offset while a text field has focus.
///
/// Pins #54.
#[test]
fn no_keyboard_scrolling_with_text_focus() {
    let keys = [
        (Key::ArrowDown, Modifiers::NONE),
        (Key::PageUp, Modifiers::NONE),
        (Key::Home, Modifiers::NONE),
        (Key::End, Modifiers::NONE),
        (Key::ArrowDown, Modifiers::COMMAND),
    ];

    for (key, modifiers) in keys {
        let mut field = String::new();
        let (start, end, scrolled) = key_scroll(press(key, modifiers), |frame, ui| {
            let response = ui.text_edit_singleline(&mut field);

            if frame == 0 {
                response.request_focus();
            }
        });
        assert_eq!((end, scrolled), (start, false), "{key:?} {modifiers:?}");
    }
}

/// `apply_pending_scroll_delta` scrolls a viewer shown with `show` in a scroll area
/// by the delta `handle_keyboard_scrolling` stored.
///
/// Pins #54.
#[test]
fn pending_scroll_delta_with_show() {
    let markdown = long_document();
    let tops = unscrolled_tops();
    let mut inputs = vec![Vec::new(); 2 + SETTLE];
    inputs[1] = press(Key::PageDown, Modifiers::NONE);
    let result = run(
        |ctx, _| {
            ctx.all_styles_mut(|style| {
                style.scroll_animation = egui::style::ScrollAnimation::none();
            });
        },
        inputs,
        |ui, cache| {
            ui.allocate_ui(egui::vec2(800.0, VIEW), |ui| {
                cache.handle_keyboard_scrolling(&id(), ui);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    cache.apply_pending_scroll_delta(&id(), ui);
                    CommonMarkViewer::new()
                        .enable_scroll_to_heading(true)
                        .show(ui, cache, &markdown);
                });
            });
        },
    );
    let offsets: Vec<f32> = result.iter().map(|f| offset(&tops, f)).collect();
    assert_eq!(offsets, [0.0, 0.0, 0.0, VIEW]);
}

/// `apply_pending_scroll_delta` panics for an id no viewer or call has used.
///
/// Pins #54 and #58.
#[test]
#[should_panic(expected = "None")]
fn pending_scroll_delta_without_viewer() {
    run(
        |_, _| {},
        vec![Vec::new()],
        |ui, cache| cache.apply_pending_scroll_delta(&id(), ui),
    );
}

/// `clear_viewer` removes one viewer's state, such as a pending scroll to a heading,
/// and returns whether the viewer had any. `clear_viewers` removes the state of all
/// of them.
///
/// Pins #54.
#[test]
fn clear_viewers() {
    /// Whether the viewer `id` scrolls to the middle heading when it and `other`
    /// have a pending scroll to it, and `clear` then runs.
    fn pending(other: egui::Id, clear: impl FnOnce(&mut CommonMarkCache)) -> bool {
        let offsets = offsets(
            |cache| {
                cache.scroll_to_heading(&id(), Some("middle".to_owned()));
                cache.scroll_to_heading(&other, Some("middle".to_owned()));
                clear(cache);
            },
            vec![Vec::new(); 1 + SETTLE],
            |_, _, _| {},
        );
        offsets[SETTLE] > 0.0
    }

    let other = egui::Id::unique("other");
    assert!(pending(other, |_| {}));
    assert!(pending(other, |cache| assert!(cache.clear_viewer(&other))));
    assert!(!pending(other, |cache| assert!(cache.clear_viewer(&id()))));
    assert!(!pending(other, CommonMarkCache::clear_viewers));

    let mut cache = CommonMarkCache::default();
    assert!(!cache.clear_viewer(&id()));
    cache.scroll_to_heading(&id(), None);
    cache.scroll_to_heading(&other, None);
    assert!(cache.clear_viewer(&id()));
    assert!(!cache.clear_viewer(&id()));
    cache.clear_viewers();
    assert!(!cache.clear_viewer(&other));
}
