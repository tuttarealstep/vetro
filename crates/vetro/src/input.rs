//! GlassInput: a text field of liquid glass whose clear button is a drop of it. While there is
//! text the drop pinches off the field's end; it melts back in as the text goes. A value marked
//! invalid shakes the field from side to side.
//!
//! ```ignore
//! GlassInput::new("email").placeholder("Email").on_change(|text, _, _| println!("{text}"));
//! GlassInput::new("site").start("https://").value("example.com");
//! ```
//!
//! Editing: typing, Backspace and Delete (with Ctrl, a word), the arrows (with Ctrl, by words),
//! Home and End, Shift to select, Ctrl+A, copy, cut and paste; the mouse places the caret, drags
//! a selection, a double click takes a word and a triple click everything. No input method yet.
//! With `error`, a value marked invalid also shows its message in a pill under the field.

use std::rc::Rc;
use web_time::Instant;

use gpui::{
    App, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, PathBuilder, PathStyle, RenderOnce, SharedString, StrokeOptions,
    StyleRefinement, Styled, Window, canvas, div, point, prelude::*, px,
};
use vetro_core::action::{DropletMotion, with_droplet};
use vetro_core::{BendMode, GlassStyle, Material, Motion, Optics, Rgb, build_lens, dark_tone};

use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassPage, paint_lens};

/// Apart, the body ends this far from the field's end (× its height): the drop and its gap.
const APART: f32 = 1.25;
/// The shake of a value that fails its check: these steps (px) in this long (s), each step on an ease-in.
const SHAKE: [f32; 6] = [0., -2., 2., -2., 2., 0.];
const SHAKE_TIME: f32 = 0.2;

/// The error pill (Liquid Glass UI's `INPUT_ERROR`): it rises 20 px in on a spring with a little
/// bounce, stays 2 s, and goes 20 px up and out in 0.3 s.
const PILL_RISE: f32 = 20.;
const PILL_STAY: f32 = 2.;
const PILL_LEAVE: f32 = 0.3;
const PILL_OMEGA: f32 = 2. * std::f32::consts::PI / (0.2 * 1.2);
const PILL_ZETA: f32 = 0.8;

/// How far the pill has come in, `t` s after it started (overshoots a little past 1).
fn pill_in(t: f32) -> f32 {
    let wd = PILL_OMEGA * (1. - PILL_ZETA * PILL_ZETA).sqrt();
    let e = (-PILL_ZETA * PILL_OMEGA * t).exp();
    1. - e * ((wd * t).cos() + PILL_ZETA * PILL_OMEGA / wd * (wd * t).sin())
}

type ChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// 32, 40 or 48 px tall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum InputSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl InputSize {
    /// Height, padding at each end, text size.
    fn metrics(self) -> (f32, f32, f32) {
        match self {
            InputSize::Small => (32., 12., 13.),
            InputSize::Medium => (40., 16., 14.),
            InputSize::Large => (48., 18., 16.),
        }
    }
}

/// The field's glass (Search's in Liquid Glass UI): a button's glass with a frosted face that
/// takes a quarter of the light, a hairline of dark on its edge, vivid colour through it and a
/// card's shadow.
pub fn field_style() -> GlassStyle {
    GlassStyle {
        material: Material::Clear,
        tint: 0.74,
        blur: 3.5,
        corner: None,
        swell: false,
        optics: Optics {
            outline_color: Some(Rgb::BLACK),
            outline_alpha: Some(0.13),
            outline_width: Some(0.85),
            inner: Some(0.25),
            reflection: Some(0.25),
            caustic: Some(0.25),
            rim: Some(0.75),
            mirror: Some(0.25),
            saturation: Some(2.),
            shadow: Some(1.74),
            shadow_softness: Some(4.17),
            shadow_offset: Some(1.82),
            shadow_flush: Some(true),
            bend_mode: BendMode::Edge,
            ..Optics::default()
        },
    }
}

