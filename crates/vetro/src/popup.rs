//! GlassPopup, and the menu and popover built on it: a button whose glass grows into a surface
//! over the page. The side the surface lies on runs ahead, the corners stay round on the way,
//! the button's label goes, the glass turns from a button's into the surface's frosted card and
//! the content comes in. Closing plays it backwards, the content leaving first.

use std::rc::Rc;
use web_time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, BoxShadow, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent, PathBuilder, PathStyle, RenderOnce,
    SharedString, StrokeOptions, Window, anchored, canvas, deferred, div, point, prelude::*, px, size,
};
use vetro_core::{Motion, PopupMotion, Rect, Rgb, button_style, dark_tone, growing_style, item_in, popup};

use crate::button::ButtonSize;
use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassMotion, GlassPage, glass_layer, paint_glass};

/// Where the surface lies, from the button.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PopupSide {
    #[default]
    Below,
    Above,
}

/// What a popup keeps across frames.
pub struct PopupState {
    pub motion: PopupMotion,
    clock: FrameClock,
    /// The button's and the surface's boxes in the window, as last laid out.
    anchor: Rect,
    surface: Rect,
    focus: FocusHandle,
    /// The option the keyboard is on, while the list is open.
    pub highlight: Option<usize>,
    /// What was typed to find an option, and when the last letter came.
    typed: String,
    typed_at: Option<Instant>,
    pub reduced: bool,
    /// The content's own height (a popover's, which the glass cuts to its shape as it morphs).
    content_h: f32,
    /// Shown on the last frame, and when the surface was last back in its button (its label then
    /// comes back letter by letter).
    was_shown: bool,
    returned: Option<Instant>,
}

/// Each letter of a popover's label, as it comes back: how long it takes and how long after the
/// one before it it starts (LETTER of the original).
const LETTER_TIME: f32 = 0.4;
const LETTER_GAP: f32 = 0.01;

/// Letters typed further apart than this start a new search.
const TYPEAHEAD: Duration = Duration::from_millis(700);

impl PopupState {
    pub fn is_open(&self) -> bool {
        self.motion.opened()
    }
}

/// A handle on an open popup, for its content: close it from an option or a button.
#[derive(Clone)]
pub struct PopupHandle(Entity<PopupState>);

impl PopupHandle {
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |s, _| s.motion.set(false));
        window.refresh();
    }

    /// The option the keyboard is on.
    pub fn highlight(&self, cx: &App) -> Option<usize> {
        self.0.read(cx).highlight
    }

    /// How far the content has come in, 0 to 1 (for an entrance of its own).
    pub fn shown(&self, cx: &App) -> f32 {
        self.0.read(cx).motion.out()
    }
}

type Content = Rc<dyn Fn(&PopupHandle, &mut Window, &mut App) -> AnyElement>;

/// The options of a list, for the keyboard: the arrows, Home and End move among those that are
/// enabled, Enter or Space chooses, and letters typed in a row find an option by its start.
#[derive(Clone)]
pub struct KeyOptions {
    pub labels: Vec<SharedString>,
    pub enabled: Vec<bool>,
    /// Where the keyboard starts when the list opens (the chosen option).
    pub start: Option<usize>,
    pub choose: SelectHandler,
}

impl KeyOptions {
    fn first_from(&self, from: usize, forward: bool) -> Option<usize> {
        let n = self.labels.len();
        let mut i = from;
        loop {
            if i < n && self.enabled[i] {
                return Some(i);
            }
            if forward {
                i += 1;
                if i >= n {
                    return None;
                }
            } else {
                i = i.checked_sub(1)?;
            }
        }
    }

    /// The first enabled option after `from` (going round) whose label starts with `typed`.
    fn find(&self, typed: &str, from: usize) -> Option<usize> {
        let n = self.labels.len();
        let typed = typed.to_lowercase();
        (0..n).map(|k| (from + k) % n).find(|&i| self.enabled[i] && self.labels[i].to_lowercase().starts_with(&typed))
    }
}

/// A button that opens a surface of liquid glass grown out of itself.
#[derive(IntoElement)]
pub struct GlassPopup {
    id: ElementId,
    label: SharedString,
    size: ButtonSize,
    side: PopupSide,
    width: f32,
    radius: f32,
    gap: f32,
    padding: f32,
    content: Content,
    keys: Option<KeyOptions>,
    /// The button morphs into the surface over it (the popover) instead of growing into it.
    morphs: bool,
    /// A field rather than a button: this wide, the label at the start (dimmed when it is a
    /// placeholder), a chevron at the end, and the surface as wide as the field.
    field: Option<Field>,
}

