//! GlassAccordion: a block of glass tiles that lie against each other and part to let one open,
//! for questions and answers (Liquid Glass UI's `variant="tiles"`). Press a question and its tile
//! steps 10 px away from its neighbours, rounds its corners and grows to hold the answer, with a
//! small bounce; press it again and it closes.
//!
//! ```ignore
//! GlassAccordion::new("faq")
//!     .item("Quando inizia il digiuno?", "All'alba, e finisce al tramonto.")
//!     .item("Chi ne è esentato?", "Chi è malato o in viaggio.");
//! ```
//!
//! It wears the glass of everything that opens over the page: put it over something.

use std::rc::Rc;

use gpui::{
    App, BoxShadow, ElementId, IntoElement, PathBuilder, PathStyle, RenderOnce, SharedString, StrokeOptions, StyleRefinement, Styled,
    Window, canvas, div, point, prelude::*, px,
};
use vetro_core::accordion::{BOUNCE, CORNER, FLAT, tile_corners, tile_margins};
use vetro_core::{Motion, Rgb, Spring, build_lens, dark_tone, surface_style};

use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassPage, paint_lens};

type ChangeHandler = Rc<dyn Fn(&[usize], &mut Window, &mut App)>;

/// What an accordion keeps across frames.
#[derive(Default)]
pub struct AccordionState {
    /// Which tiles are open, and how far each is on its way (springs, 0 to 1).
    pub opened: Vec<bool>,
    open: Vec<Spring>,
    /// The answers' own heights.
    heights: Vec<f32>,
    given: Option<Vec<usize>>,
    clock: FrameClock,
    pub reduced: bool,
}

impl AccordionState {
    fn fit(&mut self, n: usize) {
        self.opened.resize(n, false);
        self.open.resize(n, Spring::at(0.));
        self.heights.resize(n, 0.);
    }

    fn open_list(&self) -> Vec<usize> {
        self.opened.iter().enumerate().filter(|(_, o)| **o).map(|(i, _)| i).collect()
    }
}

#[derive(IntoElement)]
pub struct GlassAccordion {
    id: ElementId,
    items: Vec<(SharedString, SharedString)>,
    open: Option<Vec<usize>>,
    multiple: bool,
    bounce: bool,
    width: f32,
    refinement: StyleRefinement,
    on_change: Option<ChangeHandler>,
}

impl GlassAccordion {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: vec![],
            open: None,
            multiple: false,
            bounce: true,
            width: 480.,
            refinement: StyleRefinement::default(),
            on_change: None,
        }
    }

    /// A question and its answer.
    pub fn item(mut self, question: impl Into<SharedString>, answer: impl Into<SharedString>) -> Self {
        self.items.push((question.into(), answer.into()));
        self
    }

    /// The open tiles; the accordion follows them when they change and keeps its own choices between.
    pub fn open(mut self, open: Vec<usize>) -> Self {
        self.open = Some(open);
        self
    }

    /// More than one tile open at a time.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Whether the height goes a little past its size before it settles (true).
    pub fn bounce(mut self, bounce: bool) -> Self {
        self.bounce = bounce;
        self
    }

    /// The block's width in px (480).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&[usize], &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for GlassAccordion {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.refinement
    }
}

/// The chevron at a question's end: down when closed, up when open (`turn` 0 to 1).
fn chevron(color: Rgb, turn: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let u = f32::from(bounds.size.width) / 24.;
            let flip = 1. - 2. * turn.clamp(0., 1.);
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x * u), bounds.origin.y + px((12. + (y - 12.) * flip) * u));
            let mut path = PathBuilder::stroke(px(2. * u)).with_style(PathStyle::Stroke(StrokeOptions {
                line_width: 2. * u,
                line_cap: gpui::LineCap::Round,
                line_join: gpui::LineJoin::Round,
                ..Default::default()
            }));
            path.move_to(at(6., 9.));
            path.line_to(at(12., 15.));
            path.line_to(at(18., 9.));
            if let Ok(path) = path.build() {
                window.paint_path(path, hsla(color, 0.6));
            }
        },
    )
    .flex_none()
    .mt(px(4.))
    .size(px(16.))
}

