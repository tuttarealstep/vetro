//! GlassCard: a card made of liquid glass. Your content sits on it; its face frosts and tints
//! what lies behind, so text stays readable, and its rim pulls it towards the centre.

use gpui::{
    AnyElement, App, BoxShadow, Div, IntoElement, ParentElement, RenderOnce, StyleRefinement, Styled, Window, div, hsla, point, px,
};
use vetro_core::{CARD_SHADOW, GlassStyle, Motion, card_style, dark_tone};

use crate::layer::{GlassPage, paint_glass};

#[derive(IntoElement)]
pub struct GlassCard {
    base: Div,
    style: GlassStyle,
    children: Vec<AnyElement>,
}

impl GlassCard {
    pub fn new() -> Self {
        Self { base: div(), style: card_style(), children: Vec::new() }
    }

    /// How much tint covers the backdrop, 0 to 1 (0.85 light, 0.62 dark).
    pub fn tint(mut self, tint: f32) -> Self {
        self.style.tint = tint;
        self.style.optics.dark.tint = Some(tint);
        self
    }

    /// How much the backdrop is frosted, in px (3). `0` shows it sharp.
    pub fn blur(mut self, blur: f32) -> Self {
        self.style.blur = blur;
        self
    }

    /// Corner radius in px (28).
    pub fn corner(mut self, radius: f32) -> Self {
        self.style.corner = Some(radius);
        self
    }

    /// Any change to the glass's own look.
    pub fn glass(mut self, f: impl FnOnce(&mut GlassStyle)) -> Self {
        f(&mut self.style);
        self
    }
}

impl Default for GlassCard {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for GlassCard {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for GlassCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GlassCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let page = GlassPage::get(cx);
        let dark = dark_tone(&self.style, page);
        let radius = self.style.corner.unwrap_or(28.);
        let style = self.style;
        let shadows = CARD_SHADOW
            .iter()
            .map(|&(y, blur, alpha)| BoxShadow {
                color: hsla(0., 0., 0., alpha),
                offset: point(px(0.), px(y)),
                // CSS blurs over twice the deviation that GPUI's radius stands for.
                blur_radius: px(blur / 2.),
                spread_radius: px(0.),
                inset: false,
            })
            .collect();
        self.base
            .relative()
            .rounded(px(radius))
            .shadow(shadows)
            .text_color(if dark { gpui::white() } else { gpui::rgb(0x171717).into() })
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| paint_glass(bounds, &style, GlassPage::get(cx), &Motion::default(), window),
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .children(self.children)
    }
}
