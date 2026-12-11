mod support;

use gpui::{div, prelude::*, px, rgb, size};

struct Root;
impl Render for Root {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div().size_full().bg(rgb(0x2050c0)).child(div().m(px(20.)).size(px(60.)).bg(rgb(0xffffff)).rounded(px(12.)))
    }
}

#[test]
fn renders_headless() {
    let mut cx = support::headless_app();
    let w = cx.open_window(size(px(200.), px(120.)), |_, cx| cx.new(|_| Root)).unwrap();
    cx.run_until_parked();
    let img = cx.capture_screenshot(w.into()).unwrap();
    img.save(std::env::temp_dir().join("vetro-smoke.png")).unwrap();
    let p = img.get_pixel(50, 50);
    assert_eq!(p.0[0], 255, "{p:?}");
}
