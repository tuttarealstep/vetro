//! GlassBadge: a small drop of tinted glass with its label flowing through it. The words run
//! beneath the glass, so its rim bends them as they pass. Hovered, the flow speeds up.
//!
//! ```ignore
//! div().relative().child(card).child(GlassBadge::new("new", "Nuovo").absolute().top(px(-8.)).right(px(-8.)))
//! ```

use gpui::{
    App, Bounds, ContentMask, ElementId, FontWeight, IntoElement, Refineable, RenderOnce, SharedString, StyleRefinement, Styled, TextAlign,
    TextRun, Window, canvas, div, fill, point, prelude::*, px, size,
};
use vetro_core::Rgb;
use vetro_core::badge::{BadgeMotion, DOT, GAP, HEIGHT, SPEED, TINT, WIDTH, badge_lens};

use crate::GLASS_SHADER;
use crate::knob::{FrameClock, hsla};
use crate::layer::GlassPage;

/// What a badge keeps across frames.
#[derive(Default)]
pub struct BadgeState {
    pub motion: BadgeMotion,
    clock: FrameClock,
    hovered: bool,
}

#[derive(IntoElement)]
pub struct GlassBadge {
    id: ElementId,
    label: SharedString,
    color: Rgb,
    ink: Rgb,
    dot: Option<Rgb>,
    speed: f32,
    tint: f32,
    still: bool,
    style: StyleRefinement,
}

impl GlassBadge {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            color: Rgb::hex(0x3291ff),
            ink: Rgb::WHITE,
            dot: None,
            speed: SPEED,
            tint: TINT,
            still: false,
            style: StyleRefinement::default(),
        }
    }

    /// The badge's own colour (blue).
    pub fn color(mut self, color: Rgb) -> Self {
        self.color = color;
        self
    }

    /// The colour of the label (white).
    pub fn ink(mut self, ink: Rgb) -> Self {
        self.ink = ink;
        self
    }

    /// The colour of the separators (the label's).
    pub fn dot(mut self, dot: Rgb) -> Self {
        self.dot = Some(dot);
        self
    }

    /// Labels per second at rest (0.4).
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// Opacity of the colour over what is behind, 0 to 1 (0.82). At 0.6 or less the rim also
    /// mirrors the page around it, as a clear button does.
    pub fn tint(mut self, tint: f32) -> Self {
        self.tint = tint;
        self
    }

    /// Reduced motion: the label stands still in the middle.
    pub fn still(mut self, still: bool) -> Self {
        self.still = still;
        self
    }
}

impl Styled for GlassBadge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for GlassBadge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| BadgeState::default());
        let (label, ink, dot, speed, still, tint) = (self.label, self.ink, self.dot.unwrap_or(self.ink), self.speed, self.still, self.tint);

        let words = state.clone();
        let flow = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let font_size = px(12.);
                let mut font = window.text_style().font();
                font.weight = FontWeight::SEMIBOLD;
                let run =
                    TextRun { len: label.len(), font, color: hsla(ink, 1.), background_color: None, underline: None, strikethrough: None };
                let line = window.text_system().shape_line(label.clone(), font_size, &[run], None);
                let line_height = px(14.);
                let top = bounds.origin.y + (bounds.size.height - line_height) / 2.;
                if still {
                    let left = bounds.origin.x + (bounds.size.width - line.width) / 2.;
                    line.paint(point(left, top), line_height, TextAlign::Left, None, window, cx).ok();
                    return;
                }
                let motion = words.update(cx, |s, _| {
                    let dt = s.clock.tick();
                    s.motion.step(dt, speed, s.hovered);
                    s.motion
                });
                // Past the round ends the words would show outside the drop.
                let end = h * 0.3;
                let mask = ContentMask {
                    bounds: Bounds {
                        origin: point(bounds.origin.x + px(end), bounds.origin.y),
                        size: size(px(w - 2. * end), bounds.size.height),
                    },
                };
                window.with_content_mask(Some(mask), |window| {
                    for start in motion.starts(f32::from(line.width), w) {
                        let x = bounds.origin.x + px(start);
                        line.paint(point(x, top), line_height, TextAlign::Left, None, window, cx).ok();
                        let square = Bounds {
                            origin: point(x - px(GAP / 2. + DOT / 2.), bounds.origin.y + px(h / 2. - 1.5)),
                            size: size(px(DOT), px(DOT)),
                        };
                        window.paint_quad(fill(square, hsla(dot, 1.)));
                    }
                });
                window.request_animation_frame();
            },
        )
        .size_full();

        let glass = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let viewport = window.viewport_size();
                let viewport = (f32::from(viewport.width), f32::from(viewport.height));
                let badge = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let (lens, (pad_x, pad_top)) = badge_lens(badge, tint, GlassPage::get(cx), viewport);
                let at = Bounds {
                    origin: point(bounds.origin.x - px(pad_x), bounds.origin.y - px(pad_top)),
                    size: size(px(lens.width), px(lens.height)),
                };
                let reach = px(lens.reflection.map_or(0., |h| (h * 0.55).clamp(24., 96.)) + 8.);
                window.paint_backdrop(at, reach, &GLASS_SHADER, &lens.params(window.scale_factor()));
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let mut root = div().id(self.id).relative().flex_none().w(px(WIDTH)).h(px(HEIGHT));
        root.style().refine(&self.style);
        root.on_hover(move |hovered, _, cx| state.update(cx, |s, _| s.hovered = *hovered))
            .child(div().absolute().top_0().left_0().size_full().rounded_full().overflow_hidden().bg(hsla(self.color, tint)).child(flow))
            .child(glass)
    }
}
