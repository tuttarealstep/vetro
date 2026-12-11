//! A toast pulled a little goes back; pulled far it leaves that way. Neither opens the pile.

mod support;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PlatformInput, Render, Styled, Window, div, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassPage, GlassToaster, Toast, Toasts, toast};

struct Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        div().size_full().relative().font_family("IBM Plex Sans").bg(rgb(0xf2f2f5)).child(GlassToaster::new())
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.run_until_parked();
}

fn send(cx: &mut HeadlessAppContext, w: AnyWindowHandle, event: PlatformInput) {
    cx.update_window(w, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
    frame(cx, w);
}

fn swipe(cx: &mut HeadlessAppContext, w: AnyWindowHandle, xs: &[f32]) {
    let modifiers = Modifiers::default();
    let at = |x: f32| point(px(x), px(40.));
    send(
        cx,
        w,
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: at(xs[0]),
            modifiers,
            click_count: 1,
            first_mouse: false,
        }),
    );
    for &x in &xs[1..] {
        send(cx, w, PlatformInput::MouseMove(MouseMoveEvent { position: at(x), pressed_button: Some(MouseButton::Left), modifiers }));
    }
    let last = *xs.last().unwrap();
    send(cx, w, PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: at(last), modifiers, click_count: 1 }));
    for _ in 0..40 {
        frame(cx, w);
    }
}

fn count(cx: &mut HeadlessAppContext) -> (usize, bool) {
    cx.update(|cx| cx.try_global::<Toasts>().map_or((0, false), |t| (t.len(), t.expanded())))
}

#[test]
fn a_toast_swiped_far_leaves_and_a_short_pull_goes_back() {
    let mut cx = support::headless_app();
    let w = cx.open_window(size(px(800.), px(300.)), |_, cx| cx.new(|_| Page)).unwrap();
    cx.run_until_parked();
    let w: AnyWindowHandle = w.into();
    cx.update(|cx| {
        cx.default_global::<Toasts>().reduced = true;
        let stay = std::time::Duration::from_secs(60);
        toast(cx, Toast::new("Bozza salvata").duration(stay));
        toast(cx, Toast::new("Modifiche salvate").description("Venerdì alle 10").success().duration(stay));
    });
    for _ in 0..5 {
        frame(&mut cx, w);
    }
    assert_eq!(count(&mut cx), (2, false));

    // A short pull: it goes back, and the press does not open the pile.
    swipe(&mut cx, w, &[600., 604., 608., 612., 616., 620.]);
    assert_eq!(count(&mut cx), (2, false));

    // Far to the right: the newest leaves.
    swipe(&mut cx, w, &[600., 620., 650., 690.]);
    assert_eq!(count(&mut cx), (1, false));

    // A plain press still opens the pile.
    swipe(&mut cx, w, &[600.]);
    assert_eq!(count(&mut cx), (1, true));
}
