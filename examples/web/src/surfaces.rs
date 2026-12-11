use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px};
use vetro::{GlassAccordion, GlassActionButton, GlassCard, GlassPageTurn, GlassPillAccordion, SweepFrom};

use super::{Demo, preview_status};

#[derive(Default)]
pub(super) struct State {
    alternate_scene: bool,
}

pub(super) fn render(story: &str, demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let width = (f32::from(window.viewport_size().width) - 48.).clamp(120., 340.);
    match story {
        "accordion" => accordion(width).into_any_element(),
        "pill-accordion" => pill_accordion(width).into_any_element(),
        "sweep" => sweep_preview(demo, width.min(240.), cx).into_any_element(),
        _ => unreachable!("unknown surface preview: {story}"),
    }
}

fn accordion(width: f32) -> impl IntoElement {
    // docs:start accordion
    let accordion = GlassAccordion::new("material-faq")
        .width(width)
        .item("What does glass sample?", "It samples the scene already drawn in the window.")
        .item("How do I soften the glass?", "Increase the blur on a glass card.");
    // docs:end accordion
    accordion.on_change(|open, _, _| match open {
        [0] => preview_status(true, "Backdrop answer expanded."),
        [1] => preview_status(true, "Blur answer expanded."),
        _ => preview_status(true, "All answers collapsed."),
    })
}

fn pill_accordion(width: f32) -> impl IntoElement {
    // docs:start pill-accordion
    let accordion = GlassPillAccordion::new("material-notes")
        .card_width(width)
        .item("Refraction", "The rim bends the colors and lines behind it.")
        .item("Frost", "Blur softens detail while the backdrop stays visible.");
    // docs:end pill-accordion
    accordion.on_change(|open, _, _| match open {
        Some(0) => preview_status(true, "Refraction card open."),
        Some(1) => preview_status(true, "Frost card open."),
        _ => preview_status(true, "All cards closed."),
    })
}

fn sweep_preview(demo: &Demo, width: f32, cx: &Context<Demo>) -> impl IntoElement {
    let (heading, label) = if demo.surfaces.alternate_scene { ("Frost", "Show clear glass") } else { ("Clear", "Show frosted glass") };
    let page = cx.entity().downgrade();
    // docs:start sweep
    let button = GlassActionButton::new("trigger-sweep", label)
        .pending_label("Turning")
        // The page leans in towards the button while the action runs; on success it changes and
        // a wave leaves the button as a ring, bending and colouring the page as it crosses it.
        .sweep(SweepFrom::Control, move |_, cx| {
            page.update(cx, |demo, cx| change_scene(demo, cx)).ok();
        })
        .on_action(|handle, _, cx| handle.succeed(cx));
    // docs:end sweep
    GlassCard::new()
        .w(px(width))
        .p(px(20.))
        .tint(if demo.surfaces.alternate_scene { 0.75 } else { 0.25 })
        .blur(if demo.surfaces.alternate_scene { 12. } else { 0. })
        .flex()
        .flex_col()
        .items_start()
        .gap(px(14.))
        .child(div().text_size(px(34.)).font_weight(FontWeight::SEMIBOLD).child(heading))
        .child(button)
}

fn change_scene(demo: &mut Demo, cx: &mut Context<Demo>) {
    let state = &mut demo.surfaces;
    state.alternate_scene = !state.alternate_scene;
    preview_status(true, if state.alternate_scene { "Frosted glass scene." } else { "Clear glass scene." });
    cx.notify();
}

/// Where the page turns: the last layer of the preview.
pub(super) fn sweep_overlay(dark: bool) -> impl IntoElement {
    GlassPageTurn::new().dark(dark)
}
