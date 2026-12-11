//! GlassCheckbox: a glass cap over a recessed box. The box fills with colour and the check
//! draws itself in beneath the glass, which bends it; a press swells the cap.

use std::rc::Rc;

use gpui::{
    App, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, PathBuilder, PathStyle, RenderOnce, SharedString, StrokeOptions,
    Window, canvas, div, point, prelude::*, px,
};
use vetro_core::{CheckMotion, Rgb, checkbox, control_tokens};

use crate::knob::{FrameClock, hsla, paint_knob};
use crate::layer::GlassPage;
use crate::switch::ControlSize;

type ChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// A rounded box or a circle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum CheckShape {
    #[default]
    Rounded,
    Circle,
}

/// What a checkbox keeps across frames.
pub struct CheckState {
    pub motion: CheckMotion,
    pub on: bool,
    given: bool,
    clock: FrameClock,
    focus: FocusHandle,
    /// The box's top left corner in the window, as last painted.
    origin: (f32, f32),
    pub reduced: bool,
}

#[derive(IntoElement)]
pub struct GlassCheckbox {
    id: ElementId,
    checked: bool,
    size: ControlSize,
    shape: CheckShape,
    color: Option<Rgb>,
    label: Option<SharedString>,
    description: Option<SharedString>,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl GlassCheckbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            size: ControlSize::default(),
            shape: CheckShape::default(),
            color: None,
            label: None,
            description: None,
            disabled: false,
            on_change: None,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn shape(mut self, shape: CheckShape) -> Self {
        self.shape = shape;
        self
    }

    /// The box's colour while checked (the kit's blue by default).
    pub fn color(mut self, color: Rgb) -> Self {
        self.color = Some(color);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

fn toggle(state: &gpui::Entity<CheckState>, handler: &Option<ChangeHandler>, window: &mut Window, cx: &mut App) {
    let next = state.update(cx, |s, _| {
        s.on = !s.on;
        s.on
    });
    if let Some(handler) = handler {
        handler(next, window, cx);
    }
    window.refresh();
}

/// The check, drawn in up to `progress` of its length, on a box of `size` px at `origin`.
fn paint_mark(origin: gpui::Point<gpui::Pixels>, size: f32, progress: f32, window: &mut Window) {
    if progress <= 0.02 {
        return;
    }
    let at = |(x, y): (f32, f32)| (f32::from(origin.x) + size / 2. + x * size, f32::from(origin.y) + size / 2. + y * size);
    let [a, b, c] = checkbox::MARK.map(at);
    let len = |p: (f32, f32), q: (f32, f32)| ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt();
    let (l1, l2) = (len(a, b), len(b, c));
    let mut drawn = (l1 + l2) * progress.min(1.);
    let mut path = PathBuilder::stroke(px(size * checkbox::MARK_WIDTH)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: size * checkbox::MARK_WIDTH,
        line_cap: gpui::LineCap::Round,
        line_join: gpui::LineJoin::Round,
        ..Default::default()
    }));
    path.move_to(point(px(a.0), px(a.1)));
    for (from, to, l) in [(a, b, l1), (b, c, l2)] {
        if drawn <= 0. {
            break;
        }
        let t = (drawn / l).min(1.);
        path.line_to(point(px(from.0 + (to.0 - from.0) * t), px(from.1 + (to.1 - from.1) * t)));
        drawn -= l;
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, hsla(Rgb::WHITE, progress.min(1.)));
    }
}

