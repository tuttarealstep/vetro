//! Slide to confirm: let go early and the thumb springs back; drag it to the end and the action
//! runs, then on a success the thumb takes the fill's colour.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassPage, GlassSlideToConfirm, SlideHandle, SlideSize};

struct Page {
    handle: Rc<RefCell<Option<SlideHandle>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let slot = self.handle.clone();
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(div().absolute().left(px(380.)).top(px(0.)).w(px(60.)).h(px(260.)).bg(rgb(0xf5a623)))
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .top(px(40.))
                    .w(px(400.))
                    .flex()
                    .flex_col()
                    .gap(px(32.))
                    .child(
                        GlassSlideToConfirm::new("send", "Scorri per inviare")
                            .pending_label("Invio")
                            .success_label("Inviato")
                            .on_confirm(move |handle, _, _| *slot.borrow_mut() = Some(handle)),
                    )
                    .child(GlassSlideToConfirm::new("pay", "Scorri per pagare").size(SlideSize::Large).fill(Rgb::hex(0x16a34a)))
                    .child(GlassSlideToConfirm::new("off", "Non disponibile").size(SlideSize::Small).disabled(true)),
            )
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

fn settle(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    let mut img = frame(cx, w);
    for _ in 0..50 {
        img = frame(cx, w);
    }
    img
}

fn mouse(cx: &mut HeadlessAppContext, w: AnyWindowHandle, event: PlatformInput) {
    cx.update_window(w, |_, window, cx| {
        window.dispatch_event(event, cx);
    })
    .unwrap();
}

fn down(x: f32, y: f32) -> PlatformInput {
    let position = point(px(x), px(y));
    PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    })
}

fn moved(x: f32, y: f32) -> PlatformInput {
    PlatformInput::MouseMove(MouseMoveEvent {
        position: point(px(x), px(y)),
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    })
}

fn up(x: f32, y: f32) -> PlatformInput {
    PlatformInput::MouseUp(MouseUpEvent {
        button: MouseButton::Left,
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        click_count: 1,
    })
}

/// The colour at the thumb's middle when it rests at the end of the first track (device px).
fn at_end(img: &image::RgbaImage) -> [u8; 3] {
    let p = img.get_pixel(2 * (40 + 400 - 24), 2 * 64).0;
    [p[0], p[1], p[2]]
}

#[test]
fn the_thumb_springs_back_or_confirms_at_the_end() {
    let mut cx = support::headless_app();
    let handle: Rc<RefCell<Option<SlideHandle>>> = Rc::default();
    let slot = handle.clone();
    let w = cx.open_window(size(px(480.), px(260.)), |_, cx| cx.new(|_| Page { handle: slot })).unwrap();
    cx.run_until_parked();
    let w: AnyWindowHandle = w.into();
    let idle = settle(&mut cx, w);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    idle.save(dir.join("scorri-ferma.png")).unwrap();
    // At rest the thumb is a white disc at the start.
    let start = idle.get_pixel(2 * 64, 2 * 64).0;
    assert!(start[0] > 245 && start[1] > 245 && start[2] > 245, "a white disc: {start:?}");

    // Half way and let go: it springs back, nothing runs.
    mouse(&mut cx, w, down(64., 64.));
    frame(&mut cx, w);
    for x in (70..=200).step_by(10) {
        mouse(&mut cx, w, moved(x as f32, 64.));
        frame(&mut cx, w);
    }
    let held = frame(&mut cx, w);
    held.save(dir.join("scorri-trascinata.png")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(120));
    mouse(&mut cx, w, up(200., 64.));
    // The press spring relaxes after the position spring reaches home.
    let mut home = [0; 4];
    for _ in 0..120 {
        home = frame(&mut cx, w).get_pixel(2 * 64, 2 * 64).0;
        if home[0] > 245 && home[2] > 245 {
            break;
        }
    }
    assert!(handle.borrow().is_none(), "let go early, nothing runs");
    assert!(home[0] > 245 && home[2] > 245, "back home: {home:?}");

    // All the way: the action runs while it is still held.
    mouse(&mut cx, w, down(64., 64.));
    frame(&mut cx, w);
    for x in (80..=460).step_by(20) {
        mouse(&mut cx, w, moved(x as f32, 64.));
        frame(&mut cx, w);
    }
    assert!(handle.borrow().is_some(), "the end confirms");
    mouse(&mut cx, w, up(460., 64.));
    let pending = settle(&mut cx, w);
    pending.save(dir.join("scorri-in-corso.png")).unwrap();
    let thumb = at_end(&pending);
    assert!(thumb[0] > 230 && thumb[2] > 230, "a white thumb with the spinner at the end: {thumb:?}");

    let done = handle.borrow().clone().unwrap();
    cx.update(|cx| done.succeed(cx));
    let success = settle(&mut cx, w);
    success.save(dir.join("scorri-riuscita.png")).unwrap();
    let thumb = at_end(&success);
    // A spot beside the check: the fill's blue.
    let side = success.get_pixel(2 * (40 + 400 - 24) - 2 * 14, 2 * 64).0;
    assert!(side[2] > 200 && side[0] < 120, "the thumb takes the fill's colour: {side:?} (middle {thumb:?})");
}
