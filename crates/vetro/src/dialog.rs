//! GlassDialog: a pane of glass that rises over the whole window. The window dims and waits
//! behind it; the pane comes up in the middle, a little past its size, then settles, in the
//! frosted glass of every surface, and bends what it covers. Closing lets it sink back, faster
//! than it came. Laid out as Apple's alerts: the title and the message lead, the buttons are
//! capsules, side by side and of one width (stacked when there are three, the main one on top).

use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, ElementId, IntoElement, KeyDownEvent, RenderOnce, SharedString, Window, canvas, deferred, div, point,
    prelude::*, px,
};
use vetro_core::{DialogMotion, Motion, Rgb, dark_tone, popup::dialog, surface_style};

use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassPage, paint_glass};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// How an answer looks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ActionKind {
    /// A soft button in the pane's own tone (Cancel, and most answers).
    #[default]
    Quiet,
    /// The main action, in Apple's blue.
    Solid,
    /// An answer that destroys what the user did not set out to destroy, in red words.
    Destructive,
}

/// One answer of a dialog. Choosing it closes the dialog (through `on_dismiss`) after `on_click`.
pub struct DialogAction {
    label: SharedString,
    kind: ActionKind,
    on_click: Option<Handler>,
}

impl DialogAction {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), kind: ActionKind::Quiet, on_click: None }
    }

    pub fn solid(mut self) -> Self {
        self.kind = ActionKind::Solid;
        self
    }

    pub fn destructive(mut self) -> Self {
        self.kind = ActionKind::Destructive;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// What a dialog keeps across frames.
pub struct DialogState {
    pub motion: DialogMotion,
    clock: FrameClock,
    focus: gpui::FocusHandle,
    /// Just opened: the pane takes the focus (Escape) on its next paint.
    focus_pending: bool,
    pub reduced: bool,
}

#[derive(IntoElement)]
pub struct GlassDialog {
    id: ElementId,
    open: bool,
    alert: bool,
    title: Option<SharedString>,
    description: Option<SharedString>,
    body: Option<AnyElement>,
    actions: Vec<DialogAction>,
    dim: f32,
    on_dismiss: Option<Handler>,
}

impl GlassDialog {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            open: false,
            alert: false,
            title: None,
            description: None,
            body: None,
            actions: vec![],
            dim: dialog::DIM,
            on_dismiss: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// An alert: a question that must be answered. A press outside does not close it, and the
    /// pane is narrower.
    pub fn alert(mut self) -> Self {
        self.alert = true;
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Any content between the message and the buttons (a field, a list).
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    pub fn action(mut self, action: DialogAction) -> Self {
        self.actions.push(action);
        self
    }

    /// How dark the window goes behind the pane, 0 to 1 (0.3).
    pub fn dim(mut self, dim: f32) -> Self {
        self.dim = dim.clamp(0., 1.);
        self
    }

    /// Asked to close: Escape, a press outside (not for an alert), or any answer.
    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for GlassDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| DialogState {
            motion: DialogMotion::default(),
            clock: FrameClock::default(),
            focus: cx.focus_handle(),
            focus_pending: false,
            reduced: false,
        });
        let open = self.open;
        let motion = state.update(cx, |s, _| {
            if s.motion.opened != open {
                s.motion.set(open);
                s.clock.stop();
                s.focus_pending = open;
            }
            s.motion
        });
        let focus = state.read(cx).focus.clone();
        if !motion.shown() {
            return div().into_any_element();
        }
        let page = GlassPage::get(cx);
        let style = surface_style(dialog::CORNER);
        let dark = dark_tone(&style, page);
        let width = if self.alert { dialog::ALERT_WIDTH } else { dialog::WIDTH };

        let paint_state = state.clone();
        let glass = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let pending = paint_state.update(cx, |s, _| std::mem::take(&mut s.focus_pending).then(|| s.focus.clone()));
                if let Some(handle) = pending {
                    window.focus(&handle, cx);
                }
                let (scale, moving) = paint_state.update(cx, |s, _| {
                    let dt = s.clock.tick();
                    let moving = s.motion.step(dt, s.reduced);
                    if !moving {
                        s.clock.stop();
                    }
                    (s.motion.scale.x, moving)
                });
                // The pane grows about its middle, so it pictures what is behind it at every size.
                let c = bounds.center();
                let body = gpui::Bounds::centered_at(c, bounds.size.map(|v| v * scale));
                paint_glass(body, &surface_style(dialog::CORNER * scale), GlassPage::get(cx), &Motion::default(), window);
                if moving {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let text = if dark { Rgb::WHITE } else { Rgb::hex(0x171717) };
        let mut pane = div()
            .relative()
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(16.))
            .rounded(px(dialog::CORNER))
            .px(px(22.))
            .pt(px(23.))
            .pb(px(14.))
            .text_size(px(15.))
            .text_color(hsla(text, 1.))
            .shadow(vec![BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.16 * motion.alpha),
                offset: point(px(0.), px(28.)),
                blur_radius: px(35.),
                spread_radius: px(0.),
                inset: false,
            }])
            .occlude()
            .child(glass);
        let mut head = div().relative().flex().flex_col().gap(px(6.)).opacity(motion.alpha);
        if let Some(title) = self.title {
            head = head.child(div().text_size(px(17.)).font_weight(gpui::FontWeight::SEMIBOLD).child(title));
        }
        if let Some(description) = self.description {
            head = head.child(div().opacity(0.75).child(description));
        }
        pane = pane.child(head);
        if let Some(body) = self.body {
            pane = pane.child(div().relative().opacity(motion.alpha).child(body));
        }

        let stacked = self.actions.len() > 2;
        let mut actions: Vec<_> = self.actions.into_iter().enumerate().collect();
        if stacked {
            // Stacked, the main answer goes on top and the first (Cancel) at the bottom.
            actions.reverse();
        }
        let dismiss = self.on_dismiss.clone();
        let mut row = div().relative().flex().gap(px(10.)).mt(px(8.)).opacity(motion.alpha);
        row = if stacked { row.flex_col() } else { row.mx(px(-8.)) };
        for (i, action) in actions {
            let (bg, fg) = match action.kind {
                ActionKind::Quiet => (hsla(text, 0.1), text),
                ActionKind::Solid => (hsla(if dark { Rgb::hex(0x0091ff) } else { Rgb::hex(0x0088ff) }, 1.), Rgb::WHITE),
                ActionKind::Destructive => (hsla(text, 0.1), if dark { Rgb::hex(0xff4245) } else { Rgb::hex(0xff383c) }),
            };
            let (handler, dismiss) = (action.on_click.clone(), dismiss.clone());
            row = row.child(
                div()
                    .id(i)
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .h(px(48.))
                    .px(px(20.))
                    .rounded(px(24.))
                    .bg(bg)
                    .text_color(hsla(fg, 1.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .child(action.label)
                    .on_click(move |_, window, cx| {
                        if let Some(handler) = &handler {
                            handler(window, cx);
                        }
                        if let Some(dismiss) = &dismiss {
                            dismiss(window, cx);
                        }
                    }),
            );
        }
        pane = pane.child(row);

        let (outside, key) = (self.on_dismiss.clone(), self.on_dismiss);
        let alert = self.alert;
        let layer = div()
            .id(self.id)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::hsla(0., 0., 0., self.dim * motion.alpha))
            .track_focus(&focus)
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                if !alert && let Some(dismiss) = &outside {
                    dismiss(window, cx);
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape"
                    && let Some(dismiss) = &key
                {
                    dismiss(window, cx);
                    cx.stop_propagation();
                }
            })
            .child(pane.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation()));
        deferred(
            gpui::anchored()
                .position(point(px(0.), px(0.)))
                .child(div().w(window.viewport_size().width).h(window.viewport_size().height).child(layer)),
        )
        .with_priority(2)
        .into_any_element()
    }
}
