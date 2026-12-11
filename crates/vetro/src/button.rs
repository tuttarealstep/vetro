//! GlassButton: a button made of liquid glass. It swells under the pointer, grows when
//! pressed, and a press lets light in where it lands.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, IntoElement, MouseButton, PathBuilder, PathStyle, RenderOnce, SharedString, StrokeOptions, StyleRefinement,
    Styled, Window, canvas, div, point, prelude::*, px,
};
use vetro_core::{GlassStyle, Material, Rgb, button_style, dark_tone};

use crate::layer::{GlassMotion, GlassPage, glass_layer};

/// Heights and paddings of the kit's sizes: sm, md, lg, xl.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ButtonSize {
    Small,
    #[default]
    Medium,
    Large,
    ExtraLarge,
}

impl ButtonSize {
    pub(crate) fn metrics(self) -> (f32, f32, f32) {
        // height, horizontal padding, text size
        match self {
            ButtonSize::Small => (32., 16., 13.),
            ButtonSize::Medium => (40., 20., 14.),
            ButtonSize::Large => (48., 24., 15.),
            ButtonSize::ExtraLarge => (64., 32., 18.),
        }
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// An icon in place of a label: the button is then a disc. Drawn as strokes, so it needs no
/// glyph from the font.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ButtonIcon {
    /// A chevron pointing up.
    Up,
    /// A chevron pointing down.
    Down,
    /// A cross.
    Close,
}

impl ButtonIcon {
    /// The strokes, in a 24 × 24 box (Lucide's chevron-up, chevron-down and x).
    fn strokes(self) -> &'static [&'static [(f32, f32)]] {
        match self {
            ButtonIcon::Up => &[&[(18., 15.), (12., 9.), (6., 15.)]],
            ButtonIcon::Down => &[&[(6., 9.), (12., 15.), (18., 9.)]],
            ButtonIcon::Close => &[&[(18., 6.), (6., 18.)], &[(6., 6.), (18., 18.)]],
        }
    }
}

/// An icon drawn in `color`, `size` px square, its strokes 2.5 of 24 wide.
pub(crate) fn icon_element(icon: ButtonIcon, color: gpui::Hsla, size: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let u = f32::from(bounds.size.width) / 24.;
            let at = |(x, y): (f32, f32)| point(bounds.origin.x + px(x * u), bounds.origin.y + px(y * u));
            for line in icon.strokes() {
                let mut path = PathBuilder::stroke(px(2.5 * u)).with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: 2.5 * u,
                    line_cap: gpui::LineCap::Round,
                    line_join: gpui::LineJoin::Round,
                    ..Default::default()
                }));
                path.move_to(at(line[0]));
                for &p in &line[1..] {
                    path.line_to(at(p));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(size))
}

#[derive(IntoElement)]
pub struct GlassButton {
    id: ElementId,
    label: SharedString,
    size: ButtonSize,
    style: GlassStyle,
    refinement: StyleRefinement,
    on_click: Option<ClickHandler>,
    pull: bool,
    icon: Option<ButtonIcon>,
    disabled: bool,
}

impl GlassButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            size: ButtonSize::default(),
            style: button_style(),
            refinement: StyleRefinement::default(),
            on_click: None,
            pull: true,
            icon: None,
            disabled: false,
        }
    }

    /// A disc with an icon instead of a label (the label is kept for nothing but its id's sake).
    pub fn icon(mut self, icon: ButtonIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Dimmed, and a press does nothing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Glass in its own colour instead of clear glass.
    pub fn tinted(mut self, color: Rgb) -> Self {
        self.style.material = Material::Tinted(color);
        self
    }

    /// Clear glass: how much tint covers the backdrop (0.6).
    pub fn tint(mut self, tint: f32) -> Self {
        self.style.tint = tint;
        self
    }

    /// Corner radius in px; a pill by default.
    pub fn corner(mut self, radius: f32) -> Self {
        self.style.corner = Some(radius);
        self
    }

    pub fn glass(mut self, f: impl FnOnce(&mut GlassStyle)) -> Self {
        f(&mut self.style);
        self
    }

    /// Hold and drag: the button follows the pointer a little way, stretches along the pull
    /// and swings back when let go (on by default).
    pub fn pull(mut self, pull: bool) -> Self {
        self.pull = pull;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for GlassButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.refinement
    }
}

impl RenderOnce for GlassButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let motion = window.use_keyed_state(self.id.clone(), cx, |_, _| GlassMotion::default());
        let page = GlassPage::get(cx);
        let light_text = dark_tone(&self.style, page);
        let (height, pad, text) = self.size.metrics();
        let radius = self.style.corner.unwrap_or(height / 2.);
        let (down, up, up_out, hover) = (motion.clone(), motion.clone(), motion.clone(), motion.clone());
        // A held pointer pulls it after itself: laid out where the pull has it.
        let inset = &self.refinement.inset;
        let placed = inset.left.is_some() || inset.top.is_some() || inset.right.is_some() || inset.bottom.is_some();
        let (dx, dy) = motion.update(cx, |m, _| {
            m.pullable = self.pull;
            m.offset(!placed)
        });
        let ink = if light_text { gpui::white() } else { gpui::rgb(0x171717).into() };
        let icon = self.icon;
        let mut button = div()
            .id(self.id)
            .relative()
            .when(!placed, |b| b.left(px(dx)).top(px(dy)))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(height))
            .map(|b| if icon.is_some() { b.w(px(height)) } else { b.px(px(pad)) })
            .rounded(px(radius))
            .text_size(px(text))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(ink)
            .when(self.disabled, |b| b.opacity(0.4))
            .when(!self.disabled, |b| b.cursor_pointer())
            .child(glass_layer(self.style, Some(motion)))
            .map(|b| match icon {
                Some(icon) => b.child(icon_element(icon, ink, (height * 0.56).round())),
                None => b.child(self.label),
            })
            .on_hover(move |hovered, window, cx| {
                hover.update(cx, |m, _| m.motion.hover(*hovered));
                window.refresh();
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                down.update(cx, |m, _| m.press_at(event.position, true));
                window.refresh();
            })
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                up.update(cx, |m, _| m.motion.release());
                window.refresh();
            })
            .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                up_out.update(cx, |m, _| m.motion.release());
                window.refresh();
            });
        if let Some(handler) = self.on_click.filter(|_| !self.disabled) {
            button = button.on_click(move |event, window, cx| handler(event, window, cx));
        }
        button.style().refine(&self.refinement);
        button
    }
}
