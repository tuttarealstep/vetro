//! A held button follows the pointer a little way, stretched, and swings back when let go.

mod support;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassButton, GlassPage};

struct Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(div().absolute().left(px(20.)).top(px(20.)).w(px(460.)).h(px(120.)).bg(rgb(0x1f6feb)))
            .child(div().absolute().left(px(100.)).top(px(60.)).child(GlassButton::new("pulled", "Trascinami").tinted(Rgb::WHITE)))
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

fn send(cx: &mut HeadlessAppContext, w: AnyWindowHandle, event: PlatformInput) {
    cx.update_window(w, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
}

/// The last column of white glass across the button's middle row (device px).
fn right_edge(img: &image::RgbaImage) -> u32 {
    (2 * 100..2 * 470).filter(|&x| img.get_pixel(x, 2 * 80).0[..3].iter().all(|&c| c > 200)).max().unwrap()
}

#[test]
fn a_held_button_is_pulled_and_swings_back() {
    let mut cx = support::headless_app();
    let w: AnyWindowHandle = cx.open_window(size(px(500.), px(160.)), |_, cx| cx.new(|_| Page)).unwrap().into();
    cx.run_until_parked();
    let mut img = frame(&mut cx, w);
    for _ in 0..4 {
        img = frame(&mut cx, w);
    }
    let rest = right_edge(&img);
    let modifiers = Modifiers::default();
    let at = |x: f32| point(px(x), px(80.));
    send(
        &mut cx,
        w,
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: at(150.),
            modifiers,
            click_count: 1,
            first_mouse: false,
        }),
    );
    frame(&mut cx, w);
    for x in [200., 260., 320., 380.] {
        send(&mut cx, w, PlatformInput::MouseMove(MouseMoveEvent { position: at(x), pressed_button: Some(MouseButton::Left), modifiers }));
        frame(&mut cx, w);
    }
    for _ in 0..30 {
        img = frame(&mut cx, w);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join("bottone-tirato.png")).unwrap();
    let pulled = right_edge(&img);
    // Past its edge by far: it comes after the pointer, but no more than 10 px (and its stretch).
    assert!(pulled > rest + 2 * 6, "pulled: {rest} → {pulled}");
    assert!(pulled < rest + 2 * 24, "held back by the band: {rest} → {pulled}");

    send(&mut cx, w, PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: at(380.), modifiers, click_count: 1 }));
    for _ in 0..60 {
        img = frame(&mut cx, w);
    }
    let back = right_edge(&img);
    assert!(back.abs_diff(rest) <= 2, "back at rest: {rest} vs {back}");
}
