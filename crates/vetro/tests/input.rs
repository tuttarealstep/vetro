//! A text field whose clear button is a drop of its glass.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, ParentElement, PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassInput, GlassPage};

struct Page {
    typed: Rc<RefCell<String>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let typed = self.typed.clone();
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(div().absolute().left(px(20.)).top(px(20.)).w(px(660.)).h(px(170.)).bg(rgb(0x1f6feb)))
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .top(px(40.))
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .child(GlassInput::new("email").placeholder("Email").on_change(move |text, _, _| *typed.borrow_mut() = text.into()))
                    .child(GlassInput::new("site").start("https://").value("esempio.it")),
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

fn press(cx: &mut HeadlessAppContext, w: AnyWindowHandle, x: f32, y: f32) {
    let at = point(px(x), px(y));
    let down =
        MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1, first_mouse: false };
    let up = MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1 };
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::MouseDown(down), cx)).unwrap();
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::MouseUp(up), cx)).unwrap();
}

fn key(cx: &mut HeadlessAppContext, w: AnyWindowHandle, key: &str, typed: Option<&str>) {
    let keystroke = Keystroke { modifiers: Modifiers::default(), key: key.into(), key_char: typed.map(Into::into) };
    let event = KeyDownEvent { keystroke, is_held: false, prefer_character_input: false };
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::KeyDown(event), cx)).unwrap();
}

/// Whether the blue page shows across the field's row (under its soft shadow): the gap before the drop.
fn gap(img: &image::RgbaImage, y: f32) -> bool {
    (2 * 200..2 * 325).any(|x| {
        let p = img.get_pixel(x, (2. * y) as u32).0;
        p[0] < 80 && p[1] < 140 && p[2] > 170
    })
}

#[test]
fn the_clear_button_pinches_off_while_there_is_text() {
    let mut cx = support::headless_app();
    let typed = Rc::new(RefCell::new(String::new()));
    let seen = typed.clone();
    let w: AnyWindowHandle = cx.open_window(size(px(700.), px(210.)), move |_, cx| cx.new(|_| Page { typed: seen })).unwrap().into();
    cx.run_until_parked();
    let img = frames(&mut cx, w, 60);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join("campo.png")).unwrap();
    // Empty, one body; with text, the drop stands apart.
    assert!(!gap(&img, 60.), "the empty field is one body");
    assert!(gap(&img, 124.), "the filled field has its drop apart");

    press(&mut cx, w, 100., 60.);
    for (k, c) in [("c", "c"), ("i", "i"), ("a", "a"), ("o", "o"), ("backspace", ""), ("o", "o")] {
        key(&mut cx, w, k, if c.is_empty() { None } else { Some(c) });
    }
    assert_eq!(typed.borrow().as_str(), "ciao");
    let img = frames(&mut cx, w, 60);
    img.save(dir.join("campo-scritto.png")).unwrap();
    assert!(gap(&img, 60.), "typing pinches the drop off");

    // The drop of the first field clears it.
    press(&mut cx, w, 40. + 288. - 20., 60.);
    assert_eq!(typed.borrow().as_str(), "");
    let img = frames(&mut cx, w, 60);
    assert!(!gap(&img, 60.), "cleared, it melts back in");
}
