//! GlassPillAccordion: a list of glass pills that each open into a card (Liquid Glass UI's
//! accordion, `variant="pills"`). Press a pill and it grows, in width and height together, into a
//! card that holds its content, while the other pills make room. Its label leaves at once; the
//! content arrives once the card has room for it. The up and down buttons step from card to card
//! without closing one, and the close button, or Escape, hands the card back to its pill.
//!
//! ```ignore
//! GlassPillAccordion::new("pillars")
//!     .item("Salah", "Cinque preghiere al giorno, rivolti verso la Kaaba.")
//!     .item("Sawm", "Il digiuno di Ramadan, dall'alba al tramonto.");
//! ```
//!
//! It wears the glass of everything that opens over the page: put it over something.

use std::rc::Rc;
use web_time::Instant;

use gpui::{
    App, ElementId, FocusHandle, IntoElement, KeyDownEvent, RenderOnce, SharedString, StyleRefinement, Styled, Window, canvas, div,
    prelude::*, px,
};
use vetro_core::accordion::{CARD_WIDTH, PILL_CORNER, PILL_HEIGHT, PillTween, content_shown, label_shown};
use vetro_core::{Motion, Rgb, build_lens, dark_tone, surface_style};

use crate::button::{ButtonIcon, ButtonSize, GlassButton};
use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassPage, paint_lens};

type ChangeHandler = Rc<dyn Fn(Option<usize>, &mut Window, &mut App)>;

/// One pill across frames.
#[derive(Clone, Copy)]
struct Pill {
    tween: PillTween,
    changed: Option<Instant>,
    /// Its label's and its card's own sizes, as last laid out.
    label: (f32, f32),
    card: (f32, f32),
}

/// What a pill accordion keeps across frames.
pub struct PillsState {
    /// The open card.
    pub open: Option<usize>,
    given: Option<Option<usize>>,
    pills: Vec<Pill>,
    clock: FrameClock,
    focus: FocusHandle,
    pub reduced: bool,
}

impl PillsState {
    /// Opens `next` (or closes everything): the pills that change head for their new size.
    fn set(&mut self, next: Option<usize>) {
        if next == self.open {
            return;
        }
        let before = self.open;
        self.open = next;
        let reduced = self.reduced;
        for (i, pill) in self.pills.iter_mut().enumerate() {
            let (was, is) = (before == Some(i), next == Some(i));
            if was == is {
                continue;
            }
            let from = if pill.tween.moving() {
                pill.tween.at()
            } else if was {
                pill.card
            } else {
                pill.label
            };
            let to = if is { pill.card } else { pill.label };
            pill.tween.head(from, to);
            if reduced {
                pill.tween.t = pill.tween.d;
            }
            pill.changed = Some(Instant::now());
        }
    }

    fn step(&mut self) -> bool {
        let dt = self.clock.tick();
        let mut moving = false;
        for (i, pill) in self.pills.iter_mut().enumerate() {
            moving |= pill.tween.walk(dt);
            // While it moves its goal follows a card or a label whose size changed.
            let open = self.open == Some(i);
            pill.tween.to = if open { pill.card } else { pill.label };
            moving |= pill.changed.is_some_and(|c| c.elapsed().as_secs_f32() < 0.6);
        }
        if !moving {
            self.clock.stop();
        }
        moving
    }
}

#[derive(IntoElement)]
pub struct GlassPillAccordion {
    id: ElementId,
    items: Vec<(SharedString, SharedString)>,
    open: Option<Option<usize>>,
    card_width: f32,
    controls: bool,
    refinement: StyleRefinement,
    on_change: Option<ChangeHandler>,
}

