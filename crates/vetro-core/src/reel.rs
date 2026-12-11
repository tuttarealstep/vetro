//! Date reel (Liquid Glass UI's `GlassDateReel`): wheels of entries that turn through one band
//! across them. Flick a reel and it glides on and lands on an entry; drag it past its first or
//! last entry and it stretches and comes back; a tap above or below the band turns that entry in.
//! The month, the day, the hour and the minute go round; the year and AM/PM end.
//!
//! The band is not glass: a flat fill, and a sharp copy of the rows over it. The numbers are the
//! kit's (`DATE_REEL`), measured on Arc UI's Date reel.

use crate::spring::{Spring, SpringConfig};

/// One row, px.
pub const ROW: f32 = 36.;
/// A row turns the drum this far (rad: 20°).
pub const ANGLE: f32 = 20. * std::f32::consts::PI / 180.;
/// The drum's radius, in rows.
pub const RADIUS: f32 = 3.36;
/// How far the eye is, in radii.
pub const DEPTH: f32 = 4.;
/// A row's opacity is cos(angle)^FADE.
pub const FADE: f32 = 1.5;
/// Px the finger moves for one row.
pub const DRAG: f32 = 42.;
/// A flick glides on with velocity × e^(−FRICTION·t).
pub const FRICTION: f32 = 3.;
/// A reel let go or stepped by a key settles on this spring.
pub const SPRING: SpringConfig = SpringConfig { omega: 17.5, zeta: 1.04 };
/// A value set from outside turns the reels on this softer one.
pub const SET: SpringConfig = SpringConfig { omega: 12.75, zeta: 1.04 };
/// Past its ends a reel follows the finger through `rubber_band(d, STRETCH_LIMIT, STRETCH_RESISTANCE)`.
pub const STRETCH_LIMIT: f32 = 3.;
pub const STRETCH_RESISTANCE: f32 = 0.5;
/// Px of a wheel's delta for one row, followed on a stiffer spring.
pub const WHEEL: f32 = 60.;
pub const WHEEL_SPRING: SpringConfig = SpringConfig { omega: 52.5, zeta: 1.18 };
/// Seconds without wheel events before a wheeled reel lands.
pub const WHEEL_IDLE: f32 = 0.15;
/// Seconds between two reels setting off together.
pub const STAGGER: f32 = 0.07;
/// Rows each reel turns on its way in (one more for each reel after the first).
pub const INTRO: f32 = 6.;
/// The fade of the way in: its length, and how long after its start the reel turns (s).
pub const REVEAL: f32 = 0.36;
pub const REVEAL_TURN: f32 = 0.12;
/// Rows drawn on each side of the band: past 4 a row has turned away.
pub const SIDE: i32 = 5;

/// The drum's height: its diameter.
pub fn height() -> f32 {
    2. * RADIUS * ROW
}

/// The kit's `rubberBand`: past an end the reel gives less and less, up to `limit`.
pub fn rubber_band(offset: f32, limit: f32, resistance: f32) -> f32 {
    if limit <= 0. {
        return 0.;
    }
    offset.signum() * limit * (1. - 1. / (offset.abs() * resistance / limit + 1.))
}

fn modulo(a: i64, n: i64) -> i64 {
    ((a % n) + n) % n
}

/// What a reel shows: entries `min + i × step` for `i < count`, and whether they go round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReelSpec {
    pub min: i32,
    pub count: i32,
    pub step: i32,
    pub cyclic: bool,
}

impl ReelSpec {
    /// The entry of a value.
    pub fn index(&self, value: i32) -> i32 {
        ((value - self.min) as f32 / self.step as f32).round() as i32
    }

    /// The value of an entry (a cyclic reel's index goes round, an ending one is held at its ends).
    pub fn value_at(&self, i: i32) -> i32 {
        let i = if self.cyclic { modulo(i as i64, self.count as i64) as i32 } else { i.clamp(0, self.count - 1) };
        self.min + i * self.step
    }

    /// Whether a row index holds an entry (cyclic reels always do).
    pub fn holds(&self, i: i32) -> bool {
        self.cyclic || (0..self.count).contains(&i)
    }

