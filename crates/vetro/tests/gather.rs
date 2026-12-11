//! As a toast arrives the page leans in towards where it will stand, then lets go and is flat again.

mod support;

use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassPage, GlassToaster, Toast, toast};

struct Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        // Stripes, so a page drawn in shows.
        let stripes = (0..40).map(|i| div().absolute().left(px(i as f32 * 20.)).top_0().w(px(10.)).h_full().bg(rgb(0x1f6feb)));
        div().size_full().relative().bg(rgb(0xf2f2f5)).children(stripes).child(GlassToaster::new())
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

/// How many pixels of the band left of the toast differ from `rest`.
fn moved(img: &image::RgbaImage, rest: &image::RgbaImage) -> usize {
    let mut n = 0;
    for y in (2 * 20..2 * 120).step_by(2) {
        for x in (2 * 300..2 * 400).step_by(2) {
            if img.get_pixel(x, y).0 != rest.get_pixel(x, y).0 {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn the_page_leans_in_for_a_toast_and_lets_go() {
    let mut cx = support::headless_app();
    let w: AnyWindowHandle = cx.open_window(size(px(800.), px(300.)), |_, cx| cx.new(|_| Page)).unwrap().into();
    cx.run_until_parked();
    let rest = frame(&mut cx, w);
    let shown = Instant::now();
    cx.update(|cx| toast(cx, Toast::new("Bozza salvata").duration(Duration::from_secs(60))));
    // Leaning in: from the lead (48 ms) to the end of the lean (360 ms later).
    let mut most = 0;
    let mut leaning = None;
    while shown.elapsed() < Duration::from_millis(420) {
        let img = frame(&mut cx, w);
        let m = moved(&img, &rest);
        if m > most {
            most = m;
            leaning = Some(img);
        }
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(img) = &leaning {
        img.save(dir.join("toast-pagina.png")).unwrap();
    }
    assert!(most > 200, "the page leant in: {most} pixels moved");
    // Let go and the ripple gone: the page as it was.
    while shown.elapsed() < Duration::from_millis(1700) {
        frame(&mut cx, w);
    }
    let after = frame(&mut cx, w);
    assert_eq!(moved(&after, &rest), 0, "flat again");
}
