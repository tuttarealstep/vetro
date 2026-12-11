//! A dropdown menu with a hairline and a destructive option, and a select.

mod support;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
    PlatformInput, Point, Render, Styled, Window, div, hsla, point, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassMenu, GlassPage, GlassSelect, MenuItem};

struct Page {
    action: Rc<Cell<Option<usize>>>,
    role: Rc<Cell<Option<usize>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let (action, role) = (self.action.clone(), self.role.clone());
        let blob = |x: f32, y: f32, d: f32, h: f32| {
            div().absolute().left(px(x)).top(px(y)).size(px(d)).rounded(px(d / 2.)).bg(hsla(h, 0.85, 0.58, 1.))
        };
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(blob(40., 110., 180., 0.58))
            .child(blob(420., 130., 170., 0.95))
            .child(
                div().absolute().left(px(40.)).top(px(30.)).child(
                    GlassMenu::new("azioni", "Azioni")
                        .item(MenuItem::new("Rinomina").detail("F2"))
                        .item("Duplica")
                        .separator()
                        .item(MenuItem::new("Elimina").destructive())
                        .on_select(move |i, _, _| action.set(Some(i))),
                ),
            )
            .child(
                div().absolute().left(px(360.)).top(px(30.)).child(
                    GlassSelect::new("ruolo")
                        .options(["Amministratore", "Autore", "Lettore"])
                        .placeholder("Scegli un ruolo")
                        .selected(self.role.get())
                        .on_change(move |i, _, _| role.set(Some(i))),
                ),
            )
    }
}

fn frame(cx: &mut HeadlessAppContext, w: AnyWindowHandle) -> image::RgbaImage {
    std::thread::sleep(std::time::Duration::from_millis(16));
    cx.update_window(w, |_, window, _| window.refresh()).unwrap();
    cx.capture_screenshot(w).unwrap()
}

fn frames(cx: &mut HeadlessAppContext, w: AnyWindowHandle, n: usize) -> image::RgbaImage {
    let mut last = frame(cx, w);
    for _ in 1..n {
        last = frame(cx, w);
    }
    last
}

fn click(cx: &mut HeadlessAppContext, w: AnyWindowHandle, at: Point<gpui::Pixels>) {
    let down = PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    let up =
        PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1 });
    cx.update_window(w, |_, window, cx| window.dispatch_event(down, cx)).unwrap();
    frame(cx, w);
    cx.update_window(w, |_, window, cx| window.dispatch_event(up, cx)).unwrap();
}

fn save(img: &image::RgbaImage, name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join(format!("{name}.png"))).unwrap();
}

#[test]
fn a_destructive_option_after_a_hairline_and_a_select() {
    let mut cx = support::headless_app();
    let (action, role) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(None)));
    let (a, r) = (action.clone(), role.clone());
    let w: AnyWindowHandle = cx.open_window(size(px(700.), px(340.)), move |_, cx| cx.new(|_| Page { action: a, role: r })).unwrap().into();
    cx.run_until_parked();

    click(&mut cx, w, point(px(70.), px(50.)));
    let menu = frames(&mut cx, w, 90);
    save(&menu, "menu-azioni");
    // The option after the hairline is the third: "Elimina", in red.
    let elimina_y = 30. + 40. + 8. + 6. + 36. * 2. + 9. + 18.;
    let red = (2 * 52..2 * 110).any(|x| {
        let p = menu.get_pixel(x, (2. * elimina_y) as u32).0;
        p[0] > 150 && p[1] < 90 && p[2] < 90
    });
    assert!(red, "Elimina is red");
    click(&mut cx, w, point(px(90.), px(elimina_y)));
    assert_eq!(action.get(), Some(2));
    frames(&mut cx, w, 60);

    // The select: a 48 px field, its list 12 px below, 6 px in, 40 px a row.
    click(&mut cx, w, point(px(420.), px(54.)));
    let list = frames(&mut cx, w, 90);
    save(&list, "select-aperta");
    click(&mut cx, w, point(px(420.), px(30. + 48. + 12. + 6. + 40. + 20.)));
    assert_eq!(role.get(), Some(1));
    let chosen = frames(&mut cx, w, 60);
    save(&chosen, "select-scelta");

    // The keyboard: the field keeps the focus after a click; Escape closes the list.
    click(&mut cx, w, point(px(420.), px(54.)));
    frames(&mut cx, w, 20);
    key(&mut cx, w, "escape", None);
    frames(&mut cx, w, 40);
    // Down opens on the chosen option, Down moves on, Enter chooses.
    key(&mut cx, w, "down", None);
    frames(&mut cx, w, 30);
    key(&mut cx, w, "down", None);
    let lit = frames(&mut cx, w, 30);
    save(&lit, "select-tastiera");
    key(&mut cx, w, "enter", None);
    assert_eq!(role.get(), Some(2), "Lettore, one below Autore");
    frames(&mut cx, w, 40);
    // Letters find an option by its start, going round from the one after.
    key(&mut cx, w, "down", None);
    frames(&mut cx, w, 10);
    key(&mut cx, w, "a", Some("a"));
    key(&mut cx, w, "u", Some("u"));
    key(&mut cx, w, "enter", None);
    assert_eq!(role.get(), Some(1), "typing «au» finds Autore");
}

fn key(cx: &mut HeadlessAppContext, w: AnyWindowHandle, key: &str, typed: Option<&str>) {
    let keystroke = gpui::Keystroke { modifiers: Modifiers::default(), key: key.into(), key_char: typed.map(Into::into) };
    let event = PlatformInput::KeyDown(gpui::KeyDownEvent { keystroke, is_held: false, prefer_character_input: false });
    cx.update_window(w, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
}
