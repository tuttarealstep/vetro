//! GlassSearch: a search field that looks in several layers at once (apps, files, people) and
//! grows down into its results, one body of liquid glass throughout.
//!
//! ```ignore
//! GlassSearch::new("cerca")
//!     .placeholder("Cerca")
//!     .layer(SearchLayer::new("App").item("Note").item("Calendario"))
//!     .layer(SearchLayer::new("File").item(SearchItem::new("Bozza.pdf").description("Documenti")))
//!     .on_action(|layer, item, _, _| println!("{layer} {item}"));
//! ```
//!
//! Typing ranks what every layer holds and the best match completes the text: Tab or → takes it.
//! ↑ and ↓ move through the results, Enter runs the highlighted one and empties the field,
//! Escape empties it. A layer's chip looks in that layer alone; Backspace in the empty field
//! lets it go.
//!
//! A layer can also answer later, from a search of its own: `on_query` tells the app what was
//! typed (and the layer picked), the app marks the layer `loading` while it looks and hands it
//! what it `found` when it has it. Found results are not filtered again, only ranked. While
//! layers are still looking and nothing has answered yet, the field waits with a spinner
//! instead of saying there is nothing.
//!
//! Left empty for a while (`layers_after`, 2 s) under focus or the pointer, the field lets its
//! layers out: up to four bud off its end as droplets, as many as leave it room to type in.
//! Each droplet's icon comes into focus as it lands; pressing one looks in that layer alone.
//! A placeholder that does not fit the field (it is at its narrowest with the droplets out)
//! flows through it without end, fading at both ends.

use std::rc::Rc;
use web_time::{SystemTime, UNIX_EPOCH};

use gpui::{
    App, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, PathBuilder, PathStyle, RenderOnce, SharedString, StrokeOptions,
    StyleRefinement, Styled, Window, canvas, div, point, prelude::*, px,
};
use vetro_core::accordion::bezier;
use vetro_core::search::{
    BudMotion, CLOSING, CORNER, HEIGHT, Hit, OPENING, answered, buds, completion, droplet_count, flow_fade, flow_offset, icon_in,
    rank_found,
};
use vetro_core::{DESIGN_HEIGHT, Motion, Rgb, Spring, build_lens, dark_tone};

use crate::input::{TextEdit, field_style};
use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassPage, paint_lens};

type ActionHandler = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;
type QueryHandler = Rc<dyn Fn(&str, Option<usize>, &mut Window, &mut App)>;

/// One result a layer holds.
#[derive(Clone, Debug)]
pub struct SearchItem {
    pub label: SharedString,
    pub description: Option<SharedString>,
}

impl SearchItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), description: None }
    }

    /// A second, quieter line under the label.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
}

impl From<&str> for SearchItem {
    fn from(label: &str) -> Self {
        SearchItem::new(label.to_string())
    }
}

/// Where the field looks: a name and what it holds.
#[derive(Clone, Debug)]
pub struct SearchLayer {
    pub label: SharedString,
    pub items: Vec<SearchItem>,
    /// What the layer's own search answered for the text: already matched, only ranked.
    pub found: Vec<SearchItem>,
    /// Its own search is still looking.
    pub loading: bool,
    /// What its droplet shows: a glyph (its name's first letter if none).
    pub icon: Option<SharedString>,
}

impl SearchLayer {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), items: vec![], found: vec![], loading: false, icon: None }
    }

    pub fn item(mut self, item: impl Into<SearchItem>) -> Self {
        self.items.push(item.into());
        self
    }

    /// Results its own search answered with (see [`GlassSearch::on_query`]). In `on_action`
    /// they count after the layer's items.
    pub fn found<I: Into<SearchItem>>(mut self, items: impl IntoIterator<Item = I>) -> Self {
        self.found.extend(items.into_iter().map(Into::into));
        self
    }

    /// The glyph its droplet shows (an emoji, a letter, an icon font's character).
    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    fn glyph(&self) -> SharedString {
        self.icon.clone().unwrap_or_else(|| self.label.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into())
    }

    /// Its own search is still looking.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Its `index`-th result: its items, then what it found.
    fn get(&self, index: usize) -> &SearchItem {
        self.items.get(index).unwrap_or_else(|| &self.found[index - self.items.len()])
    }
}

