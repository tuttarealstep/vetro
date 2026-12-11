//! Switches and checkboxes on the GPU software renderer: screenshots in `target/gallery/`,
//! what can be measured in them, and a click that toggles.

mod support;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, HeadlessAppContext, Hsla, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
    PlatformInput, Render, Styled, Window, canvas, div, hsla, point, prelude::*, px, rgb, size,
};
use vetro::core::{CheckMotion, Rgb, SliderMotion, SwitchMotion, checkbox, slider, switch};
use vetro::{CheckShape, GlassCheckbox, GlassPage, GlassSlider, GlassSwitch, paint_knob};

fn backdrop(dark: bool) -> AnyElement {
    let blob = |x: f32, y: f32, d: f32, c: Hsla| div().absolute().left(px(x)).top(px(y)).size(px(d)).rounded(px(d / 2.)).bg(c);
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(if dark { rgb(0x101014) } else { rgb(0xf2f2f5) })
        .child(blob(380., 30., 200., hsla(0.58, 0.9, 0.55, 1.)))
        .child(blob(520., 150., 160., hsla(0.95, 0.85, 0.6, 1.)))
        .into_any_element()
}

/// A switch held mid-way across its track, painted by hand: its knob swollen into clear glass.
fn held_switch(dark: bool) -> impl IntoElement {
    let height = 36.;
    let unit = height / switch::TRACK.1;
    let mut motion = SwitchMotion::at(false);
    motion.pos.x = 0.55;
    motion.press.x = 1.;
    let track = if dark { rgb(0x34353b) } else { rgb(0xc6c5c9) };
    div()
        .relative()
        .w(px(switch::TRACK.0 * unit))
        .h(px(height))
        .child(div().absolute().size_full().rounded(px(height / 2.)).bg(track))
        .child(div().absolute().size_full().rounded(px(height / 2.)).bg(rgb(0x3291ff)).opacity(0.55))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let (lens, area) = motion.lens(height);
                    let origin = point(bounds.origin.x - px(switch::MARGIN.0 * unit), bounds.origin.y - px(switch::MARGIN.1 * unit));
                    paint_knob(origin, &lens, area, &motion.light, window, cx);
                },
            )
            .absolute()
            .size_full(),
        )
}

/// A checked checkbox held down: its cap swollen.
fn held_checkbox() -> impl IntoElement {
    let size = 28.;
    let unit = size / checkbox::BOX;
    let mut motion = CheckMotion::at(true);
    motion.press.x = 1.;
    div().relative().size(px(size)).child(div().absolute().size_full().rounded(px(30. * unit)).bg(rgb(0x3291ff))).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let (lens, area) = motion.lens(size, checkbox::RADIUS);
                let origin = point(bounds.origin.x - px(checkbox::MARGIN.0 * unit), bounds.origin.y - px(checkbox::MARGIN.1 * unit));
                paint_knob(origin, &lens, area, &motion.light, window, cx);
            },
        )
        .absolute()
        .size_full(),
    )
}

/// A slider held at 60%, its thumb a clear lens over the track (`lens_scale`: its size; `None`:
/// the track alone, no thumb).
fn held_slider_scaled(lens_scale: Option<f32>) -> impl IntoElement {
    let height = 12.;
    let unit = height / slider::TRACK;
    let mut motion = SliderMotion::at(0.6);
    motion.press.x = 1.;
    motion.set_lens_scale(lens_scale.unwrap_or(1.));
    div()
        .relative()
        .w(px(260.))
        .h(px(slider::REST.1 * unit + 8.))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px((slider::REST.1 * unit + 8. - height) / 2.))
                .h(px(height))
                .rounded(px(6.))
                .bg(rgb(0xc6c5c9))
                .child(div().h_full().w(px(156.)).rounded(px(6.)).bg(rgb(0x3291ff))),
        )
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    if lens_scale.is_none() {
                        return;
                    }
                    let (lens, area) = motion.lens(f32::from(bounds.size.width), height);
                    let origin = point(
                        bounds.origin.x - px(slider::MARGIN.0 * unit),
                        bounds.origin.y + bounds.size.height / 2. - px(slider::MARGIN.1 * unit),
                    );
                    paint_knob(origin, &lens, area, &motion.light, window, cx);
                },
            )
            .absolute()
            .size_full(),
        )
}

fn held_slider() -> impl IntoElement {
    held_slider_scaled(Some(1.))
}

struct Controls {
    dark: bool,
}

impl Render for Controls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = self.dark;
        cx.set_global(GlassPage(if dark { Rgb::hex(0x101014) } else { Rgb::hex(0xf2f2f5) }));
        let column = || div().flex().flex_col().gap(px(26.)).items_start();
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .child(backdrop(dark))
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .top(px(40.))
                    .flex()
                    .gap(px(60.))
                    .child(
                        column()
                            .child(GlassSwitch::new("off").label("Notifiche").description("Spente"))
                            .child(GlassSwitch::new("on").checked(true).label("Wi-Fi"))
                            .child(GlassSwitch::new("green").checked(true).color(Rgb::hex(0x30d158)).size(vetro::ControlSize::Large))
                            .child(GlassSwitch::new("disabled").checked(true).disabled(true).label("Disattivato"))
                            .child(held_switch(dark)),
                    )
                    .child(
                        column()
                            .child(GlassCheckbox::new("c-off").label("Ricordami"))
                            .child(GlassCheckbox::new("c-on").checked(true).label("Accetto").description("Le condizioni d'uso"))
                            .child(GlassCheckbox::new("c-circle").checked(true).shape(CheckShape::Circle).color(Rgb::hex(0xff375f)))
                            .child(
                                GlassCheckbox::new("c-large")
                                    .checked(true)
                                    .size(vetro::ControlSize::Large)
                                    .label("Disattivata")
                                    .disabled(true),
                            )
                            .child(held_checkbox()),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .top(px(370.))
                    .w(px(560.))
                    .flex()
                    .gap(px(40.))
                    .child(div().w(px(260.)).child(GlassSlider::new("volume").value(30.).label("Volume")))
                    .child(div().pt(px(26.)).child(held_slider())),
            )
    }
}

