//! GlassDateReel: a date and time picker of wheels that turn through one band across them.
//!
//! ```text
//!   Sep   24   2026    8   55   AM
//! ( Oct   25   2027    9   00   PM )   ← the band: one quiet fill across every reel
//!   Nov   26   2028   10   05
//! ```
//!
//! Flick a reel and it glides on and lands on an entry; drag it past its first or last entry and
//! it stretches and comes back; a tap above or below the band turns that entry in; the wheel
//! turns it too. Up and Down step the reel that has the keyboard, Left and Right move between
//! reels, and digits typed in a row set it (moving on once it can take no more). The month, the day, the hour and the minute go round; the year and AM/PM end.
//!
//! ```ignore
//! GlassDateReel::new("send-at")
//!     .value(ReelDate::parse("2026-12-10T09:00").unwrap())
//!     .minute_step(5)
//!     .on_change(|date, _, _| println!("{}", date.iso(true, true)));
//! ```

use std::rc::Rc;
use web_time::Instant;

use gpui::{
    App, Bounds, DispatchPhase, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels,
    RenderOnce, ScrollEvent, SharedString, Window, canvas, div, prelude::*, px,
};
use vetro_core::reel::{REVEAL, ROW, ReelDate, ReelMotion, ReelSpec, SET, SIDE, SPRING, STAGGER, days_in, height, row_look, typed_value};
use vetro_core::{Rgb, control_tokens};

use crate::knob::{FrameClock, hsla};
use crate::layer::GlassPage;

/// Which reels: date and time, the date alone, or the time alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReelMode {
    #[default]
    DateTime,
    Date,
    Time,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Month,
    Day,
    Year,
    Hour,
    Minute,
    Period,
}

/// The text size of the rows (the kit's `text-lg`).
const TEXT: f32 = 18.;
const ENGLISH_MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

type ChangeHandler = Rc<dyn Fn(ReelDate, &mut Window, &mut App)>;

/// The picker's options that decide its reels.
#[derive(Clone, PartialEq)]
struct Layout {
    mode: ReelMode,
    day_first: bool,
    twelve: bool,
    minute_step: u32,
    years: (i32, i32),
}

impl Layout {
    fn kinds(&self) -> Vec<Kind> {
        let mut kinds = vec![];
        if self.mode != ReelMode::Time {
            if self.day_first {
                kinds.extend([Kind::Day, Kind::Month, Kind::Year]);
            } else {
                kinds.extend([Kind::Month, Kind::Day, Kind::Year]);
            }
        }
        if self.mode != ReelMode::Date {
            kinds.extend([Kind::Hour, Kind::Minute]);
            if self.twelve {
                kinds.push(Kind::Period);
            }
        }
        kinds
    }

    fn spec(&self, kind: Kind, date: ReelDate) -> ReelSpec {
        match kind {
            Kind::Month => ReelSpec { min: 1, count: 12, step: 1, cyclic: true },
            Kind::Day => ReelSpec { min: 1, count: days_in(date.year, date.month) as i32, step: 1, cyclic: true },
            Kind::Year => ReelSpec { min: self.years.0, count: self.years.1 - self.years.0 + 1, step: 1, cyclic: false },
            Kind::Hour if self.twelve => ReelSpec { min: 1, count: 12, step: 1, cyclic: true },
            Kind::Hour => ReelSpec { min: 0, count: 24, step: 1, cyclic: true },
            Kind::Minute => {
                let step = self.minute_step.max(1) as i32;
                ReelSpec { min: 0, count: 60 / step, step, cyclic: true }
            }
            Kind::Period => ReelSpec { min: 0, count: 2, step: 1, cyclic: false },
        }
    }

    /// The value a reel shows for a date.
    fn value_of(&self, kind: Kind, date: ReelDate) -> i32 {
        match kind {
            Kind::Month => date.month as i32,
            Kind::Day => date.day as i32,
            Kind::Year => date.year,
            Kind::Hour if self.twelve => ((date.hour + 11) % 12 + 1) as i32,
            Kind::Hour => date.hour as i32,
            Kind::Minute => date.minute as i32,
            Kind::Period => (date.hour >= 12) as i32,
        }
    }

