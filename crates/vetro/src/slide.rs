//! GlassSlideToConfirm: a track whose thumb you drag to the end to run one deliberate action.
//! At rest the thumb is a white disc with a chevron; held, it turns into clear glass that swells,
//! stretches with its speed and bends the fill it pulls behind it. Let go early and it springs
//! back; reach the end (or flick it past half the way) and the action runs: a spinner turns in
//! the thumb, then on a success the disc takes the fill's colour and a check draws itself in.
//!
//! ```ignore
//! GlassSlideToConfirm::new("send", "Scorri per inviare")
//!     .pending_label("Invio")
//!     .success_label("Inviato")
//!     .on_confirm(|done, _, cx| {
//!         cx.spawn(async move |cx| {
//!             let ok = send().await;
//!             cx.update(|cx| if ok { done.succeed(cx) } else { done.fail(cx) });
//!         })
//!         .detach();
//!     });
//! ```

use std::rc::Rc;
use web_time::{Duration, Instant};

use gpui::{
    App, Bounds, DispatchPhase, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent,
    PathBuilder, PathStyle, Pixels, RenderOnce, SharedString, StrokeOptions, Window, canvas, div, point, prelude::*, px, size,
};
use vetro_core::action::{ActionPhase, CHECK, SPIN, ease_out};
use vetro_core::slide::{
    DRAWN, SLIDE_HUGE, SLIDE_LARGE, SLIDE_MEDIUM, SLIDE_SMALL, SPIN_AT, SlideAim, SlideMetrics, SlideMotion, THRESHOLD, confirms, shimmer,
    thumb_lens,
};
use vetro_core::{Rgb, control_tokens};

use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassPage, paint_lens};

/// The kit's sizes: tracks 40, 48, 56 or 96 px tall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SlideSize {
    Small,
    #[default]
    Medium,
    Large,
    ExtraLarge,
}

impl SlideSize {
    fn metrics(self) -> SlideMetrics {
        match self {
            SlideSize::Small => SLIDE_SMALL,
            SlideSize::Medium => SLIDE_MEDIUM,
            SlideSize::Large => SLIDE_LARGE,
            SlideSize::ExtraLarge => SLIDE_HUGE,
        }
    }
}

/// The kit's fill: `#3291FF`.
const FILL: Rgb = Rgb::hex(0x3291ff);
/// A speed sample older than this no longer counts as a flick (s).
const FLICK_WINDOW: f32 = 0.08;

type ConfirmHandler = Rc<dyn Fn(SlideHandle, &mut Window, &mut App)>;

struct Drag {
    start_x: f32,
    start: f32,
    /// The last pointer sample: when, and the thumb's place then.
    last: (Instant, f32),
    speed: f32,
}

/// What a slide keeps across frames.
pub struct SlideState {
    pub phase: ActionPhase,
    /// The last action failed: the error label shows until the next slide.
    pub failed: bool,
    pub motion: SlideMotion,
    /// Where the thumb is going, in px from its home.
    goal: f32,
    drag: Option<Drag>,
    /// The track as last painted, in the window.
    bounds: Option<Bounds<Pixels>>,
    changed: Instant,
    /// When the slide was first drawn: the shimmer's clock.
    born: Instant,
    run: u64,
    spin: f32,
    clock: FrameClock,
    focus: FocusHandle,
    pub reduced: bool,
}

impl SlideState {
    fn enter(&mut self, phase: ActionPhase) {
        self.phase = phase;
        self.changed = Instant::now();
    }

    fn elapsed(&self) -> f32 {
        self.changed.elapsed().as_secs_f32()
    }
}

/// How far the thumb can travel on a track `width` px wide.
fn travel(width: f32, m: SlideMetrics) -> f32 {
    (width - m.height).max(0.)
}

/// Handed to the action: tell the slide how it went. A result for an older run is dropped.
#[derive(Clone)]
pub struct SlideHandle {
    state: Entity<SlideState>,
    run: u64,
}

impl SlideHandle {
    /// The action succeeded: the thumb takes the fill's colour and shows a check.
    pub fn succeed(&self, cx: &mut App) {
        let run = self.run;
        self.state.update(cx, |s, cx| {
            if s.run != run || s.phase != ActionPhase::Pending {
                return;
            }
            s.enter(ActionPhase::Success);
            cx.notify();
        });
    }

