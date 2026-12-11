use std::time::Duration;

use gpui::{AnyElement, Context, Div, IntoElement, KeyDownEvent, Window, div, prelude::*, px, rgb};
use vetro::{DialogAction, GlassButton, GlassDialog, GlassMenu, GlassSelect, GlassToaster, MenuItem, Toast, glass_popover, toast};

use super::{Demo, Theme, feedback_pill, preview_status};

#[derive(Default)]
pub(super) struct State {
    message: Option<&'static str>,
    selected_role: Option<usize>,
    dialog_open: bool,
}

impl State {
    fn announce(&mut self, message: &'static str, cx: &mut Context<Demo>) {
        self.message = Some(message);
        preview_status(true, message);
        cx.notify();
    }
}

pub(super) fn render(story: &str, demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    match story {
        "menu" => menu(demo, cx).into_any_element(),
        "select" => select(demo, cx).into_any_element(),
        "popover" => popover().into_any_element(),
        "dialog" => dialog(demo, cx).into_any_element(),
        "toast" => toaster(demo, window, cx).into_any_element(),
        _ => unreachable!("unknown overlay preview: {story}"),
    }
}

fn top_controls() -> Div {
    div().size_full().flex().flex_col().items_center().gap(px(14.)).pt(px(32.))
}

fn menu(demo: &Demo, cx: &Context<Demo>) -> impl IntoElement {
    // docs:start menu
    let choose_file = cx.listener(|demo, index: &usize, _, cx| {
        demo.overlays.announce(["Open selected.", "Duplicate selected."][*index], cx);
    });
    let file = GlassMenu::new("file-menu", "File")
        .width(164.)
        .item("Open")
        .item("Duplicate")
        .on_select(move |index, window, cx| choose_file(&index, window, cx));

    let choose_action = cx.listener(|demo, index: &usize, _, cx| {
        demo.overlays.announce(["Rename selected.", "Archive selected.", "Delete selected."][*index], cx);
    });
    let actions = GlassMenu::new("actions-menu", "Actions")
        .width(164.)
        .item("Rename")
        .item(MenuItem::new("Archive").disabled(true))
        .separator()
        .item(MenuItem::new("Delete").destructive())
        .on_select(move |index, window, cx| choose_action(&index, window, cx));
    // docs:end menu

    top_controls()
        .child(div().flex().gap(px(12.)).child(file).child(actions))
        .when_some(demo.overlays.message, |root, text| root.child(feedback_pill(cx).child(text)))
}

fn select(demo: &Demo, cx: &Context<Demo>) -> impl IntoElement {
    // docs:start select
    let change_role = cx.listener(|demo, index: &usize, _, cx| {
        demo.overlays.selected_role = Some(*index);
        demo.overlays.announce(["Selected Viewer.", "Selected Editor.", "Selected Owner."][*index], cx);
    });
    let role = GlassSelect::new("role")
        .label("Workspace role")
        .placeholder("Choose a role")
        .options(["Viewer", "Editor", "Owner"])
        .selected(demo.overlays.selected_role)
        .width(224.)
        .on_change(move |index, window, cx| change_role(&index, window, cx));
    // docs:end select

    top_controls().child(role)
}

fn popover() -> impl IntoElement {
    // docs:start popover
    glass_popover("file-details", "File details", |handle, _, _| {
        let close = handle.clone();
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child("Project notes"))
            .child("Markdown document · 12 KB")
            .child(GlassButton::new("close-details", "Done").on_click(move |_, window, cx| {
                close.close(window, cx);
                preview_status(true, "File details closed.");
            }))
            .into_any_element()
    })
    .width(252.)
    // docs:end popover
}

fn trigger(demo: &Demo, label: &'static str, activate: fn(&mut Demo, &mut Context<Demo>), cx: &Context<Demo>) -> impl IntoElement {
    let focus_color = cx.global::<Theme>().focus;
    div()
        .id("overlay-trigger")
        .track_focus(&demo.focus)
        .tab_stop(true)
        .rounded_full()
        .focus_visible(move |style| style.border_1().border_color(rgb(focus_color)))
        .on_key_down(cx.listener(move |demo, event: &KeyDownEvent, _, cx| {
            if !event.is_held && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                activate(demo, cx);
                cx.stop_propagation();
            }
        }))
        .child(GlassButton::new("overlay-button", label).on_click(cx.listener(move |demo, _, _, cx| activate(demo, cx))))
}

fn dialog(demo: &Demo, cx: &Context<Demo>) -> impl IntoElement {
    let show = trigger(
        demo,
        "Open dialog",
        |demo, cx| {
            demo.overlays.dialog_open = true;
            demo.overlays.message = None;
            preview_status(true, "Publish draft dialog open. Choose Cancel or Publish, or press Escape.");
            cx.notify();
        },
        cx,
    );

    // docs:start dialog
    let publish = cx.listener(|demo, _: &(), _, cx| demo.overlays.announce("Draft published.", cx));
    let dismiss = cx.listener(|demo, _: &(), window, cx| {
        demo.overlays.dialog_open = false;
        window.focus(&demo.focus, cx);
        if demo.overlays.message.is_none() {
            demo.overlays.announce("Dialog dismissed.", cx);
        } else {
            cx.notify();
        }
    });
    let dialog = GlassDialog::new("publish-dialog")
        .alert()
        .open(demo.overlays.dialog_open)
        .title("Publish this draft?")
        .description("Anyone with the link will be able to read it.")
        .action(DialogAction::new("Cancel"))
        .action(DialogAction::new("Publish").solid().on_click(move |window, cx| publish(&(), window, cx)))
        .on_dismiss(move |window, cx| dismiss(&(), window, cx));
    // docs:end dialog

    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(14.))
        .child(show)
        .when_some(demo.overlays.message, |root, text| root.child(feedback_pill(cx).child(text)))
        .child(dialog)
}

fn toaster(demo: &Demo, window: &Window, cx: &Context<Demo>) -> impl IntoElement {
    let offset = (f32::from(window.viewport_size().width) - vetro::core::popup::toast::WIDTH).clamp(0., 12.);
    // docs:start toast
    let show = trigger(
        demo,
        "Show toast",
        |demo, cx| {
            demo.overlays.announce("Draft saved notification shown.", cx);
            toast(
                cx,
                Toast::new("Draft saved")
                    .description("Changes synced.")
                    .success()
                    .duration(Duration::from_secs(8))
                    .action("Undo", |_, _| preview_status(true, "Save undone.")),
            );
        },
        cx,
    );
    let notifications = GlassToaster::new().offset(offset);
    // docs:end toast

    div().flex().items_center().justify_center().child(show).child(notifications)
}
