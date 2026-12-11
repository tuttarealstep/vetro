//! An accordion of tiles that part to let one open.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
    PlatformInput, Render, Styled, Window, div, hsla, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassAccordion, GlassPage};

struct Page {
    open: Rc<RefCell<Vec<usize>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let open = self.open.clone();
        let blob = |x: f32, y: f32, d: f32, h: f32| {
            div().absolute().left(px(x)).top(px(y)).size(px(d)).rounded(px(d / 2.)).bg(hsla(h, 0.85, 0.58, 1.))
        };
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(blob(30., 60., 220., 0.58))
            .child(blob(330., 150., 200., 0.95))
            .child(
                div().absolute().left(px(40.)).top(px(30.)).child(
                    GlassAccordion::new("faq")
                        .item("Quando inizia il digiuno?", "All'alba, e finisce al tramonto: un pasto prima, uno dopo.")
                        .item("Chi ne è esentato?", "Chi è malato, in viaggio, anziano, incinta o allatta.")
                        .item("Si può recuperare?", "Sì, i giorni saltati si recuperano più avanti nell'anno.")
                        .on_change(move |list, _, _| *open.borrow_mut() = list.to_vec()),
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

#[test]
fn a_tile_parts_its_neighbours_and_closes_again() {
    let mut cx = support::headless_app();
    let open = Rc::new(RefCell::new(vec![]));
    let seen = open.clone();
    let w: AnyWindowHandle = cx.open_window(size(px(560.), px(420.)), move |_, cx| cx.new(|_| Page { open: seen })).unwrap().into();
    cx.run_until_parked();
    let shut = frames(&mut cx, w, 6);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    shut.save(dir.join("fisarmonica-chiusa.png")).unwrap();
    // Each question is about 58 px tall: the second one's middle.
    click(&mut cx, w, 120., 30. + 58. + 29.);
    assert_eq!(*open.borrow(), vec![1]);
    let opened = frames(&mut cx, w, 80);
    opened.save(dir.join("fisarmonica.png")).unwrap();
    // The third tile moved down to make room: its old place shows something else.
    let probe = (2 * 450, 2 * (30 + 58 * 3 - 6));
    assert_ne!(shut.get_pixel(probe.0, probe.1), opened.get_pixel(probe.0, probe.1), "the tiles part");

    click(&mut cx, w, 120., 30. + 58. + 10. + 29.);
    assert!(open.borrow().is_empty(), "pressed again, it closes");
    let closed = frames(&mut cx, w, 120);
    let (a, b) = (shut.get_pixel(probe.0, probe.1).0, closed.get_pixel(probe.0, probe.1).0);
    assert!((0..3).all(|c| (a[c] as i32 - b[c] as i32).abs() <= 6), "closed as it was: {a:?} {b:?}");
}
