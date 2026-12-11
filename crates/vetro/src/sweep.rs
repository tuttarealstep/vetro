//! The sweep: for the one moment a page is asked for something and becomes another, a wave
//! crosses the window. Along its front the page swells as under a lens, its colours split and it
//! blurs; colour rides the front and is left on the edges of the window, and specks of light are
//! thrown out ahead of it.
//!
//! The wave is Jakub Antalik's Distortion Waves (libraries.dev/waves, MIT), as Liquid Glass UI
//! takes it whole for its Sweep: the timeline is `vetro_core::wave`, the shader `wave.wgsl`.
//!
//! Put [`sweep_layer`] last in the window (so it reads everything), drive it with a [`Sweep`]
//! and change the page when it starts: the wave bends the new page as it crosses it.
//!
//! Or let the kit keep the time: put one [`GlassPageTurn`] near the root of the window, call
//! [`begin_turn`] when the page is asked for something (the page leans in towards where the wave
//! will come from while the work runs), then [`finish_turn`] with what turns the page (it is
//! struck further in, the page changes, the wave leaves and the page is let go as it does), or
//! [`cancel_turn`] if the work failed. `SweepFrom::Control` sends the wave out of the control
//! itself as a ring: the Action Button's `sweep` does all of this.

use web_time::{Duration, Instant};

use gpui::{
    App, Bounds, Global, IntoElement, ParentElement, RenderOnce, Styled, Window, anchored, canvas, deferred, div, fill, point, px, size,
};
use vetro_core::gather::{self, turn_at};
use vetro_core::wave::{self, Front, WaveRect, WaveStyle, WaveType};

use crate::WAVE_SHADER;
use crate::gather::gather_field;

/// Where the wave comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SweepFrom {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
    /// A ring that opens from a point of the window (logical px).
    Point(f32, f32),
    /// A ring out of the control that turns the page ([`begin_turn`] is given its centre).
    Control,
}

/// Liquid Glass UI's SWEEP numbers for the wave.
pub mod numbers {
    /// The screen the wave was tuned on: a point is as many px as this screen is larger.
    pub const PHONE: f32 = 393. * 852.;
    /// a + b × cos(2π(c × t + d)): cyan, blue, indigo, purple, read at seven places.
    pub const PALETTE: [[f32; 3]; 4] = [[0.3868, 0.4775, 0.9051], [0.3987, 0.2431, 0.0931], [0.5, 0.5, 0.5], [0.4333, 0.0268, 0.7671]];
}

/// The kit's palette as the wave's (`paletteOf` of the original, with no colours of one's own).
fn kit_palette() -> wave::Palette {
    let [a, b, c, d] = numbers::PALETTE;
    let at = |t: f32| -> [f32; 3] {
        std::array::from_fn(|i| (a[i] + b[i] * (2. * std::f32::consts::PI * (c[i] * t + d[i])).cos()).clamp(0., 1.) * 255.)
    };
    let blend = |x: [f32; 3], y: [f32; 3], t: f32| std::array::from_fn(|i| x[i] + (y[i] - x[i]) * t);
    wave::Palette {
        colors: (0..7).map(|i| at(i as f32 / 7.)).collect(),
        ahead: blend(at(0.2), [255.; 3], 0.45),
        behind: blend(at(0.7), [0.; 3], 0.3),
    }
}

/// One sweep in time.
#[derive(Clone, Copy, Debug)]
pub struct Sweep {
    pub from: SweepFrom,
    pub started: Instant,
    /// A box of the window (x, y, w, h) a ring comes out from under, which stays in front of it.
    pub keep: Option<(f32, f32, f32, f32)>,
    /// The page has leaned in towards the wave already: it leaves at once, with no gather of its own.
    pub at_once: bool,
}

impl Sweep {
    pub fn start(from: SweepFrom) -> Self {
        Self { from, started: Instant::now(), keep: None, at_once: false }
    }

    fn kind(&self) -> WaveType {
        match self.from {
            SweepFrom::Top | SweepFrom::Bottom => WaveType::Vertical,
            SweepFrom::Left | SweepFrom::Right => WaveType::Horizontal,
            SweepFrom::Point(..) | SweepFrom::Control => WaveType::Center,
        }
    }

