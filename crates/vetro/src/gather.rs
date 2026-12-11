//! The page leans in towards a point, lets go, and a ripple runs out of it: what meets a toast as
//! it arrives. The window beneath is read live, so nothing is pictured ahead of time.
//!
//! ```ignore
//! // Once per frame while it runs, over the whole window, after the page:
//! div().absolute().size_full().child(gather_layer(Gather::new(x, y), window))
//! ```

use web_time::Instant;

use gpui::{IntoElement, Styled, Window, canvas};
use vetro_core::gather::{self, FALLOFF, GatherFrame, PULL, SPLIT};

use crate::GATHER_SHADER;

/// One gather: towards which point of the window (px), since when, with how wide a ring of blur.
#[derive(Clone, Copy, Debug)]
pub struct Gather {
    pub x: f32,
    pub y: f32,
    pub started: Instant,
    pub haze: f32,
    pub span: f32,
}

impl Gather {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y, started: Instant::now(), haze: gather::HAZE, span: gather::SPAN }
    }

    /// The wider ring a toast asks for.
    pub fn haze(mut self, haze: f32) -> Self {
        self.haze = haze;
        self
    }

    /// Still running: draw it, and ask for the next frame.
    pub fn running(&self) -> bool {
        self.started.elapsed().as_secs_f32() < gather::IN + gather::RUN
    }
}

/// The field, over the whole of its parent (the window). Requests frames while it runs.
pub fn gather_layer(g: Gather, window: &mut Window) -> impl IntoElement {
    if g.running() {
        window.request_animation_frame();
    }
    let (reach, _, _) = gather::field(g.span);
    let frame = gather::gather_at(g.started.elapsed().as_secs_f32(), 0., reach);
    gather_field((g.x, g.y), frame, g.haze, g.span, None)
}

/// The field at one frame its caller worked out, towards `point` (window px).
/// `keep`: a box of the window (x, y, w, h) left as it is, a pill: what was pressed.
pub(crate) fn gather_field(
    point: (f32, f32),
    frame: Option<GatherFrame>,
    haze: f32,
    span: f32,
    keep: Option<(f32, f32, f32, f32)>,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let Some(f) = frame else { return };
            let (reach, scale, width) = gather::field(span);
            let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let keep = keep.map_or([0.; 8], |(x, y, w, h)| [x + w / 2. - ox, y + h / 2. - oy, w / 2., h / 2., h.min(w) / 2., 0., 0., 0.]);
            let mut params = vec![
                window.scale_factor(),
                point.0 - f32::from(bounds.origin.x),
                point.1 - f32::from(bounds.origin.y),
                span,
                reach,
                scale,
                f.gather,
                f.haze,
                f.front,
                width,
                f.ring,
                SPLIT,
                PULL,
                FALLOFF,
                0.,
                0.,
                haze,
                gather::CREST,
                gather::TROUGH,
                gather::WAKE,
            ];
            params.extend_from_slice(&keep);
            window.paint_backdrop(bounds, gpui::px(0.), &GATHER_SHADER, &params);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
