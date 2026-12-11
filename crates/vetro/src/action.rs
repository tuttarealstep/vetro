//! GlassActionButton: a button for one action, whose arrow is a separate drop of glass. Press it
//! and the drop melts into the body and stays merged while the action runs (a spinner turns
//! where the arrow was) and after it succeeds (a check draws itself in and the glass swells
//! once). If the action fails the drop splits off again and the error label takes the label's
//! place until the next press.
//!
//! ```ignore
//! GlassActionButton::new("deploy", "Pubblica")
//!     .pending_label("Pubblico")
//!     .success_label("Pubblicato")
//!     .on_action(|done, _, cx| {
//!         cx.spawn(async move |cx| {
//!             let ok = publish().await;
//!             cx.update(|cx| if ok { done.succeed(cx) } else { done.fail(cx) });
//!         })
//!         .detach();
//!     });
//! ```

use std::rc::Rc;
use web_time::{Duration, Instant};

use gpui::{
    App, Bounds, ElementId, Entity, IntoElement, MouseButton, PathBuilder, PathStyle, Pixels, Refineable, RenderOnce, SharedString,
    StrokeOptions, StyleRefinement, Styled, Window, canvas, div, point, prelude::*, px,
};
use vetro_core::action::{
    ACTION_LARGE, ACTION_MEDIUM, ACTION_SMALL, ActionMetrics, ActionPhase, CHECK, DropletMotion, LabelWidth, MERGED_SHIFT, SPACER, SPIN,
    ease_out, letter_in, spelled, swollen, with_droplet,
};
use vetro_core::{GlassStyle, Material, Motion, Rgb, build_lens, button_style, dark_tone};

use crate::button::ButtonSize;
use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassPage, paint_lens};
use crate::sweep::{SweepFrom, begin_turn, cancel_turn, finish_turn, follow_control};

/// A pulse lasts this long when the drop splits off or melts in (a nod, s).
const NOD: f32 = 0.16;

type ActionHandler = Rc<dyn Fn(ActionHandle, &mut Window, &mut App)>;
/// The blur a letter comes out of (px), and how many copies draw it.
const LETTER_BLUR: f32 = 10.;
const LETTER_GHOSTS: usize = 12;
type TurnHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A label letter by letter, letter `i` `shown(i)` of the way in: out of the dark and out of a
/// blur (GPUI blurs no text: while a letter comes in it is drawn as a ring of faint copies that
/// close in on it, 10 px at first).
pub(crate) fn spell(label: &SharedString, shown: impl Fn(usize) -> f32, ink: Rgb) -> impl Iterator<Item = gpui::Div> {
    let letters: Vec<_> = label.chars().enumerate().map(|(i, c)| (c, shown(i))).collect();
    letters.into_iter().map(move |(c, t)| {
        let glyph = SharedString::from(c.to_string());
        let color = hsla(Rgb::BLACK.mix(ink, t), 1.);
        let spread = LETTER_BLUR * (1. - t);
        let ghost = glyph.clone();
        let ghosts = (spread > 0.3).then(|| {
            (0..LETTER_GHOSTS).map(move |k| {
                // A golden-angle spiral, as the kit's own blurs read.
                let a = k as f32 * 2.39996;
                let r = spread * ((k as f32 + 0.5) / LETTER_GHOSTS as f32).sqrt();
                div().absolute().left(px(r * a.cos())).top(px(r * a.sin())).opacity(1.5 / LETTER_GHOSTS as f32).child(ghost.clone())
            })
        });
        div()
            .relative()
            .opacity(t)
            .text_color(color)
            .children(ghosts.into_iter().flatten())
            .child(div().opacity(if spread > 0.3 { t } else { 1. }).child(glyph))
    })
}

