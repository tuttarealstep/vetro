//! GlassTabs: a segmented control whose selection slides as a liquid glass lens. At rest the
//! selected option carries a flat highlight; when the selection changes the highlight swells
//! into clear glass that bends the options it passes, then settles. Press the selected option
//! and the lens opens in place; drag it and let go to choose. Under the clear lens the labels
//! read in the selected colour, changing at its edge.

use std::rc::Rc;

use gpui::{
    App, Bounds, DispatchPhase, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, RenderOnce,
    SharedString, Window, canvas, div, point, prelude::*, px, size,
};
use vetro_core::{Rgb, TabBox, TabsMotion, nearest_tab};

use crate::GLASS_SHADER;
use crate::knob::{FrameClock, hsla};
use crate::layer::GlassPage;

/// Option heights: 28, 32 or 40 px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TabsSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl TabsSize {
    /// Height, horizontal padding, text size, outer corner when stacked.
    fn metrics(self) -> (f32, f32, f32, f32) {
        match self {
            TabsSize::Small => (28., 12., 12., 18.),
            TabsSize::Medium => (32., 14., 13., 20.),
            TabsSize::Large => (40., 16., 14., 24.),
        }
    }
}

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What a segmented control keeps across frames.
pub struct TabsState {
    pub motion: TabsMotion,
    /// The selected option: follows `selected` when that changes, and its own choices between.
    pub selected: usize,
    given: usize,
    /// The option the lens was last sent to.
    shown: Option<usize>,
    by_key: bool,
    boxes: Vec<TabBox>,
    origin: (f32, f32),
    size: (f32, f32),
    clock: FrameClock,
    down: Option<(f32, f32)>,
    focus: FocusHandle,
    /// Where each label lies in the window, and the font they are drawn in, as last painted.
    labels: Vec<Bounds<gpui::Pixels>>,
    font: Option<(gpui::Font, gpui::Pixels)>,
    pub reduced: bool,
}

#[derive(IntoElement)]
pub struct GlassTabs {
    id: ElementId,
    options: Vec<SharedString>,
    selected: usize,
    vertical: bool,
    size: TabsSize,
    highlight: Option<Rgb>,
    on_select: Option<SelectHandler>,
}

impl GlassTabs {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), options: vec![], selected: 0, vertical: false, size: TabsSize::default(), highlight: None, on_select: None }
    }

    pub fn option(mut self, label: impl Into<SharedString>) -> Self {
        self.options.push(label.into());
        self
    }

    pub fn options<S: Into<SharedString>>(mut self, labels: impl IntoIterator<Item = S>) -> Self {
        self.options.extend(labels.into_iter().map(Into::into));
        self
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    /// Stacked instead of side by side.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    pub fn size(mut self, size: TabsSize) -> Self {
        self.size = size;
        self
    }

    /// The colour of the selected pill, and of the lens (white, or #404040 on a dark page).
    pub fn highlight(mut self, color: Rgb) -> Self {
        self.highlight = Some(color);
        self
    }

    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

fn choose(state: &gpui::Entity<TabsState>, index: usize, by_key: bool, handler: &Option<SelectHandler>, window: &mut Window, cx: &mut App) {
    let changed = state.update(cx, |s, _| {
        s.by_key = by_key;
        std::mem::replace(&mut s.selected, index) != index
    });
    if changed && let Some(handler) = handler {
        handler(index, window, cx);
    }
    window.refresh();
}

