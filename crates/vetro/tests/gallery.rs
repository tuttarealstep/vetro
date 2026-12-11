//! Screenshots of the glass over a busy backdrop, on the current platform renderer.
//! They land in `target/gallery/`; the assertions check what can be measured.

mod support;

use gpui::{
    AnyElement, Context, FontWeight, Hsla, IntoElement, ParentElement, Render, Styled, Window, canvas, div, hsla, prelude::*, px, rgb, size,
};
use vetro::core::{Motion, Rgb, button_style, card_style};
use vetro::{GlassButton, GlassCard, GlassPage, Sweep, SweepFrom, paint_glass, sweep_layer};

fn backdrop(dark: bool) -> AnyElement {
    let blob = |x: f32, y: f32, d: f32, c: Hsla| div().absolute().left(px(x)).top(px(y)).size(px(d)).rounded(px(d / 2.)).bg(c);
    let text = if dark { rgb(0xe8e8ee) } else { rgb(0x20222a) };
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(if dark { rgb(0x101014) } else { rgb(0xf2f2f5) })
        .child(blob(30., 40., 220., hsla(0.58, 0.9, 0.55, 1.)))
        .child(blob(300., 10., 180., hsla(0.95, 0.85, 0.6, 1.)))
        .child(blob(520., 160., 240., hsla(0.12, 0.95, 0.55, 1.)))
        .child(blob(180., 250., 160., hsla(0.35, 0.7, 0.45, 1.)))
        .child(
            div()
                .absolute()
                .left(px(40.))
                .top(px(300.))
                .w(px(700.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .text_color(text)
                .text_size(px(15.))
                .children((0..5).map(|i| div().child(format!("Riga {i}: il vetro piega quello che c'è dietro, la sfuma e la tinge.")))),
        )
        .into_any_element()
}

struct Gallery {
    dark: bool,
    sweep: Option<f32>,
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = self.dark;
        cx.set_global(GlassPage(if dark { Rgb::hex(0x101014) } else { Rgb::hex(0xf2f2f5) }));
        let mut pressed = Motion::default();
        pressed.press((10., 4.), true);
        for _ in 0..12 {
            pressed.step(1. / 60., false);
        }
        let mut root = div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .child(backdrop(dark))
            .child(
                GlassCard::new()
                    .absolute()
                    .left(px(120.))
                    .top(px(70.))
                    .w(px(320.))
                    .p(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child("Vetro"))
                    .child(div().text_size(px(14.)).child("Una scheda di vetro: il testo resta leggibile su qualsiasi sfondo.")),
            )
            .child(
                div()
                    .absolute()
                    .left(px(480.))
                    .top(px(90.))
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .items_start()
                    .child(GlassButton::new("start", "Inizia"))
                    .child(GlassButton::new("save", "Salva").tinted(Rgb::hex(0x2563eb)))
                    .child(
                        // A button held down: its glass swollen, the light of the press in it.
                        div()
                            .relative()
                            .w(px(140.))
                            .h(px(40.))
                            .child(
                                canvas(
                                    |_, _, _| (),
                                    move |bounds, _, window, cx| paint_glass(bounds, &button_style(), GlassPage::get(cx), &pressed, window),
                                )
                                .absolute()
                                .size_full(),
                            )
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if dark { rgb(0xffffff) } else { rgb(0x171717) })
                            .child("Premuto"),
                    ),
            );
        if let Some(progress) = self.sweep {
            root = root.child(sweep_layer(Sweep::start(SweepFrom::Top), progress, dark));
        }
        let _ = card_style;
        root
    }
}

fn shot(name: &str, dark: bool, sweep: Option<f32>) -> image::RgbaImage {
    let mut cx = support::headless_app();
    let w = cx.open_window(size(px(800.), px(460.)), move |_, cx| cx.new(|_| Gallery { dark, sweep })).unwrap();
    cx.run_until_parked();
    let img = cx.capture_screenshot(w.into()).unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join(format!("{name}.png"))).unwrap();
    img
}

fn luma(p: image::Rgba<u8>) -> f32 {
    0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32
}

#[test]
fn light_gallery() {
    let img = shot("chiaro", false, None);
    // Sample the top padding across differently colored backgrounds. This avoids
    // foreground glyphs, whose exact positions depend on the platform fonts.
    for (x, y) in [(158, 84), (270, 84), (400, 84)] {
        let p = *img.get_pixel(x * 2, y * 2);
        assert!(luma(p) > 200., "card at {x},{y}: {p:?}");
    }
}

#[test]
fn dark_gallery() {
    let img = shot("scuro", true, None);
    let p = *img.get_pixel(270 * 2, 84 * 2);
    assert!(luma(p) < 90., "dark card: {p:?}");
}

#[test]
fn sweep_gallery() {
    for (i, progress) in [0.12, 0.18, 0.3].into_iter().enumerate() {
        shot(&format!("sweep-{i}"), false, Some(progress));
    }
    let img = shot("sweep", false, Some(0.45));
    // Across the grey page at the right edge, the wave leaves a run of colour.
    let column: Vec<_> = (0..460).map(|y| *img.get_pixel(790 * 2, y * 2)).collect();
    let coloured = column.iter().filter(|p| (p[0] as i32 - p[1] as i32).abs() + (p[2] as i32 - p[1] as i32).abs() > 60).count();
    assert!(coloured > 20, "{coloured} coloured pixels");
}