    /// The date with one reel's value changed.
    fn with(&self, kind: Kind, value: i32, mut date: ReelDate) -> ReelDate {
        let pm = date.hour >= 12;
        match kind {
            Kind::Month => date.month = value as u32,
            Kind::Day => date.day = value as u32,
            Kind::Year => date.year = value,
            Kind::Hour if self.twelve => date.hour = value as u32 % 12 + if pm { 12 } else { 0 },
            Kind::Hour => date.hour = value as u32,
            Kind::Minute => date.minute = value as u32,
            Kind::Period => date.hour = date.hour % 12 + if value == 1 { 12 } else { 0 },
        }
        date.clamped()
    }
}

/// What a date reel keeps across frames.
pub struct DateReelState {
    pub value: ReelDate,
    given: Option<ReelDate>,
    layout: Option<Layout>,
    reels: Vec<(Kind, ReelMotion)>,
    /// The reel the keyboard turns.
    active: usize,
    dragging: Option<usize>,
    /// The keyboard was used last: the reel it turns shows a ring.
    keyed: bool,
    /// Digits typed into the active reel, and when the last came.
    typed: String,
    typed_at: Option<Instant>,
    /// When the way in started (None: not yet, or no way in).
    intro: Option<Instant>,
    played: bool,
    epoch: Instant,
    /// The picker as last painted.
    bounds: Option<Bounds<Pixels>>,
    clock: FrameClock,
    focus: FocusHandle,
    pub reduced: bool,
}

impl DateReelState {
    fn now(&self) -> f32 {
        self.epoch.elapsed().as_secs_f32()
    }

    /// Builds the reels for a layout, resting on `value`.
    fn rebuild(&mut self, layout: Layout) {
        self.reels =
            layout.kinds().into_iter().map(|k| (k, ReelMotion::new(layout.spec(k, self.value), layout.value_of(k, self.value)))).collect();
        self.active = self.active.min(self.reels.len().saturating_sub(1));
        self.layout = Some(layout);
    }

    /// Turns every reel that differs to `value`, one after another, on `pace`. With `keep_user`
    /// a reel on its way to an entry the user chose keeps going there.
    fn turn_all(&mut self, pace: vetro_core::SpringConfig, keep_user: bool) {
        let Some(layout) = self.layout.clone() else { return };
        self.refresh_days(&layout);
        let mut order = 0;
        for (kind, reel) in &mut self.reels {
            if keep_user && reel.choosing() {
                continue;
            }
            if reel.turn_to(layout.value_of(*kind, self.value), order as f32 * STAGGER, pace) {
                order += 1;
            }
        }
    }

    /// A month or a year that changes the days changes the day reel's entries.
    fn refresh_days(&mut self, layout: &Layout) {
        let value = self.value;
        for (kind, reel) in &mut self.reels {
            if *kind == Kind::Day {
                let spec = layout.spec(Kind::Day, value);
                if reel.spec != spec {
                    reel.spec = spec;
                    if reel.phase == vetro_core::reel::Phase::Rest {
                        *reel = ReelMotion::new(spec, value.day as i32);
                    }
                }
            }
        }
    }

    /// A reel the user turned landed on `value`: the date changes. Returns the new date.
    fn commit(&mut self, kind: Kind, value: i32) -> Option<ReelDate> {
        let layout = self.layout.clone()?;
        let next = layout.with(kind, value, self.value);
        if next == self.value {
            return None;
        }
        self.value = next;
        // A shorter month can move the day; the others follow on the spring a release lands on.
        self.turn_all(SPRING, true);
        Some(next)
    }

    fn step(&mut self) -> (bool, Vec<(Kind, i32)>) {
        let dt = self.clock.tick();
        let mut moving = false;
        let mut landed = vec![];
        for (kind, reel) in &mut self.reels {
            let (m, value) = reel.step(dt, self.reduced);
            moving |= m;
            if let Some(v) = value {
                landed.push((*kind, v));
            }
        }
        if let Some(start) = self.intro {
            moving |= start.elapsed().as_secs_f32() < REVEAL + STAGGER * self.reels.len() as f32;
        }
        if !moving {
            self.clock.stop();
        }
        (moving, landed)
    }

    /// The fade of reel `order` on its way in.
    fn reveal(&self, order: usize) -> f32 {
        match self.intro {
            None if self.played => 1.,
            None => 0.,
            Some(start) => {
                let t = ((start.elapsed().as_secs_f32() - order as f32 * STAGGER) / REVEAL).clamp(0., 1.);
                1. - (1. - t).powi(3)
            }
        }
    }
}

