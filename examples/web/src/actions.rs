use std::time::Duration;

use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px};
use vetro::{ButtonSize, GlassActionButton, GlassBadge, GlassButtonGroup, GlassCard, GlassSlideToConfirm, Rgb};

use super::{Demo, feedback_pill, preview_status};

#[derive(Default)]
pub(super) struct State {
    last_command: Option<&'static str>,
}

pub(super) fn render(story: &str, demo: &Demo, _window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    match story {
        "action-button" => {
            // docs:start action-button
            let button = GlassActionButton::new("save", "Save changes")
                .size(ButtonSize::Large)
                .pending_label("Saving…")
                .success_label("Saved")
                .reset_after(Duration::from_secs(2))
                .on_action(|result, _, cx| {
                    preview_status(true, "Saving changes.");
                    let wait = cx.background_executor().timer(Duration::from_millis(650));
                    cx.spawn(async move |cx| {
                        wait.await;
                        cx.update(|cx| result.succeed(cx));
                        preview_status(true, "Changes saved.");
                    })
                    .detach();
                });
            // docs:end action-button
            button.into_any_element()
        }
        "button-group" => {
            let select = |name| {
                cx.listener(move |demo, _, _, cx| {
                    demo.actions.last_command = Some(name);
                    preview_status(true, name);
                    cx.notify();
                })
            };
            // docs:start button-group
            let group = GlassButtonGroup::new("note-actions")
                .clear(0.35)
                .item("Archive", select("Note archived."))
                .separator()
                .reveal_item("+", "Add", select("Note added."))
                .separator()
                .disabled_item("Export");
            // docs:end button-group
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(18.))
                .child(group)
                .child(feedback_pill(cx).child(demo.actions.last_command.unwrap_or("Choose an action")))
                .into_any_element()
        }
        "badge" => {
            // docs:start badge
            let badge = GlassBadge::new("workspace-status", "New").color(Rgb::hex(0x5449b8)).speed(0.65).still(cx.reduce_motion());
            // docs:end badge
            GlassCard::new()
                .w_full()
                .max_w(px(280.))
                .tint(0.42)
                .p(px(24.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(div().text_size(px(23.)).font_weight(FontWeight::SEMIBOLD).child("Workspace"))
                .child(badge)
                .into_any_element()
        }
        "slide-to-confirm" => {
            // docs:start slide-to-confirm
            let slide = GlassSlideToConfirm::new("send", "Slide to send")
                .pending_label("Sending…")
                .success_label("Sent")
                .fill(Rgb::hex(0x405bd7))
                .reset_after(Duration::from_secs(2))
                .on_confirm(|result, _, cx| {
                    preview_status(true, "Sending message.");
                    let wait = cx.background_executor().timer(Duration::from_millis(650));
                    cx.spawn(async move |cx| {
                        wait.await;
                        cx.update(|cx| result.succeed(cx));
                        preview_status(true, "Message sent.");
                    })
                    .detach();
                });
            // docs:end slide-to-confirm
            div().w_full().max_w(px(280.)).child(slide).into_any_element()
        }
        _ => unreachable!("unknown actions preview: {story}"),
    }
}