impl RenderOnce for GlassTabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.options.len();
        let given = self.selected.min(count.saturating_sub(1));
        let vertical = self.vertical;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| TabsState {
            motion: TabsMotion::default(),
            selected: given,
            given,
            shown: None,
            by_key: false,
            boxes: vec![],
            origin: (0., 0.),
            size: (0., 0.),
            clock: FrameClock::default(),
            down: None,
            focus: cx.focus_handle(),
            labels: vec![],
            font: None,
            reduced: false,
        });
        let (focus, selected, open) = state.update(cx, |s, _| {
            if s.given != given {
                s.given = given;
                s.selected = given;
            }
            s.selected = s.selected.min(count.saturating_sub(1));
            s.boxes.resize(count, TabBox::default());
            s.labels.resize(count, Bounds::default());
            s.motion.vertical = vertical;
            // A new selection sets off the lens now, so this frame already hides the highlight.
            if s.shown != Some(s.selected)
                && let Some(&next) = s.boxes.get(s.selected)
                && next.w > 1.
            {
                let slide = s.shown.is_some() && !s.by_key && !s.reduced;
                s.motion.select(next, slide);
                s.shown = Some(s.selected);
            }
            (s.focus.clone(), s.selected, s.motion.active)
        });
        let travelling = state.read(cx).motion.open_now();
        let page = GlassPage::get(cx);
        let dark = page.luma() <= 0.5;
        let highlight = self.highlight.unwrap_or(if dark { Rgb::hex(0x404040) } else { Rgb::WHITE });
        let (strong, muted) = if dark { (Rgb::WHITE, Rgb::hex(0xa3a3a3)) } else { (Rgb::hex(0x171717), Rgb::hex(0x737373)) };
        let (height, pad, text, stacked) = self.size.metrics();
        let on_select = self.on_select;

        let glass_state = state.clone();
        let paint_handler = on_select.clone();
        let glass = canvas(
            move |bounds, _, cx| {
                glass_state.update(cx, |s, _| {
                    s.origin = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                    s.size = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                });
                glass_state.clone()
            },
            move |_, state, window, cx| {
                let viewport = window.viewport_size();
                let viewport = (f32::from(viewport.width), f32::from(viewport.height));
                let (lens, origin, moving) = state.update(cx, |s, _| {
                    if s.shown != Some(s.selected)
                        && let Some(&next) = s.boxes.get(s.selected)
                        && next.w > 1.
                    {
                        let slide = s.shown.is_some() && !s.by_key && !s.reduced;
                        s.motion.select(next, slide);
                        s.shown = Some(s.selected);
                    }
                    let dt = s.clock.tick();
                    let moving = s.motion.step(&s.boxes, dt, s.reduced);
                    if !moving {
                        s.clock.stop();
                    }
                    (s.motion.lens(s.size, highlight, page, viewport), s.origin, moving)
                });
                if let Some((lens, (pad_x, pad_top))) = lens {
                    let bounds =
                        Bounds { origin: point(px(origin.0 - pad_x), px(origin.1 - pad_top)), size: size(px(lens.width), px(lens.height)) };
                    let reach = px(lens.reflection.map_or(0., |h| (h * 0.55).clamp(24., 96.)) + 8.);
                    window.paint_backdrop(bounds, reach, &GLASS_SHADER, &lens.params(window.scale_factor()));
                }
                if moving {
                    window.request_animation_frame();
                }
                if state.read(cx).down.is_none() {
                    return;
                }
                // A press follows the pointer anywhere in the window until it is let go.
                let (moved, released) = (state.clone(), state.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    moved.update(cx, |s, _| {
                        let Some(down) = s.down else { return };
                        let at = (f32::from(event.position.x) - s.origin.0, f32::from(event.position.y) - s.origin.1);
                        let along = if s.motion.vertical { at.1 - down.1 } else { at.0 - down.0 };
                        if s.motion.drag.is_none() && along.abs() < 4. {
                            return;
                        }
                        if !s.motion.active {
                            s.motion.open();
                        }
                        s.motion.drag = Some(at);
                    });
                    window.refresh();
                });
                let handler = paint_handler.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    let chosen = released.update(cx, |s, _| {
                        s.down = None;
                        s.motion.pressed = false;
                        let drag = s.motion.drag.take()?;
                        nearest_tab(&s.boxes, drag.0, drag.1, s.motion.vertical)
                    });
                    if let Some(index) = chosen {
                        choose(&released, index, false, &handler, window, cx);
                    }
                    window.refresh();
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let mut root = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_none()
            .gap(px(4.))
            .p(px(4.))
            .bg(if dark { hsla(Rgb::WHITE, 0.08) } else { hsla(Rgb::BLACK, 0.05) })
            .track_focus(&focus)
            .child(glass);
        root = if vertical { root.flex_col().rounded(px(stacked)) } else { root.items_center().rounded(px(height / 2. + 4.)) };

        let labels: Vec<SharedString> = self.options.clone();
        for (index, label) in self.options.into_iter().enumerate() {
            let is_selected = index == selected;
            let measure = state.clone();
            let probe = canvas(
                move |bounds, _, cx| {
                    measure.update(cx, |s, _| {
                        let c = bounds.center();
                        if let Some(b) = s.boxes.get_mut(index) {
                            *b = TabBox {
                                x: f32::from(c.x) - s.origin.0,
                                y: f32::from(c.y) - s.origin.1,
                                w: f32::from(bounds.size.width),
                                h: f32::from(bounds.size.height),
                            };
                        }
                    })
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full();
            let color = if is_selected && !travelling { strong } else { muted };
            let (down, click) = (state.clone(), state.clone());
            let handler = on_select.clone();
            let mut option = div()
                .id(index)
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .h(px(height))
                .px(px(pad))
                .rounded(px(height / 2.))
                .text_size(px(text))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(hsla(color, 1.))
                .cursor_pointer()
                .child(probe);
            if is_selected && !open {
                option = option.child(div().absolute().size_full().rounded(px(height / 2.)).bg(hsla(highlight, 1.)));
            }
            option = option
                .child({
                    let measure = state.clone();
                    let probe = canvas(
                        move |bounds, window, cx| {
                            let style = window.text_style();
                            let font = (style.font(), style.font_size.to_pixels(window.rem_size()));
                            measure.update(cx, |s, _| {
                                if let Some(b) = s.labels.get_mut(index) {
                                    *b = bounds;
                                }
                                s.font = Some(font);
                            })
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full();
                    div().relative().whitespace_nowrap().child(probe).child(label)
                })
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    down.update(cx, |s, _| {
                        s.down = Some((f32::from(event.position.x) - s.origin.0, f32::from(event.position.y) - s.origin.1));
                        s.by_key = false;
                        // On the selected option the lens opens in place, at once.
                        if index == s.selected && !s.reduced {
                            s.motion.open();
                        }
                    });
                    window.refresh();
                })
                .on_click(move |_, window, cx| {
                    let dragged = click.read(cx).motion.drag.is_some();
                    if !dragged {
                        choose(&click, index, false, &handler, window, cx);
                    }
                });
            if vertical {
                option = option.w_full();
            }
            root = root.child(option);
        }

        // Over the labels, where the clear lens covers them, they read in the selected colour.
        let tint = state.clone();
        root = root.child(
            canvas(
                |_, _, _| (),
                move |_, _, window, cx| {
                    let s = tint.read(cx);
                    let (Some(body), Some((font, font_size))) = (s.motion.body().filter(|_| s.motion.open_now()), s.font.clone()) else {
                        return;
                    };
                    let mask = gpui::ContentMask {
                        bounds: Bounds {
                            origin: point(px(s.origin.0 + body.x - body.w / 2.), px(s.origin.1 + body.y - body.h / 2.)),
                            size: size(px(body.w), px(body.h)),
                        },
                    };
                    let places = s.labels.clone();
                    window.with_content_mask(Some(mask), |window| {
                        for (text, at) in labels.iter().zip(places) {
                            let run = gpui::TextRun {
                                len: text.len(),
                                font: font.clone(),
                                color: hsla(strong, 1.),
                                background_color: None,
                                underline: None,
                                strikethrough: None,
                            };
                            let line = window.text_system().shape_line(text.clone(), font_size, &[run], None);
                            line.paint(at.origin, at.size.height, gpui::TextAlign::Left, None, window, cx).ok();
                        }
                    });
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        );

        let key_state = state.clone();
        let key_handler = on_select.clone();
        root.on_key_down(move |event: &KeyDownEvent, window, cx| {
            let current = key_state.read(cx).selected;
            let next = match (event.keystroke.key.as_str(), vertical) {
                ("left", false) | ("up", true) => current.checked_sub(1),
                ("right", false) | ("down", true) => (current + 1 < count).then_some(current + 1),
                ("home", _) => Some(0),
                ("end", _) => count.checked_sub(1),
                _ => None,
            };
            if let Some(next) = next {
                choose(&key_state, next, true, &key_handler, window, cx);
                cx.stop_propagation();
            }
        })
    }
}