#[derive(Clone, Copy)]
struct Field {
    width: f32,
    placeholder: bool,
}

impl GlassPopup {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        content: impl Fn(&PopupHandle, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            size: ButtonSize::default(),
            side: PopupSide::default(),
            width: 240.,
            radius: 24.,
            gap: 8.,
            padding: 6.,
            content: Rc::new(content),
            keys: None,
            field: None,
            morphs: false,
        }
    }

    /// The gap between the button and the surface in px (8).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// A select's field `width` px wide: the label at the start, a chevron at the end, the
    /// surface as wide as the field. `placeholder` dims the label.
    pub fn field(mut self, width: f32, placeholder: bool) -> Self {
        self.field = Some(Field { width, placeholder });
        self.width = width;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn side(mut self, side: PopupSide) -> Self {
        self.side = side;
        self
    }

    /// The surface's width in px (240).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The list's options, for the keyboard (see [`KeyOptions`]).
    pub fn keys(mut self, keys: KeyOptions) -> Self {
        self.keys = Some(keys);
        self
    }

    /// The surface's corner radius (24) and inner padding (6).
    /// The button itself becomes the surface, over where it is: thrown by the press, it opens
    /// out of its box, comes up into place and settles (the popover's opening).
    pub fn morph(mut self) -> Self {
        self.morphs = true;
        self
    }

    pub fn surface(mut self, radius: f32, padding: f32) -> Self {
        self.radius = radius;
        self.padding = padding;
        self
    }
}

fn rect(bounds: Bounds<gpui::Pixels>) -> Rect {
    Rect { x: f32::from(bounds.origin.x), y: f32::from(bounds.origin.y), w: f32::from(bounds.size.width), h: f32::from(bounds.size.height) }
}

fn toggle(state: &Entity<PopupState>, start: Option<usize>, window: &mut Window, cx: &mut App) {
    state.update(cx, |s, _| {
        let open = !s.motion.opened();
        s.motion.set(open);
        s.highlight = if open { start } else { None };
    });
    window.refresh();
}

/// A key on the trigger of a list. Returns whether the key was the list's.
fn list_key(state: &Entity<PopupState>, keys: &KeyOptions, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
    let k = &event.keystroke;
    if k.modifiers.control || k.modifiers.platform || k.modifiers.alt {
        return false;
    }
    let (open, highlight) = {
        let s = state.read(cx);
        (s.is_open(), s.highlight)
    };
    let n = keys.labels.len();
    let first = keys.first_from(0, true);
    let last = n.checked_sub(1).and_then(|l| keys.first_from(l, false));
    let typed = k
        .key_char
        .as_deref()
        .filter(|c| c.chars().all(|c| !c.is_control()) && (*c != " " || state.read(cx).typed_at.is_some_and(|t| t.elapsed() < TYPEAHEAD)));
    let next = match k.key.as_str() {
        "down" if open => highlight.map_or(first, |h| keys.first_from(h + 1, true).or(Some(h))),
        "up" if open => highlight.map_or(last, |h| h.checked_sub(1).and_then(|i| keys.first_from(i, false)).or(Some(h))),
        "home" if open => first,
        "end" if open => last,
        "down" | "up" | "enter" | "space" if !open => {
            state.update(cx, |s, _| {
                s.motion.set(true);
                s.highlight = keys.start.filter(|&i| i < n && keys.enabled[i]).or(first);
            });
            window.refresh();
            return true;
        }
        "enter" | "space" if open && typed.is_none() => {
            state.update(cx, |s, _| s.motion.set(false));
            if let Some(h) = highlight {
                (keys.choose)(h, window, cx);
            }
            window.refresh();
            return true;
        }
        _ => match typed {
            Some(c) if open => {
                let (buffer, from) = state.update(cx, |s, _| {
                    let fresh = s.typed_at.is_none_or(|t| t.elapsed() >= TYPEAHEAD);
                    if fresh {
                        s.typed.clear();
                    }
                    s.typed.push_str(c);
                    s.typed_at = Some(Instant::now());
                    // A new search starts after the option it is on; a longer word stays on it.
                    let from = highlight.map_or(0, |h| if fresh { h + 1 } else { h });
                    (s.typed.clone(), from)
                });
                keys.find(&buffer, from).or(highlight)
            }
            _ => return false,
        },
    };
    state.update(cx, |s, _| s.highlight = next);
    window.refresh();
    true
}

