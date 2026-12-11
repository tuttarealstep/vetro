//! A menu that grows out of its button, and a popover: shut, on the way, open, and a choice.

mod support;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, Hsla, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
    PlatformInput, Point, Render, Styled, Window, div, hsla, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassButton, GlassMenu, GlassPage, MenuItem, PopupHandle, glass_popover};

struct Page {
    dark: bool,
    chosen: Rc<Cell<Option<usize>>>,
    popover: Rc<std::cell::RefCell<Option<PopupHandle>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = self.dark;
        cx.set_global(GlassPage(if dark { Rgb::hex(0x101014) } else { Rgb::hex(0xf2f2f5) }));
        let blob = |x: f32, y: f32, d: f32, c: Hsla| div().absolute().left(px(x)).top(px(y)).size(px(d)).rounded(px(d / 2.)).bg(c);
        let text = if dark { rgb(0xe8e8ee) } else { rgb(0x20222a) };
        let chosen = self.chosen.clone();
        let slot = self.popover.clone();
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(if dark { rgb(0x101014) } else { rgb(0xf2f2f5) })
            .child(blob(60., 120., 200., hsla(0.58, 0.9, 0.55, 1.)))
            .child(blob(300., 200., 160., hsla(0.95, 0.85, 0.6, 1.)))
            .child(
                div()
                    .absolute()
                    .left(px(20.))
                    .top(px(90.))
                    .w(px(560.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_color(text)
                    .text_size(px(15.))
                    .children(
                        (0..10).map(|i| div().child(format!("Riga {i}: il vetro piega quello che c'è dietro, la sfuma e la tinge."))),
                    ),
            )
            .child(
                div().absolute().left(px(40.)).top(px(30.)).child(
                    GlassMenu::new("file", "Archivio")
                        .item("Nuovo")
                        .item(MenuItem::new("Apri…").detail("⌘O"))
                        .item("Duplica")
                        .item(MenuItem::new("Elimina").disabled(true))
                        .on_select(move |i, _, _| chosen.set(Some(i))),
                ),
            )
            .child(div().absolute().left(px(360.)).top(px(30.)).child(glass_popover("info", "Dettagli", move |handle, _, _| {
                *slot.borrow_mut() = Some(handle.clone());
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(div().text_size(px(15.)).font_weight(gpui::FontWeight::SEMIBOLD).child("Vetro"))
                    .child(div().text_size(px(13.)).child("Un popover di vetro: cresce dal suo bottone e ci torna dentro."))
                    .child(GlassButton::new("done", "Fatto"))
                    .into_any_element()
            })))
    }
}

fn open(dark: bool) -> (HeadlessAppContext, AnyWindowHandle, Rc<Cell<Option<usize>>>) {
    let mut cx = support::headless_app();
    let chosen = Rc::new(Cell::new(None));
    let seen = chosen.clone();
    let w = cx.open_window(size(px(700.), px(420.)), move |_, cx| cx.new(|_| Page { dark, chosen: seen, popover: Rc::default() })).unwrap();
    cx.run_until_parked();
    (cx, w.into(), chosen)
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

fn save(img: &image::RgbaImage, name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join(format!("{name}.png"))).unwrap();
}

fn luma(p: [u8; 4]) -> f32 {
    0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32
}

#[test]
fn the_menu_grows_out_of_its_button_and_a_choice_closes_it() {
    for dark in [false, true] {
        let (mut cx, w, chosen) = open(dark);
        let shut = frame(&mut cx, w);
        // Below the button, over the blue circle: the page as it is.
        let before = shut.get_pixel(2 * 120, 2 * 160).0;
        click(&mut cx, w, point(px(70.), px(50.)));
        let mut frames = vec![];
        for _ in 0..90 {
            frames.push(frame(&mut cx, w));
        }
        let name = if dark { "menu-scuro" } else { "menu-chiaro" };
        save(&frames[3], &format!("{name}-viaggio"));
        let open = frames.pop().unwrap();
        save(&open, name);
        // The surface frosts and tints the circle beneath it: lighter on a light page, darker on a dark one.
        let after = open.get_pixel(2 * 120, 2 * 160).0;
        if dark {
            assert!(luma(after) < luma(before) - 20., "{before:?} -> {after:?}");
        } else {
            assert!(luma(after) > luma(before) + 30., "{before:?} -> {after:?}");
        }
        // "Duplica", the third option.
        click(&mut cx, w, point(px(90.), px(30. + 40. + 8. + 6. + 36. * 2. + 18.)));
        assert_eq!(chosen.get(), Some(2));
        for _ in 0..60 {
            frame(&mut cx, w);
        }
        let closed = frame(&mut cx, w);
        assert_eq!(closed.get_pixel(2 * 120, 2 * 160).0, before, "closed again");
    }
}

#[test]
fn the_popover_opens() {
    let (mut cx, w, _) = open(false);
    let shut = frame(&mut cx, w);
    click(&mut cx, w, point(px(400.), px(50.)));
    let mut last = frame(&mut cx, w);
    for i in 0..90 {
        last = frame(&mut cx, w);
        if [4, 8, 12, 20].contains(&i) {
            save(&last, &format!("popover-chiaro-{i}"));
        }
    }
    save(&last, "popover-chiaro");
    // The button became the surface, over where it was: it reaches above the button's top.
    let above = (2 * 400, 2 * 18);
    assert_ne!(shut.get_pixel(above.0, above.1).0, last.get_pixel(above.0, above.1).0, "the surface lies over the button");
}

#[test]
fn the_popover_closes_with_its_glass_buttons() {
    let mut cx = support::headless_app();
    let handle: Rc<std::cell::RefCell<Option<PopupHandle>>> = Rc::default();
    let slot = handle.clone();
    let w: AnyWindowHandle = cx
        .open_window(size(px(700.), px(420.)), move |_, cx| cx.new(|_| Page { dark: false, chosen: Rc::default(), popover: slot }))
        .unwrap()
        .into();
    cx.run_until_parked();
    let shut = frame(&mut cx, w);
    click(&mut cx, w, point(px(400.), px(50.)));
    let mut open = frame(&mut cx, w);
    for _ in 0..90 {
        open = frame(&mut cx, w);
    }
    let popover = handle.borrow().clone().expect("the popover is open");
    cx.update_window(w, |_, window, cx| popover.close(window, cx)).unwrap();
    // The content, its glass button too, leaves ahead of the surface.
    let mut closing = vec![];
    for i in 0..60 {
        let img = frame(&mut cx, w);
        if [2, 5, 9, 14, 20, 30].contains(&i) {
            save(&img, &format!("popover-chiusura-{i}"));
        }
        closing.push(img);
    }
    // Where the glass button lay: nothing of it is left a few frames into the close.
    let differs = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let mut n = 0;
        for y in (0..a.height()).step_by(3) {
            for x in (0..a.width()).step_by(3) {
                if a.get_pixel(x, y).0 != b.get_pixel(x, y).0 {
                    n += 1;
                }
            }
        }
        n
    };
    assert!(differs(&open, &shut) > 500);
    assert!(differs(closing.last().unwrap(), &shut) < 50, "closed again: {}", differs(closing.last().unwrap(), &shut));
}