impl RenderOnce for GlassCheckbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let checked = self.checked;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| CheckState {
            motion: CheckMotion::at(checked),
            on: checked,
            given: checked,
            clock: FrameClock::default(),
            focus: cx.focus_handle(),
            origin: (0., 0.),
            reduced: false,
        });
        let focus = state.update(cx, |s, _| {
            if s.given != checked {
                s.given = checked;
                s.on = checked;
            }
            s.focus.clone()
        });
        let tokens = control_tokens(GlassPage::get(cx));
        let size = checkbox::SIZES[self.size.index()];
        let unit = size / checkbox::BOX;
        let radius = match self.shape {
            CheckShape::Rounded => checkbox::RADIUS,
            CheckShape::Circle => checkbox::BOX / 2.,
        };
        let corner = radius * unit;
        let fill = state.read(cx).motion.fill.x.clamp(0., 1.);
        let accent = self.color.unwrap_or(tokens.accent);
        let on_change = self.on_change;
        let disabled = self.disabled;

        let mark = canvas(|_, _, _| (), move |bounds, _, window, _| paint_mark(bounds.origin, size, fill, window)).absolute().size_full();
        let paint_state = state.clone();
        let glass = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let (lens, area, light, moving) = paint_state.update(cx, |s, _| {
                    s.origin =
                        (f32::from(bounds.origin.x) + checkbox::MARGIN.0 * unit, f32::from(bounds.origin.y) + checkbox::MARGIN.1 * unit);
                    let dt = s.clock.tick();
                    let moving = s.motion.step(s.on, dt, s.reduced);
                    if !moving {
                        s.clock.stop();
                    }
                    let (mut lens, area) = s.motion.lens(size, radius);
                    if disabled {
                        lens.opacity = 0.4;
                    }
                    (lens, area, s.motion.light, moving)
                });
                paint_knob(bounds.origin, &lens, area, &light, window, cx);
                if moving {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .left(px(-checkbox::MARGIN.0 * unit))
        .top(px(-checkbox::MARGIN.1 * unit))
        .w(px((checkbox::BOX + 2. * checkbox::MARGIN.0) * unit))
        .h(px((checkbox::BOX + checkbox::MARGIN.1 + checkbox::MARGIN.2) * unit));

        let (well, well_alpha) = tokens.well;
        let mut control = div()
            .id(self.id.clone())
            .relative()
            .flex_none()
            .size(px(size))
            .rounded(px(corner))
            .child(div().absolute().size_full().rounded(px(corner)).bg(hsla(well, well_alpha)))
            .child(div().absolute().size_full().rounded(px(corner)).bg(hsla(accent, fill)))
            .child(mark)
            .child(glass);
        if disabled {
            control = control.opacity(0.4).cursor_not_allowed();
        } else {
            let (down, up, out, key_state) = (state.clone(), state.clone(), state.clone(), state.clone());
            let click_change = on_change.clone();
            let key_change = on_change.clone();
            let click_state = state.clone();
            control = control
                .cursor_pointer()
                .track_focus(&focus)
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    down.update(cx, |s, _| {
                        s.motion.pressed = true;
                        let half = size / 2.;
                        s.motion
                            .light
                            .press((f32::from(event.position.x) - s.origin.0 - half, f32::from(event.position.y) - s.origin.1 - half));
                    });
                    let handle = down.read(cx).focus.clone();
                    window.focus(&handle, cx);
                    window.refresh();
                })
                .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                    up.update(cx, |s, _| {
                        s.motion.pressed = false;
                        s.motion.light.release();
                    });
                    window.refresh();
                })
                .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                    out.update(cx, |s, _| {
                        s.motion.pressed = false;
                        s.motion.light.release();
                    });
                    window.refresh();
                })
                .on_click(move |_, window, cx| toggle(&click_state, &click_change, window, cx))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "space" {
                        toggle(&key_state, &key_change, window, cx);
                        cx.stop_propagation();
                    }
                });
        }

        let Some(label) = self.label else {
            return div().flex().child(control);
        };
        let label_state = state.clone();
        let mut text =
            div().id(SharedString::from(format!("{:?}-label", self.id))).flex().flex_col().justify_center().min_h(px(size)).child(
                div()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(hsla(tokens.text, 1.))
                    .child(label),
            );
        if let Some(description) = self.description {
            text = text.child(div().text_size(px(12.)).text_color(hsla(tokens.text_muted, 1.)).child(description));
        }
        if !disabled {
            text = text.cursor_pointer().on_click(move |_, window, cx| toggle(&label_state, &on_change, window, cx));
        }
        div().flex().items_start().gap(px(12.)).child(control).child(text)
    }
}