    fn style(&self) -> WaveStyle {
        let mut style = WaveStyle::new(self.kind());
        if self.at_once {
            style.anticipation = 0.;
            style.pull = 0.;
            style.inhale = 0.;
            style.gather_glow = 0.;
            style.gather_dots = 0.;
        }
        style.palette = kit_palette();
        style.corner_radius = 0.;
        style
    }

    /// How long the wave lasts, its edges cleared and its last speck gone.
    pub fn run(&self) -> Duration {
        Duration::from_secs_f32(self.style().duration())
    }

    /// How far along the wave is (0 to 1 of its time), or `None` once it is over.
    pub fn progress(&self, now: Instant) -> Option<f32> {
        let k = now.saturating_duration_since(self.started).as_secs_f32() / self.style().duration();
        (k < 1.).then_some(k.max(0.))
    }
}

/// The wave, over the whole of its parent (the window). Request animation frames while it runs.
/// `dark` is kept for the band this replaced: the wave is the same on either page.
pub fn sweep_layer(sweep: Sweep, progress: f32, dark: bool) -> impl IntoElement {
    let _ = dark;
    canvas(|_, _, _| (), move |bounds, _, window, _| paint_wave(&sweep, progress, bounds, window)).absolute().top_0().left_0().size_full()
}

/// The wave at `progress`, over `bounds` (the window).
fn paint_wave(sweep: &Sweep, progress: f32, bounds: Bounds<gpui::Pixels>, window: &mut Window) {
    let scale = window.scale_factor();
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    if w < 2. || h < 2. {
        return;
    }
    let mut style = sweep.style();
    // A point is k px: the wave grows with the window, the hairline and the specks with its root.
    let k = (w * h / numbers::PHONE).sqrt().clamp(0.6, 2.2);
    style.hairline_width /= k.sqrt();
    style.particle_size /= k.sqrt();
    let (vw, vh) = (w / k, h / k);
    // His wave goes up from the bottom or across from the left: from the top or the right it is
    // that one in a mirror.
    let flip_x = sweep.from == SweepFrom::Right;
    let flip_y = sweep.from == SweepFrom::Top;
    let keep = sweep.keep.map(|(x, y, kw, kh)| (x - ox, y - oy, kw, kh));
    let toward = match sweep.from {
        SweepFrom::Point(x, y) => (x - ox, y - oy),
        _ => keep.map_or((w / 2., h / 2.), |(x, y, kw, kh)| (x + kw / 2., y + kh / 2.)),
    };
    let (px_, py_) = (if flip_x { w - toward.0 } else { toward.0 }, if flip_y { h - toward.1 } else { toward.1 });
    let css = match style.kind {
        WaveType::Center => match keep {
            Some((x, y, kw, kh)) if kw > 0. => {
                WaveRect { x: if flip_x { w - x - kw } else { x }, y: if flip_y { h - y - kh } else { y }, w: kw, h: kh }
            }
            _ => WaveRect { x: px_ - 29. * k, y: py_ - 29. * k, w: 58. * k, h: 58. * k },
        },
        WaveType::Horizontal => {
            let long = (h * 0.5).min(240. * k);
            WaveRect { x: -20. * k, y: py_ - long / 2., w: 40. * k, h: long }
        }
        WaveType::Vertical => {
            let long = (w - 48. * k).min(345. * k);
            WaveRect { x: px_ - long / 2., y: h - 20. * k, w: long, h: 40. * k }
        }
    };
    let src = WaveRect { x: css.x / k, y: css.y / k, w: css.w / k, h: css.h / k };
    let front = wave::wave_front(progress, src, vw, vh, &style, None);
    let lumps = wave::rim_lumps(progress * style.duration(), vw, vh, 0., style.rim_pulse);
    let params = wave_params(&front, &style, &lumps, (vw, vh), scale * k, (flip_x, flip_y), keep.map(|r| (r, scale)));
    window.paint_backdrop(bounds, px(0.), &WAVE_SHADER, &params);

    // The specks thrown ahead of the front: white, as large as each one's own size.
    for particle in wave::make_particles(&style) {
        let (x, y, a) = wave::particle_at(&particle, &front, src, &style);
        if a <= 0.002 {
            continue;
        }
        let (x, y) = (if flip_x { vw - x } else { x } * k + ox, if flip_y { vh - y } else { y } * k + oy);
        let d = particle.size * k;
        let dot = Bounds { origin: point(px(x - d / 2.), px(y - d / 2.)), size: size(px(d), px(d)) };
        window.paint_quad(fill(dot, gpui::hsla(0., 0., 1., a.min(1.))).corner_radii(px(d / 2.)));
    }
}

