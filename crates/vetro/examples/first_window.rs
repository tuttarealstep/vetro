use gpui::{App, AppContext, Context, IntoElement, ParentElement, Render, Styled, TaskExt, Window, WindowOptions, div, px, rgb};
use vetro::{GlassButton, GlassCard, GlassPage, Rgb};

const PAGE_COLOR: u32 = 0xe7eaf4;

struct FirstWindow {
    activations: usize,
}

impl Render for FirstWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // docs:start button
        let button = GlassButton::new("increment", "Increment").on_click(cx.listener(|this, _, _, cx| {
            this.activations += 1;
            cx.notify();
        }));
        // docs:end button

        // docs:start card
        let card = GlassCard::new()
            .w(px(288.))
            .p(px(24.))
            .tint(0.55)
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.))
            .child("First window with Vetro")
            .child(format!("Activations: {}", self.activations))
            .child(button);
        // docs:end card

        div()
            .size_full()
            .relative()
            .bg(rgb(PAGE_COLOR))
            .flex()
            .items_center()
            .justify_center()
            .child(div().absolute().left_0().top_0().bottom_0().w_1_2().bg(rgb(0x5278ef)))
            .child(card)
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.set_global(GlassPage(Rgb::hex(PAGE_COLOR)));
        cx.open_window(WindowOptions::default(), |window, cx| {
            window.set_window_title("First window with Vetro");
            cx.new(|_| FirstWindow { activations: 0 })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