/// A line of text being edited: the text, the caret and the selection, and the keys that change
/// them.
#[derive(Clone, Debug, Default)]
pub struct TextEdit {
    pub text: String,
    /// The caret, in characters from the start.
    pub caret: usize,
    /// The other end of the selection (characters), when there is one.
    pub anchor: Option<usize>,
}

/// The character under a window x, in the text as last painted.
fn char_at_x(state: &InputState, x: f32, window: &Window) -> usize {
    let Some((font, size)) = state.font.clone() else { return state.edit.caret };
    let text = state.edit.text.clone();
    if text.is_empty() {
        return 0;
    }
    let run = gpui::TextRun { len: text.len(), font, color: gpui::black(), background_color: None, underline: None, strikethrough: None };
    let line = window.text_system().shape_line(text.into(), size, &[run], None);
    state.edit.char_at_byte(line.closest_index_for_x(px(x - state.line_x)))
}

/// What a field keeps across frames.
pub struct InputState {
    pub edit: TextEdit,
    given: Option<String>,
    focus: FocusHandle,
    drop: DropletMotion,
    clock: FrameClock,
    shaken: Option<Instant>,
    was_invalid: bool,
    /// Where the text starts in the window, and the font it is drawn in, as last painted.
    line_x: f32,
    font: Option<(gpui::Font, gpui::Pixels)>,
    /// A mouse button is down in the text: moving it selects.
    selecting: bool,
    /// The error pill: when it came in, and when it started to go.
    error_in: Option<Instant>,
    error_out: Option<Instant>,
    pub reduced: bool,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl TextEdit {
    pub fn set(&mut self, text: &str) {
        self.text = text.to_string();
        self.caret = self.text.chars().count();
        self.anchor = None;
    }

    fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// The selection as a range of characters, if it is not empty.
    pub fn selection(&self) -> Option<std::ops::Range<usize>> {
        let a = self.anchor?;
        (a != self.caret).then(|| a.min(self.caret)..a.max(self.caret))
    }

    /// The selected text.
    pub fn selected(&self) -> Option<String> {
        let r = self.selection()?;
        Some(self.text[self.byte(r.start)..self.byte(r.end)].to_string())
    }

    /// The text before the caret and after it.
    pub fn halves(&self) -> (String, String) {
        let at = self.byte(self.caret);
        (self.text[..at].to_string(), self.text[at..].to_string())
    }

    /// The text before the selection, the selection and the text after it (the caret's halves
    /// with nothing between when nothing is selected).
    pub fn parts(&self) -> (String, String, String) {
        let r = self.selection().unwrap_or(self.caret..self.caret);
        let (a, b) = (self.byte(r.start), self.byte(r.end));
        (self.text[..a].to_string(), self.text[a..b].to_string(), self.text[b..].to_string())
    }

    fn byte(&self, chars: usize) -> usize {
        self.text.char_indices().nth(chars).map_or(self.text.len(), |(i, _)| i)
    }

    /// The character index of a byte index (as text shaping gives it).
    pub fn char_at_byte(&self, byte: usize) -> usize {
        self.text.char_indices().take_while(|(i, _)| *i < byte).count()
    }

    /// Moves the caret; with `extend` the selection grows from where it was.
    pub fn move_to(&mut self, at: usize, extend: bool) {
        let at = at.min(self.len());
        if extend {
            self.anchor.get_or_insert(self.caret);
        } else {
            self.anchor = None;
        }
        self.caret = at;
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.caret = self.len();
    }

    /// Selects the word around a character (a double click).
    pub fn select_word(&mut self, at: usize) {
        let chars: Vec<char> = self.text.chars().collect();
        let at = at.min(chars.len());
        let word = |i: usize| chars.get(i).is_some_and(|&c| is_word(c));
        let (mut a, mut b) = (at, at);
        if word(at) || (at > 0 && word(at - 1)) {
            while a > 0 && word(a - 1) {
                a -= 1;
            }
            while word(b) {
                b += 1;
            }
        }
        self.anchor = Some(a);
        self.caret = b;
    }

    /// The start of the word before the caret, or the end of the word after it.
    fn word_from(&self, forward: bool) -> usize {
        let chars: Vec<char> = self.text.chars().collect();
        let mut i = self.caret;
        if forward {
            while i < chars.len() && !is_word(chars[i]) {
                i += 1;
            }
            while i < chars.len() && is_word(chars[i]) {
                i += 1;
            }
        } else {
            while i > 0 && !is_word(chars[i - 1]) {
                i -= 1;
            }
            while i > 0 && is_word(chars[i - 1]) {
                i -= 1;
            }
        }
        i
    }

    /// Removes the selection. Returns whether there was one.
    fn delete_selection(&mut self) -> bool {
        let Some(r) = self.selection() else {
            self.anchor = None;
            return false;
        };
        let (a, b) = (self.byte(r.start), self.byte(r.end));
        self.text.replace_range(a..b, "");
        self.caret = r.start;
        self.anchor = None;
        true
    }

    fn insert(&mut self, text: &str) {
        self.delete_selection();
        let at = self.byte(self.caret);
        let clean: String = text.chars().filter(|c| !c.is_control()).collect();
        self.text.insert_str(at, &clean);
        self.caret += clean.chars().count();
    }

    /// Applies a key. Returns whether the text changed, or `None` if the key is not the field's.
    pub fn key(&mut self, event: &KeyDownEvent, cx: &mut App) -> Option<bool> {
        let k = &event.keystroke;
        let command = k.modifiers.control || k.modifiers.platform;
        let shift = k.modifiers.shift;
        let len = self.len();
        let selected = self.selection().is_some();
        match k.key.as_str() {
            "backspace" | "delete" if selected => Some(self.delete_selection()),
            "backspace" if self.caret > 0 => {
                let from = if command || k.modifiers.alt { self.word_from(false) } else { self.caret - 1 };
                let (a, b) = (self.byte(from), self.byte(self.caret));
                self.text.replace_range(a..b, "");
                self.caret = from;
                self.anchor = None;
                Some(true)
            }
            "delete" if self.caret < len => {
                let to = if command || k.modifiers.alt { self.word_from(true) } else { self.caret + 1 };
                let (a, b) = (self.byte(self.caret), self.byte(to));
                self.text.replace_range(a..b, "");
                self.anchor = None;
                Some(true)
            }
            "backspace" | "delete" => Some(false),
            "left" => {
                let to = match self.selection() {
                    Some(r) if !shift && !command => r.start,
                    _ if command || k.modifiers.alt => self.word_from(false),
                    _ => self.caret.saturating_sub(1),
                };
                self.move_to(to, shift);
                Some(false)
            }
            "right" => {
                let to = match self.selection() {
                    Some(r) if !shift && !command => r.end,
                    _ if command || k.modifiers.alt => self.word_from(true),
                    _ => self.caret + 1,
                };
                self.move_to(to, shift);
                Some(false)
            }
            "home" => {
                self.move_to(0, shift);
                Some(false)
            }
            "end" => {
                self.move_to(len, shift);
                Some(false)
            }
            "a" if command => {
                self.select_all();
                Some(false)
            }
            "c" | "x" if command => {
                let Some(text) = self.selected() else { return Some(false) };
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                Some(k.key == "x" && self.delete_selection())
            }
            "v" if command => {
                let pasted = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
                let had = self.delete_selection();
                self.insert(&pasted.replace(['\n', '\r'], " "));
                Some(had || !pasted.is_empty())
            }
            _ => match &k.key_char {
                Some(typed) if !command && !k.modifiers.alt => {
                    self.insert(typed);
                    Some(true)
                }
                _ => None,
            },
        }
    }
}

impl InputState {
    /// The error pill now: its offset (px) and opacity, or `None` when it is not there.
    fn pill(&self, stay: f32) -> Option<(f32, f32)> {
        let came = self.error_in?.elapsed().as_secs_f32();
        let left = self.error_out.map(|o| o.elapsed().as_secs_f32()).or((stay > 0. && came > stay).then_some(came - stay));
        if let Some(t) = left {
            let t = (t / PILL_LEAVE).min(1.);
            if t >= 1. {
                return None;
            }
            let e = 1. - (1. - t) * (1. - t);
            return Some((-PILL_RISE * e, 1. - e));
        }
        if self.reduced {
            return Some((0., (came / 0.15).min(1.)));
        }
        Some((PILL_RISE * (1. - pill_in(came)), (came / 0.1).min(1.)))
    }