impl GlassPillAccordion {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: vec![],
            open: None,
            card_width: CARD_WIDTH,
            controls: true,
            refinement: StyleRefinement::default(),
            on_change: None,
        }
    }

    /// A pill's label and its card's text.
    pub fn item(mut self, label: impl Into<SharedString>, content: impl Into<SharedString>) -> Self {
        self.items.push((label.into(), content.into()));
        self
    }

    /// The open card; the accordion follows it when it changes and keeps its own choices between.
    pub fn open(mut self, open: Option<usize>) -> Self {
        self.open = Some(open);
        self
    }

    /// The cards' width in px (400).
    pub fn card_width(mut self, width: f32) -> Self {
        self.card_width = width;
        self
    }

    /// The up, down and close buttons above the list, shown while a card is open (true).
    pub fn controls(mut self, controls: bool) -> Self {
        self.controls = controls;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(Option<usize>, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for GlassPillAccordion {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.refinement
    }
}

/// Opens `next` and tells the app.
fn choose(state: &gpui::Entity<PillsState>, next: Option<usize>, handler: &Option<ChangeHandler>, window: &mut Window, cx: &mut App) {
    let changed = state.update(cx, |s, _| {
        let changed = s.open != next;
        s.set(next);
        changed
    });
    if changed && let Some(handler) = handler {
        handler(next, window, cx);
    }
    window.refresh();
}

impl RenderOnce for GlassPillAccordion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.items.len();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| PillsState {
            open: None,
            given: None,
            pills: vec![],
            clock: FrameClock::default(),
            focus: cx.focus_handle(),
            reduced: false,
        });
        let given = self.open;
        state.update(cx, |s, _| {
            let empty = Pill { tween: PillTween::default(), changed: None, label: (0., PILL_HEIGHT), card: (0., 0.) };
            s.pills.resize(n, empty);
            if s.open.is_some_and(|o| o >= n) {
                s.open = None;
            }
            if given.is_some() && given != s.given {
                s.given = given;
                // A card given from the start is open at once; a later one opens with the morph.
                if s.pills.iter().all(|p| p.card.1 == 0.) {
                    s.open = given.flatten();
                } else {
                    s.set(given.flatten());
                }
            }
        });

        let style = surface_style(PILL_CORNER);
        let ink = if dark_tone(&style, GlassPage::get(cx)) { Rgb::WHITE } else { Rgb::hex(0x171717) };
        let card_width = self.card_width;
        let s = state.read(cx);
        let (open, focus) = (s.open, s.focus.clone());
        let pills: Vec<Pill> = s.pills.clone();

        let stepper = state.clone();
        let step = canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                if stepper.update(cx, |s, _| s.step()) {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .size_0();

        let rows = self.items.iter().enumerate().map(|(i, (label, content))| {
            let pill = pills[i];
            let is_open = open == Some(i);
            let moving = pill.tween.moving();
            let since = pill.changed.map_or(10., |c| c.elapsed().as_secs_f32());
            let label_alpha = label_shown(is_open, since);
            let (content_alpha, rise) = content_shown(is_open, since);
            let glass = canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let viewport = window.viewport_size();
                    let size_px = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                    let lens = build_lens(
                        &style,
                        size_px,
                        GlassPage::get(cx),
                        (f32::from(viewport.width), f32::from(viewport.height)),
                        &Motion::default(),
                    );
                    paint_lens(bounds, &lens, window);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();

            let (measure_label, measure_card) = (state.clone(), state.clone());
            let label_row = div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(PILL_HEIGHT))
                .pl(px(14.))
                .pr(px(32.))
                .text_size(px(16.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .whitespace_nowrap()
                .opacity(label_alpha)
                .child(
                    canvas(
                        move |b, _, cx| measure_label.update(cx, |s, _| s.pills[i].label = (f32::from(b.size.width), PILL_HEIGHT)),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .child(label.clone());
            let card = div()
                .flex()
                .flex_col()
                .flex_none()
                .w(px(card_width))
                .p(px(28.))
                .text_size(px(16.))
                .line_height(gpui::relative(1.5))
                .opacity(content_alpha)
                .child(
                    canvas(
                        move |b, _, cx| measure_card.update(cx, |s, _| s.pills[i].card = (card_width, f32::from(b.size.height))),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .child(div().relative().top(px(rise)).child(content.clone()));

            // At rest the pill is as large as what it shows; on its way its size is the morph's.
            let (w, h) = pill.tween.at();
            let mut body = div().id(i).relative().flex_none().rounded(px(PILL_CORNER)).overflow_hidden().child(glass);
            body = if moving {
                body.w(px(w))
                    .h(px(h))
                    .child(div().absolute().top_0().left_0().child(label_row))
                    .child(div().absolute().top_0().left_0().child(card))
            } else if is_open {
                body.child(card).child(div().absolute().top_0().left_0().child(label_row))
            } else {
                body.child(label_row).child(div().absolute().top_0().left_0().child(card))
            };
            let (press, handler) = (state.clone(), self.on_change.clone());
            body.when(!is_open, |b| {
                b.cursor_pointer().on_click(move |_, window, cx| {
                    choose(&press, Some(i), &handler, window, cx);
                    let handle = press.read(cx).focus.clone();
                    window.focus(&handle, cx);
                })
            })
        });
        let rows: Vec<_> = rows.collect();

        let controls = self.controls.then(|| {
            let step_to = |by: isize| {
                let (state, handler) = (state.clone(), self.on_change.clone());
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    let open = state.read(cx).open;
                    let next = open.map(|o| (o as isize + by).clamp(0, n as isize - 1) as usize);
                    choose(&state, next, &handler, window, cx);
                }
            };
            let (close_state, close_handler) = (state.clone(), self.on_change.clone());
            // The kit's own buttons, as 36 px discs with drawn icons: the first and the last card
            // have no card above or below them.
            let disc = |id: &'static str, icon: ButtonIcon| {
                GlassButton::new(id, "").icon(icon).size(ButtonSize::Small).w(px(36.)).h(px(36.)).pull(false)
            };
            let at = open.unwrap_or(0);
            div().flex().gap(px(8.)).h(px(40.)).items_center().opacity(if open.is_some() { 1. } else { 0. }).when(open.is_some(), |d| {
                d.child(disc("previous", ButtonIcon::Up).disabled(at == 0).on_click(step_to(-1)))
                    .child(disc("next", ButtonIcon::Down).disabled(at + 1 >= n).on_click(step_to(1)))
                    .child(
                        disc("close", ButtonIcon::Close)
                            .on_click(move |_, window, cx| choose(&close_state, None, &close_handler, window, cx)),
                    )
            })
        });

        let (keys, key_handler) = (state.clone(), self.on_change.clone());
        let mut list = div()
            .id(self.id)
            .relative()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .text_color(hsla(ink, 1.))
            .track_focus(&focus)
            .child(step)
            .children(controls)
            .children(rows)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let open = keys.read(cx).open;
                let next = match (event.keystroke.key.as_str(), open) {
                    ("escape", Some(_)) => None,
                    ("down", Some(o)) => Some((o + 1).min(n.saturating_sub(1))),
                    ("up", Some(o)) => Some(o.saturating_sub(1)),
                    _ => return,
                };
                choose(&keys, next, &key_handler, window, cx);
                cx.stop_propagation();
            });
        list.style().refine(&self.refinement);
        list
    }
}