/// What an action button keeps across frames.
pub struct ActionState {
    pub phase: ActionPhase,
    /// The last action failed: the error label shows until the next press.
    pub failed: bool,
    motion: Motion,
    drop: DropletMotion,
    hovered: bool,
    pressed: bool,
    bounds: Option<Bounds<Pixels>>,
    /// Labels and icons change with an entrance only after the first press.
    touched: bool,
    changed: Instant,
    run: u64,
    reset_key: Option<u64>,
    /// Seconds the glass stays swollen (a success) or nods (the drop leaving or arriving).
    pulse: f32,
    nod: f32,
    /// The spacer between the label and the drop: 1 open (apart), 0 closed.
    spacer: f32,
    spin: f32,
    letters: usize,
    label: LabelWidth,
    /// The page turns on a success: where the band comes from, and what turns it.
    sweep: Option<(SweepFrom, TurnHandler)>,
    clock: FrameClock,
    pub reduced: bool,
}

impl Default for ActionState {
    fn default() -> Self {
        Self {
            phase: ActionPhase::Idle,
            failed: false,
            motion: Motion::default(),
            drop: DropletMotion::default(),
            hovered: false,
            pressed: false,
            bounds: None,
            touched: false,
            changed: Instant::now(),
            run: 0,
            reset_key: None,
            pulse: 0.,
            nod: 0.,
            spacer: 1.,
            spin: 0.,
            letters: 0,
            label: LabelWidth::default(),
            sweep: None,
            clock: FrameClock::default(),
            reduced: false,
        }
    }
}

impl ActionState {
    fn enter(&mut self, phase: ActionPhase) {
        let merged_before = self.phase != ActionPhase::Idle;
        self.phase = phase;
        self.changed = Instant::now();
        if merged_before != (phase != ActionPhase::Idle) {
            self.nod = NOD;
        }
    }

    fn elapsed(&self) -> f32 {
        self.changed.elapsed().as_secs_f32()
    }

    /// Advances everything by one frame. Returns `true` while anything still moves.
    fn step(&mut self) -> bool {
        let dt = self.clock.tick();
        self.pulse = (self.pulse - dt).max(0.);
        self.nod = (self.nod - dt).max(0.);
        let (swelling, nodding) = (self.pulse > 0., self.nod > 0.);
        // A success swells the glass as a press does, on top of the hover; a nod as a hover.
        self.motion.pressed = self.pressed || swelling;
        self.motion.hovered = self.hovered || swelling || nodding;
        let a = self.motion.step(dt, self.reduced);
        let apart = self.phase == ActionPhase::Idle && !self.pressed;
        let b = self.drop.step(apart, dt, self.reduced);
        let open = if self.phase == ActionPhase::Idle { 1. } else { 0. };
        let c = (self.spacer - open).abs() > 1e-3;
        let label = self.label.step(dt, self.reduced);
        self.spacer = if self.reduced { open } else { self.spacer + (open - self.spacer).clamp(-dt / SPACER, dt / SPACER) };
        let spinning = self.phase == ActionPhase::Pending && !self.reduced;
        if spinning {
            self.spin = (self.spin + dt / SPIN).fract();
        }
        let entering = self.touched && self.elapsed() < spelled(self.letters).max(CHECK) + 0.05;
        let moving = a || b || c || label || swelling || nodding || spinning || entering;
        if !moving {
            self.clock.stop();
        }
        moving
    }
}

/// Handed to the action: tell the button how it went. A result for a run the button has since
/// been reset from is dropped.
#[derive(Clone)]
pub struct ActionHandle {
    state: Entity<ActionState>,
    run: u64,
}

impl ActionHandle {
    /// The action succeeded: the check draws itself in and the glass swells once.
    pub fn succeed(&self, cx: &mut App) {
        let run = self.run;
        self.state.update(cx, |s, cx| {
            if s.run != run || s.phase != ActionPhase::Pending {
                return;
            }
            s.enter(ActionPhase::Success);
            s.pulse = swollen(s.letters);
            cx.notify();
        });
        // The page turns: struck in, then the band leaves and the page changes under it.
        let turn = self.state.read(cx).sweep.as_ref().map(|(_, change)| change.clone());
        if let Some(change) = turn
            && self.state.read(cx).run == run
        {
            finish_turn(cx, move |window, cx| change(window, cx));
        }
    }