    /// How far the field is pushed sideways by a shake now (px).
    fn shake(&self) -> Option<f32> {
        let t = self.shaken?.elapsed().as_secs_f32() / SHAKE_TIME;
        if t >= 1. {
            return None;
        }
        let steps = SHAKE.len() - 1;
        let at = t * steps as f32;
        let i = (at as usize).min(steps - 1);
        let f = at - i as f32;
        Some(SHAKE[i] + (SHAKE[i + 1] - SHAKE[i]) * f * f)
    }
}

#[derive(IntoElement)]
pub struct GlassInput {
    id: ElementId,
    value: Option<String>,
    placeholder: SharedString,
    start: Option<SharedString>,
    end: Option<SharedString>,
    size: InputSize,
    width: f32,
    clearable: bool,
    invalid: bool,
    error: Option<SharedString>,
    error_for: f32,
    disabled: bool,
    style: GlassStyle,
    refinement: StyleRefinement,
    on_change: Option<ChangeHandler>,
    on_submit: Option<ChangeHandler>,
}

impl GlassInput {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            placeholder: "".into(),
            start: None,
            end: None,
            size: InputSize::default(),
            width: 288.,
            clearable: true,
            invalid: false,
            error: None,
            error_for: PILL_STAY,
            disabled: false,
            style: field_style(),
            refinement: StyleRefinement::default(),
            on_change: None,
            on_submit: None,
        }
    }

    /// The text; the field follows it when it changes, and keeps its own edits between.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Inside the glass, before the text (`https://`). Not part of the value.
    pub fn start(mut self, start: impl Into<SharedString>) -> Self {
        self.start = Some(start.into());
        self
    }

    /// Inside the glass, after the text (`.com`), before the drop.
    pub fn end(mut self, end: impl Into<SharedString>) -> Self {
        self.end = Some(end.into());
        self
    }

    pub fn size(mut self, size: InputSize) -> Self {
        self.size = size;
        self
    }

    /// The field's width in px (288).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// A clear button that pinches off the field's end while there is text (true).
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// The value fails its check: the field shakes each time this turns true.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// The message of a value that fails its check: a pill that rises in under the field each
    /// time `invalid` turns true, and goes up and out after a while.
    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// How long the error pill stays, in seconds (2); `0` keeps it while the value is invalid.
    pub fn error_for(mut self, seconds: f32) -> Self {
        self.error_for = seconds.max(0.);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Glass in a colour of its own instead of the frosted field.
    pub fn tinted(mut self, color: Rgb) -> Self {
        self.style.material = Material::Tinted(color);
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Enter in the field.
    pub fn on_submit(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }
}

impl Styled for GlassInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.refinement
    }
}