/// The shader's numbers (see `wave.wgsl`).
fn wave_params(
    f: &Front,
    s: &WaveStyle,
    lumps: &[[f32; 3]; wave::LUMPS],
    size: (f32, f32),
    px_per_pt: f32,
    flip: (bool, bool),
    keep: Option<((f32, f32, f32, f32), f32)>,
) -> Vec<f32> {
    let b = |v: bool| if v { 1. } else { 0. };
    let mut p = vec![
        f.ox,
        f.oy,
        f.spine,
        f.radius,
        f.squash,
        f.time,
        f.energy,
        f.swell,
        f.gravity,
        f.glow,
        f.clear_radius,
        f.rim,
        f.tilt,
        b(f.ring),
        f.hold,
        f.hair_clear_radius,
        size.0,
        size.1,
        px_per_pt,
        b(f.energy > 0. || f.gravity > 0.),
        s.amplitude,
        s.lens_width,
        s.aberration,
        if f.energy > 0. { s.blur.max(7.) } else { 0. },
        s.blur_ahead,
        s.blur_behind,
        7.,
        s.palette.colors.len().min(9) as f32,
        s.lead,
        s.tail,
        s.strength,
        s.rim_width,
        s.rim_softness,
        s.corner_radius,
        s.rim_unevenness,
        s.rim_pulse,
        s.hairline_width,
        s.hairline_opacity,
        s.hairline_white,
        b(flip.0),
    ];
    let ahead = wave::oklab(s.palette.ahead);
    p.extend_from_slice(&[ahead[0], ahead[1], ahead[2], b(flip.1)]);
    let behind = wave::oklab(s.palette.behind);
    p.extend_from_slice(&[behind[0], behind[1], behind[2], 1.]);
    p.extend_from_slice(&keep.map_or([0.; 8], |((x, y, w, h), scale)| {
        [(x + w / 2.) * scale, (y + h / 2.) * scale, w / 2. * scale, h / 2. * scale, h.min(w) / 2. * scale, 0., 0., 0.]
    }));
    for i in 0..9 {
        let c = s.palette.colors.get(i).map_or([0.; 3], |&c| wave::oklab(c));
        p.extend_from_slice(&[c[0], c[1], c[2], 0.]);
    }
    for l in lumps {
        p.extend_from_slice(&[l[0], l[1], l[2], 0.]);
    }
    p
}

type Change = Box<dyn FnOnce(&mut Window, &mut App)>;

/// A page turning: leaning in, struck, and turned as the wave leaves.
#[derive(Default)]
pub struct PageTurn {
    turn: Option<Turn>,
}

struct Turn {
    from: SweepFrom,
    /// The control that asked: its centre, and its box (window px), left as it is.
    at: (f32, f32),
    keep: Option<(f32, f32, f32, f32)>,
    began: Instant,
    done: Option<Instant>,
    failed: Option<Instant>,
    change: Option<Change>,
    sweep: Option<Sweep>,
}

impl Global for PageTurn {}

impl PageTurn {
    /// A page is turning.
    pub fn turning(&self) -> bool {
        self.turn.is_some()
    }
}

/// The page is asked for something by the control at `control` (a box of the window: x, y, w,
/// h): it leans in towards where the wave will come from (`from`) while the work runs. The
/// control is left as it is, the page leaning in around it, and stays in front of the wave.
pub fn begin_turn(cx: &mut App, from: SweepFrom, control: (f32, f32, f32, f32)) {
    let at = (control.0 + control.2 / 2., control.1 + control.3 / 2.);
    let keep = (control.2 > 0. && control.3 > 0.).then_some(control);
    let from = if from == SweepFrom::Control && keep.is_none() { SweepFrom::Point(at.0, at.1) } else { from };
    cx.default_global::<PageTurn>().turn =
        Some(Turn { from, at, keep, began: Instant::now(), done: None, failed: None, change: None, sweep: None });
    cx.refresh_windows();
}