fn open<V: Render + 'static>(build: impl FnOnce() -> V + 'static) -> (HeadlessAppContext, gpui::AnyWindowHandle) {
    let mut cx = support::headless_app();
    let w = cx.open_window(size(px(640.), px(460.)), move |_, cx| cx.new(|_| build())).unwrap();
    cx.run_until_parked();
    (cx, w.into())
}

fn shot(name: &str, dark: bool) -> image::RgbaImage {
    let (mut cx, w) = open(move || Controls { dark });
    let img = cx.capture_screenshot(w).unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join(format!("{name}.png"))).unwrap();
    img
}

fn px_at(img: &image::RgbaImage, x: f32, y: f32) -> [u8; 4] {
    img.get_pixel((x * 2.) as u32, (y * 2.) as u32).0
}

#[test]
fn light_controls() {
    let img = shot("controlli-chiaro", false);
    // The first switch (off) at 40,40, 28 px tall: its knob at rest is a white pill on the left.
    let unit = 28. / switch::TRACK.1;
    let knob_x = 40. + (switch::PAD + switch::KNOB.0 / 2.) * unit;
    let p = px_at(&img, knob_x, 54.);
    assert!(p[0] > 235 && p[1] > 235 && p[2] > 235, "knob at rest: {p:?}");
    // The second (on): blue on the left of its track, the knob on the right.
    let p = px_at(&img, 40. + 8. * unit, 120.);
    assert!(p[2] > 200 && p[0] < 120, "track on: {p:?}");
    // The slider at 30: blue at the start of its track, grey at its end, a white thumb between.
    let track_y = 370. + 20. + 8. + (68. * 12. / 32. + 8.) / 2.;
    let blue = px_at(&img, 44., track_y);
    assert!(blue[2] > 200 && blue[0] < 120, "slider fill: {blue:?}");
    let grey = px_at(&img, 295., track_y);
    assert!((grey[0] as i32 - grey[2] as i32).abs() < 12 && grey[0] < 215, "slider track: {grey:?}");
}

#[test]
fn dark_controls() {
    let img = shot("controlli-scuro", true);
    // The knob stays a white pill on a dark page too.
    let unit = 28. / switch::TRACK.1;
    let p = px_at(&img, 40. + (switch::PAD + switch::KNOB.0 / 2.) * unit, 54.);
    assert!(p[0] > 225, "knob at rest: {p:?}");
}

struct Held(Option<f32>);

impl Render for Held {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        div()
            .size_full()
            .relative()
            .child(backdrop(false))
            .child(div().absolute().left(px(100.)).top(px(300.)).child(held_slider_scaled(self.0)))
    }
}

#[test]
fn a_smaller_lens_scale_holds_a_smaller_lens() {
    let frame = |scale: Option<f32>, name: &str| {
        let (mut cx, w) = open(move || Held(scale));
        let img = cx.capture_screenshot(w).unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
        std::fs::create_dir_all(&dir).unwrap();
        img.save(dir.join(format!("{name}.png"))).unwrap();
        img
    };
    let track = frame(None, "slider-senza-lente");
    // The rows where the held lens (or its shadow) changes the page.
    let rows = |img: &image::RgbaImage| {
        (0..img.height())
            .filter(|&y| {
                (0..img.width()).any(|x| {
                    let (a, b) = (img.get_pixel(x, y).0, track.get_pixel(x, y).0);
                    (0..3).any(|i| (a[i] as i32 - b[i] as i32).abs() > 6)
                })
            })
            .count()
    };
    let full = rows(&frame(Some(1.), "slider-lente-intera"));
    let small = rows(&frame(Some(0.57), "slider-lente-piccola"));
    assert!(small > 0 && (small as f32) < full as f32 * 0.75, "rows changed: {small} of {full}");
}

struct One {
    toggled: Rc<Cell<Option<bool>>>,
}

impl Render for One {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let toggled = self.toggled.clone();
        div().size_full().bg(rgb(0xf2f2f5)).child(
            div().absolute().left(px(100.)).top(px(100.)).child(GlassSwitch::new("s").on_change(move |on, _, _| toggled.set(Some(on)))),
        )
    }
}

#[test]
fn a_click_toggles_the_switch() {
    let toggled = Rc::new(Cell::new(None));
    let seen = toggled.clone();
    let (mut cx, w) = open(move || One { toggled: seen });
    let at = point(px(110.), px(110.));
    let down = PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    let up =
        PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1 });
    cx.update_window(w, |_, window, cx| {
        window.dispatch_event(down, cx);
        window.dispatch_event(up, cx);
    })
    .unwrap();
    assert_eq!(toggled.get(), Some(true));
}