/// What a search field keeps across frames.
pub struct SearchState {
    pub edit: TextEdit,
    /// The layer it looks in alone, if one was picked.
    pub only: Option<usize>,
    pub highlight: usize,
    focus: FocusHandle,
    height: Spring,
    /// The results' own height: the field grows by it.
    content: f32,
    /// The results last shown, with what they said: the field shuts over them, also over
    /// results a layer has since taken back.
    shown: Vec<(Hit, SearchItem, SharedString)>,
    clock: FrameClock,
    pub reduced: bool,
    /// Under the pointer.
    hovered: bool,
    /// How long the empty field has been waited on (s), and whether its layers are out.
    waited: f32,
    apart: bool,
    buds: BudMotion,
    /// The droplets going back in: the field opens once they are (s left).
    melting: f32,
    /// The text's room narrowing for the droplets: from, to, how far (0–1).
    row: (f32, f32, f32),
    /// The field's width as last painted.
    width: Option<f32>,
    /// The text's room (px), the placeholder's width and where each of its characters starts
    /// (byte, x), as last measured; how long it has flowed (s).
    room: f32,
    ph: (f32, Vec<(usize, f32)>),
    ph_key: (SharedString, f32),
    flowed: f32,
}

impl SearchState {
    fn row(&self) -> f32 {
        let (from, to, t) = self.row;
        from + (to - from) * bezier(0.2, 0.8, 0.2, 1., t)
    }
}

#[derive(IntoElement)]
pub struct GlassSearch {
    id: ElementId,
    layers: Vec<SearchLayer>,
    placeholder: SharedString,
    empty: SharedString,
    width: f32,
    refinement: StyleRefinement,
    on_action: Option<ActionHandler>,
    on_query: Option<QueryHandler>,
    layers_after: f32,
}

impl GlassSearch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            layers: vec![],
            placeholder: "".into(),
            empty: "Nessun risultato".into(),
            width: 384.,
            refinement: StyleRefinement::default(),
            on_action: None,
            on_query: None,
            layers_after: buds::LAYERS_AFTER,
        }
    }

    /// How long the empty field waits, under focus or the pointer, before its layers bud off
    /// as droplets (seconds, 2).
    pub fn layers_after(mut self, seconds: f32) -> Self {
        self.layers_after = seconds.max(0.);
        self
    }

    pub fn layer(mut self, layer: SearchLayer) -> Self {
        self.layers.push(layer);
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// What the field says when nothing answers ("Nessun risultato").
    pub fn empty(mut self, empty: impl Into<SharedString>) -> Self {
        self.empty = empty.into();
        self
    }

    /// The field's width in px (384).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// What was typed changed, or the layer it looks in: the place to start the layers' own
    /// searches (and to drop what they found for the text before).
    pub fn on_query(mut self, handler: impl Fn(&str, Option<usize>, &mut Window, &mut App) + 'static) -> Self {
        self.on_query = Some(Rc::new(handler));
        self
    }

    /// A result was chosen: its layer and its index there. The field empties.
    pub fn on_action(mut self, handler: impl Fn(usize, usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }
}

impl Styled for GlassSearch {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.refinement
    }
}

/// The magnifier at the field's start, 20 px.
fn magnifier(color: Rgb) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let u = f32::from(bounds.size.width) / 24.;
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x * u), bounds.origin.y + px(y * u));
            let mut path = PathBuilder::stroke(px(2. * u)).with_style(PathStyle::Stroke(StrokeOptions {
                line_width: 2. * u,
                line_cap: gpui::LineCap::Round,
                ..Default::default()
            }));
            for i in 0..=32 {
                let a = std::f32::consts::TAU * i as f32 / 32.;
                let p = at(11. + 7. * a.cos(), 11. + 7. * a.sin());
                if i == 0 { path.move_to(p) } else { path.line_to(p) }
            }
            path.move_to(at(16.2, 16.2));
            path.line_to(at(21., 21.));
            if let Ok(path) = path.build() {
                window.paint_path(path, hsla(color, 0.6));
            }
        },
    )
    .flex_none()
    .size(px(20.))
}

