//! Editing a field: the selection (keys, double click, drag), copy and cut, and the error pill.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassInput, GlassPage};

struct Page {
    typed: Rc<RefCell<String>>,
    invalid: Rc<RefCell<bool>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let typed = self.typed.clone();
        div().size_full().relative().font_family("IBM Plex Sans").bg(rgb(0xf2f2f5)).child(
            div()
                .absolute()
                .left(px(40.))
                .top(px(40.))
                .flex()
                .flex_col()
                .gap(px(24.))
                .child(GlassInput::new("note").placeholder("Nota").on_change(move |text, _, _| *typed.borrow_mut() = text.into()))
                .child(
                    GlassInput::new("email")
                        .value("non-una-email")
                        .invalid(*self.invalid.borrow())
                        .error("Scrivi un indirizzo email valido")
                        .error_for(0.),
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

fn mouse(cx: &mut HeadlessAppContext, w: AnyWindowHandle, x: f32, y: f32, clicks: usize) {
    let position = point(px(x), px(y));
    let modifiers = Modifiers::default();
    send(
        cx,
        w,
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: clicks,
            first_mouse: false,
        }),
    );
    send(cx, w, PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers, click_count: clicks }));
}

fn key(cx: &mut HeadlessAppContext, w: AnyWindowHandle, key: &str, typed: Option<&str>, modifiers: Modifiers) {
    let keystroke = Keystroke { modifiers, key: key.into(), key_char: typed.map(Into::into) };
    send(cx, w, PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: false, prefer_character_input: false }));
}

fn type_text(cx: &mut HeadlessAppContext, w: AnyWindowHandle, text: &str) {
    for c in text.chars() {
        let s = c.to_string();
        key(cx, w, &s, Some(&s), Modifiers::default());
    }
}

const SHIFT: Modifiers = Modifiers { shift: true, control: false, alt: false, platform: false, function: false };
const CONTROL: Modifiers = Modifiers { shift: false, control: true, alt: false, platform: false, function: false };

#[test]
fn the_selection_and_the_error_pill() {
    let mut cx = support::headless_app();
    let typed: Rc<RefCell<String>> = Rc::default();
    let invalid: Rc<RefCell<bool>> = Rc::default();
    let (t, i) = (typed.clone(), invalid.clone());
    let w = cx.open_window(size(px(480.), px(260.)), |_, cx| cx.new(|_| Page { typed: t, invalid: i })).unwrap();
    cx.run_until_parked();
    let w: AnyWindowHandle = w.into();
    frames(&mut cx, w, 3);

    // Shift+arrows select, and what is typed replaces the selection.
    mouse(&mut cx, w, 120., 60., 1);
    type_text(&mut cx, w, "ciao mondo");
    key(&mut cx, w, "left", None, SHIFT);
    key(&mut cx, w, "left", None, SHIFT);
    type_text(&mut cx, w, "ne");
    assert_eq!(*typed.borrow(), "ciao monne");

    // A double click takes the word under it: the first one.
    frames(&mut cx, w, 2);
    mouse(&mut cx, w, 64., 60., 2);
    type_text(&mut cx, w, "addio");
    assert_eq!(*typed.borrow(), "addio monne");

    // A drag from the start selects; cut takes it to the clipboard, paste brings it back.
    frames(&mut cx, w, 2);
    let modifiers = Modifiers::default();
    send(
        &mut cx,
        w,
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: point(px(56.), px(60.)),
            modifiers,
            click_count: 1,
            first_mouse: false,
        }),
    );
    send(
        &mut cx,
        w,
        PlatformInput::MouseMove(MouseMoveEvent { position: point(px(300.), px(60.)), pressed_button: Some(MouseButton::Left), modifiers }),
    );
    send(
        &mut cx,
        w,
        PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: point(px(300.), px(60.)), modifiers, click_count: 1 }),
    );
    let selected = frames(&mut cx, w, 2);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    selected.save(dir.join("campo-selezione.png")).unwrap();
    key(&mut cx, w, "x", None, CONTROL);
    assert_eq!(*typed.borrow(), "");
    key(&mut cx, w, "v", None, CONTROL);
    assert_eq!(*typed.borrow(), "addio monne");
    // Ctrl+A and Backspace empty the field.
    key(&mut cx, w, "a", None, CONTROL);
    key(&mut cx, w, "backspace", None, Modifiers::default());
    assert_eq!(*typed.borrow(), "");

    // The pill rises in under the invalid field and stays while it is invalid.
    let calm = frames(&mut cx, w, 2);
    *invalid.borrow_mut() = true;
    let pill = frames(&mut cx, w, 30);
    pill.save(dir.join("campo-errore.png")).unwrap();
    // Under the second field (top 104, 40 tall), in the pill's middle row.
    let row = 2 * (104 + 40 + 4 + 15);
    let reddish = |img: &image::RgbaImage| {
        (2 * 40..2 * 330).any(|x| {
            let p = img.get_pixel(x, row).0.map(i32::from);
            p[0] > p[1] + 40 && p[0] > p[2] + 30
        })
    };
    assert!(!reddish(&calm), "no pill while the value is fine");
    assert!(reddish(&pill), "the pill's red text under the field");
    *invalid.borrow_mut() = false;
    let gone = frames(&mut cx, w, 30);
    assert!(!reddish(&gone), "it goes once the value is fine");
}