    /// The action failed: the drop splits off again and the error label shows.
    pub fn fail(&self, cx: &mut App) {
        let run = self.run;
        self.state.update(cx, |s, cx| {
            if s.run != run {
                return;
            }
            s.enter(ActionPhase::Idle);
            s.failed = true;
            cx.notify();
        });
        if self.state.read(cx).sweep.is_some() {
            cancel_turn(cx);
        }
    }
}

#[derive(IntoElement)]
pub struct GlassActionButton {
    id: ElementId,
    label: SharedString,
    pending: Option<SharedString>,
    success: Option<SharedString>,
    error: Option<SharedString>,
    size: ButtonSize,
    style: GlassStyle,
    reset_after: Option<Duration>,
    reset_key: Option<u64>,
    disabled: bool,
    refinement: StyleRefinement,
    on_action: Option<ActionHandler>,
    sweep: Option<(SweepFrom, TurnHandler)>,
}

impl GlassActionButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            pending: None,
            success: None,
            error: None,
            size: ButtonSize::default(),
            style: button_style(),
            reset_after: None,
            reset_key: None,
            disabled: false,
            refinement: StyleRefinement::default(),
            on_action: None,
            sweep: None,
        }
    }

    /// The label while the action runs (the label).
    pub fn pending_label(mut self, label: impl Into<SharedString>) -> Self {
        self.pending = Some(label.into());
        self
    }

    /// The label after it succeeds (the label).
    pub fn success_label(mut self, label: impl Into<SharedString>) -> Self {
        self.success = Some(label.into());
        self
    }

    /// The label after a failure, until the next press: what went wrong, and that a press
    /// tries again (the label).
    pub fn error_label(mut self, label: impl Into<SharedString>) -> Self {
        self.error = Some(label.into());
        self
    }

    /// Small, medium or large (extra large is large).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Glass in its own colour.
    pub fn tinted(mut self, color: Rgb) -> Self {
        self.style.material = Material::Tinted(color);
        self
    }

    /// Clear glass: how much tint covers the backdrop, 0 to 1.
    pub fn tint(mut self, tint: f32) -> Self {
        self.style.tint = tint;
        self
    }

    /// After a success, split the drop off again after this long (by default it stays merged).
    pub fn reset_after(mut self, after: Duration) -> Self {
        self.reset_after = Some(after);
        self
    }

    /// Change it to return to idle ("Start over"): the drop springs out and a running action's
    /// result is dropped.
    pub fn reset_key(mut self, key: u64) -> Self {
        self.reset_key = Some(key);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The one action that turns the whole page (Publish, Pay, Sign in): while it runs the page
    /// leans in towards where the band will come from (`SweepFrom::Control`: out of this button,
    /// as a ring), on a success it is struck in, the band crosses the window and `change` turns
    /// the page under it; a failure lets the page go. Needs a [`crate::GlassPageTurn`] in the window.
    pub fn sweep(mut self, from: SweepFrom, change: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.sweep = Some((from, Rc::new(change)));
        self
    }

    /// Runs on press, with the handle to report the result through.
    pub fn on_action(mut self, handler: impl Fn(ActionHandle, &mut Window, &mut App) + 'static) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }
}

impl Styled for GlassActionButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.refinement
    }
}

fn metrics(size: ButtonSize) -> ActionMetrics {
    match size {
        ButtonSize::Small => ACTION_SMALL,
        ButtonSize::Medium => ACTION_MEDIUM,
        ButtonSize::Large | ButtonSize::ExtraLarge => ACTION_LARGE,
    }
}