/// The control that turns the page is now at `control` (x, y, w, h): it changed size or place
/// (a longer label), and the page keeps leaving it as it is.
pub(crate) fn follow_control(cx: &mut App, control: (f32, f32, f32, f32)) {
    if let Some(t) = cx.default_global::<PageTurn>().turn.as_mut()
        && t.keep.is_some()
    {
        t.keep = Some(control);
    }
}

/// The work is done: the page is struck further in, then it changes (`change`) and the wave
/// leaves over the new page.
pub fn finish_turn(cx: &mut App, change: impl FnOnce(&mut Window, &mut App) + 'static) {
    if let Some(t) = cx.default_global::<PageTurn>().turn.as_mut()
        && t.done.is_none()
        && t.failed.is_none()
    {
        t.done = Some(Instant::now());
        t.change = Some(Box::new(change));
    }
    cx.refresh_windows();
}

/// The work failed: the page is let go, and nothing turns.
pub fn cancel_turn(cx: &mut App) {
    if let Some(t) = cx.default_global::<PageTurn>().turn.as_mut()
        && t.done.is_none()
        && t.failed.is_none()
    {
        t.failed = Some(Instant::now());
    }
    cx.refresh_windows();
}

/// Where a page turns: put it once near the root of the window, last.
#[derive(IntoElement, Default)]
pub struct GlassPageTurn {
    dark: bool,
}

impl GlassPageTurn {
    pub fn new() -> Self {
        Self::default()
    }

    /// Kept for the band this replaced: the wave is the same on a dark page.
    pub fn dark(mut self, dark: bool) -> Self {
        self.dark = dark;
        self
    }
}

impl RenderOnce for GlassPageTurn {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let viewport = window.viewport_size();
        let (w, h) = (f32::from(viewport.width), f32::from(viewport.height));
        let Some(t) = cx.default_global::<PageTurn>().turn.as_mut() else { return div().into_any_element() };
        let now = Instant::now();
        let since = |at: Option<Instant>| at.map(|a| now.duration_since(a).as_secs_f32());
        let span = w.min(h).max(120.);
        let (reach, _, _) = gather::field(span);
        let Some((frame, running)) = turn_at(now.duration_since(t.began).as_secs_f32(), since(t.done), since(t.failed), reach) else {
            cx.default_global::<PageTurn>().turn = None;
            return div().into_any_element();
        };
        let keep = t.keep;
        // Where the page leans in towards: where the wave comes from, in line with the control.
        let lean_at = match t.from {
            SweepFrom::Top => (t.at.0, 0.),
            SweepFrom::Bottom => (t.at.0, h),
            SweepFrom::Left => (0., t.at.1),
            SweepFrom::Right => (w, t.at.1),
            SweepFrom::Point(x, y) => (x, y),
            SweepFrom::Control => t.at,
        };
        let mut wave = None;
        let mut turning = None;
        if running.is_some() {
            if t.sweep.is_none() {
                // The page has leaned in and been struck: the wave leaves at once, and the page
                // under it is the new one.
                t.sweep =
                    Some(Sweep { from: t.from, started: now, keep: if t.from == SweepFrom::Control { keep } else { None }, at_once: true });
                turning = t.change.take();
            }
            wave = t.sweep.and_then(|s| s.progress(now).map(|p| (s, p)));
            if wave.is_none() {
                cx.default_global::<PageTurn>().turn = None;
                return div().into_any_element();
            }
        }
        // The page turns as the wave leaves, once this frame is done.
        if let Some(change) = turning {
            window.defer(cx, change);
        }
        window.request_animation_frame();
        let layer =
            div()
                .w(viewport.width)
                .h(viewport.height)
                .relative()
                .when(frame.gather > 0., |d| d.child(gather_field(lean_at, Some(frame), gather::HAZE, span, keep)))
                .children(wave.map(|(s, p)| {
                    canvas(|_, _, _| (), move |bounds, _, window, _| paint_wave(&s, p, bounds, window)).absolute().size_full()
                }));
        deferred(anchored().position(point(px(0.), px(0.))).child(layer)).with_priority(4).into_any_element()
    }
}

use gpui::prelude::FluentBuilder as _;