/// The clear button's cross, 16 px.
fn paint_cross(center: gpui::Point<gpui::Pixels>, color: Rgb, alpha: f32, scale: f32, window: &mut Window) {
    let r = 4.5 * scale;
    let mut path = PathBuilder::stroke(px(1.75)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: 1.75,
        line_cap: gpui::LineCap::Round,
        ..Default::default()
    }));
    path.move_to(point(center.x - px(r), center.y - px(r)));
    path.line_to(point(center.x + px(r), center.y + px(r)));
    path.move_to(point(center.x + px(r), center.y - px(r)));
    path.line_to(point(center.x - px(r), center.y + px(r)));
    if let Ok(path) = path.build() {
        window.paint_path(path, hsla(color, alpha));
    }
}

impl RenderOnce for GlassInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| InputState {
            edit: TextEdit::default(),
            given: None,
            focus: cx.focus_handle(),
            drop: DropletMotion { drop: vetro_core::Spring::at(0.), closing: 1. },
            clock: FrameClock::default(),
            shaken: None,
            was_invalid: false,
            line_x: 0.,
            font: None,
            selecting: false,
            error_in: None,
            error_out: None,
            reduced: false,
        });
        let (value, invalid, has_error) = (self.value.clone(), self.invalid, self.error.is_some());
        state.update(cx, |s, _| {
            if value.is_some() && value != s.given {
                s.edit.set(value.as_deref().unwrap_or_default());
                s.given = value;
            }
            if invalid && !s.was_invalid {
                if !s.reduced {
                    s.shaken = Some(Instant::now());
                }
                if has_error {
                    s.error_in = Some(Instant::now());
                    s.error_out = None;
                }
            }
            // A pill that stays while the value is wrong goes once it is right.
            if !invalid && s.was_invalid && s.error_in.is_some() && s.error_out.is_none() {
                s.error_out = Some(Instant::now());
            }
            s.was_invalid = invalid;
        });

        let (height, pad, text_size) = self.size.metrics();
        let page = GlassPage::get(cx);
        let ink = if dark_tone(&self.style, page) { Rgb::WHITE } else { Rgb::hex(0x171717) };
        let s = state.read(cx);
        let focused = s.focus.is_focused(window);
        let (text, focus, shake) = (s.edit.text.clone(), s.focus.clone(), s.shake().unwrap_or(0.));
        let out = self.clearable && !text.is_empty() && !self.disabled;
        let error_for = self.error_for;
        let pill = s.pill(error_for);
        let apart = s.drop.drop.x.clamp(0., 1.);

        let style = self.style;
        let glass_state = state.clone();
        let glass = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let viewport = window.viewport_size();
                let size_px = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let (drop, moving) = glass_state.update(cx, |s, _| {
                    let dt = s.clock.tick();
                    let moving = s.drop.step(out, dt, s.reduced) || s.shake().is_some() || s.pill(error_for).is_some();
                    if !moving {
                        s.clock.stop();
                    }
                    (s.drop, moving)
                });
                let motion = Motion::default();
                let mut lens =
                    build_lens(&style, size_px, GlassPage::get(cx), (f32::from(viewport.width), f32::from(viewport.height)), &motion);
                with_droplet(&mut lens, size_px, &motion, &drop);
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

        // The text, with the caret at its end of the selection.
        let (before, selected, after) = s.edit.parts();
        let caret_first = s.edit.anchor.is_some_and(|a| a > s.edit.caret);
        let caret_bar = || div().flex_none().w(px(1.5)).h(px(text_size + 4.)).bg(hsla(Rgb::hex(0x3291ff), 1.));
        let probe_state = state.clone();
        // Measures where the text starts and the font it is drawn in, for the mouse.
        let probe = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let style = window.text_style();
                let font = (style.font(), style.font_size.to_pixels(window.rem_size()));
                probe_state.update(cx, |s, _| {
                    s.line_x = f32::from(bounds.origin.x);
                    s.font = Some(font);
                });
            },
        )
        .absolute()
        .size_full();
        let line = if text.is_empty() {
            div()
                .relative()
                .flex()
                .items_center()
                .child(probe)
                .when(focused, |d| d.child(caret_bar()))
                .child(div().text_color(hsla(ink, 0.5)).font_weight(gpui::FontWeight::NORMAL).child(self.placeholder.clone()))
        } else {
            let mark =
                div().flex_none().rounded(px(3.)).bg(hsla(Rgb::hex(0x3291ff), if focused { 0.28 } else { 0.14 })).child(selected.clone());
            div()
                .relative()
                .flex()
                .items_center()
                .child(probe)
                .child(before)
                .when(focused && (selected.is_empty() || caret_first), |d| d.child(caret_bar()))
                .when(!selected.is_empty(), |d| d.child(mark))
                .when(focused && !selected.is_empty() && !caret_first, |d| d.child(caret_bar()))
                .child(after)
        };

        let cross_state = state.clone();
        let drop = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let t = cross_state.read(cx).drop.drop.x.clamp(0., 1.);
                // The cross comes in once the drop has pinched off.
                let shown = ((t - 0.5) / 0.5).clamp(0., 1.);
                if shown > 0. {
                    paint_cross(bounds.center(), ink, 0.7 * shown, 0.4 + 0.6 * shown, window);
                }
            },
        )
        .absolute()
        .top_0()
        .right_0()
        .w(px(height))
        .h(px(height));

        let (on_change, on_submit) = (self.on_change.clone(), self.on_submit.clone());
        let (keys, click_focus, clear_state) = (state.clone(), focus.clone(), state.clone());
        let (mouse_down, mouse_move, mouse_up, mouse_out) = (state.clone(), state.clone(), state.clone(), state.clone());
        let clear_change = self.on_change.clone();
        let disabled = self.disabled;
        let mut field = div()
            .id(self.id)
            .relative()
            .left(px(shake))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .w(px(self.width))
            .h(px(height))
            .pl(px(pad))
            .pr(px(pad + (height * APART - pad / 2.) * apart))
            .rounded_full()
            .text_size(px(text_size))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(hsla(ink, 1.))
            .whitespace_nowrap()
            .when(disabled, |d| d.opacity(0.4))
            .when(!disabled, |d| d.cursor_text().track_focus(&focus))
            .child(glass)
            .when_some(self.start, |d, start| d.child(div().flex_none().opacity(0.6).child(start)))
            .child(div().flex_1().min_w_0().overflow_hidden().child(line))
            .when_some(self.end, |d, end| d.child(div().flex_none().opacity(0.6).child(end)))
            .when(self.clearable, |d| {
                d.child(drop).child(div().id("clear").absolute().top_0().right_0().w(px(height)).h(px(height)).when(out, |b| {
                    b.cursor_pointer().on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        clear_state.update(cx, |s, _| s.edit.set(""));
                        if let Some(handler) = &clear_change {
                            handler("", window, cx);
                        }
                        cx.stop_propagation();
                        window.refresh();
                    })
                }))
            });
        if let (Some((y, alpha)), Some(message)) = (pill, self.error.clone()) {
            field = field.child(
                div().absolute().left_0().right_0().top(px(height + 4. + y)).flex().justify_center().opacity(alpha).child(
                    div()
                        .px(px(14.))
                        .py(px(6.))
                        .rounded_full()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::NORMAL)
                        .bg(gpui::rgba(0xce2c3c1f))
                        .text_color(gpui::rgb(0xa12d39))
                        .child(message),
                ),
            );
        }
        if !disabled {
            field = field
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    window.focus(&click_focus, cx);
                    let x = f32::from(event.position.x);
                    mouse_down.update(cx, |s, _| {
                        let at = char_at_x(s, x, window);
                        match event.click_count {
                            2 => s.edit.select_word(at),
                            n if n >= 3 => s.edit.select_all(),
                            _ => s.edit.move_to(at, event.modifiers.shift),
                        }
                        s.selecting = event.click_count == 1;
                    });
                    window.refresh();
                })
                .on_mouse_move(move |event, window, cx| {
                    if !mouse_move.read(cx).selecting {
                        return;
                    }
                    let x = f32::from(event.position.x);
                    mouse_move.update(cx, |s, _| {
                        let at = char_at_x(s, x, window);
                        s.edit.move_to(at, true);
                    });
                    window.refresh();
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| mouse_up.update(cx, |s, _| s.selecting = false))
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| mouse_out.update(cx, |s, _| s.selecting = false))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" {
                        let text = keys.read(cx).edit.text.clone();
                        if let Some(handler) = &on_submit {
                            handler(&text, window, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    let changed = keys.update(cx, |s, cx| s.edit.key(event, cx));
                    let Some(changed) = changed else { return };
                    cx.stop_propagation();
                    if changed && let Some(handler) = &on_change {
                        let text = keys.read(cx).edit.text.clone();
                        handler(&text, window, cx);
                    }
                    window.refresh();
                });
        }
        field.style().refine(&self.refinement);
        field
    }
}
