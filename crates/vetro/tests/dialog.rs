//! The dialog's pane over a page of text: open, and dismissed by a press outside.

mod support;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, ParentElement, PlatformInput,
    Render, Styled, Window, div, hsla, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{DialogAction, GlassDialog, GlassPage};

struct Page {
    dark: bool,
    open: bool,
    dismissed: Rc<Cell<u32>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = self.dark;
        cx.set_global(GlassPage(if dark { Rgb::hex(0x101014) } else { Rgb::hex(0xf2f2f5) }));
        let dismissed = self.dismissed.clone();
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(if dark { rgb(0x101014) } else { rgb(0xf2f2f5) })
            .child(div().absolute().left(px(220.)).top(px(80.)).size(px(260.)).rounded(px(130.)).bg(hsla(0.12, 0.95, 0.55, 1.)))
            .child(
                div()
                    .absolute()
                    .left(px(20.))
                    .top(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_color(if dark { rgb(0xe8e8ee) } else { rgb(0x20222a) })
                    .children(
                        (0..16).map(|i| div().child(format!("Riga {i}: il vetro piega quello che c'è dietro, la sfuma e la tinge."))),
                    ),
            )
            .child(
                GlassDialog::new("rename")
                    .open(self.open)
                    .title("Rinomina la bacheca")
                    .description("Tutta la squadra vedrà il nuovo nome.")
                    .action(DialogAction::new("Annulla"))
                    .action(DialogAction::new("Salva").solid())
                    .on_dismiss(move |_, _| dismissed.set(dismissed.get() + 1)),
            )
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

#[test]
fn the_pane_rises_and_a_press_outside_dismisses_it() {
    for dark in [false, true] {
        let mut cx = support::headless_app();
        let dismissed = Rc::new(Cell::new(0));
        let seen = dismissed.clone();
        let w = cx.open_window(size(px(700.), px(460.)), move |_, cx| cx.new(|_| Page { dark, open: true, dismissed: seen })).unwrap();
        cx.run_until_parked();
        let w: AnyWindowHandle = w.into();
        let mut last = frame(&mut cx, w);
        for _ in 0..60 {
            last = frame(&mut cx, w);
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
        std::fs::create_dir_all(&dir).unwrap();
        last.save(dir.join(if dark { "dialogo-scuro.png" } else { "dialogo-chiaro.png" })).unwrap();
        // The corner is dimmed; the pane's middle is frosted over the orange circle.
        let corner = last.get_pixel(2 * 690, 2 * 450).0;
        let page = if dark { 0x10 } else { 0xf2 };
        assert!((corner[0] as i32) < page - 4, "dimmed: {corner:?}");
        let down = PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: point(px(20.), px(440.)),
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        });
        cx.update_window(w, |_, window, cx| window.dispatch_event(down, cx)).unwrap();
        assert_eq!(dismissed.get(), 1);
    }
}
