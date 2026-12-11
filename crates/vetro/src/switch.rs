//! GlassSwitch: a track with a frosted knob that swells into a clear lens while it crosses
//! the track or is held. A tap toggles it, a drag moves it, a flick throws it.

use std::collections::VecDeque;
use std::rc::Rc;
use web_time::Instant;

use gpui::{
    App, DispatchPhase, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, RenderOnce,
    SharedString, Window, canvas, div, prelude::*, px,
};
use vetro_core::{Rgb, SwitchMotion, control_tokens, switch, switch_release};

use crate::knob::{FrameClock, hsla, paint_knob};
use crate::layer::GlassPage;

/// The kit's sizes: a track 22, 28 or 36 px tall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ControlSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl ControlSize {
    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

type ChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

struct Drag {
    start_x: f32,
    start_pos: f32,
    moved: bool,
    /// Where the pointer has been lately (px from the switch's left edge, and when).
    trail: VecDeque<(f32, Instant)>,
}

/// What a switch keeps across frames.
pub struct SwitchState {
    pub motion: SwitchMotion,
    /// What it shows: follows `checked` when that changes, and its own toggles in between.
    pub on: bool,
    given: bool,
    clock: FrameClock,
    drag: Option<Drag>,
    /// The switch's top left corner in the window, as last painted.
    left: f32,
    top: f32,
    focus: FocusHandle,
    /// Under reduced motion every spring jumps to where it is going.
    pub reduced: bool,
}

#[derive(IntoElement)]
pub struct GlassSwitch {
    id: ElementId,
    checked: bool,
    size: ControlSize,
    color: Option<Rgb>,
    label: Option<SharedString>,
    description: Option<SharedString>,
    label_left: bool,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl GlassSwitch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            size: ControlSize::default(),
            color: None,
            label: None,
            description: None,
            label_left: false,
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

    /// The track's colour while on (the kit's blue by default).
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

