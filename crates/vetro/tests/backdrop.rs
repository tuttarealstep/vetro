//! The patched renderer: a backdrop shader reads what was drawn beneath it, and only that.

mod support;

use gpui::{BackdropShader, canvas, div, prelude::*, px, rgb, size};

static INVERT: BackdropShader = BackdropShader {
    label: "invert",
    source: r#"
fn fs_backdrop(input: BackdropVarying) -> vec4<f32> {
    let c = backdrop_sample(input.position.xy + vec2<f32>(params[0].y, 0.0), params[0].x);
    return vec4<f32>(1.0 - c.rgb, 1.0);
}
"#,
};

struct Root {
    lod: f32,
    offset: f32,
}

impl Render for Root {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let lod = self.lod;
        let offset = self.offset;
        div()
            .size_full()
            .flex()
            .child(div().w(px(100.)).h_full().bg(rgb(0xff0000)))
            .child(div().w(px(100.)).h_full().bg(rgb(0x0000ff)))
            .child(
                div().absolute().left(px(50.)).top(px(20.)).w(px(100.)).h(px(60.)).child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| window.paint_backdrop(bounds, px(8.), &INVERT, &[lod, offset, 0., 0.]),
                    )
                    .size_full(),
                ),
            )
            // Painted after the glass, over part of it: drawn on top, never read by it.
            .child(div().absolute().left(px(60.)).top(px(60.)).size(px(10.)).bg(rgb(0x00ff00)))
            .child(div().absolute().left(px(151.)).top(px(20.)).w(px(9.)).h(px(15.)).bg(rgb(0x00ff00)))
    }
}

fn shot(lod: f32, offset: f32) -> image::RgbaImage {
    let mut cx = support::headless_app();
    let w = cx.open_window(size(px(200.), px(100.)), move |_, cx| cx.new(|_| Root { lod, offset })).unwrap();
    cx.run_until_parked();
    cx.capture_screenshot(w.into()).unwrap()
}

#[test]
fn reads_what_is_beneath_and_not_what_is_above() {
    let img = shot(0., 0.);
    img.save(std::env::temp_dir().join("vetro-backdrop.png")).unwrap();
    // Device pixels are twice the logical ones.
    let px = |x: u32, y: u32| img.get_pixel(x * 2, y * 2).0;
    assert_eq!(px(20, 50)[..3], [255, 0, 0], "outside: untouched red");
    assert_eq!(px(70, 30)[..3], [0, 255, 255], "red inverted");
    assert_eq!(px(130, 30)[..3], [255, 255, 0], "blue inverted");
    assert_eq!(px(65, 65)[..3], [0, 255, 0], "the square above the glass is drawn over it");
    assert_eq!(px(75, 75)[..3], [0, 255, 255], "and not read by it");
}

#[test]
fn mips_blur_the_backdrop() {
    let img = shot(4., 0.);
    let p = img.get_pixel(200, 60).0;
    // At the red/blue edge the blurred backdrop mixes both.
    assert!(p[0] > 40 && p[2] > 40, "{p:?}");
}

#[test]
fn the_sample_margin_cannot_see_later_drawing() {
    let img = shot(0., 10.);
    assert_eq!(img.get_pixel(154 * 2, 27 * 2).0[..3], [0, 255, 0]);
    // The sample at x=152 lies outside the backdrop bounds, under the green
    // rectangle painted later. The shader must still see and invert blue.
    assert_eq!(img.get_pixel(147 * 2, 27 * 2).0[..3], [255, 255, 0]);
}
