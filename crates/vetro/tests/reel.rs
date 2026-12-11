//! Date reel: a tap below the band turns that entry in, a drag turns the reel, the arrows step it;
//! each lands on an entry and reports the new date.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassDateReel, GlassPage, ReelDate, ReelMode};

const MESI: [&str; 12] = ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"];

struct Page {
    changes: Rc<RefCell<Vec<ReelDate>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let changes = self.changes.clone();
        let at = ReelDate::parse("2026-12-10T09:00").unwrap();
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(div().absolute().left(px(40.)).top(px(20.)).child(GlassDateReel::new("when").value(at).years(2000, 2040)))
            .child(
                div().absolute().left(px(380.)).top(px(20.)).child(
                    GlassDateReel::new("giorno")
                        .mode(ReelMode::Date)
                        .day_first(true)
                        .month_names(MESI)
                        .value(at)
                        .years(2000, 2040)
                        .unavailable(|d| d.day == 10),
                ),
            )
            .child(
                div().absolute().left(px(40.)).top(px(300.)).child(
                    GlassDateReel::new("time")
                        .mode(ReelMode::Time)
                        .minute_step(5)
                        .value(at)
                        .intro(false)
                        .on_change(move |date, _, _| changes.borrow_mut().push(date)),
                ),
            )
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

fn settle(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    let mut img = frame(cx, w);
    for _ in 0..60 {
        img = frame(cx, w);
    }
    img
}

fn send(cx: &mut HeadlessAppContext, w: AnyWindowHandle, event: PlatformInput) {
    cx.update_window(w, |_, window, cx| {
        window.dispatch_event(event, cx);
    })
    .unwrap();
}

fn down(x: f32, y: f32) -> PlatformInput {
    PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    })
}

fn moved(x: f32, y: f32) -> PlatformInput {
    PlatformInput::MouseMove(MouseMoveEvent {
        position: point(px(x), px(y)),
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    })
}

fn up(x: f32, y: f32) -> PlatformInput {
    PlatformInput::MouseUp(MouseUpEvent {
        button: MouseButton::Left,
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        click_count: 1,
    })
}

fn key(name: &str) -> PlatformInput {
    let keystroke = Keystroke { modifiers: Modifiers::default(), key: name.into(), key_char: None };
    PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: false, prefer_character_input: false })
}

#[test]
fn the_reels_turn_and_land_on_entries() {
    let mut cx = support::headless_app();
    let changes: Rc<RefCell<Vec<ReelDate>>> = Rc::default();
    let slot = changes.clone();
    let w = cx.open_window(size(px(640.), px(560.)), |_, cx| cx.new(|_| Page { changes: slot })).unwrap();
    cx.run_until_parked();
    let w: AnyWindowHandle = w.into();
    let first = frame(&mut cx, w);
    let idle = settle(&mut cx, w);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    first.save(dir.join("rulli-ingresso.png")).unwrap();
    idle.save(dir.join("rulli.png")).unwrap();

    // The time picker: hour reel then minute reel, from x = 40. The band's middle is at y 300 + 121.
    let middle = 300. + 3.36 * 36.;
    let (hour, minute) = (58., 96.);

    // A tap a row below the band turns the next hour in.
    send(&mut cx, w, down(hour, middle + 37.));
    send(&mut cx, w, up(hour, middle + 37.));
    settle(&mut cx, w);
    assert_eq!(changes.borrow().last().map(|d| d.iso(false, true)), Some("10:00".into()));

    // A slow drag up by two rows turns the minutes two entries on (5 minutes each).
    send(&mut cx, w, down(minute, middle));
    for i in 1..=12 {
        send(&mut cx, w, moved(minute, middle - 7. * i as f32));
        frame(&mut cx, w);
    }
    std::thread::sleep(std::time::Duration::from_millis(120));
    send(&mut cx, w, up(minute, middle - 84.));
    let dragged = settle(&mut cx, w);
    dragged.save(dir.join("rulli-trascinati.png")).unwrap();
    assert_eq!(changes.borrow().last().map(|d| d.iso(false, true)), Some("10:10".into()));

    // Down steps the reel that has the keyboard (the minutes, last pressed) one entry back.
    send(&mut cx, w, key("down"));
    settle(&mut cx, w);
    assert_eq!(changes.borrow().last().map(|d| d.iso(false, true)), Some("10:05".into()));
    // Left gives the keyboard to the hours.
    send(&mut cx, w, key("left"));
    send(&mut cx, w, key("up"));
    let keyed = settle(&mut cx, w);
    keyed.save(dir.join("rulli-tastiera.png")).unwrap();
    assert_eq!(changes.borrow().last().map(|d| d.iso(false, true)), Some("11:05".into()));

    // Digits typed into the hours set them and move on to the minutes, which take theirs.
    for d in ["1", "4", "3", "0"] {
        send(&mut cx, w, typed(d));
    }
    settle(&mut cx, w);
    assert_eq!(changes.borrow().last().map(|d| d.iso(false, true)), Some("14:30".into()));

    // The date picker rests on an unavailable day: its band is written in red.
    let band_y = 2 * (20 + 121);
    let red = (2 * 380..2 * 630).any(|x| {
        let p = keyed.get_pixel(x, band_y).0;
        p[0] > 200 && p[1] < 120 && p[2] < 120
    });
    assert!(red, "the 10th is unavailable");
}

fn typed(c: &str) -> PlatformInput {
    let keystroke = Keystroke { modifiers: Modifiers::default(), key: c.into(), key_char: Some(c.into()) };
    PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: false, prefer_character_input: false })
}