/// The arrow, the spinner or the check, in a 24-unit box at `origin`, `size` px large.
fn paint_icon(phase: ActionPhase, elapsed: f32, spin: f32, origin: gpui::Point<Pixels>, size: f32, color: Rgb, window: &mut Window) {
    let u = size / 24.;
    let at = |x: f32, y: f32| point(origin.x + px(x * u), origin.y + px(y * u));
    let width = if phase == ActionPhase::Idle { 2. } else { 2.5 } * u;
    let mut path = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: gpui::LineCap::Round,
        line_join: gpui::LineJoin::Round,
        ..Default::default()
    }));
    let mut alpha = 1.;
    match phase {
        ActionPhase::Idle => {
            path.move_to(at(4., 12.));
            path.line_to(at(18., 12.));
            path.move_to(at(11., 5.));
            path.line_to(at(18., 12.));
            path.line_to(at(11., 19.));
        }
        ActionPhase::Pending => {
            // Three quarters and a bit of a circle, turning.
            let start = spin * std::f32::consts::TAU;
            let sweep = 1.8 * std::f32::consts::PI;
            for i in 0..=36 {
                let a = start + sweep * i as f32 / 36.;
                let p = at(12. + 9. * a.cos(), 12. + 9. * a.sin());
                if i == 0 { path.move_to(p) } else { path.line_to(p) }
            }
        }
        ActionPhase::Success => {
            let (a, b, c): ((f32, f32), (f32, f32), (f32, f32)) = ((4.5, 12.75), (10.5, 18.75), (19.5, 5.25));
            let (l1, l2) = ((b.0 - a.0).hypot(b.1 - a.1), (c.0 - b.0).hypot(c.1 - b.1));
            let mut drawn = ease_out(elapsed / CHECK) * (l1 + l2);
            alpha = ease_out(elapsed / 0.15);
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
        window.paint_path(path, hsla(color, alpha));
    }
}

