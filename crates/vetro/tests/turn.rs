//! An action that turns the page: it leans in while the action runs, and on a success the page
//! changes and a wave leaves the button as a ring, bending and colouring the page as it goes.

mod support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
    PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{ActionHandle, GlassActionButton, GlassPage, GlassPageTurn, PageTurn, SweepFrom};

struct Page {
    handle: Rc<RefCell<Option<ActionHandle>>>,
    turned: Rc<Cell<bool>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let slot = self.handle.clone();
        let turned = self.turned.clone();
        let new_page = self.turned.get();
        let stripes = (0..40).map(move |i| {
            div().absolute().left(px(i as f32 * 20.)).top_0().w(px(10.)).h_full().bg(rgb(if new_page { 0x34c759 } else { 0x1f6feb }))
        });
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .children(stripes)
            .child(
                div().absolute().left(px(340.)).top(px(130.)).child(
                    GlassActionButton::new("publish", "Pubblica")
                        .pending_label("Pubblico")
                        .success_label("Pubblicato")
                        .sweep(SweepFrom::Control, move |_, _| turned.set(true))
                        .on_action(move |handle, _, _| *slot.borrow_mut() = Some(handle)),
                ),
            )
            .child(GlassPageTurn::new())
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

/// How many sampled pixels left of the button differ from `rest`.
fn moved(img: &image::RgbaImage, rest: &image::RgbaImage) -> usize {
    let mut n = 0;
    for y in (2 * 60..2 * 240).step_by(4) {
        for x in (2 * 120..2 * 320).step_by(4) {
            if img.get_pixel(x, y).0 != rest.get_pixel(x, y).0 {
                n += 1;
            }
        }
    }
    n
}

fn turning(cx: &mut HeadlessAppContext) -> bool {
    cx.update(|cx| cx.try_global::<PageTurn>().is_some_and(|t| t.turning()))
}

#[test]
fn an_action_turns_the_page_behind_a_ring_from_the_button() {
    let mut cx = support::headless_app();
    let handle: Rc<RefCell<Option<ActionHandle>>> = Rc::default();
    let turned = Rc::new(Cell::new(false));
    let (slot, seen) = (handle.clone(), turned.clone());
    let w: AnyWindowHandle =
        cx.open_window(size(px(800.), px(300.)), move |_, cx| cx.new(|_| Page { handle: slot, turned: seen })).unwrap().into();
    cx.run_until_parked();
    let mut rest = frame(&mut cx, w);
    for _ in 0..3 {
        rest = frame(&mut cx, w);
    }
    let at = point(px(380.), px(150.));
    cx.update_window(w, |_, window, cx| {
        let modifiers = Modifiers::default();
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: at,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: at, modifiers, click_count: 1 }),
            cx,
        );
    })
    .unwrap();
    assert!(turning(&mut cx), "the page turns from the press");
    // While the action runs the page leans in towards the button.
    let start = Instant::now();
    let mut leaning = frame(&mut cx, w);
    while start.elapsed() < Duration::from_millis(900) {
        leaning = frame(&mut cx, w);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    leaning.save(dir.join("pagina-inclinata.png")).unwrap();
    assert!(moved(&leaning, &rest) > 100, "the page leans in: {}", moved(&leaning, &rest));
    assert!(!turned.get(), "nothing turns before the action is done");

    let done = handle.borrow().clone().unwrap();
    cx.update(|cx| done.succeed(cx));
    // Struck in, then the page turns and the wave leaves the button as a ring over the new page.
    let start = Instant::now();
    let mut since: Option<Instant> = None;
    let mut saved = 0;
    while start.elapsed() < Duration::from_millis(2600) {
        let img = frame(&mut cx, w);
        if turned.get() {
            let at = *since.get_or_insert_with(Instant::now);
            let marks = [150, 400, 800, 1300];
            if saved < marks.len() && at.elapsed() > Duration::from_millis(marks[saved]) {
                img.save(dir.join(format!("pagina-onda-{saved}.png"))).unwrap();
                if saved == 1 {
                    assert!(moved(&img, &rest) > 100, "the wave bends and colours the page");
                }
                saved += 1;
            }
        }
    }
    assert!(turned.get(), "the page turned");
    // It ends by itself.
    let start = Instant::now();
    while turning(&mut cx) && start.elapsed() < Duration::from_secs(6) {
        frame(&mut cx, w);
    }
    assert!(!turning(&mut cx), "the turn is over");
}