    /// The entry a reel lands on from `at`.
    pub fn land(&self, at: f32) -> i32 {
        let i = at.round() as i32;
        if self.cyclic { i } else { i.clamp(0, self.count - 1) }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Rest,
    Drag,
    Glide,
    Spring,
    Wheel,
}

/// A drag in progress: where it started and the last moves (time s, y px).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReelDrag {
    pub y0: f32,
    pub pos0: f32,
    pub samples: Vec<(f32, f32)>,
    pub moved: f32,
}

/// One reel across frames. Positions are in entries (fractional while it turns).
#[derive(Clone, Debug, PartialEq)]
pub struct ReelMotion {
    pub spec: ReelSpec,
    pub pos: f32,
    pub target: i32,
    pub phase: Phase,
    spring: Spring,
    pace: SpringConfig,
    rate: f32,
    /// Seconds before its motion starts (a stagger).
    pub wait: f32,
    /// The motion is the user's: report the entry it lands on.
    commit: bool,
    wheel_target: f32,
    wheel_idle: f32,
    pub drag: Option<ReelDrag>,
}

impl ReelMotion {
    pub fn new(spec: ReelSpec, value: i32) -> Self {
        let at = spec.index(value);
        let at = if spec.cyclic { at } else { at.clamp(0, spec.count - 1) };
        Self {
            spec,
            pos: at as f32,
            target: at,
            phase: Phase::Rest,
            spring: Spring::at(at as f32),
            pace: SPRING,
            rate: FRICTION,
            wait: 0.,
            commit: false,
            wheel_target: at as f32,
            wheel_idle: 0.,
            drag: None,
        }
    }

    /// The value it rests on (or is going to).
    pub fn value(&self) -> i32 {
        self.spec.value_at(self.target)
    }

    /// Sends the reel to an entry on `pace`, from where it is and as fast as it goes.
    pub fn settle(&mut self, target: i32, commit: bool, wait: f32, pace: SpringConfig) {
        self.target = target;
        self.pace = pace;
        self.commit = commit;
        self.wait = wait;
        self.phase = Phase::Spring;
        self.spring.x = self.pos;
    }

    /// Turns to `value` the shorter way round (a value set from outside or by a key).
    pub fn turn_to(&mut self, value: i32, wait: f32, pace: SpringConfig) -> bool {
        let want = self.spec.index(value);
        let want = if self.spec.cyclic { want } else { want.clamp(0, self.spec.count - 1) };
        let n = self.spec.count;
        let current = if self.spec.cyclic { modulo(self.target as i64, n as i64) as i32 } else { self.target };
        if want == current || self.phase == Phase::Drag {
            return false;
        }
        let mut to = want;
        if self.spec.cyclic {
            let mut d = modulo((want - current) as i64, n as i64) as i32;
            if d > n / 2 {
                d -= n;
            }
            to = self.target + d;
        }
        self.settle(to, false, wait, pace);
        true
    }

    /// Turns to `value` as the user's choice (a typed number): it is reported when it lands.
    pub fn choose(&mut self, value: i32) -> bool {
        let turned = self.turn_to(value, 0., SPRING);
        if turned {
            self.commit = true;
        }
        turned
    }

    /// Whether the reel is on its way to an entry the user chose (it will be reported).
    pub fn choosing(&self) -> bool {
        self.commit && self.phase != Phase::Rest
    }

    /// The way in: the reel turns in from `INTRO + order` rows back, after the reels before it.
    pub fn intro(&mut self, order: usize) {
        let to = self.target;
        let rows = INTRO as i32 + order as i32;
        let mut from = to - rows;
        if !self.spec.cyclic && from < 0 {
            from = if to + rows < self.spec.count {
                to + rows
            } else if to == 0 {
                (self.spec.count - 1).min(1)
            } else {
                0
            };
        }
        self.pos = from as f32;
        self.phase = Phase::Glide;
        self.rate = FRICTION;
        self.wait = order as f32 * STAGGER + REVEAL_TURN;
        self.commit = false;
    }

    /// A finger comes down at `y` (px) at time `t` (s): a turning reel stops where it is.
    pub fn grab(&mut self, y: f32, t: f32) {
        self.phase = Phase::Drag;
        self.wait = 0.;
        self.drag = Some(ReelDrag { y0: y, pos0: self.pos, samples: vec![(t, y)], moved: 0. });
    }

