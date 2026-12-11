//! The empty field, waited on, lets its layers out as droplets; a long placeholder flows.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassPage, GlassSearch, SearchLayer};

/// What `on_query` was told: the text and the layer picked.
type Asked = Rc<RefCell<Vec<(String, Option<usize>)>>>;

struct Page {
    asked: Asked,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let asked = self.asked.clone();
        div().size_full().relative().font_family("IBM Plex Sans").bg(rgb(0xf2f2f5)).child(
            div().absolute().left(px(40.)).top(px(30.)).child(
                GlassSearch::new("cerca")
                    .layers_after(0.3)
                    .placeholder("Cerca tra app, file, persone e tutto il resto")
                    .layer(SearchLayer::new("App").item("Note"))
                    .layer(SearchLayer::new("File").item("Bozza"))
                    .layer(SearchLayer::new("Persone").item("Anna"))
                    .on_query(move |query, layer, _, _| asked.borrow_mut().push((query.to_string(), layer))),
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

fn click(cx: &mut HeadlessAppContext, w: AnyWindowHandle, x: f32, y: f32) {
    let at = point(px(x), px(y));
    let down =
        MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1, first_mouse: false };
    let up = MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1 };
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::MouseDown(down), cx)).unwrap();
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::MouseUp(up), cx)).unwrap();
}

fn gray(p: [u8; 4]) -> i32 {
    p[0] as i32 + p[1] as i32 + p[2] as i32
}

#[test]
fn the_waited_field_lets_its_layers_out() {
    let mut cx = support::headless_app();
    let asked = Rc::new(RefCell::new(vec![]));
    let seen = asked.clone();
    let w: AnyWindowHandle = cx.open_window(size(px(480.), px(160.)), move |_, cx| cx.new(|_| Page { asked: seen })).unwrap().into();
    cx.run_until_parked();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();

    // The field is 384 px wide at x 40: three droplets rest with their centres at 288, 344 and
    // 400, and the body ends 8 px before the first, at 256.
    let gap = (2 * 260, 2 * 40);
    let whole = frames(&mut cx, w, 6);
    let before = whole.get_pixel(gap.0, gap.1).0;

    let moved = MouseMoveEvent { position: point(px(200.), px(54.)), pressed_button: None, modifiers: Modifiers::default() };
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::MouseMove(moved), cx)).unwrap();
    let out = frames(&mut cx, w, 80);
    out.save(dir.join("ricerca-gocce.png")).unwrap();
    let page = out.get_pixel(2 * 20, 2 * 40).0;
    let after = out.get_pixel(gap.0, gap.1).0;
    assert!((gray(after) - gray(page)).abs() < 12, "between body and droplet the page shows: {after:?} vs {page:?}");
    assert!((gray(before) - gray(page)).abs() > 12, "it was glass: {before:?}");
    // The droplet's glyph is drawn in its middle.
    let dark = (2 * 336..2 * 352).flat_map(|x| (2 * 46..2 * 62).map(move |y| (x, y))).any(|(x, y)| gray(out.get_pixel(x, y).0) < 400);
    assert!(dark, "the File droplet shows its letter");

    // The placeholder no longer fits its room: it flows.
    let later = frames(&mut cx, w, 20);
    assert_ne!(
        (0..2 * 120).map(|x| out.get_pixel(2 * 90 + x, 2 * 54).0).collect::<Vec<_>>(),
        (0..2 * 120).map(|x| later.get_pixel(2 * 90 + x, 2 * 54).0).collect::<Vec<_>>(),
        "the placeholder moves"
    );

    // A droplet looks in its layer alone, and the droplets go back in.
    click(&mut cx, w, 344., 54.);
    let picked = frames(&mut cx, w, 40);
    picked.save(dir.join("ricerca-gocce-scelta.png")).unwrap();
    assert_eq!(asked.borrow().last().cloned(), Some((String::new(), Some(1))));
    let back = picked.get_pixel(gap.0, gap.1).0;
    assert!((gray(back) - gray(page)).abs() > 12, "whole again: {back:?}");
}
