//! Buttons close together melt into one body; toasts pile up in the corner.

mod support;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassButton, GlassPage, GlassToaster, Toast, toast};

struct Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let row = |gap: f32, top: f32, prefix: &'static str| {
            div()
                .absolute()
                .left(px(40.))
                .top(px(top))
                .flex()
                .gap(px(gap))
                .child(GlassButton::new(format!("{prefix}-a"), "Taglia"))
                .child(GlassButton::new(format!("{prefix}-b"), "Copia"))
                .child(GlassButton::new(format!("{prefix}-c"), "Incolla"))
        };
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(div().absolute().left(px(20.)).top(px(30.)).w(px(380.)).h(px(200.)).bg(rgb(0x1f6feb)))
            .child(row(2., 60., "near"))
            .child(row(24., 150., "far"))
            .child(GlassToaster::new())
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

fn gap_x(img: &image::RgbaImage, y: u32) -> Vec<u32> {
    // Columns of the row at `y` (device px) where the blue page shows unchanged.
    (80..760).filter(|&x| img.get_pixel(x, y).0[..3] == [0x1f, 0x6f, 0xeb]).collect()
}

#[test]
fn close_buttons_melt_and_toasts_pile_up() {
    let mut cx = support::headless_app();
    let w = cx.open_window(size(px(800.), px(300.)), |_, cx| cx.new(|_| Page)).unwrap();
    cx.run_until_parked();
    let w: AnyWindowHandle = w.into();
    cx.update(|cx| {
        // The software renderer is slow: they stay until the screenshot is taken.
        let stay = std::time::Duration::from_secs(60);
        toast(cx, Toast::new("Bozza salvata").duration(stay));
        toast(cx, Toast::new("Messaggio archiviato").action("Annulla", |_, _| {}).duration(stay));
        toast(cx, Toast::new("Modifiche salvate").description("Venerdì alle 10").success().duration(stay));
    });
    let mut img = frame(&mut cx, w);
    for _ in 0..40 {
        img = frame(&mut cx, w);
    }
    assert_eq!(cx.update(|cx| cx.try_global::<vetro::Toasts>().map_or(0, |t| t.len())), 3);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join("coesione.png")).unwrap();
    // Across the middle of the melted row no blue shows between the buttons; across the far
    // row it does, in the two gaps.
    let near = gap_x(&img, 2 * 80);
    let far = gap_x(&img, 2 * 170);
    let runs = |cols: &[u32]| cols.windows(2).filter(|w| w[1] != w[0] + 1).count() + usize::from(!cols.is_empty());
    assert!(runs(&far) >= runs(&near) + 2, "near {} runs, far {} runs", runs(&near), runs(&far));
    // The newest toast stands in the top right corner, frosted white.
    let p = img.get_pixel(2 * 600, 2 * 30).0;
    assert!(p[0] > 200 && p[1] > 200, "toast: {p:?}");
}
