//! GlassButtonGroup: related actions in one body of liquid glass. The buttons share a single
//! lens: point at any of them and the whole body swells, press one and it grows.
//!
//! ```ignore
//! GlassButtonGroup::new("message")
//!     .item("Archivia", |_, _, _| {})
//!     .item("Segnala", |_, _, _| {})
//!     .separator()
//!     .item("…", |_, _, _| {});
//! ```
//!
//! An item that is an icon can show its word under the pointer or the keyboard: the word comes
//! in beside the icon and the body grows with it (`reveal_item("←", "Indietro", …)`).
//!
//! From the keyboard the group is one stop: the arrows (Left and Right, Up and Down when it is
//! stacked), Home and End move among its enabled items, Enter or Space uses the one it is on.
//!
//! To keep some actions together and some apart, put groups side by side with 8 px between them:
//! each is its own body, and they are far enough apart not to melt.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, IntoElement, MouseButton, RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use vetro_core::reveal::Reveal;
use vetro_core::{GlassStyle, Material, Rgb, button_style, dark_tone};

use crate::button::ButtonSize;
use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassMotion, GlassPage, glass_layer};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Where the keyboard is in a group.
struct GroupKeys {
    focus: gpui::FocusHandle,
    /// The item it is on, among the enabled ones (an index into the parts).
    active: Option<usize>,
    /// The keyboard moved last: the item it is on shows a ring.
    keyed: bool,
    /// The item under the pointer.
    hovered: Option<usize>,
    /// How open each item's word is, and how wide the word is, as last laid out.
    reveals: Vec<(Reveal, f32)>,
    clock: FrameClock,
    pub reduced: bool,
}

enum Part {
    Item { label: SharedString, word: Option<SharedString>, disabled: bool, on_click: Option<ClickHandler> },
    Separator,
    Text(SharedString),
}

/// Heights of a horizontal group: 32, 40 or 48 px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GroupSize {
    Small,
    #[default]
    Medium,
    Large,
}

struct GroupMetrics {
    /// Padding of the body, corner of a stack.
    pad: f32,
    stacked: f32,
    /// An item: height, padding at each end, text size.
    item: f32,
    item_pad: f32,
    text: f32,
    /// Between an icon and its word.
    gap: f32,
    /// A separator in a row is half an item tall.
    rule: f32,
}

impl GroupSize {
    fn metrics(self) -> GroupMetrics {
        match self {
            GroupSize::Small => GroupMetrics { pad: 2., stacked: 16., item: 28., item_pad: 12., text: 13., gap: 6., rule: 14. },
            GroupSize::Medium => GroupMetrics { pad: 4., stacked: 20., item: 32., item_pad: 14., text: 14., gap: 8., rule: 16. },
            GroupSize::Large => GroupMetrics { pad: 4., stacked: 24., item: 40., item_pad: 18., text: 15., gap: 8., rule: 20. },
        }
    }
}

impl From<ButtonSize> for GroupSize {
    fn from(size: ButtonSize) -> Self {
        match size {
            ButtonSize::Small => GroupSize::Small,
            ButtonSize::Medium => GroupSize::Medium,
            ButtonSize::Large | ButtonSize::ExtraLarge => GroupSize::Large,
        }
    }
}

#[derive(IntoElement)]
pub struct GlassButtonGroup {
    id: ElementId,
    parts: Vec<Part>,
    vertical: bool,
    size: GroupSize,
    style: GlassStyle,
    disabled: bool,
    refinement: StyleRefinement,
}