impl RenderOnce for GlassAccordion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.items.len();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| AccordionState::default());
        let given = self.open.clone();
        state.update(cx, |s, _| {
            s.fit(n);
            if given.is_some() && given != s.given {
                for (i, o) in s.opened.iter_mut().enumerate() {
                    *o = given.as_ref().is_some_and(|g| g.contains(&i));
                }
                s.given = given;
            }
        });
        let style = surface_style(CORNER);
        let ink = if dark_tone(&style, GlassPage::get(cx)) { Rgb::WHITE } else { Rgb::hex(0x171717) };
        let opens: Vec<f32> = state.read(cx).open.iter().map(|s| s.x).collect();
        let heights = state.read(cx).heights.clone();
        let (multiple, config) = (self.multiple, if self.bounce { BOUNCE } else { FLAT });

        // One spring per tile, stepped once a frame before the tiles paint.
        let stepper = state.clone();
        let step = canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                let moving = stepper.update(cx, |s, _| {
                    let dt = s.clock.tick();
                    let mut moving = false;
                    for (spring, &on) in s.open.iter_mut().zip(&s.opened) {
                        let target = if on { 1. } else { 0. };
                        if s.reduced {
                            spring.settle(target);
                        }
                        moving |= spring.step(target, config, dt);
                    }
                    if !moving {
                        s.clock.stop();
                    }
                    moving
                });
                if moving {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .size_0();

        let tiles = self.items.iter().enumerate().map(|(i, (question, answer))| {
            let o = opens.get(i).copied().unwrap_or(0.);
            let (above, below) = tile_margins(i, &opens);
            let corners = tile_corners(i, &opens);
            let glass = canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let viewport = window.viewport_size();
                    let size_px = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                    let mut lens = build_lens(
                        &surface_style(CORNER),
                        size_px,
                        GlassPage::get(cx),
                        (f32::from(viewport.width), f32::from(viewport.height)),
                        &Motion::default(),
                    );
                    lens.corners = corners;
                    paint_lens(bounds, &lens, window);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            let (toggle, measure, handler) = (state.clone(), state.clone(), self.on_change.clone());
            let shown = o.clamp(0., 1.);
            div()
                .id(i)
                .relative()
                .w_full()
                .px(px(24.))
                .mt(px(above))
                .mb(px(below))
                .rounded_tl(px(corners[0]))
                .rounded_tr(px(corners[1]))
                .rounded_br(px(corners[2]))
                .rounded_bl(px(corners[3]))
                .shadow(vec![BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.05),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(1.),
                    spread_radius: px(0.),
                    inset: false,
                }])
                .child(glass)
                .child(
                    div()
                        .id("question")
                        .relative()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(16.))
                        .py(px(16.))
                        .text_size(px(16.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .child(question.clone())
                        .child(chevron(ink, shown))
                        .on_click(move |_, window, cx| {
                            let list = toggle.update(cx, |s, _| {
                                let now = !s.opened[i];
                                if now && !multiple {
                                    s.opened.iter_mut().for_each(|o| *o = false);
                                }
                                s.opened[i] = now;
                                s.open_list()
                            });
                            if let Some(handler) = &handler {
                                handler(&list, window, cx);
                            }
                            window.refresh();
                        }),
                )
                .child(
                    div().relative().overflow_hidden().h(px(heights.get(i).copied().unwrap_or(0.) * o.max(0.))).child(
                        div()
                            .relative()
                            .pb(px(16.))
                            .text_size(px(16.))
                            .line_height(gpui::relative(1.6))
                            .opacity(0.7 * shown * shown)
                            .child(
                                canvas(move |b, _, cx| measure.update(cx, |s, _| s.heights[i] = f32::from(b.size.height)), |_, _, _, _| {})
                                    .absolute()
                                    .size_full(),
                            )
                            .child(answer.clone()),
                    ),
                )
        });
        let tiles: Vec<_> = tiles.collect();

        let mut block = div().relative().flex().flex_col().w(px(self.width)).text_color(hsla(ink, 1.)).child(step).children(tiles);
        block.style().refine(&self.refinement);
        block
    }
}