    /// The label on the left of the switch.
    pub fn label_left(mut self) -> Self {
        self.label_left = true;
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

fn set(state: &gpui::Entity<SwitchState>, next: bool, handler: &Option<ChangeHandler>, window: &mut Window, cx: &mut App) {
    let changed = state.update(cx, |s, _| std::mem::replace(&mut s.on, next) != next);
    if changed && let Some(handler) = handler {
        handler(next, window, cx);
    }
    window.refresh();
}

impl RenderOnce for GlassSwitch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let checked = self.checked;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| SwitchState {
            motion: SwitchMotion::at(checked),
            on: checked,
            given: checked,
            clock: FrameClock::default(),
            drag: None,
            left: 0.,
            top: 0.,
            focus: cx.focus_handle(),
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
        let height = switch::HEIGHTS[self.size.index()];
        let unit = height / switch::TRACK.1;
        let width = switch::TRACK.0 * unit;
        let fill = state.read(cx).motion.pos.x.clamp(0., 1.);
        let accent = self.color.unwrap_or(tokens.accent);
        let on_change = self.on_change;
        let disabled = self.disabled;

        let paint_state = state.clone();
        let paint_change = on_change.clone();
        let glass = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let state = paint_state.clone();
                let (lens, area, light, moving, dragging) = state.update(cx, |s, _| {
                    s.left = f32::from(bounds.origin.x) + switch::MARGIN.0 * unit;
                    s.top = f32::from(bounds.origin.y) + switch::MARGIN.1 * unit;
                    let dt = s.clock.tick();
                    let moving = s.motion.step(s.on, dt, s.reduced);
                    if !moving {
                        s.clock.stop();
                    }
                    let (mut lens, area) = s.motion.lens(height);
                    if disabled {
                        lens.opacity = 0.4;
                    }
                    (lens, area, s.motion.light, moving, s.drag.is_some())
                });
                paint_knob(bounds.origin, &lens, area, &light, window, cx);
                if moving {
                    window.request_animation_frame();
                }
                let travel = switch::TRAVEL * unit;
                // A click can press and release before the next paint installs drag listeners.
                let released = state.clone();
                let change = paint_change.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    let next = released.update(cx, |s, _| {
                        let d = s.drag.take()?;
                        s.motion.pressed = false;
                        s.motion.light.release();
                        let x = f32::from(event.position.x) - s.left;
                        let now = Instant::now();
                        let speed = d.trail.front().map_or(0., |&(x0, t0)| {
                            let ms = (now - t0).as_secs_f32() * 1000.;
                            if ms > 0. && ms <= switch::FLICK_WINDOW_MS * 2. { (x - x0) / ms } else { 0. }
                        });
                        let next = switch_release(s.on, d.moved, speed, s.motion.drag);
                        s.motion.drag = None;
                        Some(next)
                    });
                    if let Some(next) = next {
                        set(&released, next, &change, window, cx);
                    }
                });
                if !dragging {
                    return;
                }
                // A held knob follows the pointer anywhere in the window.
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    state.update(cx, |s, _| {
                        let x = f32::from(event.position.x) - s.left;
                        let Some(d) = s.drag.as_mut() else { return };
                        let now = Instant::now();
                        d.trail.push_back((x, now));
                        while d.trail.len() > 2
                            && d.trail.front().is_some_and(|(_, t)| (now - *t).as_secs_f32() * 1000. > switch::FLICK_WINDOW_MS)
                        {
                            d.trail.pop_front();
                        }
                        let dx = x - d.start_x;
                        if !d.moved && dx.abs() < 3. {
                            return;
                        }
                        d.moved = true;
                        s.motion.drag = Some((d.start_pos + dx / travel).clamp(0., 1.));
                    });
                    window.refresh();
                });
            },
        )
        .absolute()
        .left(px(-switch::MARGIN.0 * unit))
        .top(px(-switch::MARGIN.1 * unit))
        .w(px((switch::TRACK.0 + 2. * switch::MARGIN.0) * unit))
        .h(px((switch::TRACK.1 + switch::MARGIN.1 + switch::MARGIN.2) * unit));

        let down = state.clone();
        let key_state = state.clone();
        let key_change = on_change.clone();
        let mut control = div()
            .id(self.id.clone())
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .rounded(px(height / 2.))
            // The accent laid over the track at `fill`, as one colour: two layers would leave a
            // rim of the track around the accent's anti-aliased edge.
            .child(div().absolute().size_full().rounded(px(height / 2.)).bg(hsla(tokens.track.mix(accent, fill), 1.)))
            .child(glass);
        if disabled {
            control = control.opacity(0.4).cursor_not_allowed();
        } else {
            control = control
                .cursor_pointer()
                .track_focus(&focus)
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    down.update(cx, |s, _| {
                        let x = f32::from(event.position.x) - s.left;
                        s.motion.pressed = true;
                        let y = f32::from(event.position.y) - s.top;
                        let knob = s.motion.lens(height).0;
                        s.motion.light.press((x - (knob.x - switch::MARGIN.0) * unit, y - (knob.y - switch::MARGIN.1) * unit));
                        s.drag = Some(Drag {
                            start_x: x,
                            start_pos: if s.on { 1. } else { 0. },
                            moved: false,
                            trail: VecDeque::from([(x, Instant::now())]),
                        });
                    });
                    let handle = down.read(cx).focus.clone();
                    window.focus(&handle, cx);
                    window.refresh();
                })
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    if key == "space" || key == "enter" {
                        let next = !key_state.read(cx).on;
                        set(&key_state, next, &key_change, window, cx);
                        cx.stop_propagation();
                    }
                });
        }

        let Some(label) = self.label else {
            return div().flex().child(control);
        };
        let label_state = state.clone();
        let mut text = div()
            .id(SharedString::from(format!("{:?}-label", self.id)))
            .flex()
            .flex_col()
            .child(div().text_size(px(13.)).font_weight(gpui::FontWeight::MEDIUM).text_color(hsla(tokens.text, 1.)).child(label));
        if let Some(description) = self.description {
            text = text.child(div().text_size(px(12.)).text_color(hsla(tokens.text_muted, 1.)).child(description));
        }
        if !disabled {
            text = text.cursor_pointer().on_click(move |_, window, cx| {
                let next = !label_state.read(cx).on;
                set(&label_state, next, &on_change, window, cx);
            });
        }
        let row = div().flex().items_center().gap(px(12.));
        if self.label_left { row.child(text).child(control) } else { row.child(control).child(text) }
    }
}