impl RenderOnce for GlassPopup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| PopupState {
            motion: PopupMotion::default(),
            clock: FrameClock::default(),
            anchor: Rect::default(),
            surface: Rect::default(),
            focus: cx.focus_handle(),
            highlight: None,
            typed: String::new(),
            typed_at: None,
            reduced: false,
            content_h: 0.,
            was_shown: false,
            returned: None,
        });
        let glass_motion = window.use_keyed_state(SharedString::from(format!("{:?}-glass", self.id)), cx, |_, _| GlassMotion::default());
        let page = GlassPage::get(cx);
        let dark_page = page.luma() <= 0.5;
        let morphs = self.morphs;
        state.update(cx, |s, _| {
            s.motion.morphs = morphs;
            s.motion.morph.way = -1.;
        });
        let (s, focus) = {
            let st = state.read(cx);
            (st.motion, st.focus.clone())
        };
        // A popover's surface back in its button: the label comes back letter by letter.
        let returned = state.update(cx, |st, _| {
            let shown = st.motion.shown();
            if morphs && st.was_shown && !shown && !st.reduced {
                st.returned = Some(Instant::now());
            }
            st.was_shown = shown;
            st.returned
        });
        let letters = self.label.chars().count();
        let spelling =
            returned.map(|at| at.elapsed().as_secs_f32()).filter(|&t| !s.shown() && t < LETTER_TIME + LETTER_GAP * letters as f32);
        if spelling.is_some() {
            window.request_animation_frame();
        }
        let shape = s.shape(state.read(cx).anchor, state.read(cx).surface, self.radius);
        let (height, pad, text) = match self.field {
            Some(_) => (48., 20., 15.),
            None => self.size.metrics(),
        };
        let light_text = dark_tone(&button_style(), page);
        let label_color = if light_text { Rgb::WHITE } else { Rgb::hex(0x171717) };

        let probe_state = state.clone();
        let (click, key) = (state.clone(), state.clone());
        let keys = self.keys.clone();
        let start = keys.as_ref().and_then(|k| k.start);
        let field = self.field;
        let trigger = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(height))
            .rounded(px(height / 2.))
            .text_size(px(text))
            .map(|d| match field {
                None => d.justify_center().px(px(pad)).font_weight(gpui::FontWeight::SEMIBOLD),
                Some(f) => d.justify_between().w(px(f.width)).pl(px(pad)).pr(px(16.)).font_weight(gpui::FontWeight::MEDIUM),
            })
            .text_color(hsla(label_color, 1.))
            .cursor_pointer()
            .track_focus(&focus)
            // Out, the button's glass is the surface's: the growing shape draws it.
            .when(!s.shown(), |d| d.child(glass_layer(button_style(), Some(glass_motion))))
            .child(
                canvas(move |bounds, _, cx| probe_state.update(cx, |s, _| s.anchor = rect(bounds)), |_, _, _, _| {}).absolute().size_full(),
            )
            .child(
                div()
                    .when(field.is_some_and(|f| f.placeholder), |d| d.text_color(hsla(label_color, 0.5)))
                    .opacity(if s.shown() { shape.label } else { 1. })
                    .map(|d| match spelling {
                        Some(t) => d.flex().children(crate::action::spell(
                            &self.label,
                            |i| vetro_core::action::ease_out((t - i as f32 * LETTER_GAP) / LETTER_TIME),
                            label_color,
                        )),
                        None => d.child(self.label.clone()),
                    }),
            )
            .when(field.is_some(), |d| d.child(chevron(label_color, if s.shown() { shape.label } else { 1. })))
            .on_click(move |_, window, cx| toggle(&click, start, window, cx))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && key.read(cx).is_open() {
                    key.update(cx, |s, _| s.motion.set(false));
                    window.refresh();
                    cx.stop_propagation();
                    return;
                }
                if let Some(keys) = &keys
                    && list_key(&key, keys, event, window, cx)
                {
                    cx.stop_propagation();
                }
            });

        if !s.shown() {
            return div().flex().child(trigger);
        }

        let (anchor, laid) = (state.read(cx).anchor, state.read(cx).surface);
        let (at, corner) = if morphs {
            // Over the button, its middle on the button's.
            let (cx_, cy_) = anchor.center();
            (point(px(cx_), px(cy_ - laid.h / 2.)), gpui::Anchor::TopCenter)
        } else {
            match self.side {
                PopupSide::Below => (point(px(anchor.x), px(anchor.y + anchor.h + self.gap)), gpui::Anchor::TopLeft),
                PopupSide::Above => (point(px(anchor.x), px(anchor.y - self.gap)), gpui::Anchor::BottomLeft),
            }
        };
        let handle = PopupHandle(state.clone());
        let content = (self.content)(&handle, window, cx);
        let radius = self.radius;
        let paint_state = state.clone();
        let glass = canvas(move |bounds, _, cx| paint_state.update(cx, |s, _| s.surface = rect(bounds)), {
            let state = state.clone();
            move |_, _, window, cx| {
                let (shape, moving) = state.update(cx, |s, _| {
                    let dt = s.clock.tick();
                    let moving = s.motion.step(dt, s.reduced);
                    if !moving {
                        s.clock.stop();
                    }
                    (s.motion.shape(s.anchor, s.surface, radius), moving || s.motion.out() < 1. && s.motion.opened())
                });
                let body = Bounds {
                    origin: point(px(shape.cx - shape.hx), px(shape.cy - shape.hy)),
                    size: size(px(2. * shape.hx), px(2. * shape.hy)),
                };
                paint_glass(body, &growing_style(shape.r, shape.card), GlassPage::get(cx), &Motion::default(), window);
                if moving || state.read(cx).motion.shown() {
                    window.request_animation_frame();
                }
            }
        })
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let shadow = if dark_page {
            vec![shadow_of(popup::SURFACE_SHADOW_DARK, shape.content)]
        } else {
            popup::SURFACE_SHADOW.iter().map(|&s| shadow_of(s, shape.content)).collect()
        };
        let surface_dark = dark_tone(&growing_style(radius, 1.), page);
        let out = state.clone();
        let content_h = state.read(cx).content_h;
        let laid = state.read(cx).surface;
        // A popover's content moves with its glass on the way out and in, cut to the glass's shape
        // (its height is measured once laid out, so it can lie outside the flow).
        let cut = morphs && content_h > 0. && laid.w > 0.;
        let (dx, dy) = if morphs && laid.w > 0. {
            let (lx, ly) = laid.center();
            (shape.cx - lx, shape.cy - ly)
        } else {
            (0., 0.)
        };
        let measure = state.clone();
        let probe = canvas(
            move |bounds, _, cx| {
                let h = f32::from(bounds.size.height);
                measure.update(cx, |s, _| {
                    if (s.content_h - h).abs() > 0.5 {
                        s.content_h = h;
                    }
                })
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let padding = self.padding;
        let inner_w = self.width - 2. * padding;
        let body = if cut {
            let (x0, y0) = (shape.cx - shape.hx, shape.cy - shape.hy);
            div().absolute().left(px(x0 - laid.x)).top(px(y0 - laid.y)).w(px(2. * shape.hx)).h(px(2. * shape.hy)).overflow_hidden().child(
                div()
                    .absolute()
                    .left(px(laid.x + padding + dx - x0))
                    .top(px(laid.y + padding + dy - y0))
                    .w(px(inner_w))
                    .opacity(shape.content)
                    .child(content)
                    .child(probe),
            )
        } else {
            div().relative().left(px(dx)).top(px(dy)).opacity(shape.content).child(content).when(morphs, |d| d.child(probe))
        };
        let surface = div()
            .id(SharedString::from(format!("{:?}-surface", self.id)))
            .relative()
            .w(px(self.width))
            .when(cut, |d| d.h(px(content_h + 2. * padding)))
            .p(px(self.padding))
            .rounded(px(radius))
            .shadow(shadow)
            .text_color(if surface_dark { gpui::white() } else { gpui::rgb(0x171717).into() })
            .occlude()
            .child(glass)
            .child(body)
            .on_mouse_down_out(move |event, window, cx| {
                let s = out.read(cx);
                let a = s.anchor;
                let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                // A press on the button is its own: it closes the surface by its click.
                if x >= a.x && x <= a.x + a.w && y >= a.y && y <= a.y + a.h {
                    return;
                }
                out.update(cx, |s, _| s.motion.set(false));
                window.refresh();
            });
        let layer = deferred(anchored().position(at).anchor(corner).snap_to_window_with_margin(px(8.)).child(surface)).with_priority(1);
        div().flex().child(trigger).child(layer)
    }
}

