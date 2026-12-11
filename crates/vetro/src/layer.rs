//! The glass under a component: measured at paint time from the component's own bounds.

use web_time::Instant;

use std::collections::HashMap;

use gpui::{
    App, Bounds, DispatchPhase, Entity, EntityId, Global, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Styled, Window,
    WindowId, canvas, point, px, size,
};
use vetro_core::lens::Lens;
use vetro_core::pull::Pull;
use vetro_core::{GlassStyle, Motion, Near, Rect, Rgb, build_lens, cohesion};

use crate::GLASS_SHADER;

/// The colour of the page the glass lies on: it decides light or dark glass, and fills what
/// the window left transparent. White unless an app sets it.
#[derive(Clone, Copy, Debug)]
pub struct GlassPage(pub Rgb);

impl Global for GlassPage {}

impl GlassPage {
    pub fn get(cx: &App) -> Rgb {
        cx.try_global::<GlassPage>().map_or(Rgb::WHITE, |page| page.0)
    }
}

/// The motion of one glass across frames (press, hover, the light of a press).
#[derive(Default)]
pub struct GlassMotion {
    pub motion: Motion,
    /// The body's bounds as last painted: a press is measured from its centre.
    pub bounds: Option<Bounds<Pixels>>,
    last: Option<Instant>,
    /// A held pointer pulls it after itself (buttons), and where the pull has it.
    pub pullable: bool,
    pub pull: Pull,
    /// The pull the component was laid out with (px): the bounds are moved by it.
    pub laid: (f32, f32),
    /// Under reduced motion every spring jumps to where it is going.
    pub reduced: bool,
}

impl GlassMotion {
    /// Advances the springs to now. Returns `true` while anything still moves.
    fn advance(&mut self) -> bool {
        let now = Instant::now();
        let dt = self.last.map_or(1. / 60., |last| (now - last).as_secs_f32()).min(0.1);
        self.last = Some(now);
        let mut moving = self.motion.step(dt, self.reduced);
        if self.pullable
            && let Some(b) = self.bounds
        {
            moving |= self.pull.step(f32::from(b.size.width), f32::from(b.size.height), dt, self.reduced);
        }
        if !moving {
            self.last = None;
        }
        moving
    }

    /// A press at a point of the window.
    pub fn press_at(&mut self, position: gpui::Point<Pixels>, button: bool) {
        let at = self.bounds.map_or((0., 0.), |b| {
            let c = b.center();
            (f32::from(position.x - c.x), f32::from(position.y - c.y))
        });
        self.motion.press(at, button);
        if self.pullable && button {
            let at = self.off_rest(position);
            self.pull.hold = Some((at, at));
        }
    }

    /// A point of the window from the centre of the glass at rest, without the pull.
    fn off_rest(&self, position: gpui::Point<Pixels>) -> (f32, f32) {
        self.bounds.map_or((0., 0.), |b| {
            let c = b.center();
            (f32::from(position.x - c.x) + self.laid.0, f32::from(position.y - c.y) + self.laid.1)
        })
    }

    /// The offset to lay the component out with: where the pull has it now. A component placed
    /// by its own offsets keeps its content still (`moves` false) and only the glass is pulled.
    pub fn offset(&mut self, moves: bool) -> (f32, f32) {
        self.laid = if moves && self.pullable && self.pull.on() { (self.pull.x.x, self.pull.y.x) } else { (0., 0.) };
        self.laid
    }
}

/// Where every button's glass lies in each window this frame, so that close ones melt
/// (COHESION). Filled while the frame is laid out (prepaint), read while it is painted: in one
/// frame every prepaint comes before every paint.
#[derive(Default)]
struct Cohesion {
    windows: HashMap<WindowId, Frame>,
}

#[derive(Default)]
struct Frame {
    glass: Vec<(EntityId, Rect)>,
    /// A paint has happened since the last prepaint: the next prepaint begins a new frame.
    painted: bool,
}

impl Global for Cohesion {}

fn rect_of(b: Bounds<Pixels>) -> Rect {
    Rect { x: f32::from(b.origin.x), y: f32::from(b.origin.y), w: f32::from(b.size.width), h: f32::from(b.size.height) }
}

fn register(id: EntityId, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    let frame = cx.default_global::<Cohesion>().windows.entry(window.window_handle().window_id()).or_default();
    if frame.painted {
        frame.glass.clear();
        frame.painted = false;
    }
    frame.glass.retain(|(other, _)| *other != id);
    frame.glass.push((id, rect_of(bounds)));
}

