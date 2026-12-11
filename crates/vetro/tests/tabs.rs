//! The segmented control: at rest, while its lens travels, after a click.

mod support;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Context, Entity, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, PlatformInput,
    Render, Styled, Window, div, hsla, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassPage, GlassTabs, TabsSize};

struct Bar {
    dark: bool,
    selected: usize,
    chosen: Rc<Cell<Option<usize>>>,
}

impl Render for Bar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = self.dark;
        cx.set_global(GlassPage(if dark { Rgb::hex(0x101014) } else { Rgb::hex(0xf2f2f5) }));
        let chosen = self.chosen.clone();
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(if dark { rgb(0x101014) } else { rgb(0xf2f2f5) })
            .child(div().absolute().left(px(200.)).top(px(10.)).size(px(120.)).rounded(px(60.)).bg(hsla(0.58, 0.9, 0.55, 1.)))
            .child(
                div().absolute().left(px(40.)).top(px(40.)).child(
                    GlassTabs::new("range")
                        .options(["Giorno", "Settimana", "Mese", "Anno"])
                        .selected(self.selected)
                        .size(TabsSize::Large)
                        .on_select(move |i, _, _| chosen.set(Some(i))),
                ),
            )
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .top(px(120.))
                    .child(GlassTabs::new("side").options(["Posta", "Note", "Foto"]).selected(1).vertical()),
            )
    }
}

fn open(dark: bool) -> (HeadlessAppContext, gpui::WindowHandle<Bar>, Rc<Cell<Option<usize>>>) {
    let mut cx = support::headless_app();
    let chosen = Rc::new(Cell::new(None));
    let seen = chosen.clone();
    let w = cx.open_window(size(px(480.), px(260.)), move |_, cx| cx.new(|_| Bar { dark, selected: 0, chosen: seen })).unwrap();
    cx.run_until_parked();
    (cx, w, chosen)
}

fn save(img: &image::RgbaImage, name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join(format!("{name}.png"))).unwrap();
}

/// The next frame, as a window that keeps animating would draw it.
fn frame(cx: &mut HeadlessAppContext, w: gpui::WindowHandle<Bar>) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w.into(), |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w.into()).unwrap()
}

fn select(cx: &mut HeadlessAppContext, w: gpui::WindowHandle<Bar>, index: usize) {
    cx.update(|cx| {
        let view: Entity<Bar> = w.root(cx).unwrap();
        view.update(cx, |bar, cx| {
            bar.selected = index;
            cx.notify();
        });
    });
}

#[test]
fn the_highlight_rests_then_travels_as_glass() {
    for dark in [false, true] {
        let (mut cx, w, _) = open(dark);
        let rest = cx.capture_screenshot(w.into()).unwrap();
        save(&rest, if dark { "schede-scuro" } else { "schede-chiaro" });
        // "Giorno" is selected: its pill is the flat highlight.
        let p = rest.get_pixel(2 * 52, 2 * 48).0;
        if dark {
            assert!(p[0] > 50 && p[0] < 90, "dark highlight: {p:?}");
        } else {
            assert!(p[0] > 250 && p[2] > 250, "highlight: {p:?}");
        }
        select(&mut cx, w, 2);
        // A few frames into the travel: the lens is between the options.
        let mut frames = vec![];
        for _ in 0..6 {
            frames.push(frame(&mut cx, w));
        }
        save(&frames[5], if dark { "schede-scuro-viaggio" } else { "schede-chiaro-viaggio" });
        // Under the clear lens the labels read in the selected colour (#171717), the others
        // stay grey (#737373): only the lens can put near-black text in the row.
        if !dark {
            let inked = frames[1..]
                .iter()
                .any(|f| (2 * 44..2 * 400).any(|x| (2 * 44..2 * 84).any(|y| f.get_pixel(x, y).0[..3].iter().all(|&c| c < 70))));
            assert!(inked, "no label recoloured under the lens");
        }
        // Let it land.
        let mut last = frames.pop().unwrap();
        for _ in 0..80 {
            last = frame(&mut cx, w);
        }
        save(&last, if dark { "schede-scuro-arrivo" } else { "schede-chiaro-arrivo" });
        // Landed on "Mese": the flat highlight is there, "Giorno" is bare.
        let mese = last.get_pixel(2 * 270, 2 * 52).0;
        let giorno = last.get_pixel(2 * 52, 2 * 48).0;
        assert_eq!(mese, p, "the highlight on Mese");
        assert_ne!(giorno, p, "and gone from Giorno");
    }
}

#[test]
fn a_click_chooses_an_option() {
    let (mut cx, w, chosen) = open(false);
    cx.capture_screenshot(w.into()).unwrap();
    // "Anno" is the last option of the top row; aim at the row's right end.
    let at = point(px(345.), px(64.));
    let down = PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    let up =
        PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1 });
    let w_any: gpui::AnyWindowHandle = w.into();
    cx.update_window(w_any, |_, window, cx| window.dispatch_event(down, cx)).unwrap();
    cx.capture_screenshot(w_any).unwrap();
    cx.update_window(w_any, |_, window, cx| window.dispatch_event(up, cx)).unwrap();
    assert_eq!(chosen.get(), Some(3));
}