impl RenderOnce for GlassActionButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ActionState::default());
        let page = GlassPage::get(cx);
        let m = metrics(self.size);
        let light_text = dark_tone(&self.style, page);
        let ink = if light_text { Rgb::WHITE } else { Rgb::hex(0x171717) };

        // A new reset key, or a success that has lasted long enough, returns to idle.
        let reset_after = self.reset_after;
        let reset_key = self.reset_key;
        let sweep = self.sweep.clone();
        state.update(cx, |s, _| {
            s.sweep = sweep;
            if reset_key != s.reset_key {
                if s.reset_key.is_some() {
                    s.run += 1;
                    s.failed = false;
                    if s.phase != ActionPhase::Idle {
                        s.enter(ActionPhase::Idle);
                    }
                }
                s.reset_key = reset_key;
            }
            if let Some(after) = reset_after
                && s.phase == ActionPhase::Success
                && s.changed.elapsed() >= after
            {
                s.enter(ActionPhase::Idle);
            }
        });

        let s = state.read(cx);
        let (phase, failed, touched, elapsed, spacer, label_width) = (s.phase, s.failed, s.touched, s.elapsed(), s.spacer, s.label);
        let label = match phase {
            ActionPhase::Pending => self.pending.clone().unwrap_or(self.label.clone()),
            ActionPhase::Success => self.success.clone().unwrap_or(self.label.clone()),
            ActionPhase::Idle if failed => self.error.clone().unwrap_or(self.label.clone()),
            ActionPhase::Idle => self.label.clone(),
        };
        let letters = label.chars().count();
        state.update(cx, |s, _| s.letters = letters);

        // Plain text changes letter by letter: each comes out of the dark.
        let spelled_label = spell(&label, |i| if touched { letter_in(elapsed, i) } else { 1. }, ink);

        let open = ease_out(spacer);
        let style = self.style;
        let glass_state = state.clone();
        let glass = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let viewport = window.viewport_size();
                let size_px = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                if glass_state.read(cx).sweep.is_some() && glass_state.read(cx).phase != ActionPhase::Idle {
                    let b = bounds;
                    follow_control(cx, (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height)));
                }
                let (motion, drop, moving) = glass_state.update(cx, |s, _| {
                    s.bounds = Some(bounds);
                    let moving = s.step();
                    (s.motion.clone(), s.drop, moving)
                });
                let page = GlassPage::get(cx);
                let mut lens = build_lens(&style, size_px, page, (f32::from(viewport.width), f32::from(viewport.height)), &motion);
                with_droplet(&mut lens, size_px, &motion, &drop);
                paint_lens(bounds, &lens, window);
                if moving {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let icon_state = state.clone();
        let icon_size = m.icon;
        let icon = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let s = icon_state.read(cx);
                let (phase, spin, elapsed, touched) = (s.phase, s.spin, s.elapsed(), s.touched);
                // The icon rises in after a change; merged it moves in towards the label.
                let rise = if touched { ease_out(elapsed / 0.25) } else { 1. };
                let shift = MERGED_SHIFT * (1. - ease_out(s.spacer));
                let c = bounds.center();
                let origin = point(c.x - px(icon_size / 2. + shift), c.y - px(icon_size / 2. - 4. * (1. - rise)));
                let color = if rise < 1. { Rgb::BLACK.mix(ink, rise) } else { ink };
                paint_icon(phase, elapsed, spin, origin, icon_size, color, window);
            },
        )
        .absolute()
        .top_0()
        .right_0()
        .w(px(m.height))
        .h(px(m.height));

        let disabled = self.disabled;
        let (down, up, up_out, hover) = (state.clone(), state.clone(), state.clone(), state.clone());
        let (click_state, handler) = (state.clone(), self.on_action.clone());
        let mut button = div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(m.height))
            .pl(px(m.pad_left))
            .pr(px(m.merged))
            .rounded_full()
            .text_size(px(m.text))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(hsla(ink, 1.))
            .when(disabled, |b| b.opacity(0.4))
            .when(!disabled && phase == ActionPhase::Idle, |b| b.cursor_pointer())
            .child(glass)
            .child({
                // The label's box eases to the new label's width; the label itself is laid out
                // at its own width inside it, and measured there.
                let measure = state.clone();
                let probe =
                    canvas(move |bounds, _, cx| measure.update(cx, |s, _| s.label.measure(f32::from(bounds.size.width))), |_, _, _, _| {})
                        .absolute()
                        .size_full();
                let inner = div().relative().flex().flex_none().whitespace_nowrap().child(probe).children(spelled_label);
                let mut outer = div().flex().flex_none().overflow_hidden().child(inner);
                // Its width as last measured: a new label shows in the old box for a frame, then
                // the box eases to it.
                if label_width.known {
                    outer = outer.w(px(label_width.now()));
                }
                outer
            })
            .child(div().flex_none().w(px((m.apart - m.merged) * open)))
            .child(icon)
            .on_hover(move |hovered, window, cx| {
                hover.update(cx, |s, _| s.hovered = *hovered);
                window.refresh();
            });
        if !disabled {
            button = button
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    down.update(cx, |s, _| {
                        let at = s.bounds.map_or((0., 0.), |b| {
                            let c = b.center();
                            (f32::from(event.position.x - c.x), f32::from(event.position.y - c.y))
                        });
                        s.motion.press(at, true);
                        s.pressed = true;
                    });
                    window.refresh();
                })
                .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                    up.update(cx, |s, _| s.pressed = false);
                    window.refresh();
                })
                .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                    up_out.update(cx, |s, _| s.pressed = false);
                    window.refresh();
                })
                .on_click(move |_, window, cx| {
                    let run = click_state.update(cx, |s, _| {
                        if s.phase != ActionPhase::Idle {
                            return None;
                        }
                        s.run += 1;
                        s.touched = true;
                        s.failed = false;
                        s.enter(ActionPhase::Pending);
                        Some(s.run)
                    });
                    // A page that will turn leans in while the action runs.
                    let turn = click_state.read(cx).sweep.as_ref().map(|(from, _)| *from);
                    if let (Some(_), Some(from)) = (run, turn) {
                        let control = click_state.read(cx).bounds.map_or((0., 0., 0., 0.), |b| {
                            (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height))
                        });
                        begin_turn(cx, from, control);
                    }
                    if let (Some(run), Some(handler)) = (run, handler.as_ref()) {
                        handler(ActionHandle { state: click_state.clone(), run }, window, cx);
                    }
                    window.refresh();
                });
        }
        button.style().refine(&self.refinement);
        button
    }
}