    /// The finger moved to `y` at `t`: the drum's face moves with it, stretching past the ends.
    pub fn drag_to(&mut self, y: f32, t: f32) {
        let Some(d) = self.drag.as_mut() else { return };
        d.moved = d.moved.max((y - d.y0).abs());
        d.samples.push((t, y));
        if d.samples.len() > 8 {
            d.samples.remove(0);
        }
        let raw = d.pos0 - (y - d.y0) / DRAG;
        let last = (self.spec.count - 1) as f32;
        self.pos = if self.spec.cyclic {
            raw
        } else if raw < 0. {
            -rubber_band(-raw, STRETCH_LIMIT, STRETCH_RESISTANCE)
        } else if raw > last {
            last + rubber_band(raw - last, STRETCH_LIMIT, STRETCH_RESISTANCE)
        } else {
            raw
        };
    }

    /// The finger lifted at `t`. `tap` is where it was, in px from the band's middle, used when it
    /// barely moved: the entry tapped turns in. A flick glides on and lands on an entry.
    pub fn release(&mut self, t: f32, tap: f32) {
        let Some(d) = self.drag.take() else { return };
        if d.moved < 4. {
            let y = (tap / (RADIUS * ROW)).clamp(-1., 1.);
            let rows = y.asin() / ANGLE;
            self.settle(self.spec.land(self.pos + rows), true, 0., SPRING);
            return;
        }
        // The finger's speed over its last 60 ms, in entries a second.
        let recent: Vec<_> = d.samples.iter().filter(|s| t - s.0 < 0.06).collect();
        let v = match (recent.first(), recent.last()) {
            (Some(a), Some(b)) if b.0 - a.0 > 0.004 => -((b.1 - a.1) / DRAG) / (b.0 - a.0),
            _ => 0.,
        };
        let past = !self.spec.cyclic && (self.pos < 0. || self.pos > (self.spec.count - 1) as f32);
        if !past && v.abs() > 0.5 {
            let target = self.spec.land(self.pos + v / FRICTION);
            let rate = v / (target as f32 - self.pos);
            if rate > 1. && rate < 8. {
                self.target = target;
                self.rate = rate;
                self.phase = Phase::Glide;
                self.commit = true;
                self.wait = 0.;
                return;
            }
            self.settle(target, true, 0., SPRING);
            self.spring.v = v;
            return;
        }
        self.settle(self.spec.land(self.pos), true, 0., SPRING);
    }

    /// The wheel turned by `dy` px.
    pub fn wheel(&mut self, dy: f32) {
        if self.phase != Phase::Wheel {
            self.wheel_target = if self.phase == Phase::Rest { self.target as f32 } else { self.pos };
            self.spring.x = self.pos;
        }
        self.phase = Phase::Wheel;
        self.commit = true;
        self.wait = 0.;
        self.wheel_idle = 0.;
        self.wheel_target += dy / WHEEL;
        if !self.spec.cyclic {
            self.wheel_target = self.wheel_target.clamp(0., (self.spec.count - 1) as f32);
        }
    }

    /// Advances by `dt`. Returns whether it still moves, and the value it landed on when the user
    /// turned it there.
    pub fn step(&mut self, dt: f32, reduced: bool) -> (bool, Option<i32>) {
        match self.phase {
            Phase::Rest | Phase::Drag => return (false, None),
            _ => {}
        }
        if self.wait > 0. && !reduced {
            self.wait -= dt;
            return (true, None);
        }
        if reduced {
            if self.phase == Phase::Wheel {
                self.target = self.spec.land(self.wheel_target);
            }
            self.pos = self.target as f32;
            return (false, self.rest());
        }
        match self.phase {
            Phase::Glide => {
                let left = (self.target as f32 - self.pos) * (-self.rate * dt).exp();
                self.pos = self.target as f32 - left;
                self.spring.v = self.rate * left;
                if left.abs() < 0.002 {
                    self.pos = self.target as f32;
                    return (false, self.rest());
                }
                (true, None)
            }
            Phase::Wheel => {
                self.wheel_idle += dt;
                if self.wheel_idle > WHEEL_IDLE {
                    self.wheel_target = self.spec.land(self.wheel_target) as f32;
                }
                let moving = self.spring.step(self.wheel_target, WHEEL_SPRING, dt);
                self.pos = self.spring.x;
                if !moving && self.wheel_idle > WHEEL_IDLE {
                    self.target = self.wheel_target as i32;
                    return (false, self.rest());
                }
                (true, None)
            }
            _ => {
                let moving = self.spring.step(self.target as f32, self.pace, dt);
                self.pos = self.spring.x;
                if moving { (true, None) } else { (false, self.rest()) }
            }
        }
    }

