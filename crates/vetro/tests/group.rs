//! A button group: related actions in one body of glass.

mod support;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
    PlatformInput, Point, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassButtonGroup, GlassPage, GroupSize};

struct Page {
    pressed: Rc<Cell<Option<usize>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let p = self.pressed.clone();
        let press = move |i: usize| {
            let p = p.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, _: &mut gpui::App| p.set(Some(i))
        };
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(div().absolute().left(px(20.)).top(px(20.)).w(px(660.)).h(px(220.)).bg(rgb(0x1f6feb)))
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .top(px(40.))
                    .flex()
                    .gap(px(8.))
                    .child(GlassButtonGroup::new("back").item("←", press(9)))
                    .child(
                        GlassButtonGroup::new("message")
                            .item("Archivia", press(0))
                            .item("Segnala", press(1))
                            .separator()
                            .item("Altro", press(2)),
                    ),
            )
            .child(
                div().absolute().left(px(40.)).top(px(110.)).child(
                    GlassButtonGroup::new("zoom")
                        .tinted(Rgb::hex(0x171717))
                        .size(GroupSize::Large)
                        .item("−", press(3))
                        .text("100%")
                        .item("+", press(4)),
                ),
            )
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .top(px(186.))
                    .child(GlassButtonGroup::new("share").reveal_item("↗", "Condividi", press(7)).reveal_item("♡", "Preferito", press(8))),
            )
            .child(
                div().absolute().left(px(480.)).top(px(40.)).child(
                    GlassButtonGroup::new("stack")
                        .vertical()
                        .item("Taglia", press(5))
                        .item("Copia", press(6))
                        .separator()
                        .disabled_item("Incolla"),
                ),
            )
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

fn click(cx: &mut HeadlessAppContext, w: AnyWindowHandle, at: Point<gpui::Pixels>) {
    let down = PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    let up =
        PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1 });
    cx.update_window(w, |_, window, cx| window.dispatch_event(down, cx)).unwrap();
    frame(cx, w);
    cx.update_window(w, |_, window, cx| window.dispatch_event(up, cx)).unwrap();
}

#[test]
fn one_body_for_related_actions() {
    let mut cx = support::headless_app();
    let pressed = Rc::new(Cell::new(None));
    let seen = pressed.clone();
    let w: AnyWindowHandle = cx.open_window(size(px(700.), px(260.)), move |_, cx| cx.new(|_| Page { pressed: seen })).unwrap().into();
    cx.run_until_parked();
    let mut img = frame(&mut cx, w);
    for _ in 0..4 {
        img = frame(&mut cx, w);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join("gruppo.png")).unwrap();
    // Sample the white glass above the labels and separator, across the items.
    let row = 2 * 50;
    let start = 2 * 40 + 2 * 48 + 2 * 8;
    let white = (start + 4..start + 2 * 150).filter(|&x| img.get_pixel(x, row).0[2] > 200 && img.get_pixel(x, row).0[0] > 200).count();
    assert!(white > 200, "one white body: {white} px");
    // "Segnala", the second item.
    click(&mut cx, w, point(px(40. + 48. + 8. + 4. + 90. + 30.), px(60.)));
    assert_eq!(pressed.get(), Some(1));
    for _ in 0..20 {
        img = frame(&mut cx, w);
    }
    img.save(dir.join("gruppo-premuto.png")).unwrap();

    // The keyboard: Right goes past the separator to «Altro», Enter uses it; Home and Enter, «Archivia».
    key(&mut cx, w, "right");
    for _ in 0..4 {
        img = frame(&mut cx, w);
    }
    img.save(dir.join("gruppo-tastiera.png")).unwrap();
    key(&mut cx, w, "enter");
    assert_eq!(pressed.get(), Some(2));
    key(&mut cx, w, "home");
    key(&mut cx, w, "space");
    assert_eq!(pressed.get(), Some(0));
}

/// The span of the glass on the center row, including any pixels covered by letters.
fn glass_span(img: &image::RgbaImage) -> u32 {
    let mut glass = (2 * 40..2 * 300).filter(|&x| img.get_pixel(x, 2 * 206).0[..3].iter().all(|&c| c > 200));
    let Some(left) = glass.next() else {
        return 0;
    };
    glass.next_back().unwrap_or(left) - left + 1
}

fn move_to(cx: &mut HeadlessAppContext, w: AnyWindowHandle, at: Point<gpui::Pixels>) {
    let event = PlatformInput::MouseMove(gpui::MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::default() });
    cx.update_window(w, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
}

#[test]
fn an_icon_opens_into_its_word_under_the_pointer() {
    let mut cx = support::headless_app();
    let pressed = Rc::new(Cell::new(None));
    let seen = pressed.clone();
    let w: AnyWindowHandle = cx.open_window(size(px(700.), px(260.)), move |_, cx| cx.new(|_| Page { pressed: seen })).unwrap().into();
    cx.run_until_parked();
    let mut img = frame(&mut cx, w);
    for _ in 0..4 {
        img = frame(&mut cx, w);
    }
    // At rest two square icons: the group is about 2 × 32 + 8 px wide.
    let rest = glass_span(&img);
    assert!(rest > 2 * 60 && rest < 2 * 84, "two icons: {rest} device px");

    move_to(&mut cx, w, point(px(60.), px(206.)));
    for _ in 0..40 {
        img = frame(&mut cx, w);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    img.save(dir.join("gruppo-parola.png")).unwrap();
    let open = glass_span(&img);
    assert!(open > rest + 2 * 60, "«Condividi» came in beside its icon: {rest} → {open}");

    // The pointer leaves: the word goes again.
    move_to(&mut cx, w, point(px(600.), px(250.)));
    for _ in 0..40 {
        img = frame(&mut cx, w);
    }
    let closed = glass_span(&img);
    assert!(closed.abs_diff(rest) < 2 * 4, "closed again: {rest} vs {closed}");
}

fn key(cx: &mut HeadlessAppContext, w: AnyWindowHandle, key: &str) {
    let keystroke = gpui::Keystroke { modifiers: Modifiers::default(), key: key.into(), key_char: None };
    let event = PlatformInput::KeyDown(gpui::KeyDownEvent { keystroke, is_held: false, prefer_character_input: false });
    cx.update_window(w, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
}