    /// The action failed: the thumb springs back and the error label shows.
    pub fn fail(&self, cx: &mut App) {
        let run = self.run;
        self.state.update(cx, |s, cx| {
            if s.run != run {
                return;
            }
            s.enter(ActionPhase::Idle);
            s.failed = true;
            s.goal = 0.;
            cx.notify();
        });
    }
}

#[derive(IntoElement)]
pub struct GlassSlideToConfirm {
    id: ElementId,
    label: SharedString,
    pending: Option<SharedString>,
    success: Option<SharedString>,
    error: Option<SharedString>,
    threshold: f32,
    reset_after: Option<Duration>,
    size: SlideSize,
    fill: Rgb,
    shimmer: bool,
    disabled: bool,
    on_confirm: Option<ConfirmHandler>,
}

impl GlassSlideToConfirm {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            pending: None,
            success: None,
            error: None,
            threshold: THRESHOLD,
            reset_after: None,
            size: SlideSize::default(),
            fill: FILL,
            shimmer: true,
            disabled: false,
            on_confirm: None,
        }
    }

    /// Written beside the spinner while the action runs.
    pub fn pending_label(mut self, label: impl Into<SharedString>) -> Self {
        self.pending = Some(label.into());
        self
    }

    /// Written beside the check after a success.
    pub fn success_label(mut self, label: impl Into<SharedString>) -> Self {
        self.success = Some(label.into());
        self
    }

    /// Takes the label's place after a failure, until the next slide.
    pub fn error_label(mut self, label: impl Into<SharedString>) -> Self {
        self.error = Some(label.into());
        self
    }

    /// The share of the way past which letting go confirms (0.9).
    pub fn threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold.clamp(0.05, 1.);
        self
    }

    /// After a success, open the track again this much later (by default it stays confirmed).
    pub fn reset_after(mut self, after: Duration) -> Self {
        self.reset_after = Some(after);
        self
    }

    pub fn size(mut self, size: SlideSize) -> Self {
        self.size = size;
        self
    }

    /// The fill the thumb pulls behind it, and the thumb's colour after a success.
    pub fn fill(mut self, color: Rgb) -> Self {
        self.fill = color;
        self
    }

    /// A band of light crosses the label every two seconds while it waits (true).
    pub fn shimmer(mut self, shimmer: bool) -> Self {
        self.shimmer = shimmer;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs once the thumb reaches the end, with the handle to report the result through.
    /// Without it the slide succeeds at once.
    pub fn on_confirm(mut self, handler: impl Fn(SlideHandle, &mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(handler));
        self
    }
}

/// The thumb reached the end: the action runs.
fn confirm(state: &Entity<SlideState>, m: SlideMetrics, handler: &Option<ConfirmHandler>, window: &mut Window, cx: &mut App) {
    let run = state.update(cx, |s, _| {
        if s.phase != ActionPhase::Idle {
            return None;
        }
        s.drag = None;
        s.goal = s.bounds.map_or(s.goal, |b| travel(f32::from(b.size.width), m));
        s.failed = false;
        s.run += 1;
        s.enter(ActionPhase::Pending);
        Some(s.run)
    });
    if let Some(run) = run {
        let handle = SlideHandle { state: state.clone(), run };
        match handler {
            Some(handler) => handler(handle, window, cx),
            None => handle.succeed(cx),
        }
    }
    window.refresh();
}

