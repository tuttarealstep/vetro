//! GlassSlider: a track with a white thumb that, held, swells into a clear lens leading the
//! value, stretched by its speed. Click the track to jump, drag the thumb to slide.

use std::rc::Rc;

use gpui::{
    App, DispatchPhase, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, RenderOnce,
    SharedString, Window, canvas, div, prelude::*, px,
};
use vetro_core::{Rgb, SliderMotion, control_tokens, slider, slider_value};

use crate::knob::{FrameClock, hsla, paint_knob};
use crate::layer::GlassPage;

/// The kit's track heights: 8, 12, 18 or 26 px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SliderSize {
    Small,
    #[default]
    Medium,
    Large,
    ExtraLarge,
}

type ChangeHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

struct Drag {
    start_x: f32,
    start: f32,
}

/// What a slider keeps across frames.
pub struct SliderState {
    pub motion: SliderMotion,
    /// The value it shows: follows `value` when that changes, and its own drags in between.
    pub value: f32,
    given: f32,
    clock: FrameClock,
    drag: Option<Drag>,
    /// The track's left edge in the window and its width, as last painted.
    left: f32,
    width: f32,
    /// The track's middle, vertically.
    middle: f32,
    focus: FocusHandle,
    pub reduced: bool,
}

#[derive(IntoElement)]
pub struct GlassSlider {
    id: ElementId,
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    size: SliderSize,
    color: Option<Rgb>,
    label: Option<SharedString>,
    show_value: bool,
    lens_scale: f32,
    on_change: Option<ChangeHandler>,
}

