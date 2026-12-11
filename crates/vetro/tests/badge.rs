//! A badge: its label flows through a drop of tinted glass.

mod support;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassBadge, GlassCard, GlassPage};

struct Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let card = |title: &'static str| GlassCard::new().w(px(200.)).h(px(110.)).p(px(18.)).child(title);
        div()
            .size_full()
            .flex()
            .gap(px(40.))
            .p(px(40.))
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(
                div()
                    .relative()
                    .child(card("Nuova versione"))
                    .child(GlassBadge::new("new", "Nuovo").absolute().top(px(-8.)).right(px(-8.))),
            )
            .child(
                div()
                    .relative()
                    .child(card("Saldi"))
                    .child(GlassBadge::new("sale", "-30%").color(Rgb::hex(0xe5484d)).absolute().top(px(-8.)).right(px(-8.))),
            )
            .child(
                div()
                    .relative()
                    .child(card("Fermo"))
                    .child(GlassBadge::new("still", "Pronto").color(Rgb::hex(0x30a46c)).still(true).absolute().top(px(-8.)).right(px(-8.))),
            )
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

#[test]
fn the_label_flows_through_the_drop() {
    let mut cx = support::headless_app();
    let w = cx.open_window(size(px(800.), px(200.)), |_, cx| cx.new(|_| Page)).unwrap();
    cx.run_until_parked();
    let w: AnyWindowHandle = w.into();
    let first = frame(&mut cx, w);
    let mut img = first.clone();
    for _ in 0..12 {
        img = frame(&mut cx, w);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join("badge.png")).unwrap();
    // The first badge (top right corner of the first card: x 208..272, y 32..54) is blue.
    let p = img.get_pixel(2 * 220, 2 * 34).0;
    assert!(p[2] > 180 && p[0] < 160, "badge: {p:?}");
    // Its words move; the still badge's do not.
    let differs = |x0: u32| (2 * x0..2 * (x0 + 64)).any(|x| (2 * 36..2 * 50).any(|y| first.get_pixel(x, y) != img.get_pixel(x, y)));
    assert!(differs(208), "the label flows");
    assert!(!differs(688), "the still label stands");
}