    /// Landed: keep the position small, and report the entry if the user turned it there.
    fn rest(&mut self) -> Option<i32> {
        self.phase = Phase::Rest;
        self.spring.v = 0.;
        if self.spec.cyclic {
            let wrapped = modulo(self.target as i64, self.spec.count as i64) as i32;
            self.pos += (wrapped - self.target) as f32;
            self.target = wrapped;
        }
        self.spring.x = self.pos;
        std::mem::take(&mut self.commit).then(|| self.value())
    }
}

/// Where a row `off` entries from the band lies on the drum: its offset from the band's middle
/// (px), how much perspective narrows it (`scale`), how much turning squashes it (`squash`) and
/// its opacity. `None` once it has turned away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowLook {
    pub y: f32,
    pub scale: f32,
    pub squash: f32,
    pub opacity: f32,
}

pub fn row_look(off: f32) -> Option<RowLook> {
    let theta = off * ANGLE;
    if theta.abs() >= std::f32::consts::FRAC_PI_2 - 1e-3 {
        return None;
    }
    let r = RADIUS * ROW;
    let d = DEPTH * r;
    let cos = theta.cos();
    let p = d / (d + r * (1. - cos));
    Some(RowLook { y: r * theta.sin(), scale: p, squash: p * cos, opacity: cos.powf(FADE) })
}

/// Digits typed into a reel: the value they make, if it is one of the reel's (a year only once
/// typed in full), and whether the reel is done with them (no further digit could follow).
pub fn typed_value(spec: &ReelSpec, digits: &str) -> (Option<i32>, bool) {
    let Ok(value) = digits.parse::<i32>() else { return (None, true) };
    let max = spec.min + (spec.count - 1) * spec.step;
    let width = max.to_string().len();
    let done = digits.len() >= width || value * 10 > max;
    let fits = value >= spec.min && value <= max && (value - spec.min) % spec.step == 0;
    let whole = width < 4 || digits.len() >= 4;
    ((fits && whole).then_some(value), done)
}