#[derive(IntoElement)]
pub struct GlassDateReel {
    id: ElementId,
    value: Option<ReelDate>,
    mode: ReelMode,
    day_first: bool,
    twelve: bool,
    minute_step: u32,
    years: (i32, i32),
    months: Vec<SharedString>,
    periods: [SharedString; 2],
    intro: bool,
    disabled: bool,
    on_change: Option<ChangeHandler>,
    unavailable: Option<Rc<dyn Fn(ReelDate) -> bool>>,
}

impl GlassDateReel {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            mode: ReelMode::default(),
            day_first: false,
            twelve: false,
            minute_step: 1,
            years: (1926, 2046),
            months: ENGLISH_MONTHS.iter().map(|m| SharedString::from(*m)).collect(),
            periods: ["AM".into(), "PM".into()],
            intro: true,
            disabled: false,
            on_change: None,
            unavailable: None,
        }
    }

    /// The date it shows. When it changes from the last one given the reels turn to it.
    pub fn value(mut self, value: ReelDate) -> Self {
        self.value = Some(value);
        self
    }

    pub fn mode(mut self, mode: ReelMode) -> Self {
        self.mode = mode;
        self
    }

    /// Day, month, year (Italian order) instead of month, day, year.
    pub fn day_first(mut self, day_first: bool) -> Self {
        self.day_first = day_first;
        self
    }

    /// A 12-hour clock with an AM/PM reel (24 hours by default).
    pub fn twelve_hours(mut self, twelve: bool) -> Self {
        self.twelve = twelve;
        self
    }

    /// Minutes between two entries of the minute reel: 1 (default), 5, 10, 15 or 30.
    pub fn minute_step(mut self, step: u32) -> Self {
        self.minute_step = step.clamp(1, 30);
        self
    }

    /// The first and last year of the year reel.
    pub fn years(mut self, first: i32, last: i32) -> Self {
        self.years = (first.min(last), first.max(last));
        self
    }

    /// The months' short names, January first (English by default).
    pub fn month_names(mut self, names: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        let names: Vec<SharedString> = names.into_iter().map(Into::into).collect();
        if names.len() == 12 {
            self.months = names;
        }
        self
    }

    /// The names of the morning and the afternoon on a 12-hour clock.
    pub fn period_names(mut self, am: impl Into<SharedString>, pm: impl Into<SharedString>) -> Self {
        self.periods = [am.into(), pm.into()];
        self
    }

    /// The reels turn in, one after another, the first time it is drawn (true).
    pub fn intro(mut self, intro: bool) -> Self {
        self.intro = intro;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Dates that can't be chosen: while the reels rest on one, the band's text is red (the
    /// value still changes, as a form field marked invalid does).
    pub fn unavailable(mut self, unavailable: impl Fn(ReelDate) -> bool + 'static) -> Self {
        self.unavailable = Some(Rc::new(unavailable));
        self
    }

    /// Runs once a reel the user turned has come to rest on a new entry.
    pub fn on_change(mut self, handler: impl Fn(ReelDate, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    fn label(&self, kind: Kind, value: i32) -> SharedString {
        match kind {
            Kind::Month => self.months[(value - 1).clamp(0, 11) as usize].clone(),
            Kind::Minute => format!("{value:02}").into(),
            Kind::Hour if !self.twelve => format!("{value:02}").into(),
            Kind::Period => self.periods[value.clamp(0, 1) as usize].clone(),
            _ => value.to_string().into(),
        }
    }
}

impl RenderOnce for GlassDateReel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let given = self.value;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| DateReelState {
            value: given.unwrap_or_default().clamped(),
            given,
            layout: None,
            reels: vec![],
            active: 0,
            dragging: None,
            keyed: false,
            typed: String::new(),
            typed_at: None,
            intro: None,
            played: false,
            epoch: Instant::now(),
            bounds: None,
            clock: FrameClock::default(),
            focus: cx.focus_handle(),
            reduced: false,
        });
        let layout =
            Layout { mode: self.mode, day_first: self.day_first, twelve: self.twelve, minute_step: self.minute_step, years: self.years };
        let intro = self.intro;
        state.update(cx, |s, _| {
            if s.layout.as_ref() != Some(&layout) {
                s.rebuild(layout.clone());
            }
            if given != s.given {
                s.given = given;
                if let Some(value) = given {
                    s.value = value.clamped();
                    s.turn_all(SET, false);
                }
            }
            if !s.played {
                s.played = true;
                if intro && !s.reduced {
                    s.intro = Some(Instant::now());
                    for (order, (_, reel)) in s.reels.iter_mut().enumerate() {
                        reel.intro(order);
                    }
                }
            }
            if s.intro.is_some_and(|start| start.elapsed().as_secs_f32() > REVEAL + STAGGER * s.reels.len() as f32) {
                s.intro = None;
            }
        });

        let tokens = control_tokens(GlassPage::get(cx));
        let invalid = self.unavailable.as_ref().is_some_and(|u| u(state.read(cx).value));
        let (ink, muted) = (if invalid { Rgb::hex(if tokens.dark { 0xff453a } else { 0xff3b30 }) } else { tokens.text }, tokens.text_muted);
        let tall = height();
        let middle = tall / 2.;
        let s = state.read(cx);
        let focus = s.focus.clone();
        let focused = focus.is_focused(window);

        let columns: Vec<_> = s
            .reels
            .iter()
            .enumerate()
            .map(|(order, (kind, reel))| {
                let kind = *kind;
                let reveal = s.reveal(order);
                // As wide as its widest entry.
                let widest =
                    (0..reel.spec.count.min(60)).map(|i| self.label(kind, reel.spec.value_at(i))).max_by_key(|l| l.chars().count());
                let probe = div().h(px(ROW)).mt(px(middle - ROW / 2.)).opacity(0.).font_weight(gpui::FontWeight::MEDIUM).children(widest);
                let base = reel.pos.round() as i32;
                let mut drum = vec![];
                let mut lens = vec![];
                for k in -SIDE..=SIDE {
                    let i = base + k;
                    if !reel.spec.holds(i) {
                        continue;
                    }
                    let Some(look) = row_look(i as f32 - reel.pos) else { continue };
                    let text = self.label(kind, reel.spec.value_at(i));
                    let size = TEXT * (look.scale * look.squash).sqrt();
                    let row = |top: f32| {
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(top - ROW / 2.))
                            .h(px(ROW))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(size))
                    };
                    drum.push(row(middle + look.y).opacity(look.opacity * reveal).text_color(hsla(muted, 1.)).child(text.clone()));
                    if look.y.abs() < ROW {
                        lens.push(
                            row(ROW / 2. + look.y)
                                .opacity(reveal)
                                .text_color(hsla(ink, 1.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .child(text),
                        );
                    }
                }
                let ring = focused && s.keyed && order == s.active;
                let mut column = div()
                    .id(("reel", order))
                    .relative()
                    .h(px(tall))
                    .px(px(8.))
                    .child(probe)
                    .child(div().absolute().left(px(8.)).right(px(8.)).top_0().bottom_0().children(drum))
                    .child(
                        div().absolute().left(px(8.)).right(px(8.)).top(px(middle - ROW / 2.)).h(px(ROW)).overflow_hidden().children(lens),
                    )
                    .when(ring, |c| {
                        c.child(
                            div()
                                .absolute()
                                .left(px(4.))
                                .right(px(4.))
                                .top(px(middle - ROW / 2.))
                                .h(px(ROW))
                                .rounded(px(10.))
                                .border_2()
                                .border_color(hsla(tokens.accent, 1.)),
                        )
                    });
                if !self.disabled {
                    let (down, wheel) = (state.clone(), state.clone());
                    column = column
                        .cursor_grab()
                        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                            down.update(cx, |s, _| {
                                let t = s.now();
                                if let Some((_, reel)) = s.reels.get_mut(order) {
                                    reel.grab(f32::from(event.position.y), t);
                                    s.dragging = Some(order);
                                    s.active = order;
                                    s.keyed = false;
                                }
                            });
                            let handle = down.read(cx).focus.clone();
                            window.focus(&handle, cx);
                            window.refresh();
                        })
                        .on_scroll(move |event: &ScrollEvent, window, cx| {
                            let dy = -f32::from(event.delta.pixel_delta(px(16.)).y);
                            wheel.update(cx, |s, _| {
                                if let Some((_, reel)) = s.reels.get_mut(order) {
                                    reel.wheel(dy);
                                }
                            });
                            cx.stop_propagation();
                            window.refresh();
                        });
                }
                column
            })
            .collect();

        let stepper = state.clone();
        let handler = self.on_change.clone();
        let step = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let (moving, landed) = stepper.update(cx, |s, _| {
                    s.bounds = Some(bounds);
                    s.step()
                });
                let mut changed = None;
                for (kind, value) in landed {
                    changed = stepper.update(cx, |s, _| s.commit(kind, value)).or(changed);
                }
                if let (Some(date), Some(handler)) = (changed, handler.clone()) {
                    window.defer(cx, move |window, cx| handler(date, window, cx));
                }
                if moving || changed.is_some() {
                    window.request_animation_frame();
                }
                // A tap can release before the next paint sees the active reel.
                let released = stepper.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    let released_reel = released.update(cx, |s, _| {
                        let Some(order) = s.dragging.take() else { return false };
                        let t = s.now();
                        let mid = s.bounds.map_or(0., |b| f32::from(b.origin.y) + middle);
                        if let Some((_, reel)) = s.reels.get_mut(order) {
                            reel.release(t, f32::from(event.position.y) - mid);
                        }
                        true
                    });
                    if released_reel {
                        window.refresh();
                    }
                });
                let Some(order) = stepper.read(cx).dragging else { return };
                let moved = stepper.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    moved.update(cx, |s, _| {
                        let t = s.now();
                        if let Some((_, reel)) = s.reels.get_mut(order) {
                            reel.drag_to(f32::from(event.position.y), t);
                        }
                    });
                    window.refresh();
                });
            },
        )
        .absolute()
        .size_full();

        let keys = state.clone();
        let band = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(middle - ROW / 2.))
            .h(px(ROW))
            .rounded(px(12.))
            .bg(hsla(if tokens.dark { Rgb::WHITE } else { Rgb::BLACK }, if tokens.dark { 0.1 } else { 0.05 }));
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .h(px(tall))
            .text_size(px(TEXT))
            .whitespace_nowrap()
            .track_focus(&focus)
            .when(self.disabled, |d| d.opacity(0.5))
            .child(band)
            .children(columns)
            .child(step)
            .when(!self.disabled, |d| {
                d.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let handled = keys.update(cx, |s, _| {
                        let count = s.reels.len();
                        if count == 0 {
                            return false;
                        }
                        let active = s.active.min(count - 1);
                        s.keyed = true;
                        // Digits typed in a row make the active reel's value; a reel that can
                        // take no further digit hands the keyboard to the next.
                        let typed = event.keystroke.key_char.as_deref().unwrap_or_default();
                        let kind = s.reels[active].0;
                        if kind == Kind::Period && matches!(typed, "a" | "A" | "p" | "P") {
                            let pm = matches!(typed, "p" | "P") as i32;
                            s.reels[active].1.choose(pm);
                            return true;
                        }
                        if typed.len() == 1 && typed.chars().all(|c| c.is_ascii_digit()) {
                            if s.typed_at.is_none_or(|t| t.elapsed().as_secs_f32() > 1.) {
                                s.typed.clear();
                            }
                            s.typed.push_str(typed);
                            s.typed_at = Some(Instant::now());
                            let spec = s.reels[active].1.spec;
                            let (value, done) = typed_value(&spec, &s.typed);
                            if let Some(value) = value {
                                s.reels[active].1.choose(value);
                            }
                            if done {
                                s.typed.clear();
                                s.active = (active + 1).min(count - 1);
                            }
                            return true;
                        }
                        s.typed.clear();
                        match key {
                            "left" => s.active = active.saturating_sub(1),
                            "right" => s.active = (active + 1).min(count - 1),
                            "tab" if active + 1 < count => s.active = active + 1,
                            "up" | "down" | "pageup" | "pagedown" | "home" | "end" => {
                                let reel = &mut s.reels[active].1;
                                let last = reel.spec.count - 1;
                                let to = match key {
                                    "up" => reel.target + 1,
                                    "down" => reel.target - 1,
                                    "pageup" => reel.target + 5,
                                    "pagedown" => reel.target - 5,
                                    "home" => 0,
                                    _ => last,
                                };
                                let to = if reel.spec.cyclic { to } else { to.clamp(0, last) };
                                reel.settle(to, true, 0., SPRING);
                            }
                            _ => return false,
                        }
                        true
                    });
                    if handled {
                        cx.stop_propagation();
                        window.refresh();
                    }
                })
            })
    }
}
