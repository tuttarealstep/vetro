//! A search field that grows down into its results.

mod support;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, ParentElement, PlatformInput, Render, Styled, Window, div, hsla, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassPage, GlassSearch, SearchItem, SearchLayer};

struct Page {
    chosen: Rc<Cell<Option<(usize, usize)>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let chosen = self.chosen.clone();
        let blob = |x: f32, y: f32, d: f32, h: f32| {
            div().absolute().left(px(x)).top(px(y)).size(px(d)).rounded(px(d / 2.)).bg(hsla(h, 0.85, 0.58, 1.))
        };
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(blob(60., 90., 200., 0.58))
            .child(blob(300., 160., 160., 0.95))
            .child(
                div().absolute().left(px(40.)).top(px(30.)).child(
                    GlassSearch::new("cerca")
                        .placeholder("Cerca app, file e persone")
                        .layer(SearchLayer::new("App").item("Note").item("Calendario").item("Mappe"))
                        .layer(
                            SearchLayer::new("File")
                                .item(SearchItem::new("Note della riunione.pdf").description("Documenti"))
                                .item("Bozza"),
                        )
                        .layer(SearchLayer::new("Persone").item(SearchItem::new("Anna Notari").description("Progettazione")))
                        .on_action(move |layer, item, _, _| chosen.set(Some((layer, item)))),
                ),
            )
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

fn frames(cx: &mut HeadlessAppContext, w: AnyWindowHandle, n: usize) -> image::RgbaImage {
    let mut last = frame(cx, w);
    for _ in 1..n {
        last = frame(cx, w);
    }
    last
}

fn key(cx: &mut HeadlessAppContext, w: AnyWindowHandle, key: &str, typed: Option<&str>) {
    let keystroke = Keystroke { modifiers: Modifiers::default(), key: key.into(), key_char: typed.map(Into::into) };
    let event = KeyDownEvent { keystroke, is_held: false, prefer_character_input: false };
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::KeyDown(event), cx)).unwrap();
}

#[test]
fn the_field_grows_into_its_results() {
    let mut cx = support::headless_app();
    let chosen = Rc::new(Cell::new(None));
    let seen = chosen.clone();
    let w: AnyWindowHandle = cx.open_window(size(px(640.), px(420.)), move |_, cx| cx.new(|_| Page { chosen: seen })).unwrap().into();
    cx.run_until_parked();
    let shut = frames(&mut cx, w, 4);
    // Under the field, over the blue circle: the page as it is.
    let probe = (2 * 150, 2 * 200);
    let before = shut.get_pixel(probe.0, probe.1).0;

    let at = point(px(200.), px(54.));
    let down =
        MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1, first_mouse: false };
    let up = MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1 };
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::MouseDown(down), cx)).unwrap();
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::MouseUp(up), cx)).unwrap();
    key(&mut cx, w, "n", Some("n"));
    key(&mut cx, w, "o", Some("o"));
    let open = frames(&mut cx, w, 90);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    open.save(dir.join("ricerca.png")).unwrap();
    let after = open.get_pixel(probe.0, probe.1).0;
    assert!(after[0] as i32 - before[0] as i32 > 30, "the results frost the circle: {before:?} -> {after:?}");

    // The second result: the file.
    key(&mut cx, w, "down", None);
    key(&mut cx, w, "enter", None);
    assert_eq!(chosen.get(), Some((1, 0)));
    let closed = frames(&mut cx, w, 120);
    assert_eq!(closed.get_pixel(probe.0, probe.1).0, before, "emptied, it shuts");
}