/// The chevron, the spinner or the check, in a 24-unit box at `origin`, `size` px large.
fn paint_icon(phase: ActionPhase, elapsed: f32, spin: f32, origin: gpui::Point<Pixels>, size: f32, color: Rgb, window: &mut Window) {
    let u = size / 24.;
    let at = |x: f32, y: f32| point(origin.x + px(x * u), origin.y + px(y * u));
    let width = 2.5 * u;
    let mut path = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: gpui::LineCap::Round,
        line_join: gpui::LineJoin::Round,
        ..Default::default()
    }));
    match phase {
        ActionPhase::Idle => {
            path.move_to(at(9., 5.));
            path.line_to(at(16., 12.));
            path.line_to(at(9., 19.));
        }
        ActionPhase::Pending => {
            let start = spin * std::f32::consts::TAU;
            let sweep = 1.8 * std::f32::consts::PI;
            for i in 0..=36 {
                let a = start + sweep * i as f32 / 36.;
                let p = at(12. + 8. * a.cos(), 12. + 8. * a.sin());
                if i == 0 { path.move_to(p) } else { path.line_to(p) }
            }
        }
        ActionPhase::Success => {
            let (a, b, c): ((f32, f32), (f32, f32), (f32, f32)) = ((5., 12.5), (10., 17.5), (19., 6.5));
            let (l1, l2) = ((b.0 - a.0).hypot(b.1 - a.1), (c.0 - b.0).hypot(c.1 - b.1));
            let mut drawn = ease_out(elapsed / CHECK) * (l1 + l2);
            path.move_to(at(a.0, a.1));
            for (from, to, l) in [(a, b, l1), (b, c, l2)] {
                if drawn <= 0. {
                    break;
                }
                let t = (drawn / l).min(1.);
                path.line_to(at(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
                drawn -= l;
            }
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, hsla(color, 1.));
    }
}

impl RenderOnce for GlassSlideToConfirm {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| SlideState {
            phase: ActionPhase::Idle,
            failed: false,
            motion: SlideMotion::default(),
            goal: 0.,
            drag: None,
            bounds: None,
            changed: Instant::now(),
            born: Instant::now(),
            run: 0,
            spin: 0.,
            clock: FrameClock::default(),
            focus: cx.focus_handle(),
            reduced: false,
        });
        let m = self.size.metrics();
        let pad = (m.height - m.thumb) / 2.;
        let tokens = control_tokens(GlassPage::get(cx));
        let fill_color = self.fill;

        // A success that has lasted long enough opens the track again.
        if let Some(after) = self.reset_after {
            state.update(cx, |s, _| {
                if s.phase == ActionPhase::Success && s.changed.elapsed() >= after {
                    s.enter(ActionPhase::Idle);
                    s.goal = 0.;
                }
            });
        }

        let s = state.read(cx);
        let (phase, failed, focus) = (s.phase, s.failed, s.focus.clone());
        let width = s.bounds.map_or(0., |b| f32::from(b.size.width));
        let way = if travel(width, m) > 0. { (s.motion.x.x / travel(width, m)).clamp(0., 1.) } else { 0. };
        let tail = s.motion.tail.x.max(0.);
        let collapse = s.motion.collapse.x.clamp(0., 1.);
        // The track draws into the thumb from its start: this much of it is gone.
        let off = collapse * travel(width, m);
        let shown = (s.motion.x.x / 12.).clamp(0., 1.).max(if phase == ActionPhase::Idle { 0. } else { 1. });
        let status = match phase {
            ActionPhase::Pending => self.pending.clone(),
            ActionPhase::Success => self.success.clone(),
            ActionPhase::Idle => None,
        };
        let label = if failed { self.error.clone().unwrap_or(self.label.clone()) } else { self.label.clone() };
        let label_color = if failed { Rgb::hex(0xdc2626) } else { tokens.text_muted };
        // Only the instruction shimmers: not an error, nor the label of a disabled slide.
        let shimmering = self.shimmer && !failed && !self.disabled && !s.reduced && phase == ActionPhase::Idle && way < 0.6;
        let t = s.born.elapsed().as_secs_f32();
        let letters = label.chars().count().max(1);
        let label_row = div().flex().children(label.chars().enumerate().map(|(i, c)| {
            let lit = if shimmering { shimmer((i as f32 + 0.5) / letters as f32, t) } else { 0. };
            div().text_color(hsla(label_color.mix(tokens.text, lit), 1.)).child(SharedString::from(c.to_string()))
        }));

        // The track: what is left of it after it drew into the thumb.
        let bed = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(off))
            .right_0()
            .rounded_full()
            .bg(hsla(if tokens.dark { Rgb::WHITE } else { Rgb::BLACK }, if tokens.dark { 0.1 } else { 0.06 }));
        // The fill reaches from the track's start to just past its trailing tail.
        let fill = div()
            .absolute()
            .left(px(off))
            .top_0()
            .h_full()
            .w(px((tail.min(s.motion.x.x.max(0.)) + m.height - off).max(m.height)))
            .rounded_full()
            .opacity(shown)
            .bg(hsla(fill_color, 1.));
        // What the action is doing, beside the ring the track drew into.
        let smooth = |t: f32| t * t * (3. - 2. * t);
        let status = div()
            .absolute()
            .top_0()
            .h_full()
            .right(px(width - off + 12.))
            .flex()
            .items_center()
            .opacity(smooth(((collapse - 0.5) / 0.5).clamp(0., 1.)))
            .text_color(hsla(tokens.text, 1.))
            .children(status);

        let glass_state = state.clone();
        let (paint_handler, threshold) = (self.on_confirm.clone(), self.threshold);
        let glass = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let viewport = window.viewport_size();
                let page = GlassPage::get(cx);
                let (lens, x, press, dissolve, phase, elapsed, spin, moving) = glass_state.update(cx, |s, _| {
                    s.bounds = Some(bounds);
                    let dt = s.clock.tick();
                    let width = f32::from(bounds.size.width);
                    let held = s.drag.is_some();
                    let success = s.phase == ActionPhase::Success;
                    let end = travel(width, m);
                    let running = s.phase != ActionPhase::Idle;
                    let aim = SlideAim { goal: s.goal.min(end), end, held, running, success };
                    let mut moving = s.motion.step(aim, dt, s.reduced) || shimmering;
                    if s.phase == ActionPhase::Pending && !s.reduced {
                        s.spin = (s.spin + dt / SPIN).fract();
                        moving = true;
                    }
                    let elapsed = s.elapsed();
                    moving |= success && elapsed < CHECK + 0.05;
                    if !moving {
                        s.clock.stop();
                    }
                    let window_size = (f32::from(viewport.width), f32::from(viewport.height));
                    let (lens, _) = thumb_lens(width, m, &s.motion, Rgb::WHITE, fill_color, page, window_size);
                    let (press, dissolve) = (s.motion.press.x.clamp(0., 1.), s.motion.dissolve.x.clamp(0., 1.));
                    // The spinner once the track is well drawn in, the check once it is all in.
                    let c = s.motion.collapse.x;
                    let icon = match s.phase {
                        ActionPhase::Success if c > DRAWN => ActionPhase::Success,
                        ActionPhase::Idle => ActionPhase::Idle,
                        _ if c > SPIN_AT => ActionPhase::Pending,
                        _ => ActionPhase::Idle,
                    };
                    (lens, s.motion.x.x, press, dissolve, icon, elapsed, s.spin, moving)
                });
                let origin = point(bounds.origin.x + px(pad + x), bounds.origin.y + px(pad));
                let thumb = Bounds { origin, size: size(px(m.thumb), px(m.thumb)) };
                // At rest a white disc; held, it fades under the clear glass.
                let disc = Rgb::WHITE.mix(fill_color, dissolve);
                // The kit's disc shadow: 0 1px 2px black 14%, 0 3px 8px black 12%.
                let rest = 1. - press * (1. - dissolve);
                let shadow = |y: f32, blur: f32, a: f32| gpui::BoxShadow {
                    color: hsla(Rgb::BLACK, a * rest),
                    offset: point(px(0.), px(y)),
                    blur_radius: px(blur),
                    spread_radius: px(0.),
                    inset: false,
                };
                window.paint_drop_shadows(thumb, gpui::Corners::all(px(m.thumb / 2.)), &[shadow(1., 2., 0.14), shadow(3., 8., 0.12)]);
                window.paint_quad(gpui::fill(thumb, hsla(disc, rest)).corner_radii(px(m.thumb / 2.)));
                if press > 0.01 {
                    let mut lens = lens;
                    lens.strength = press;
                    paint_lens(thumb, &lens, window);
                }
                let icon = (m.thumb * 0.45).round();
                let ink = if dissolve > 0.5 { Rgb::WHITE } else { Rgb::hex(0x171717) };
                let c = thumb.center();
                paint_icon(phase, elapsed, spin, point(c.x - px(icon / 2.), c.y - px(icon / 2.)), icon, ink, window);
                if moving {
                    window.request_animation_frame();
                }
                let released = glass_state.clone();
                let up_handler = paint_handler.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    let done = released.update(cx, |s, _| {
                        let d = s.drag.take()?;
                        let room = s.bounds.map_or(0., |b| travel(f32::from(b.size.width), m));
                        let speed = if d.last.0.elapsed().as_secs_f32() > FLICK_WINDOW { 0. } else { d.speed };
                        let way = if room > 0. { s.goal / room } else { 0. };
                        let done = confirms(way, speed, threshold);
                        if !done {
                            s.goal = 0.;
                        }
                        Some(done)
                    });
                    if let Some(done) = done {
                        if done {
                            confirm(&released, m, &up_handler, window, cx);
                        }
                        window.refresh();
                    }
                });
                if glass_state.read(cx).drag.is_none() {
                    return;
                }
                let moved = glass_state.clone();
                let move_handler = paint_handler.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let end = moved.update(cx, |s, _| {
                        let Some(bounds) = s.bounds else { return false };
                        let room = travel(f32::from(bounds.size.width), m);
                        let Some(d) = s.drag.as_mut() else { return false };
                        let x = f32::from(event.position.x - bounds.origin.x);
                        let goal = (d.start + x - d.start_x).clamp(0., room);
                        let now = Instant::now();
                        let dt = (now - d.last.0).as_secs_f32();
                        if dt > 0. {
                            d.speed = (goal - d.last.1) / dt;
                        }
                        d.last = (now, goal);
                        s.goal = goal;
                        room > 0. && goal >= room - 0.5
                    });
                    // Reaching the end confirms while still dragging.
                    if end {
                        confirm(&moved, m, &move_handler, window, cx);
                    }
                    window.refresh();
                });
            },
        )
        .absolute()
        .size_full();

        let disabled = self.disabled;
        let (down, key_state, key_handler) = (state.clone(), state.clone(), self.on_confirm.clone());
        let mut root = div()
            .id(self.id)
            .relative()
            .w_full()
            .h(px(m.height))
            .flex_none()
            .rounded_full()
            .text_size(px(m.text))
            .font_weight(gpui::FontWeight::MEDIUM)
            .whitespace_nowrap()
            .track_focus(&focus)
            .when(disabled, |r| r.opacity(0.4))
            .when(!disabled && phase == ActionPhase::Idle, |r| r.cursor_grab())
            .child(bed)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(m.height))
                    .right(px(pad * 2.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .opacity((1. - way * 1.6).clamp(0., 1.) * if phase == ActionPhase::Idle { 1. } else { 0. })
                    .child(label_row),
            )
            .child(fill)
            .child(status)
            .child(glass);
        if !disabled {
            root = root
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    let grabbed = down.update(cx, |s, _| {
                        let Some(bounds) = s.bounds else { return false };
                        if s.phase != ActionPhase::Idle {
                            return false;
                        }
                        let x = f32::from(event.position.x - bounds.origin.x);
                        let left = pad + s.motion.x.x;
                        // Only the thumb is grabbed, with a little room around it.
                        if x < left - 8. || x > left + m.thumb + 8. {
                            return false;
                        }
                        s.failed = false;
                        s.drag = Some(Drag { start_x: x, start: s.goal.max(0.), last: (Instant::now(), s.goal), speed: 0. });
                        true
                    });
                    if grabbed {
                        let handle = down.read(cx).focus.clone();
                        window.focus(&handle, cx);
                        window.refresh();
                    }
                })
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let s = key_state.read(cx);
                    if s.phase != ActionPhase::Idle {
                        return;
                    }
                    let room = s.bounds.map_or(0., |b| travel(f32::from(b.size.width), m));
                    let goal = match event.keystroke.key.as_str() {
                        "right" | "up" => s.goal + room / 10.,
                        "left" | "down" => s.goal - room / 10.,
                        "home" => 0.,
                        "end" | "enter" | "space" => room,
                        _ => return,
                    }
                    .clamp(0., room);
                    key_state.update(cx, |s, _| {
                        s.goal = goal;
                        s.failed = false;
                    });
                    if room > 0. && goal >= room - 0.5 {
                        confirm(&key_state, m, &key_handler, window, cx);
                    }
                    cx.stop_propagation();
                    window.refresh();
                });
        }
        root
    }
}
