//! The pill accordion: a pill grows into its card, the keyboard steps between cards and closes.

mod support;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
    PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassPage, GlassPillAccordion};

struct Page {
    open: Rc<Cell<Option<Option<usize>>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0x1f6feb)));
        let open = self.open.clone();
        div().size_full().relative().font_family("IBM Plex Sans").bg(rgb(0x1f6feb)).child(
            div().absolute().left(px(40.)).top(px(40.)).child(
                GlassPillAccordion::new("pilastri")
                    .item("Salah", "Cinque preghiere al giorno, rivolti verso la Kaaba.")
                    .item("Sawm", "Il digiuno di Ramadan, dall'alba al tramonto, per un mese intero.")
                    .item("Zakat", "Una parte di ciò che si possiede, data a chi ne ha bisogno.")
                    .on_change(move |o, _, _| open.set(Some(o))),
            ),
        )
    }
}

fn frames(cx: &mut HeadlessAppContext, w: AnyWindowHandle, n: usize) -> image::RgbaImage {
    let mut last = None;
    for _ in 0..n {
        std::thread::sleep(std::time::Duration::from_millis(16));
        cx.update_window(w, |_, window, _| window.refresh()).unwrap();
        last = Some(cx.capture_screenshot(w).unwrap());
    }
    last.unwrap()
}

fn send(cx: &mut HeadlessAppContext, w: AnyWindowHandle, event: PlatformInput) {
    cx.update_window(w, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
}

fn click(cx: &mut HeadlessAppContext, w: AnyWindowHandle, x: f32, y: f32) {
    let (position, modifiers) = (point(px(x), px(y)), Modifiers::default());
    send(
        cx,
        w,
        PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }),
    );
    send(cx, w, PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers, click_count: 1 }));
}

fn key(cx: &mut HeadlessAppContext, w: AnyWindowHandle, key: &str) {
    let keystroke = gpui::Keystroke { modifiers: Modifiers::default(), key: key.into(), key_char: None };
    send(cx, w, PlatformInput::KeyDown(gpui::KeyDownEvent { keystroke, is_held: false, prefer_character_input: false }));
}

/// Whether the glass covers a point (darker than the blue page: the glass is tinted for it).
fn glass_at(img: &image::RgbaImage, x: f32, y: f32) -> bool {
    img.get_pixel((2. * x) as u32, (2. * y) as u32).0[2] < 200
}

#[test]
fn a_pill_grows_into_its_card() {
    let mut cx = support::headless_app();
    let open = Rc::new(Cell::new(None));
    let seen = open.clone();
    let w: AnyWindowHandle = cx.open_window(size(px(560.), px(460.)), move |_, cx| cx.new(|_| Page { open: seen })).unwrap().into();
    cx.run_until_parked();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();

    // The controls' row (40 px and a gap of 8) is above the pills, 56 px each and 8 apart.
    let idle = frames(&mut cx, w, 6);
    idle.save(dir.join("pillole.png")).unwrap();
    let (second, far) = (88. + 64. + 28., 40. + 380.);
    assert!(glass_at(&idle, 47., second), "the second pill");
    assert!(!glass_at(&idle, far, second), "as wide as its label");

    click(&mut cx, w, 60., second);
    assert_eq!(open.get(), Some(Some(1)));
    let half = frames(&mut cx, w, 12);
    half.save(dir.join("pillole-cresce.png")).unwrap();
    let card = frames(&mut cx, w, 50);
    card.save(dir.join("pillole-scheda.png")).unwrap();
    assert!(glass_at(&card, far, second), "the card is 400 px wide");

    // Down steps to the next card without closing; Escape hands it back to its pill.
    key(&mut cx, w, "down");
    assert_eq!(open.get(), Some(Some(2)));
    frames(&mut cx, w, 50);
    key(&mut cx, w, "escape");
    assert_eq!(open.get(), Some(None));
    let closed = frames(&mut cx, w, 50);
    assert!(!glass_at(&closed, far, second), "back to a pill");
}
