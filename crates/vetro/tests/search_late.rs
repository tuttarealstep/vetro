//! A layer that answers later: the field waits for it, then opens with what it found.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, Context, HeadlessAppContext, IntoElement, KeyDownEvent, Keystroke, Modifiers, ParentElement, PlatformInput, Render,
    Styled, Window, div, prelude::*, px, rgb, size,
};
use vetro::core::Rgb;
use vetro::{GlassPage, GlassSearch, SearchLayer};

#[derive(Default)]
struct Late {
    asked: Vec<String>,
    loading: bool,
    found: Vec<&'static str>,
    chosen: Option<(usize, usize)>,
}

struct Page {
    late: Rc<RefCell<Late>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
        let (asks, picks) = (self.late.clone(), self.late.clone());
        let late = self.late.borrow();
        div()
            .size_full()
            .relative()
            .font_family("IBM Plex Sans")
            .bg(rgb(0xf2f2f5))
            .child(div().absolute().left(px(20.)).top(px(90.)).w(px(600.)).h(px(200.)).bg(rgb(0x1f6feb)))
            .child(
                div().absolute().left(px(40.)).top(px(30.)).child(
                    GlassSearch::new("archivio")
                        .placeholder("Cerca nell'archivio")
                        .layer(SearchLayer::new("Archivio").found(late.found.iter().copied()).loading(late.loading))
                        .on_query(move |text, _, _, _| {
                            let mut late = asks.borrow_mut();
                            late.asked.push(text.to_string());
                            // The app starts looking; what it found for the text before goes.
                            late.loading = !text.is_empty();
                            late.found.clear();
                        })
                        .on_action(move |layer, item, _, _| picks.borrow_mut().chosen = Some((layer, item))),
                ),
            )
    }
}

fn frames(cx: &mut HeadlessAppContext, w: AnyWindowHandle, n: usize) -> image::RgbaImage {
    let mut last = None;
    for _ in 0..n {
        std::thread::sleep(std::time::Duration::from_millis(16));
        cx.update_window(w, |_, window, _| window.refresh()).unwrap();
        last = Some(cx.capture_screenshot(w).unwrap());
    }
    last.unwrap()
}

fn key(cx: &mut HeadlessAppContext, w: AnyWindowHandle, key: &str, typed: Option<&str>) {
    let keystroke = Keystroke { modifiers: Modifiers::default(), key: key.into(), key_char: typed.map(Into::into) };
    let event = KeyDownEvent { keystroke, is_held: false, prefer_character_input: false };
    cx.update_window(w, |_, window, cx| window.dispatch_event(PlatformInput::KeyDown(event), cx)).unwrap();
}

/// Under the field, where its results would be: the blue page while it is shut.
fn shut(img: &image::RgbaImage) -> bool {
    img.get_pixel(2 * 150, 2 * 150).0[..3] == [0x1f, 0x6f, 0xeb]
}

#[test]
fn the_field_waits_for_a_layer_that_answers_later() {
    let mut cx = support::headless_app();
    let late = Rc::new(RefCell::new(Late::default()));
    let page = late.clone();
    let w: AnyWindowHandle = cx.open_window(size(px(640.), px(320.)), move |_, cx| cx.new(|_| Page { late: page })).unwrap().into();
    cx.run_until_parked();
    let img = frames(&mut cx, w, 3);
    img.save(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery/ricerca-ferma.png")).unwrap();
    assert!(shut(&img));
    // Focus the field, then type.
    cx.update_window(w, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseDown(gpui::MouseDownEvent {
                button: gpui::MouseButton::Left,
                position: gpui::point(px(150.), px(54.)),
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        )
    })
    .unwrap();
    for c in ["v", "e", "r"] {
        key(&mut cx, w, c, Some(c));
        frames(&mut cx, w, 1);
    }
    assert_eq!(late.borrow().asked, ["v", "ve", "ver"]);
    // Still looking: no "nothing found", the field stays shut.
    let img = frames(&mut cx, w, 30);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gallery");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join("ricerca-attesa.png")).unwrap();
    assert!(shut(&img), "it waits while the layer looks");

    // The answer arrives: it opens with it, though "Verbale" was never filtered by the field.
    {
        let mut l = late.borrow_mut();
        l.loading = false;
        l.found = vec!["Verbale del 3 marzo", "Contratto (versione 2)"];
    }
    let img = frames(&mut cx, w, 40);
    img.save(dir.join("ricerca-arrivata.png")).unwrap();
    assert!(!shut(&img), "it opens with what was found");
    key(&mut cx, w, "enter", None);
    assert_eq!(late.borrow().chosen, Some((0, 0)));
    assert_eq!(late.borrow().asked.last().map(String::as_str), Some(""));
}