impl GlassSlider {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: 50.,
            min: 0.,
            max: 100.,
            step: 1.,
            size: SliderSize::default(),
            color: None,
            label: None,
            show_value: true,
            lens_scale: 1.,
            on_change: None,
        }
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    pub fn range(mut self, min: f32, max: f32) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    pub fn size(mut self, size: SliderSize) -> Self {
        self.size = size;
        self
    }

    /// The filled part's colour (the kit's blue by default).
    pub fn color(mut self, color: Rgb) -> Self {
        self.color = Some(color);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Show the value at the right of the label (true).
    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }

    /// The size of the lens while the thumb is held: 1 (the default) is the full lens, down to
    /// 0.57, where it is no taller than the thumb at rest, for a tight toolbar or a sidebar. Its
    /// bend, rim and shadow shrink with it.
    pub fn lens_scale(mut self, scale: f32) -> Self {
        self.lens_scale = scale;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

struct Range {
    min: f32,
    max: f32,
    step: f32,
}

impl Range {
    fn fraction(&self, value: f32) -> f32 {
        if self.max > self.min { ((value - self.min) / (self.max - self.min)).clamp(0., 1.) } else { 0. }
    }
}

fn set(state: &gpui::Entity<SliderState>, value: f32, handler: &Option<ChangeHandler>, window: &mut Window, cx: &mut App) {
    let changed = state.update(cx, |s, _| std::mem::replace(&mut s.value, value) != value);
    if changed && let Some(handler) = handler {
        handler(value, window, cx);
    }
    window.refresh();
}

impl RenderOnce for GlassSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let range = Rc::new(Range { min: self.min, max: self.max, step: self.step });
        let given = self.value;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| SliderState {
            motion: SliderMotion::at(range.fraction(given)),
            value: given,
            given,
            clock: FrameClock::default(),
            drag: None,
            left: 0.,
            width: 0.,
            middle: 0.,
            focus: cx.focus_handle(),
            reduced: false,
        });
        let lens_scale = self.lens_scale;
        let (focus, value) = state.update(cx, |s, _| {
            s.motion.set_lens_scale(lens_scale);
            if s.given != given {
                s.given = given;
                s.value = given;
            }
            (s.focus.clone(), s.value)
        });
        let tokens = control_tokens(GlassPage::get(cx));
        let height = slider::HEIGHTS[self.size as usize];
        let unit = height / slider::TRACK;
        let area = slider::REST.1 * unit + 8.;
        let accent = self.color.unwrap_or(tokens.accent);
        let on_change = self.on_change;
        let fill = state.read(cx).motion.value.x.clamp(0., 1.);

        let paint_state = state.clone();
        let paint_range = range.clone();
        let paint_change = on_change.clone();
        // The canvas covers the track and the margins around it; it is laid out as wide as the
        // track (the margins are added at paint time, when the width is known).
        let glass = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let state = paint_state.clone();
                let width = f32::from(bounds.size.width);
                let (lens, area, light, moving, dragging) = state.update(cx, |s, _| {
                    s.left = f32::from(bounds.origin.x);
                    s.width = width;
                    s.middle = f32::from(bounds.origin.y + bounds.size.height / 2.);
                    let dt = s.clock.tick();
                    let fraction = paint_range.fraction(s.value);
                    let moving = s.motion.step(fraction, (width / unit).max(1.), dt, s.reduced);
                    if !moving {
                        s.clock.stop();
                    }
                    let (lens, area) = s.motion.lens(width, height);
                    (lens, area, s.motion.light, moving, s.drag.is_some())
                });
                let origin = gpui::point(
                    bounds.origin.x - px(slider::MARGIN.0 * unit),
                    bounds.origin.y + bounds.size.height / 2. - px(slider::MARGIN.1 * unit),
                );
                paint_knob(origin, &lens, area, &light, window, cx);
                if moving {
                    window.request_animation_frame();
                }
                let released = state.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    let ended = released.update(cx, |s, _| {
                        if s.drag.take().is_none() {
                            return false;
                        }
                        s.motion.pressed = false;
                        s.motion.light.release();
                        true
                    });
                    if ended {
                        window.refresh();
                    }
                });
                if !dragging {
                    return;
                }
                let (range, change) = (paint_range.clone(), paint_change.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let next = state.read(cx).drag.as_ref().map(|d| {
                        let s = state.read(cx);
                        let x = f32::from(event.position.x) - s.left;
                        slider_value(d.start + (x - d.start_x) / s.width.max(1.), range.min, range.max, range.step)
                    });
                    if let Some(next) = next {
                        set(&state, next, &change, window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full();

        let down = state.clone();
        let down_range = range.clone();
        let down_change = on_change.clone();
        let key_state = state.clone();
        let key_range = range.clone();
        let key_change = on_change.clone();
        let radius = height / 2.;
        let track = div()
            .id(self.id.clone())
            .relative()
            .flex_1()
            .h(px(area))
            .cursor_grab()
            .track_focus(&focus)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px((area - height) / 2.))
                    .h(px(height))
                    .rounded(px(radius))
                    .bg(hsla(tokens.track, 1.))
                    .child(div().h_full().rounded(px(radius)).bg(hsla(accent, 1.)).w(gpui::relative(fill)).min_w(px(height))),
            )
            .child(glass)
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let x = down.update(cx, |s, _| {
                    let x = f32::from(event.position.x) - s.left;
                    let length = (s.width / unit).max(1.);
                    let (lens, gx) = s.motion.thumb(length);
                    s.motion.pressed = true;
                    s.motion.light.press((x - gx * unit, f32::from(event.position.y) - s.middle));
                    let mut start = down_range.fraction(s.value);
                    // The track, not the thumb: jump there, then drag from it.
                    let jump = (x / unit - gx).abs() > lens.hx + 8.;
                    if jump {
                        start = (x / s.width.max(1.)).clamp(0., 1.);
                    }
                    s.drag = Some(Drag { start_x: x, start });
                    jump.then_some(start)
                });
                if let Some(start) = x {
                    set(&down, slider_value(start, down_range.min, down_range.max, down_range.step), &down_change, window, cx);
                }
                let handle = down.read(cx).focus.clone();
                window.focus(&handle, cx);
                window.refresh();
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let step = if key_range.step > 0. { key_range.step } else { (key_range.max - key_range.min) / 100. };
                let delta = match event.keystroke.key.as_str() {
                    "left" | "down" => -step,
                    "right" | "up" => step,
                    "pageup" => (key_range.max - key_range.min) / 10.,
                    "pagedown" => -(key_range.max - key_range.min) / 10.,
                    _ => return,
                };
                let value = key_state.read(cx).value;
                let next = (value + delta).clamp(key_range.min.min(key_range.max), key_range.max.max(key_range.min));
                set(&key_state, next, &key_change, window, cx);
                cx.stop_propagation();
            });

        let mut root = div().flex().flex_col().gap(px(8.)).w_full();
        if self.label.is_some() || self.show_value {
            let mut head =
                div().flex().items_center().justify_between().px(px(4.)).text_size(px(13.)).font_weight(gpui::FontWeight::MEDIUM);
            head = head.child(div().text_color(hsla(tokens.text, 1.)).child(self.label.unwrap_or_default()));
            if self.show_value {
                head = head.child(div().text_color(hsla(tokens.text_muted, 1.)).child(format!("{}", value.round())));
            }
            root = root.child(head);
        }
        root.child(div().flex().items_center().child(track))
    }
}
