//! The lens of the controls, painted: what Switch, Checkbox and the slider share.

use web_time::Instant;

use gpui::{App, Bounds, Pixels, Point, Window, px, size};
use vetro_core::{KnobCanvas, KnobLens, KnobLight, Rgb, control_tokens};

use crate::KNOB_SHADER;
use crate::layer::GlassPage;

/// The time between two frames of one control's springs.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameClock {
    last: Option<Instant>,
}

impl FrameClock {
    /// Seconds since the last frame (a 60th on the first), at most a tenth.
    pub fn tick(&mut self) -> f32 {
        let now = Instant::now();
        let dt = self.last.map_or(1. / 60., |last| (now - last).as_secs_f32()).min(0.1);
        self.last = Some(now);
        dt
    }

    /// Nothing moves: the next frame starts afresh.
    pub fn stop(&mut self) {
        self.last = None;
    }
}

/// Paints a control's lens on a canvas whose top left corner is at `origin` (window coordinates).
pub fn paint_knob(origin: Point<Pixels>, lens: &KnobLens, canvas: KnobCanvas, light: &KnobLight, window: &mut Window, cx: &App) {
    let page = GlassPage::get(cx);
    let tokens = control_tokens(page);
    let uniform = light.uniform(lens, canvas.unit, tokens.dark);
    let mut params = lens.params(canvas, window.scale_factor(), page, &tokens, uniform);
    // Faded with its element (a popover's content as it closes).
    params[11 * 4 + 1] *= window.element_opacity().clamp(0., 1.);
    let bounds = Bounds { origin, size: size(px(canvas.width), px(canvas.height)) };
    // The bend reads a little past the canvas at most: its refraction stays inside it.
    window.paint_backdrop(bounds, px(4.), &KNOB_SHADER, &params);
}

/// A colour of the kit as GPUI takes it.
pub(crate) fn hsla(color: Rgb, alpha: f32) -> gpui::Hsla {
    let [r, g, b] = color.0;
    gpui::Rgba { r, g, b, a: alpha }.into()
}