impl GlassButtonGroup {
    /// White tinted glass, side by side, 40 px tall.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let mut style = button_style();
        style.material = Material::Tinted(Rgb::WHITE);
        Self {
            id: id.into(),
            parts: vec![],
            vertical: false,
            size: GroupSize::default(),
            style,
            disabled: false,
            refinement: StyleRefinement::default(),
        }
    }

    /// An action.
    pub fn item(mut self, label: impl Into<SharedString>, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.parts.push(Part::Item { label: label.into(), word: None, disabled: false, on_click: Some(Rc::new(on_click)) });
        self
    }

    /// An action that is an icon, whose `word` comes in beside it under the pointer or the
    /// keyboard and goes again after. The item is square at rest.
    pub fn reveal_item(
        mut self,
        icon: impl Into<SharedString>,
        word: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.parts.push(Part::Item { label: icon.into(), word: Some(word.into()), disabled: false, on_click: Some(Rc::new(on_click)) });
        self
    }

    /// An action that cannot be used now.
    pub fn disabled_item(mut self, label: impl Into<SharedString>) -> Self {
        self.parts.push(Part::Item { label: label.into(), word: None, disabled: true, on_click: None });
        self
    }

    /// A hairline between two items. It turns with the group.
    pub fn separator(mut self) -> Self {
        self.parts.push(Part::Separator);
        self
    }

    /// Text that is not a button: a unit, a count, a label for the items next to it.
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.parts.push(Part::Text(text.into()));
        self
    }

    /// Stacked instead of side by side.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    pub fn size(mut self, size: impl Into<GroupSize>) -> Self {
        self.size = size.into();
        self
    }

    /// Glass in a colour of its own (white by default).
    pub fn tinted(mut self, color: Rgb) -> Self {
        self.style.material = Material::Tinted(color);
        self
    }

    /// Clear glass that bends the page behind it, `tint` of it covered (0.6).
    pub fn clear(mut self, tint: f32) -> Self {
        self.style.material = Material::Clear;
        self.style.tint = tint;
        self
    }

    /// Stops every item from being used.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Styled for GlassButtonGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.refinement
    }
}