/// A turning arc in the magnifier's place while layers are still looking, 20 px.
fn spinner(color: Rgb) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let u = f32::from(bounds.size.width) / 24.;
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x * u), bounds.origin.y + px(y * u));
            let phase = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0., |elapsed| (elapsed.as_millis() % 800) as f32 / 800.);
            let start = phase * std::f32::consts::TAU;
            let mut path = PathBuilder::stroke(px(2. * u)).with_style(PathStyle::Stroke(StrokeOptions {
                line_width: 2. * u,
                line_cap: gpui::LineCap::Round,
                ..Default::default()
            }));
            for i in 0..=32 {
                let a = start + 1.5 * std::f32::consts::PI * i as f32 / 32.;
                let p = at(12. + 8. * a.cos(), 12. + 8. * a.sin());
                if i == 0 { path.move_to(p) } else { path.line_to(p) }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, hsla(color, 0.6));
            }
            window.request_animation_frame();
        },
    )
    .flex_none()
    .size(px(20.))
}

/// Tells the app when what was typed, or the layer picked, is not what it was.
fn ask(
    handler: &Option<QueryHandler>,
    state: &gpui::Entity<SearchState>,
    before: (String, Option<usize>),
    window: &mut Window,
    cx: &mut App,
) {
    let s = state.read(cx);
    let now = (s.edit.text.clone(), s.only);
    if now != before
        && let Some(handler) = handler
    {
        handler(&now.0, now.1, window, cx);
    }
}

fn asked(state: &gpui::Entity<SearchState>, cx: &App) -> (String, Option<usize>) {
    let s = state.read(cx);
    (s.edit.text.clone(), s.only)
}