/// The select's chevron: a 16 px `v`, at 60% of the label's colour.
fn chevron(color: Rgb, opacity: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let u = f32::from(bounds.size.width) / 24.;
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x * u), bounds.origin.y + px(y * u));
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
                window.paint_path(path, hsla(color, 0.6 * opacity));
            }
        },
    )
    .flex_none()
    .size(px(16.))
}

fn shadow_of((y, blur, alpha): (f32, f32, f32), k: f32) -> BoxShadow {
    BoxShadow {
        color: gpui::hsla(0., 0., 0., alpha * k),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur / 2.),
        spread_radius: px(0.),
        inset: false,
    }
}

pub type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// One option of a menu.
#[derive(Clone)]
pub struct MenuItem {
    pub label: SharedString,
    pub detail: Option<SharedString>,
    pub disabled: bool,
    /// Painted red: an action that removes or cannot be undone.
    pub destructive: bool,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), detail: None, disabled: false, destructive: false }
    }

    /// A shortcut or a note at the right.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Painted red: an action that removes or cannot be undone.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
}

/// A line of a menu: an option, or a hairline between options.
#[derive(Clone)]
enum Line {
    Item(MenuItem),
    Separator,
}

/// A menu: a button whose glass grows into a list of options that come in one after another.
#[derive(IntoElement)]
pub struct GlassMenu {
    id: ElementId,
    label: SharedString,
    items: Vec<Line>,
    size: ButtonSize,
    side: PopupSide,
    width: f32,
    on_select: Option<SelectHandler>,
}