fn neighbours(id: EntityId, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) -> Vec<Near> {
    let Some(frame) = cx.default_global::<Cohesion>().windows.get_mut(&window.window_handle().window_id()) else { return vec![] };
    frame.painted = true;
    let others: Vec<Rect> = frame.glass.iter().filter(|(other, _)| *other != id).map(|(_, r)| *r).collect();
    cohesion::nears(rect_of(bounds), &others)
}

/// Paints the glass for a body at `body` (window coordinates): the shader draws on a canvas
/// larger than the body, so the shadow and the swell fit.
pub fn paint_glass(body: Bounds<Pixels>, style: &GlassStyle, page: Rgb, motion: &Motion, window: &mut Window) {
    paint_melted(body, style, page, motion, vec![], window);
}

/// [`paint_glass`], melted into the neighbours `nears` (COHESION).
pub fn paint_melted(body: Bounds<Pixels>, style: &GlassStyle, page: Rgb, motion: &Motion, nears: Vec<Near>, window: &mut Window) {
    let viewport = window.viewport_size();
    let size_px = (f32::from(body.size.width), f32::from(body.size.height));
    if size_px.0 < 2. || size_px.1 < 2. {
        return;
    }
    let mut lens = build_lens(style, size_px, page, (f32::from(viewport.width), f32::from(viewport.height)), motion);
    lens.nears = nears;
    paint_lens(body, &lens, window);
}

/// Paints a lens built for a body at `body` (window coordinates).
pub fn paint_lens(body: Bounds<Pixels>, lens: &Lens, window: &mut Window) {
    let size_px = (f32::from(body.size.width), f32::from(body.size.height));
    let origin = point(body.origin.x - px(lens.cx - size_px.0 / 2.), body.origin.y - px(lens.cy - size_px.1 / 2.));
    let canvas_bounds = Bounds { origin, size: size(px(lens.width), px(lens.height)) };
    // The rim mirrors what lies up to its reach away; the bend reads a little past the body.
    let reach = px(lens.reflection.map_or(0., |h| (h * 0.55).clamp(24., 96.)) + 8.);
    let mut params = lens.params(window.scale_factor());
    // An element faded out (a popover's content as it closes) takes its glass with it.
    params[vetro_core::FADE] = 1. - window.element_opacity().clamp(0., 1.);
    if params[vetro_core::FADE] >= 1. {
        return;
    }
    window.paint_backdrop(canvas_bounds, reach, &GLASS_SHADER, &params);
}

/// An element that fills its parent (absolutely positioned) and paints glass for it. Put it
/// first among the parent's children, so the content is drawn over the glass. Buttons (glass
/// that swells) melt into the buttons close to them.
pub fn glass_layer(style: GlassStyle, motion: Option<Entity<GlassMotion>>) -> impl IntoElement {
    let melts = style.swell;
    let id = motion.as_ref().map(|m| m.entity_id());
    canvas(
        move |bounds, window, cx| {
            if let (true, Some(id)) = (melts, id) {
                register(id, bounds, window, cx);
            }
        },
        move |bounds, _, window, cx| {
            let page = GlassPage::get(cx);
            let state = motion.as_ref().map(|motion| {
                motion.update(cx, |m, _| {
                    m.bounds = Some(bounds);
                    let moving = m.advance();
                    // The glass is where the pull has it now (the content a frame behind), stretched along it.
                    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                    let (sx, sy) = if m.pullable { m.pull.stretch(w, h) } else { (1., 1.) };
                    let shift = if m.pullable { (m.pull.x.x - m.laid.0, m.pull.y.x - m.laid.1) } else { (0., 0.) };
                    let c = bounds.center();
                    let body = Bounds::centered_at(point(c.x + px(shift.0), c.y + px(shift.1)), size(px(w * sx), px(h * sy)));
                    (m.motion.clone(), moving, body, m.pull.hold.is_some())
                })
            });
            let (now, moving, body, held) = state.unwrap_or((Motion::default(), false, bounds, false));
            let nears = match (melts, id) {
                (true, Some(id)) => neighbours(id, bounds, window, cx),
                _ => vec![],
            };
            paint_melted(body, &style, page, &now, nears, window);
            if held && let Some(motion) = motion.clone() {
                // The pointer that holds it is followed anywhere in the window until it lets go.
                let released = motion.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        motion.update(cx, |m, _| {
                            let at = m.off_rest(event.position);
                            if let Some(hold) = m.pull.hold.as_mut() {
                                hold.1 = at;
                            }
                        });
                        window.refresh();
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                        released.update(cx, |m, _| m.pull.hold = None);
                        window.refresh();
                    }
                });
            }
            if moving {
                window.request_animation_frame();
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
