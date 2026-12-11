//! An action button: the drop melts in while the action runs and stays merged after it succeeds.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
    PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{ActionHandle, ButtonSize, GlassActionButton, GlassPage};

struct Page {
    handle: Rc<RefCell<Option<ActionHandle>>>,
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
            .child(div().absolute().left(px(20.)).top(px(30.)).w(px(760.)).h(px(100.)).bg(rgb(0x1f6feb)))
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .top(px(60.))
                    .flex()
                    .gap(px(40.))
                    .child(
                        GlassActionButton::new("publish", "Pubblica")
                            .pending_label("Pubblico")
                            .success_label("Pubblicato")
                            .on_action(move |handle, _, _| *slot.borrow_mut() = Some(handle)),
                    )
                    .child(GlassActionButton::new("deploy", "Rilascia").tinted(Rgb::hex(0x171717)).size(ButtonSize::Large))
                    .child(GlassActionButton::new("off", "Spenta").disabled(true).size(ButtonSize::Small)),
            )
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

const BLUE: [u8; 3] = [0x1f, 0x6f, 0xeb];

/// The first column across the first button's row (device px) where the blue page shows.
fn first_gap(img: &image::RgbaImage) -> Option<u32> {
    (2 * 44..2 * 230).find(|&x| img.get_pixel(x, 2 * 80).0[..3] == BLUE)
}

fn click(cx: &mut HeadlessAppContext, w: AnyWindowHandle, x: f32, y: f32) {
    let position = point(px(x), px(y));
    cx.update_window(w, |_, window, cx| {
        let down =
            MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
        let up = MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1 };
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
    })
    .unwrap();
}

#[test]
fn the_drop_melts_in_and_the_check_draws_itself() {
    let mut cx = support::headless_app();
    let handle: Rc<RefCell<Option<ActionHandle>>> = Rc::default();
    let slot = handle.clone();
    let w = cx.open_window(size(px(800.), px(160.)), |_, cx| cx.new(|_| Page { handle: slot })).unwrap();
    cx.run_until_parked();
    let w: AnyWindowHandle = w.into();
    let mut idle = frame(&mut cx, w);
    for _ in 0..4 {
        idle = frame(&mut cx, w);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    idle.save(dir.join("azione-ferma.png")).unwrap();
    // Apart, the page shows between the body and the drop, before the drop's own end.
    let gap = first_gap(&idle).expect("a gap");
    assert!(idle.get_pixel(gap + 2 * 16, 2 * 80).0[..3] != BLUE, "the drop is after the gap");

    click(&mut cx, w, 70., 80.);
    assert!(handle.borrow().is_some(), "the action ran");
    let mut pending = frame(&mut cx, w);
    for _ in 0..30 {
        pending = frame(&mut cx, w);
    }
    pending.save(dir.join("azione-in-corso.png")).unwrap();
    assert!(pending.get_pixel(gap + 4, 2 * 80).0[..3] != BLUE, "merged, no gap");

    let done = handle.borrow().clone().unwrap();
    let before = first_gap(&pending).expect("the end of the pending button");
    cx.update(|cx| done.succeed(cx));
    // The core test checks the easing with fixed time steps. Here the renderer
    // verifies the settled width, since a slow frame can span the whole transition.
    let first = frame(&mut cx, w);
    first.save(dir.join("azione-lettere.png")).unwrap();
    let mut success = frame(&mut cx, w);
    for _ in 0..30 {
        success = frame(&mut cx, w);
    }
    success.save(dir.join("azione-riuscita.png")).unwrap();
    assert!(success.get_pixel(gap + 4, 2 * 80).0[..3] != BLUE, "still merged after it succeeds");
    let end = first_gap(&success).expect("the end of the successful button");
    assert!(end > before + 2 * 8, "Pubblicato is wider than Pubblico: {before} → {end}");
}