impl GlassMenu {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: vec![],
            size: ButtonSize::default(),
            side: PopupSide::default(),
            width: 220.,
            on_select: None,
        }
    }

    pub fn item(mut self, item: impl Into<MenuItem>) -> Self {
        self.items.push(Line::Item(item.into()));
        self
    }

    /// A hairline between the options before it and those after it.
    pub fn separator(mut self) -> Self {
        self.items.push(Line::Separator);
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn side(mut self, side: PopupSide) -> Self {
        self.side = side;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl From<&str> for MenuItem {
    fn from(label: &str) -> Self {
        MenuItem::new(label.to_string())
    }
}

impl RenderOnce for GlassMenu {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let items: Vec<&MenuItem> = self.items.iter().filter_map(|l| if let Line::Item(i) = l { Some(i) } else { None }).collect();
        let chooser = self.on_select.clone();
        let keys = KeyOptions {
            labels: items.iter().map(|i| i.label.clone()).collect(),
            enabled: items.iter().map(|i| !i.disabled).collect(),
            start: None,
            choose: Rc::new(move |i, window, cx| {
                if let Some(handler) = &chooser {
                    handler(i, window, cx);
                }
            }),
        };
        let lines = Rc::new(self.items);
        let on_select = self.on_select;
        GlassPopup::new(self.id, self.label, move |handle, _, cx| {
            let out = handle.shown(cx);
            let lit = handle.highlight(cx);
            let dark = GlassPage::get(cx).luma() <= 0.5;
            let n = lines.len();
            let mut option = 0;
            let rows = lines.iter().enumerate().map(|(i, line)| {
                // Each line's place in the queue; options are counted apart for the handler.
                let shown = item_in(out, i, n);
                match line {
                    Line::Separator => div()
                        .mx(px(14.))
                        .my(px(4.))
                        .h(px(1.))
                        .bg(hsla(if dark { Rgb::WHITE } else { Rgb::BLACK }, 0.15 * shown))
                        .into_any_element(),
                    Line::Item(item) => {
                        let index = option;
                        option += 1;
                        let (handle, handler) = (handle.clone(), on_select.clone());
                        let row = menu_row(item, index, shown, dark, lit == Some(index)).when(!item.disabled, |row| {
                            row.on_click(move |_, window, cx| {
                                handle.close(window, cx);
                                if let Some(handler) = &handler {
                                    handler(index, window, cx);
                                }
                            })
                        });
                        row.into_any_element()
                    }
                }
            });
            div().flex().flex_col().children(rows.collect::<Vec<_>>()).into_any_element()
        })
        .size(self.size)
        .side(self.side)
        .width(self.width)
        .surface(24., 6.)
        .keys(keys)
    }
}

/// One option's row: its label, its detail at the right, and the light of the pointer over it
/// (or of the keyboard on it: `lit`).
fn menu_row(item: &MenuItem, index: usize, shown: f32, dark: bool, lit: bool) -> gpui::Stateful<gpui::Div> {
    let red = if dark { Rgb::hex(0xf87171) } else { Rgb::hex(0xdc2626) };
    let mut row = div()
        .id(index)
        .flex()
        .items_center()
        .justify_between()
        .h(px(36.))
        .px(px(12.))
        .rounded(px(18.))
        .text_size(px(14.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .when(item.destructive, |d| d.text_color(hsla(red, 1.)))
        .opacity(shown * if item.disabled { 0.4 } else { 1. })
        .mt(px((1. - shown) * 6.))
        .when(lit, |d| d.bg(if dark { hsla(Rgb::WHITE, 0.1) } else { hsla(Rgb::BLACK, 0.06) }))
        .child(item.label.clone());
    if let Some(detail) = &item.detail {
        row = row.child(div().text_size(px(13.)).opacity(0.5).child(detail.clone()));
    }
    if !item.disabled {
        row = row.cursor_pointer().hover(move |s| s.bg(if dark { hsla(Rgb::WHITE, 0.1) } else { hsla(Rgb::BLACK, 0.06) }));
    }
    row
}

/// A select: a field whose glass grows into the list of its options, as wide as itself. The
/// chosen option is written in the field and set in bold in the list.
#[derive(IntoElement)]
pub struct GlassSelect {
    id: ElementId,
    label: Option<SharedString>,
    options: Vec<MenuItem>,
    selected: Option<usize>,
    placeholder: SharedString,
    width: f32,
    on_change: Option<SelectHandler>,
}

impl GlassSelect {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), label: None, options: vec![], selected: None, placeholder: "".into(), width: 256., on_change: None }
    }

    /// The field's label, above it.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn option(mut self, option: impl Into<MenuItem>) -> Self {
        self.options.push(option.into());
        self
    }

    pub fn options<I: Into<MenuItem>>(mut self, options: impl IntoIterator<Item = I>) -> Self {
        self.options.extend(options.into_iter().map(Into::into));
        self
    }

    /// The chosen option; the app keeps it and sets it again from `on_change`.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// What the field says while nothing is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The field's width in px (256).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for GlassSelect {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let chosen = self.selected.and_then(|i| self.options.get(i)).map(|o| o.label.clone());
        let placeholder = chosen.is_none();
        let chooser = self.on_change.clone();
        let keys = KeyOptions {
            labels: self.options.iter().map(|o| o.label.clone()).collect(),
            enabled: self.options.iter().map(|o| !o.disabled).collect(),
            start: self.selected,
            choose: Rc::new(move |i, window, cx| {
                if let Some(handler) = &chooser {
                    handler(i, window, cx);
                }
            }),
        };
        let options = Rc::new(self.options);
        let (selected, on_change) = (self.selected, self.on_change);
        let dark = GlassPage::get(cx).luma() <= 0.5;
        let popup = GlassPopup::new(self.id, chosen.unwrap_or(self.placeholder), move |handle, _, cx| {
            let out = handle.shown(cx);
            let lit = handle.highlight(cx);
            let dark = GlassPage::get(cx).luma() <= 0.5;
            let n = options.len();
            let rows = options.iter().enumerate().map(|(i, option)| {
                let (handle, handler) = (handle.clone(), on_change.clone());
                menu_row(option, i, item_in(out, i, n), dark, lit == Some(i))
                    .h(px(40.))
                    .px(px(14.))
                    .rounded(px(16.))
                    .text_size(px(15.))
                    .when(selected == Some(i), |row| row.font_weight(gpui::FontWeight::SEMIBOLD))
                    .when(!option.disabled, |row| {
                        row.on_click(move |_, window, cx| {
                            handle.close(window, cx);
                            if let Some(handler) = &handler {
                                handler(i, window, cx);
                            }
                        })
                    })
            });
            div().flex().flex_col().children(rows).into_any_element()
        })
        .field(self.width, placeholder)
        .gap(12.)
        .surface(24., 6.)
        .keys(keys);
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .when_some(self.label, |d, label| {
                d.child(
                    div()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(if dark { gpui::white() } else { gpui::rgb(0x171717).into() })
                        .child(label),
                )
            })
            .child(popup)
    }
}

/// A popover: a button whose glass grows into a card with any content.
pub fn glass_popover(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    content: impl Fn(&PopupHandle, &mut Window, &mut App) -> AnyElement + 'static,
) -> GlassPopup {
    GlassPopup::new(id, label, content).width(300.).surface(28., 18.).morph()
}