fn chip(label: SharedString, tint: Rgb) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(28.))
        .px(px(10.))
        .rounded(px(14.))
        .bg(hsla(tint, 0.1))
        .text_size(px(13.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .child(label)
}

impl RenderOnce for GlassSearch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| SearchState {
            edit: TextEdit::default(),
            only: None,
            highlight: 0,
            focus: cx.focus_handle(),
            height: Spring::at(HEIGHT),
            content: 0.,
            shown: vec![],
            clock: FrameClock::default(),
            reduced: false,
            hovered: false,
            waited: 0.,
            apart: false,
            buds: BudMotion::default(),
            melting: 0.,
            row: (0., 0., 1.),
            width: None,
            room: 0.,
            ph: (0., vec![]),
            ph_key: (SharedString::default(), 0.),
            flowed: 0.,
        });
        let style = {
            let mut s = field_style();
            s.corner = Some(CORNER);
            s
        };
        let ink = if dark_tone(&style, GlassPage::get(cx)) { Rgb::WHITE } else { Rgb::hex(0x171717) };
        let layers = Rc::new(self.layers);
        let labels: Vec<Vec<String>> =
            layers.iter().map(|l| l.items.iter().chain(&l.found).map(|i| i.label.to_string()).collect()).collect();
        let own: Vec<usize> = layers.iter().map(|l| l.items.len()).collect();

        let (query, only, highlight, focus) = {
            let s = state.read(cx);
            (s.edit.text.clone(), s.only, s.highlight, s.focus.clone())
        };
        let hits = rank_found(&query, &labels, &own, only);
        // Layers still looking: with nothing to show yet the field waits rather than say "nothing".
        let loading = !query.trim().is_empty() && layers.iter().enumerate().any(|(i, l)| l.loading && only.is_none_or(|o| o == i));
        let typed = !query.trim().is_empty() && (!hits.is_empty() || !loading);
        // The layers bud off once the empty field has been waited on, under focus or the pointer.
        let width = state.read(cx).width.unwrap_or(self.width);
        let count = droplet_count(width, layers.len());
        let waitable = (focus.is_focused(window) || state.read(cx).hovered) && query.is_empty() && only.is_none() && count > 0;
        let (apart, melting) = {
            let s = state.read(cx);
            (s.apart, s.melting > 0.)
        };
        let open = typed && !melting;
        let highlight = highlight.min(hits.len().saturating_sub(1));
        state.update(cx, |s, _| {
            s.highlight = highlight;
            if open {
                s.shown = hits.iter().map(|h| (*h, layers[h.layer].get(h.item).clone(), layers[h.layer].label.clone())).collect();
            }
        });
        let shown = state.read(cx).shown.clone();
        let focused = focus.is_focused(window);
        let (before, selected, after) = state.read(cx).edit.parts();
        let caret_first = state.read(cx).edit.anchor.is_some_and(|a| a > state.read(cx).edit.caret);
        let rest = hits
            .first()
            .filter(|_| after.is_empty() && selected.is_empty())
            .and_then(|h| completion(&query, &labels[h.layer][h.item]).map(|c| (c, h.layer)));

        // The text's room and the placeholder in the font it is drawn in, measured as laid out.
        let (measure_room, placeholder) = (state.clone(), self.placeholder.clone());
        let probe = canvas(
            move |bounds, window, cx| {
                let mut style = window.text_style();
                style.font_weight = gpui::FontWeight::NORMAL;
                let font_size = style.font_size.to_pixels(window.rem_size());
                let key = (placeholder.clone(), f32::from(font_size));
                let known = measure_room.read(cx).ph_key == key;
                let ph = (!known).then(|| {
                    // Drawn a character at a time: each starts where the text before it ends, so
                    // a ligature (fi) does not put two of them in one place.
                    let width = |text: &str| {
                        let run = style.to_run(text.len());
                        f32::from(window.text_system().shape_line(text.to_string().into(), font_size, &[run], None).width)
                    };
                    let xs = placeholder.char_indices().map(|(i, _)| (i, width(&placeholder[..i]))).collect();
                    (width(&placeholder), xs)
                });
                measure_room.update(cx, |s, _| {
                    s.room = f32::from(bounds.size.width);
                    if let Some(ph) = ph {
                        s.ph = ph;
                        s.ph_key = key;
                    }
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        // The field's own row: the magnifier, the chosen layer, the text and its completion.
        let caret = || div().flex_none().w(px(1.5)).h(px(20.)).bg(hsla(Rgb::hex(0x3291ff), 1.));
        let (room, (ph_width, ph_xs), flowed) = {
            let s = state.read(cx);
            (s.room, s.ph.clone(), s.flowed)
        };
        let flows = query.is_empty() && ph_width > room + 0.5 && !ph_xs.is_empty();
        let text = if flows {
            // Two copies, sliding by one, each character fading out at the room's ends.
            let shift = flow_offset(ph_width, flowed);
            let placeholder = self.placeholder.clone();
            let glyphs = (0..2).flat_map(|copy| {
                let base = shift + copy as f32 * (ph_width + buds::FLOW_GAP);
                let placeholder = placeholder.clone();
                let xs = ph_xs.clone();
                (0..xs.len()).filter_map(move |i| {
                    let (start, x) = xs[i];
                    let (end, next) = xs.get(i + 1).copied().unwrap_or((placeholder.len(), ph_width));
                    let at = base + x;
                    let seen = flow_fade(at + (next - x) / 2., room);
                    (at + (next - x) > 0. && at < room && seen > 0.).then(|| {
                        div()
                            .absolute()
                            .top_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .left(px(at))
                            .opacity(seen)
                            .child(SharedString::from(placeholder[start..end].to_string()))
                    })
                })
            });
            div()
                .relative()
                .size_full()
                .text_color(hsla(ink, 0.5))
                .font_weight(gpui::FontWeight::NORMAL)
                .children(glyphs)
                .when(focused, |d| d.child(div().absolute().top_0().h_full().flex().items_center().child(caret())))
        } else if query.is_empty() {
            div()
                .flex()
                .items_center()
                .h_full()
                .when(focused, |d| d.child(caret()))
                .child(div().text_color(hsla(ink, 0.5)).font_weight(gpui::FontWeight::NORMAL).child(self.placeholder.clone()))
        } else {
            let mark = div().flex_none().rounded(px(3.)).bg(hsla(Rgb::hex(0x3291ff), 0.28)).child(selected.clone());
            div()
                .flex()
                .items_center()
                .child(before)
                .when(focused && (selected.is_empty() || caret_first), |d| d.child(caret()))
                .when(!selected.is_empty(), |d| d.child(mark))
                .when(focused && !selected.is_empty() && !caret_first, |d| d.child(caret()))
                .child(after)
                .h_full()
                .when_some(rest.clone(), |d, (rest, layer)| {
                    d.child(div().rounded(px(5.)).bg(hsla(ink, 0.15)).child(rest)).child(
                        div()
                            .font_weight(gpui::FontWeight::NORMAL)
                            .opacity(0.5)
                            .child(SharedString::from(format!(" — {}", layers[layer].label))),
                    )
                })
        };
        let field_row = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(HEIGHT))
            .pl(px(16.))
            .pr(px(14. + (count as f32 * (HEIGHT + buds::GAP) + 8. - 14.) * state.read(cx).row()))
            .when(loading, |d| d.child(spinner(ink)))
            .when(!loading, |d| d.child(magnifier(ink)))
            .when_some(only, |d, l| d.child(chip(layers[l].label.clone(), ink)))
            .child(div().relative().flex_1().min_w_0().h_full().overflow_hidden().whitespace_nowrap().child(probe).child(text));

        // The results: a hairline, the layers that answered as chips, and the rows.
        let chips: Vec<usize> = answered(&shown.iter().map(|(h, _, _)| *h).collect::<Vec<_>>());
        let on_action = self.on_action.clone();
        let rows = shown.iter().enumerate().map(|(i, (hit, item, layer_label))| {
            let (pick, handler, hit, query_handler) = (state.clone(), on_action.clone(), *hit, self.on_query.clone());
            div()
                .id(i)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .min_h(px(44.))
                .py(px(6.))
                .px(px(12.))
                .rounded(px(16.))
                .cursor_pointer()
                .when(i == highlight, |d| d.bg(hsla(ink, 0.08)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(15.)).font_weight(gpui::FontWeight::MEDIUM).child(item.label.clone()))
                        .when_some(item.description.clone(), |d, text| d.child(div().text_size(px(13.)).opacity(0.6).child(text))),
                )
                .child(div().flex_none().text_size(px(12.)).opacity(0.5).child(layer_label.clone()))
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    let before = asked(&pick, cx);
                    pick.update(cx, |s, _| {
                        s.edit.set("");
                        s.only = None;
                    });
                    ask(&query_handler, &pick, before, window, cx);
                    if let Some(handler) = &handler {
                        handler(hit.layer, hit.item, window, cx);
                    }
                    cx.stop_propagation();
                    window.refresh();
                })
        });
        let measure = state.clone();
        let chip_row = (chips.len() > 1 && only.is_none()).then(|| {
            div().flex().gap(px(6.)).px(px(12.)).pt(px(10.)).children(chips.iter().map(|&l| {
                let (pick, query_handler) = (state.clone(), self.on_query.clone());
                chip(layers[l].label.clone(), ink).id(("chip", l)).cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    move |_, window, cx| {
                        let before = asked(&pick, cx);
                        pick.update(cx, |s, _| s.only = Some(l));
                        ask(&query_handler, &pick, before, window, cx);
                        cx.stop_propagation();
                        window.refresh();
                    },
                )
            }))
        });
        let body = div()
            .relative()
            .flex()
            .flex_col()
            .child(
                canvas(move |b, _, cx| measure.update(cx, |s, _| s.content = f32::from(b.size.height)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(div().mx(px(16.)).h(px(1.)).bg(hsla(ink, 0.1)))
            .children(chip_row)
            .when(!shown.is_empty(), |d| d.child(div().flex().flex_col().p(px(6.)).children(rows)))
            .when(shown.is_empty(), |d| {
                d.child(div().px(px(16.)).py(px(24.)).flex().justify_center().text_size(px(14.)).opacity(0.6).child(self.empty.clone()))
            });

        // The glass: shaded for the field's height however far it has opened.
        let glass_state = state.clone();
        let layers_after = self.layers_after;
        let glass = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let viewport = window.viewport_size();
                let (moving, shape) = glass_state.update(cx, |s, _| {
                    let dt = s.clock.tick();
                    s.width = Some(f32::from(bounds.size.width));
                    // The droplets: out once the field has been waited on, back in as soon as it is not.
                    s.waited = if waitable { s.waited + dt } else { 0. };
                    let apart = waitable && s.waited >= layers_after;
                    if s.apart && !apart && typed {
                        s.melting = buds::MELT;
                    } else {
                        s.melting = (s.melting - dt).max(0.);
                    }
                    s.apart = apart;
                    let row_to = if apart { 1. } else { 0. };
                    if s.row.1 != row_to {
                        s.row = (s.row(), row_to, 0.);
                    }
                    let row_time = if apart { buds::ROW } else { buds::ROW_BACK };
                    s.row.2 = (s.row.2 + dt / row_time).min(1.);
                    let mut moving = s.row.2 < 1. || s.melting > 0. || (waitable && !apart);
                    if s.reduced {
                        s.buds.settle(count, apart);
                        s.row.2 = 1.;
                    } else if s.buds.step(count, apart, dt) {
                        moving = true;
                    }
                    if flows {
                        s.flowed += dt;
                        moving = moving || !s.reduced;
                    } else {
                        s.flowed = 0.;
                    }

                    let target = if open { HEIGHT + s.content } else { HEIGHT };
                    if s.reduced {
                        s.height.settle(target);
                    }
                    moving |= s.height.step(target, if target > s.height.x { OPENING } else { CLOSING }, dt);
                    if !moving {
                        s.clock.stop();
                    }
                    (moving, s.buds.shape(f32::from(bounds.size.width), f32::from(bounds.size.height)))
                });
                let size_px = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let mut lens = build_lens(
                    &style,
                    size_px,
                    GlassPage::get(cx),
                    (f32::from(viewport.width), f32::from(viewport.height)),
                    &Motion::default(),
                );
                lens.unit = HEIGHT / DESIGN_HEIGHT;
                lens.bevel = (DESIGN_HEIGHT * 0.42).min(CORNER / lens.unit * 1.2);
                lens.reflection = Some(HEIGHT);
                // The body pulls back from its end and the droplets bud off it; the canvas keeps
                // room for the furthest one's swing past its place.
                let (pull, buds_now) = shape;
                if !buds_now.is_empty() {
                    lens.hx -= pull / 2.;
                    lens.body_x = -pull / 2.;
                    lens.droplets = buds_now.iter().filter_map(|b| b.drop).collect();
                    let swing = (buds_now.len() as f32 * (HEIGHT + buds::GAP) * buds::OVERSHOOT).ceil() + 2.;
                    lens.width += 2. * swing;
                    lens.cx += swing;
                }
                paint_lens(bounds, &lens, window);
                if moving {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        // The layers, as droplets at the field's end: each button rides with its droplet, and its
        // glyph fades up, grows from its centre and clears as the droplet lands.
        let (_, shape) = state.read(cx).buds.shape(width, HEIGHT);
        let droplets = shape.into_iter().enumerate().filter(|_| count > 0).map(|(i, bud)| {
            let r = HEIGHT / 2.;
            let centre = width - r - (count - 1 - i) as f32 * (HEIGHT + buds::GAP) + bud.dx;
            let d = HEIGHT * bud.size;
            let (seen, scale, blur) = icon_in(bud.out);
            let (pick, query_handler, click_focus) = (state.clone(), self.on_query.clone(), focus.clone());
            let glyph = layers[i].glyph();
            // The blur, as in the Action Button's letters: faint copies on a spiral that close in.
            let ghosts = (blur > 0.3).then(|| {
                (0..8).map(move |k| {
                    let a = k as f32 * 2.39996;
                    let r = blur * ((k as f32 + 0.5) / 8.).sqrt();
                    div().absolute().left(px(r * a.cos())).top(px(r * a.sin())).opacity(1.5 / 8.).child(glyph.clone())
                })
            });
            div()
                .id(("droplet", i))
                .absolute()
                .top(px(r - d / 2.))
                .left(px(centre - d / 2.))
                .size(px(d))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(d / 2.))
                .when(apart, |d| d.cursor_pointer())
                .child(
                    div()
                        .relative()
                        .text_size(px(20. * scale))
                        .opacity(seen)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .children(ghosts.into_iter().flatten())
                        .child(div().opacity(1. - 0.6 * blur / buds::ICON_BLUR).child(layers[i].glyph())),
                )
                .when(apart, |d| {
                    d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        let before = asked(&pick, cx);
                        pick.update(cx, |s, _| s.only = Some(i));
                        ask(&query_handler, &pick, before, window, cx);
                        window.focus(&click_focus, cx);
                        cx.stop_propagation();
                        window.refresh();
                    })
                })
        });

        let height = state.read(cx).height.x.max(HEIGHT);
        let (keys, click_focus) = (state.clone(), focus.clone());
        let on_action = self.on_action.clone();
        let key_hits = hits.clone();
        let completion_rest = rest.map(|(r, _)| r);
        let query_handler = self.on_query.clone();
        let host = div()
            .id(self.id)
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(height))
            .rounded(px(CORNER))
            .text_size(px(16.))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(hsla(ink, 1.))
            .cursor_text()
            .track_focus(&focus)
            .on_hover({
                let hover = state.clone();
                move |hovered, window, cx| {
                    hover.update(cx, |s, _| s.hovered = *hovered);
                    window.refresh();
                }
            })
            .child(glass)
            .child(div().relative().size_full().overflow_hidden().rounded(px(CORNER)).child(field_row).child(body))
            .children(droplets)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&click_focus, cx);
                window.refresh();
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let before = asked(&keys, cx);
                let key = event.keystroke.key.as_str();
                let n = key_hits.len();
                let handled = match key {
                    "down" if n > 0 => {
                        keys.update(cx, |s, _| s.highlight = (s.highlight + 1) % n);
                        true
                    }
                    "up" if n > 0 => {
                        keys.update(cx, |s, _| s.highlight = (s.highlight + n - 1) % n);
                        true
                    }
                    "escape" => {
                        keys.update(cx, |s, _| s.edit.set(""));
                        true
                    }
                    "enter" => {
                        if let Some(hit) = key_hits.get(highlight).copied() {
                            keys.update(cx, |s, _| {
                                s.edit.set("");
                                s.only = None;
                            });
                            if let Some(handler) = &on_action {
                                handler(hit.layer, hit.item, window, cx);
                            }
                        }
                        true
                    }
                    "tab" | "right" if completion_rest.is_some() => {
                        let rest = completion_rest.clone().unwrap_or_default();
                        keys.update(cx, |s, _| {
                            let full = format!("{}{rest}", s.edit.text);
                            s.edit.set(&full);
                        });
                        true
                    }
                    "backspace" if keys.read(cx).edit.text.is_empty() => {
                        keys.update(cx, |s, _| s.only = None);
                        true
                    }
                    _ => keys.update(cx, |s, cx| {
                        let changed = s.edit.key(event, cx);
                        if changed == Some(true) {
                            s.highlight = 0;
                        }
                        changed.is_some()
                    }),
                };
                if handled {
                    ask(&query_handler, &keys, before, window, cx);
                    cx.stop_propagation();
                    window.refresh();
                }
            });

        let mut root = div().relative().flex_none().w(px(self.width)).h(px(HEIGHT)).child(host);
        root.style().refine(&self.refinement);
        root
    }
}
