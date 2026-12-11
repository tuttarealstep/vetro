use gpui::{AnyElement, Context, Div, Window, div, prelude::*, px, rgba};
use vetro::{CheckShape, ControlSize, GlassCheckbox, GlassSlider, GlassSwitch, GlassTabs, Rgb};

use super::{Demo, Theme, preview_status};

pub(super) fn render(story: &str, _demo: &Demo, _window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let panel = panel(cx.global::<Theme>());
    match story {
        "switch" => switch(panel),
        "checkbox" => checkbox(panel),
        "slider" => slider(panel),
        "tabs" => tabs(panel),
        _ => unreachable!("unknown control preview: {story}"),
    }
    .into_any_element()
}

fn panel(theme: &Theme) -> Div {
    div().w_full().max_w(px(256.)).p(px(22.)).rounded(px(24.)).bg(rgba(theme.panel)).flex().flex_col().gap(px(18.))
}

fn switch(panel: Div) -> Div {
    // docs:start switch
    let notifications = GlassSwitch::new("notifications").label("Notifications").checked(true);
    // docs:end switch

    panel
        .child(notifications.on_change(|on, _, _| preview_status(true, if on { "Notifications on." } else { "Notifications off." })))
        .child(
            GlassSwitch::new("sound")
                .label("Sound effects")
                .size(ControlSize::Small)
                .color(Rgb::hex(0x24ad78))
                .on_change(|on, _, _| preview_status(true, if on { "Sound effects on." } else { "Sound effects off." })),
        )
}

fn checkbox(panel: Div) -> Div {
    // docs:start checkbox
    let checklist = GlassCheckbox::new("remember").label("Remember me").description("On this device").checked(true);
    // docs:end checkbox

    panel
        .child(
            checklist
                .on_change(|checked, _, _| preview_status(true, if checked { "Remember me checked." } else { "Remember me unchecked." })),
        )
        .child(GlassCheckbox::new("email").label("Email updates").shape(CheckShape::Circle).on_change(|checked, _, _| {
            preview_status(true, if checked { "Email updates checked." } else { "Email updates unchecked." });
        }))
}

fn slider(panel: Div) -> Div {
    // docs:start slider
    let slider = GlassSlider::new("volume").label("Volume").range(0., 100.).step(5.).value(40.);
    // docs:end slider

    panel.child(slider.on_change(|value, _, _| preview_status(true, &format!("Volume: {value:.0}."))))
}

fn tabs(panel: Div) -> Div {
    // docs:start tabs
    let periods = ["Day", "Week", "Month"];
    let tabs = GlassTabs::new("range").options(periods).selected(1);
    // docs:end tabs

    panel.items_center().child(tabs.on_select(move |index, _, _| preview_status(true, &format!("Selected period: {}.", periods[index]))))
}