impl RenderOnce for GlassButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let motion = window.use_keyed_state(self.id.clone(), cx, |_, _| GlassMotion::default());
        let m = self.size.metrics();
        let vertical = self.vertical;
        let mut style = self.style;
        if vertical {
            // The glass sizes its shadow by its height; a stack is several items tall.
            style.corner = Some(m.stacked);
            style.optics.shadow_offset = Some(0.35);
            style.optics.shadow_softness = Some(0.35);
        }
        let ink = if dark_tone(&style, GlassPage::get(cx)) { Rgb::WHITE } else { Rgb::hex(0x171717) };
        let disabled = self.disabled;
        let keys = window.use_keyed_state(SharedString::from(format!("{:?}-keys", self.id)), cx, |_, cx| GroupKeys {
            focus: cx.focus_handle(),
            active: None,
            keyed: false,
            hovered: None,
            reveals: vec![],
            clock: FrameClock::default(),
            reduced: false,
        });
        // The items the keyboard can reach, in order, with what they do.
        let reachable: Vec<(usize, Option<ClickHandler>)> = self
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| match p {
                Part::Item { disabled: off, on_click, .. } if !off && !disabled => Some((i, on_click.clone())),
                _ => None,
            })
            .collect();
        let focus = keys.read(cx).focus.clone();
        let focused = focus.is_focused(window);
        let ring_at = {
            let k = keys.read(cx);
            (focused && k.keyed).then_some(k.active).flatten()
        };

        // Words open under the pointer or the keyboard's focus, and close again after.
        let count = self.parts.len();
        let worded: Vec<bool> = self.parts.iter().map(|p| matches!(p, Part::Item { word: Some(_), .. })).collect();
        let opening = keys.update(cx, |k, _| {
            k.reveals.resize(count, (Reveal::default(), 0.));
            let dt = k.clock.tick();
            let mut moving = false;
            for (i, (reveal, _)) in k.reveals.iter_mut().enumerate() {
                let shown = worded[i] && (k.hovered == Some(i) || (focused && k.keyed && k.active == Some(i)));
                moving |= reveal.step(shown, dt, k.reduced);
            }
            if !moving {
                k.clock.stop();
            }
            moving
        });
        if opening {
            window.request_animation_frame();
        }
        let reveals = keys.read(cx).reveals.clone();

        let parts = self.parts.into_iter().enumerate().map(|(i, part)| match part {
            Part::Item { label, word, disabled: off, on_click } => {
                let off = off || disabled;
                let (down, up, pointer, hover) = (motion.clone(), motion.clone(), keys.clone(), keys.clone());
                let (reveal, word_w) = reveals.get(i).copied().unwrap_or_default();
                let open = reveal.open();
                let pad = if word.is_some() { m.item_pad * open } else { m.item_pad };
                div()
                    .id(i)
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .h(px(m.item))
                    .min_w(px(m.item))
                    .px(px(pad))
                    .rounded(px(m.item / 2.))
                    .text_size(px(m.text))
                    .when(off, |d| d.opacity(0.4))
                    .on_hover(move |hovered, window, cx| {
                        hover.update(cx, |k, _| {
                            if *hovered {
                                k.hovered = Some(i);
                            } else if k.hovered == Some(i) {
                                k.hovered = None;
                            }
                        });
                        window.refresh();
                    })
                    .when(ring_at == Some(i), |d| d.border_2().border_color(hsla(Rgb::hex(0x3291ff), 1.)))
                    .when(!off, |d| {
                        d.cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                                down.update(cx, |g, _| g.press_at(event.position, true));
                                pointer.update(cx, |k, _| {
                                    k.active = Some(i);
                                    k.keyed = false;
                                });
                                window.refresh();
                            })
                            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                                up.update(cx, |g, _| g.motion.release());
                                window.refresh();
                            })
                            .when_some(on_click, |d, handler| d.on_click(move |event, window, cx| handler(event, window, cx)))
                    })
                    .child(label)
                    .when_some(word, |d, word| {
                        // The word at its own width, measured, in a box that opens to it; the
                        // space between icon and word is the word's own, so it opens with it.
                        let measure = keys.clone();
                        let probe = gpui::canvas(
                            move |bounds, _, cx| {
                                measure.update(cx, |k, _| {
                                    if let Some(r) = k.reveals.get_mut(i) {
                                        r.1 = f32::from(bounds.size.width);
                                    }
                                })
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full();
                        let inner = div().relative().flex_none().pl(px(m.gap)).whitespace_nowrap().child(probe).child(word);
                        d.child(div().flex().flex_none().overflow_hidden().w(px(word_w * open)).opacity(open).child(inner))
                    })
                    .into_any_element()
            }
            Part::Separator => {
                let line = div().flex_none().bg(hsla(ink, 0.2));
                if vertical { line.mx(px(10.)).my(px(2.)).h(px(1.)) } else { line.mx(px(2.)).w(px(1.)).h(px(m.rule)) }.into_any_element()
            }
            Part::Text(text) => div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(m.item))
                .px(px(m.item_pad))
                .text_size(px(m.text))
                .font_weight(gpui::FontWeight::MEDIUM)
                .opacity(0.7)
                .child(text)
                .into_any_element(),
        });
        let parts: Vec<_> = parts.collect();

        let (hover, up_out, key_state) = (motion.clone(), motion.clone(), keys.clone());
        // A held pointer pulls the group after itself, as a button.
        let inset = &self.refinement.inset;
        let placed = inset.left.is_some() || inset.top.is_some() || inset.right.is_some() || inset.bottom.is_some();
        let (dx, dy) = motion.update(cx, |g, _| {
            g.pullable = !disabled;
            g.offset(!placed)
        });
        let mut group = div()
            .id(self.id)
            .relative()
            .when(!placed, |d| d.left(px(dx)).top(px(dy)))
            .flex()
            .flex_none()
            .when(vertical, |d| d.flex_col())
            .when(!vertical, |d| d.items_center())
            .rounded(px(if vertical { m.stacked } else { (m.item + 2. * m.pad) / 2. }))
            .p(px(m.pad))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(hsla(ink, 1.))
            .whitespace_nowrap()
            .track_focus(&focus)
            .child(glass_layer(style, Some(motion)))
            .children(parts)
            .on_key_down(move |event: &gpui::KeyDownEvent, window, cx| {
                if reachable.is_empty() {
                    return;
                }
                let (back, on) = if vertical { ("up", "down") } else { ("left", "right") };
                let at = key_state.read(cx).active.and_then(|a| reachable.iter().position(|(i, _)| *i == a));
                let last = reachable.len() - 1;
                let next = match event.keystroke.key.as_str() {
                    k if k == on => at.map_or(0, |p| (p + 1).min(last)),
                    k if k == back => at.map_or(0, |p| p.saturating_sub(1)),
                    "home" => 0,
                    "end" => last,
                    "enter" | "space" => {
                        if let Some((_, Some(handler))) = at.map(|p| &reachable[p]) {
                            handler(&ClickEvent::default(), window, cx);
                        }
                        key_state.update(cx, |k, _| k.keyed = true);
                        cx.stop_propagation();
                        window.refresh();
                        return;
                    }
                    _ => return,
                };
                let item = reachable[next].0;
                key_state.update(cx, |k, _| {
                    k.active = Some(item);
                    k.keyed = true;
                });
                cx.stop_propagation();
                window.refresh();
            })
            .on_hover(move |hovered, window, cx| {
                hover.update(cx, |g, _| g.motion.hover(*hovered));
                window.refresh();
            })
            .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                up_out.update(cx, |g, _| g.motion.release());
                window.refresh();
            });
        group.style().refine(&self.refinement);
        group
    }
}