/// Days in a month of a year (proleptic Gregorian).
pub fn days_in(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// A date and a time of day, as the reels hold it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReelDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

impl Default for ReelDate {
    fn default() -> Self {
        Self { year: 2026, month: 1, day: 1, hour: 9, minute: 0 }
    }
}

impl ReelDate {
    /// Reads `"2026-12-10T09:00"`, `"2026-12-10"` or `"09:00"` (the missing part is the default's).
    pub fn parse(text: &str) -> Option<Self> {
        let mut out = Self::default();
        let (date, time) = match text.split_once('T') {
            Some((d, t)) => (Some(d), Some(t)),
            None if text.contains(':') => (None, Some(text)),
            None => (Some(text), None),
        };
        if let Some(date) = date {
            let mut parts = date.split('-');
            out.year = parts.next()?.parse().ok()?;
            out.month = parts.next()?.parse().ok().filter(|m| (1..=12).contains(m))?;
            out.day = parts.next()?.parse().ok().filter(|&d| d >= 1 && d <= days_in(out.year, out.month))?;
        }
        if let Some(time) = time {
            let mut parts = time.split(':');
            out.hour = parts.next()?.parse().ok().filter(|h| *h < 24)?;
            out.minute = parts.next()?.parse().ok().filter(|m| *m < 60)?;
        }
        Some(out)
    }

    /// The ISO text of the date, the time, or both.
    pub fn iso(&self, date: bool, time: bool) -> String {
        let d = format!("{:04}-{:02}-{:02}", self.year, self.month, self.day);
        let t = format!("{:02}:{:02}", self.hour, self.minute);
        match (date, time) {
            (true, true) => format!("{d}T{t}"),
            (true, false) => d,
            _ => t,
        }
    }

    /// The same date with the day held inside its month.
    pub fn clamped(mut self) -> Self {
        self.day = self.day.clamp(1, days_in(self.year, self.month));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minutes() -> ReelSpec {
        ReelSpec { min: 0, count: 60, step: 1, cyclic: true }
    }

    fn run(m: &mut ReelMotion) -> Option<i32> {
        let mut landed = None;
        for _ in 0..600 {
            let (moving, value) = m.step(1. / 60., false);
            landed = landed.or(value);
            if !moving {
                return landed;
            }
        }
        panic!("never lands");
    }

    #[test]
    fn a_flick_glides_on_and_lands_on_an_entry() {
        let mut m = ReelMotion::new(minutes(), 10);
        m.grab(100., 0.);
        for i in 1..=5 {
            m.drag_to(100. - 20. * i as f32, i as f32 * 0.01);
        }
        m.release(0.05, 0.);
        assert_eq!(m.phase, Phase::Glide);
        let landed = run(&mut m).expect("the user turned it");
        assert!(landed > 13, "it glides past where the finger left it: {landed}");
        assert_eq!(m.pos, m.target as f32);
    }

    #[test]
    fn a_minute_reel_goes_round_the_shorter_way() {
        let mut m = ReelMotion::new(minutes(), 58);
        assert!(m.turn_to(2, 0., SET));
        assert_eq!(m.target, 62, "forward over the hour, not back across it");
        assert_eq!(run(&mut m), None, "a value set from outside is not reported back");
        assert_eq!((m.target, m.value()), (2, 2));
    }

    #[test]
    fn a_year_reel_stretches_past_its_end_and_comes_back() {
        let years = ReelSpec { min: 2000, count: 30, step: 1, cyclic: false };
        let mut m = ReelMotion::new(years, 2000);
        m.grab(0., 0.);
        m.drag_to(400., 0.5);
        assert!(m.pos < 0. && m.pos > -STRETCH_LIMIT, "it gives, less and less: {}", m.pos);
        m.release(1., 0.);
        assert_eq!(run(&mut m), Some(2000));
    }

    #[test]
    fn a_tap_below_the_band_turns_that_entry_in() {
        let mut m = ReelMotion::new(minutes(), 30);
        m.grab(0., 0.);
        m.release(0.1, ROW * 1.05);
        assert_eq!(run(&mut m), Some(31));
    }

    #[test]
    fn rows_turn_away_and_fade() {
        let mid = row_look(0.).unwrap();
        assert_eq!((mid.y, mid.opacity), (0., 1.));
        let far = row_look(3.).unwrap();
        assert!(far.opacity < 0.5 && far.scale < 1. && far.y > 2. * ROW);
        assert!(row_look(4.6).is_none());
        assert_eq!(days_in(2028, 2), 29);
        assert_eq!(days_in(2100, 2), 28);
    }

    #[test]
    fn typed_digits_make_a_value() {
        let days = ReelSpec { min: 1, count: 31, step: 1, cyclic: true };
        assert_eq!(typed_value(&days, "1"), (Some(1), false), "a 1 may become 12");
        assert_eq!(typed_value(&days, "4"), (Some(4), true), "no day is 40 or more");
        assert_eq!(typed_value(&days, "15"), (Some(15), true));
        assert_eq!(typed_value(&days, "35"), (None, true));
        let years = ReelSpec { min: 2000, count: 41, step: 1, cyclic: false };
        assert_eq!(typed_value(&years, "20"), (None, false));
        assert_eq!(typed_value(&years, "2031"), (Some(2031), true));
        let minutes = ReelSpec { min: 0, count: 12, step: 5, cyclic: true };
        assert_eq!(typed_value(&minutes, "25"), (Some(25), true));
        assert_eq!(typed_value(&minutes, "27"), (None, true));
    }

    #[test]
    fn dates_read_and_write_as_iso() {
        let d = ReelDate::parse("2026-12-10T09:05").unwrap();
        assert_eq!(d, ReelDate { year: 2026, month: 12, day: 10, hour: 9, minute: 5 });
        assert_eq!(d.iso(true, true), "2026-12-10T09:05");
        assert_eq!(ReelDate::parse("21:30").unwrap().iso(false, true), "21:30");
        assert!(ReelDate::parse("2026-02-30").is_none());
        assert_eq!(ReelDate { day: 31, month: 4, ..d }.clamped().day, 30);
    }
}
