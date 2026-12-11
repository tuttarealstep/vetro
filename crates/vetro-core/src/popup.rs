//! Surfaces that open over the page: a menu or a popover that grows out of its control, and
//! a dialog's pane. The numbers are Liquid Glass UI's (`engine.ts` MENU, `glass-popup.tsx`,
//! `glass-dialog.tsx`).
//!
//! Boxes are in logical px of the window.

use crate::color::Rgb;
use crate::optics::{GlassStyle, card_style};
use crate::spring::{Spring, SpringConfig, springs};

/// A box: its top left corner and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0., 1.)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = clamp01((v - a) / (b - a));
    t * t * (3. - 2. * t)
}

/// The glass of everything that opens over the page (a dialog's pane, a menu, a popover): the
/// card's, with a 60% tint (white, or black on a dark page), a 10.25 px frost that lets 11% of
/// the sharp page through and is a little heavier at the rim, and a 0.3 px line, black at 8% on
/// light glass and white at 79% on dark.
pub fn surface_style(corner: f32) -> GlassStyle {
    let mut style = card_style();
    style.tint = 0.6;
    style.blur = 10.25;
    style.corner = Some(corner);
    let o = &mut style.optics;
    o.border_color = Some(Rgb::BLACK);
    o.border_alpha = Some(0.08);
    o.border_width = Some(0.3);
    o.frost_mix = Some(0.89);
    o.frost_edge = Some(1.15);
    o.saturation = Some(1.5);
    o.bend_depth = Some(0.7);
    o.bend_curve = Some(12.);
    o.dark.tint = Some(0.6);
    o.dark.tint_color = Some(Rgb::BLACK);
    o.dark.border_color = Some(Rgb::WHITE);
    o.dark.border_alpha = Some(0.79);
    o.dark.outline_alpha = Some(0.);
    style
}

/// The soft shadow a surface casts (offset y, blur, alpha of black): light page, dark page.
pub const SURFACE_SHADOW: [(f32, f32, f32); 2] = [(20., 48., 0.105), (3., 10., 0.045)];
pub const SURFACE_SHADOW_DARK: (f32, f32, f32) = (22., 55., 0.34);

/// The growing menu (MENU): the control's outline is thrown towards where the surface lies and
/// swells into it. On each axis the edge that leads and the size run on springs of their own, so
/// the edge on the control's side is carried along behind the body, the glass lands past the
/// surface and comes back, and takes the surface's corners as it settles. The opening is the
/// context menu of iOS 26, fitted frame by frame on a screen recording by Liquid Glass UI 3.4.6.
pub mod menu {
    /// The pace of the opening (period in s, and bounce): what lies on the glass follows it (the
    /// label, the content, the frost, the corners). Closing: one spring for everything.
    pub const OPEN: f32 = 0.94;
    pub const OPEN_BOUNCE: f32 = 0.18;
    pub const CLOSE: f32 = 0.56;
    pub const CLOSE_BOUNCE: f32 = 0.1;
    /// The shape, opening, along the way to the surface: the edge that leads (REACH, landing past
    /// its place by REACH_BOUNCE) and the size (SIZE). The size is there first and the edge lands
    /// past its place, so the whole body is thrown past the surface and comes back.
    pub const REACH: f32 = 0.43;
    pub const REACH_BOUNCE: f32 = 0.47;
    pub const SIZE: f32 = 0.33;
    pub const SIZE_BOUNCE: f32 = 0.;
    /// The same across it: slower, and only a little past the surface.
    pub const REACH_ACROSS: f32 = 0.54;
    pub const REACH_ACROSS_BOUNCE: f32 = 0.28;
    pub const SIZE_ACROSS: f32 = 0.58;
    pub const SIZE_ACROSS_BOUNCE: f32 = 0.2;
    /// On the way the corners stay round: no tighter than ROUND × the shorter side (0.5: a pill),
    /// until ROUND_FROM of the way, easing to the surface's own corners by ROUND_UNTIL.
    pub const ROUND: f32 = 0.5;
    pub const ROUND_FROM: f32 = 0.55;
    pub const ROUND_UNTIL: f32 = 0.85;
    /// The control's label goes between these points of the way: at once.
    pub const LABEL_FROM: f32 = 0.01;
    pub const LABEL_TO: f32 = 0.12;
    /// The surface's content shows between these points.
    pub const CONTENT_FROM: f32 = 0.3;
    pub const CONTENT_TO: f32 = 0.7;
    /// Closing, the content is gone this long (s) after the close begins.
    pub const CLOSE_FADE: f32 = 0.12;
    /// The control's glass gives way to the surface's between these points.
    pub const FROST_FROM: f32 = 0.;
    pub const FROST_TO: f32 = 0.3;
    /// The options come in one after another: the delay between two, and each one's fade (s),
    /// as shares of the content's own way in.
    pub const ITEMS_GAP: f32 = 0.06;
    pub const ITEMS_FADE: f32 = 0.22;
}

/// A spring with a period (s) and a bounce, as Liquid Glass UI writes them.
pub fn period(seconds: f32, bounce: f32) -> SpringConfig {
    SpringConfig { omega: std::f32::consts::TAU / seconds.max(0.05), zeta: 1. - bounce.clamp(0., 0.95) }
}

/// One frame of a growing surface: the glass's centre, half size and corner radius, how far
/// it has turned into the surface's glass, how much of the control's label is left, and how
/// much of the content shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrowShape {
    pub cx: f32,
    pub cy: f32,
    pub hx: f32,
    pub hy: f32,
    pub r: f32,
    pub card: f32,
    pub label: f32,
    pub content: f32,
}

/// A surface growing out of its control, and back in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GrowMotion {
    /// The pace of the way: the label, the content, the frost and the corners follow it.
    pub open: Spring,
    /// The shape's own springs: along the way to the surface, the edge that leads and the size;
    /// across it, the same two.
    pub reach: Spring,
    pub size: Spring,
    pub reach_across: Spring,
    pub size_across: Spring,
    pub opened: bool,
    /// How much of the content shows (it leaves ahead of the glass when closing).
    pub out: f32,
}

/// One axis of the growing shape, from the control's middle `c0` and half size `h0` to the
/// surface's `c1` and `h1`: the edge on the surface's side goes by `e` and the size by `s`, so
/// the edge on the control's side is whatever the two leave it (carried along, then back). A
/// surface whose middle is the control's has no such side: both its edges go by `e`. Returns
/// the middle and the half size.
fn grow_axis(c0: f32, h0: f32, c1: f32, h1: f32, e: f32, s: f32) -> (f32, f32) {
    let dh = h1 - h0;
    let w = clamp01((c1 - c0).abs() / dh.abs().max(1.));
    let q = lerp(e, s, w);
    let mid = c0 + (c1 - c0) * e + w * (c1 - c0).signum() * dh * (e - q);
    (mid, (h0 + dh * q).max(0.5))
}

impl GrowMotion {
    pub fn set(&mut self, open: bool) {
        self.opened = open;
    }

    /// Out at all: open, or on its way in or out.
    pub fn shown(&self) -> bool {
        self.opened || self.open.x > 1e-3
    }

    fn shape_springs(&mut self) -> [&mut Spring; 4] {
        [&mut self.reach, &mut self.size, &mut self.reach_across, &mut self.size_across]
    }

    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        let goal = if self.opened { 1. } else { 0. };
        if reduced {
            self.open.settle(goal);
            self.shape_springs().into_iter().for_each(|s| s.settle(goal));
            self.out = goal;
            return false;
        }
        let pace = if self.opened { period(menu::OPEN, menu::OPEN_BOUNCE) } else { period(menu::CLOSE, menu::CLOSE_BOUNCE) };
        let mut moving = self.open.step(goal, pace, dt);
        // Opening, each of the shape's springs runs at its own pace; closing, all of them as one.
        let own = |seconds: f32, bounce: f32| if goal > 0. { period(seconds, bounce) } else { pace };
        let configs = [
            own(menu::REACH, menu::REACH_BOUNCE),
            own(menu::SIZE, menu::SIZE_BOUNCE),
            own(menu::REACH_ACROSS, menu::REACH_ACROSS_BOUNCE),
            own(menu::SIZE_ACROSS, menu::SIZE_ACROSS_BOUNCE),
        ];
        for (spring, config) in self.shape_springs().into_iter().zip(configs) {
            moving |= spring.step(goal, config, dt);
        }
        // Back on the control: the shape is there too.
        if !self.shown() {
            self.shape_springs().into_iter().for_each(|s| s.settle(0.));
        }
        let follows = smooth(menu::CONTENT_FROM, menu::CONTENT_TO, clamp01(self.open.x));
        self.out = if self.opened { follows } else { follows.min((self.out - dt / menu::CLOSE_FADE).max(0.)) };
        moving
    }

    /// The shape between the control `a` (a pill) and the surface `c` with corners `radius`.
    pub fn shape(&self, a: Rect, c: Rect, radius: f32) -> GrowShape {
        let (acx, acy) = a.center();
        let (ccx, ccy) = c.center();
        let apart_y = c.y >= a.y + a.h - 0.5 || c.y + c.h <= a.y + 0.5;
        let apart_x = c.x >= a.x + a.w - 0.5 || c.x + c.w <= a.x + 0.5;
        let off_x = (ccx - acx).abs() / c.w.max(1.);
        let off_y = (ccy - acy).abs() / c.h.max(1.);
        let along_y = if apart_y == apart_x { off_y >= off_x } else { apart_y };
        let (along, across) = ((self.reach.x, self.size.x), (self.reach_across.x, self.size_across.x));
        let ((ex, sx), (ey, sy)) = if along_y { (across, along) } else { (along, across) };
        let (cx, hx) = grow_axis(acx, a.w / 2., ccx, c.w / 2., ex, sx);
        let (cy, hy) = grow_axis(acy, a.h / 2., ccy, c.h / 2., ey, sy);
        // Corners: from the control's (a pill) to the surface's own, and no tighter than
        // ROUND of the shorter side on the way.
        let half = hx.min(hy);
        let far = clamp01(self.open.x);
        let own = lerp((a.w / 2.).min(a.h / 2.), radius.min(half), far);
        let round = half.min(own.max(2. * menu::ROUND * half));
        let r = half.min(lerp(own, round, 1. - smooth(menu::ROUND_FROM, menu::ROUND_UNTIL, far)));
        GrowShape {
            cx,
            cy,
            hx,
            hy,
            r,
            card: smooth(menu::FROST_FROM, menu::FROST_TO, far),
            label: 1. - smooth(menu::LABEL_FROM, menu::LABEL_TO, far),
            content: self.out,
        }
    }
}

/// The morphing popup (GlassPopover): the control itself becomes the surface. Thrown by its own
/// weight at the press, it opens out of its box a moment later, round all the way, the side with
/// further to go leading and the other following with a bounce; carried past its place, it comes
/// into it on a soft spring, and its corners, frost and content follow calmly. It closes on one
/// spring with no bounce, the content going first. The numbers are `MORPH` of the original.
pub mod morph {
    pub const OPEN_SPEED: f32 = 30.;
    pub const OPEN_DAMPING: f32 = 1.;
    pub const CROSS_SPEED: f32 = 16.;
    pub const CROSS_DAMPING: f32 = 0.58;
    pub const CALM_SPEED: f32 = 12.;
    pub const LABEL_OUT: f32 = 0.02;
    pub const CONTENT_FADE: f32 = 0.75;
    pub const CORNERS_FROM: f32 = 0.3;
    pub const WEIGHT: f32 = 8.;
    pub const KICK: f32 = 8.;
    pub const SWING_SPEED: f32 = 17.5;
    pub const SWING_DAMPING: f32 = 0.6;
    pub const THROW: f32 = 80.;
    pub const OPEN_DELAY: f32 = 0.1;
    pub const DROP: f32 = 60.;
    pub const DROP_DELAY: f32 = 0.2;
    pub const DROP_SPEED: f32 = 9.;
    pub const CLOSE_SPEED: f32 = 14.;
    pub const CLOSE_FADE: f32 = 0.12;
    pub const FROST_TO: f32 = 0.05;
}

/// A control morphing into its surface, and back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorphMotion {
    pub opened: bool,
    /// The side with further to go, the other one, and what follows calmly (corners, frost, content).
    pub open: Spring,
    pub cross: Spring,
    pub calm: Spring,
    /// How far the surface has come down (or up) into its place.
    pub drop: Spring,
    /// The control thrown by the press, in throws.
    pub recoil: Spring,
    /// Seconds since it was asked to open.
    pub waited: f32,
    pushed: bool,
    pub out: f32,
    /// 1: it comes down from above (the control thrown down); -1: up from below.
    pub way: f32,
}

impl MorphMotion {
    pub fn set(&mut self, open: bool) {
        self.opened = open;
    }

    pub fn shown(&self) -> bool {
        self.opened || self.open.x.max(self.cross.x).max(self.calm.x) > 4e-3
    }

    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        let goal = if self.opened { 1. } else { 0. };
        if reduced {
            for s in [&mut self.open, &mut self.cross, &mut self.calm, &mut self.drop] {
                s.settle(goal);
            }
            self.recoil.settle(0.);
            self.out = goal;
            return false;
        }
        let back = SpringConfig { omega: morph::CLOSE_SPEED, zeta: 1. };
        let heavy = morph::WEIGHT;
        if self.opened && !self.pushed {
            self.pushed = true;
            // Reopened on its way back in: it carries on, with no throw and no wait.
            if self.open.x > 0.02 {
                self.waited = morph::OPEN_DELAY.max(morph::DROP_DELAY);
            } else {
                self.waited = 0.;
                self.recoil.v += morph::KICK / heavy;
            }
        }
        if !self.opened {
            self.pushed = false;
        }
        let held = self.opened && self.waited < morph::OPEN_DELAY;
        if self.opened {
            self.waited += dt;
        }
        let spring = |omega: f32, zeta: f32| if self.opened { SpringConfig { omega, zeta } } else { back };
        let (o, c, k) = (
            spring(morph::OPEN_SPEED, morph::OPEN_DAMPING),
            spring(morph::CROSS_SPEED, morph::CROSS_DAMPING),
            spring(morph::CALM_SPEED, 1.),
        );
        let m1 = held || self.open.step(goal, o, dt);
        let m2 = held || self.cross.step(goal, c, dt);
        let m3 = held || self.calm.step(goal, k, dt);
        let falls = self.opened && self.waited >= morph::DROP_DELAY;
        let m5 = (self.opened && !falls) || self.drop.step(if falls { 1. } else { goal }, spring(morph::DROP_SPEED, 1.), dt);
        let swing = SpringConfig { omega: morph::SWING_SPEED / heavy.sqrt(), zeta: morph::SWING_DAMPING };
        let mut m4 = self.recoil.step(0., if self.opened { swing } else { back }, dt);
        if m4 && self.recoil.x.abs() < 0.006 && self.recoil.v.abs() < 0.02 {
            self.recoil = Spring::default();
            m4 = false;
        }
        let follows = smooth(0., morph::CONTENT_FADE, clamp01(self.calm.x));
        self.out = if self.opened { follows } else { follows.min((self.out - dt / morph::CLOSE_FADE).max(0.)) };
        if !self.opened && self.open.x.max(self.cross.x).max(self.calm.x) < 4e-3 {
            for s in [&mut self.open, &mut self.cross, &mut self.calm, &mut self.drop] {
                *s = Spring::default();
            }
            self.out = 0.;
            return m4;
        }
        m1 || m2 || m3 || m4 || m5
    }

    /// The shape between the control `a` (a pill) and the surface `c` over it, with corners
    /// `radius`.
    pub fn shape(&self, a: Rect, c: Rect, radius: f32) -> GrowShape {
        let (acx, acy) = a.center();
        let (ccx, ccy) = c.center();
        // The control, thrown by the press.
        let body_cy = acy + self.way * morph::THROW * self.recoil.x;
        let tall = (c.h - a.h).abs() >= (c.w - a.w).abs();
        let (lead, follow) = (self.open.x, self.cross.x);
        let hx = lerp(a.w / 2., c.w / 2., if tall { follow } else { lead }).max(1.);
        let hy = lerp(a.h / 2., c.h / 2., if tall { lead } else { follow }).max(1.);
        let cx = lerp(acx, ccx, if tall { follow } else { lead });
        let carried = clamp01(lead) - self.drop.x.min(clamp01(lead));
        let cy = lerp(body_cy, ccy, if tall { lead } else { follow }) - self.way * morph::DROP * carried;
        let calm = clamp01(self.calm.x);
        let r = lerp(hx.min(hy), radius, smooth(morph::CORNERS_FROM, 1., calm)).min(hx).min(hy);
        GrowShape {
            cx,
            cy,
            hx,
            hy,
            r,
            card: smooth(0., morph::FROST_TO, calm),
            label: 1. - smooth(0., morph::LABEL_OUT, clamp01(lead)),
            content: self.out,
        }
    }
}

/// How a popup's surface comes out of its control.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PopupMotion {
    /// The control morphs into the surface over it (the popover) rather than growing into a
    /// surface beside it (menus and selects).
    pub morphs: bool,
    pub grow: GrowMotion,
    pub morph: MorphMotion,
}

impl PopupMotion {
    pub fn set(&mut self, open: bool) {
        if self.morphs { self.morph.set(open) } else { self.grow.set(open) }
    }

    pub fn opened(&self) -> bool {
        if self.morphs { self.morph.opened } else { self.grow.opened }
    }

    pub fn shown(&self) -> bool {
        if self.morphs { self.morph.shown() } else { self.grow.shown() }
    }

    /// How much of the content shows.
    pub fn out(&self) -> f32 {
        if self.morphs { self.morph.out } else { self.grow.out }
    }

    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        if self.morphs { self.morph.step(dt, reduced) } else { self.grow.step(dt, reduced) }
    }

    pub fn shape(&self, a: Rect, c: Rect, radius: f32) -> GrowShape {
        if self.morphs { self.morph.shape(a, c, radius) } else { self.grow.shape(a, c, radius) }
    }
}

/// How far item `i` of `n` has come in when the content as a whole is `out` of the way.
pub fn item_in(out: f32, i: usize, n: usize) -> f32 {
    let span = menu::ITEMS_GAP * n.saturating_sub(1) as f32 + menu::ITEMS_FADE;
    clamp01((out * span - menu::ITEMS_GAP * i as f32) / menu::ITEMS_FADE)
}

/// The surface's glass at `card` of the way from the control's (a button's: clear, lit, no
/// frost) to its own.
pub fn growing_style(radius: f32, card: f32) -> GlassStyle {
    let mut style = surface_style(radius);
    let card = clamp01(card);
    style.blur *= card;
    style.optics.light = Some(1. - card);
    style.optics.frost_mix = Some(lerp(1., 0.89, card));
    style
}

/// A dialog's pane (GlassDialog): it rises from 92% on a spring that lands a little past its
/// size while it fades in over 0.2 s; it sinks to 97% and goes in 0.15 s.
pub mod dialog {
    pub const DIM: f32 = 0.3;
    pub const FROM: f32 = 0.92;
    pub const TO: f32 = 0.97;
    pub const FADE_IN: f32 = 0.2;
    pub const FADE_OUT: f32 = 0.15;
    /// Corners of the pane, its padding, and its width (28rem; an alert 20rem).
    pub const CORNER: f32 = 38.;
    pub const WIDTH: f32 = 448.;
    pub const ALERT_WIDTH: f32 = 320.;
}

/// A dialog's pane coming and going.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DialogMotion {
    pub scale: Spring,
    pub alpha: f32,
    pub opened: bool,
}

impl DialogMotion {
    pub fn set(&mut self, open: bool) {
        if open && !self.opened && self.alpha <= 0. {
            self.scale = Spring::at(dialog::FROM);
        }
        self.opened = open;
    }

    pub fn shown(&self) -> bool {
        self.opened || self.alpha > 0.
    }

    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        if reduced {
            self.scale.settle(1.);
            self.alpha = if self.opened { 1. } else { 0. };
            return false;
        }
        if self.opened {
            self.alpha = (self.alpha + dt / dialog::FADE_IN).min(1.);
            let moving = self.scale.step(1., springs::PRESS, dt);
            moving || self.alpha < 1.
        } else {
            self.alpha = (self.alpha - dt / dialog::FADE_OUT).max(0.);
            // Ease out towards 97% in the same time.
            let k = 1. - self.alpha;
            self.scale.settle(lerp(self.scale.x, dialog::TO, (k * 0.5).min(1.)));
            self.alpha > 0.
        }
    }
}

/// A toast (GlassToast): it arrives from 80% on a spring (mass 1, stiffness 256, damping 19.2)
/// and leaves in 0.15 s, growing to 103% as it goes. Toasts pile up behind the newest.
pub mod toast {
    pub const FROM: f32 = 0.8;
    pub const LEAVE: f32 = 0.15;
    pub const LEAVE_SCALE: f32 = 1.03;
    pub const CORNER: f32 = 22.;
    pub const WIDTH: f32 = 356.;
    pub const GAP: f32 = 10.;
    /// Behind the newest: each one this much smaller and this far down (px), at most this many.
    pub const BEHIND_SCALE: f32 = 0.05;
    pub const BEHIND_OFFSET: f32 = 10.;
    pub const MAX_VISIBLE: usize = 3;
    /// How long a toast stays by itself (s).
    pub const DURATION: f32 = 4.;
    /// A toast pulled sideways this far (px) leaves when let go; less and it goes back.
    pub const SWIPE_THRESHOLD: f32 = 40.;
    /// Or let go this fast (px/s) the way it was pulled.
    pub const SWIPE_FLICK: f32 = 500.;
    /// It leaves the way it was swiped, this much of its width off to the side.
    pub const SWIPE_OUT: f32 = 1.1;
    /// How far (px) the pointer moves before a press on a toast becomes a swipe.
    pub const SWIPE_SLOP: f32 = 4.;
}

/// A toast coming, staying and going.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ToastMotion {
    pub scale: Spring,
    pub alpha: f32,
    pub leaving: bool,
    /// Its place in the pile (0 the newest) or the list, eased.
    pub place: Spring,
    /// Pulled sideways by this many px (its `v` in px/s while held).
    pub swipe: Spring,
    /// Under the pointer: `swipe` follows it rather than easing.
    pub held: bool,
    /// Swiped away: -1 to the left, 1 to the right, 0 not swiped.
    pub fling: f32,
}

impl ToastMotion {
    pub fn arrive() -> Self {
        Self { scale: Spring::at(toast::FROM), alpha: 0., leaving: false, place: Spring::at(0.), ..Default::default() }
    }

    /// Follows the pointer: pulled `dx` px sideways, at `v` px/s.
    pub fn pull(&mut self, dx: f32, v: f32) {
        self.held = true;
        self.swipe = Spring { x: dx, v };
    }

    /// Let go: it leaves the way it was pulled when pulled far or fast enough, else it goes back.
    /// Returns `true` when it leaves.
    pub fn release(&mut self) -> bool {
        self.held = false;
        let Spring { x, v } = self.swipe;
        let far = x.abs() >= toast::SWIPE_THRESHOLD;
        let flick = v.abs() >= toast::SWIPE_FLICK && v.signum() == x.signum() && x != 0.;
        if far || flick {
            self.fling = x.signum();
            self.leaving = true;
        }
        self.leaving
    }

    /// Gone: it can be dropped.
    pub fn gone(&self) -> bool {
        self.leaving && self.alpha <= 0.
    }

    /// Advances towards `place`. Returns `true` while it still moves.
    pub fn step(&mut self, place: f32, dt: f32, reduced: bool) -> bool {
        let aside = self.fling * toast::WIDTH * toast::SWIPE_OUT;
        if reduced {
            self.scale.settle(1.);
            self.place.settle(place);
            if !self.held {
                self.swipe.settle(aside);
            }
            self.alpha = if self.leaving { 0. } else { 1. };
            return false;
        }
        let mut moved = self.place.step(place, springs::SLIDE, dt);
        if !self.held {
            moved |= self.swipe.step(aside, springs::SLIDE, dt);
        }
        if self.leaving {
            self.alpha = (self.alpha - dt / toast::LEAVE).max(0.);
            self.scale.settle(lerp(1., toast::LEAVE_SCALE, 1. - self.alpha));
            return self.alpha > 0. || moved;
        }
        self.alpha = (self.alpha + dt / 0.2).min(1.);
        let a = self.scale.step(1., springs::PRESS, dt);
        a || moved || self.alpha < 1.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mut f: impl FnMut() -> bool) {
        let mut frames = 0;
        while f() {
            frames += 1;
            assert!(frames < 2000, "never settles");
        }
    }

    #[test]
    fn a_toast_swiped_far_or_fast_leaves_that_way_else_it_goes_back() {
        let mut m = ToastMotion::arrive();
        m.pull(20., 100.);
        assert!(!m.release());
        run(|| m.step(0., 1. / 60., false));
        assert!(m.swipe.x.abs() < 0.5 && !m.leaving);

        let mut far = ToastMotion::arrive();
        far.pull(-60., 0.);
        assert!(far.release());
        assert_eq!(far.fling, -1.);
        run(|| far.step(0., 1. / 60., false) && far.swipe.x > -toast::WIDTH);
        assert!(far.swipe.x < -toast::WIDTH * 0.9 && far.gone());

        let mut fast = ToastMotion::arrive();
        fast.pull(12., 900.);
        assert!(fast.release());
        assert_eq!(fast.fling, 1.);

        // Fast, but going back: it stays.
        let mut back = ToastMotion::arrive();
        back.pull(12., -900.);
        assert!(!back.release());
    }

    #[test]
    fn a_menu_grows_from_its_control_down_first_and_lands_on_its_box() {
        let a = Rect { x: 100., y: 100., w: 100., h: 40. };
        let c = Rect { x: 100., y: 148., w: 220., h: 200. };
        let mut m = GrowMotion::default();
        let start = m.shape(a, c, 24.);
        assert_eq!((start.cx, start.cy, start.hx, start.hy), (150., 120., 50., 20.));
        m.set(true);
        for _ in 0..8 {
            m.step(1. / 60., false);
        }
        let early = m.shape(a, c, 24.);
        // Below the control, the vertical side leads.
        let along = (early.hy - 20.) / 80.;
        let across = (early.hx - 50.) / 60.;
        assert!(along > across, "{along} {across}");
        run(|| m.step(1. / 60., false));
        // On the way it is a pill, and the label is already gone.
        assert_eq!(early.r, early.hx.min(early.hy));
        assert_eq!(early.label, 0.);
        run(|| m.step(1. / 60., false));
        let end = m.shape(a, c, 24.);
        assert_eq!((end.cx, end.cy, end.hx, end.hy, end.r), (210., 248., 110., 100., 24.));
        assert_eq!((end.card, end.label, end.content), (1., 0., 1.));
        m.set(false);
        m.step(1. / 60., false);
        assert!(m.out < 1., "the content leaves first");
        run(|| m.step(1. / 60., false));
        assert!(!m.shown());
        let back = m.shape(a, c, 24.);
        assert_eq!((back.cx, back.cy, back.hx, back.hy), (150., 120., 50., 20.));
    }

    #[test]
    fn a_menu_is_thrown_past_its_box_and_comes_back() {
        let a = Rect { x: 100., y: 100., w: 100., h: 40. };
        let c = Rect { x: 100., y: 148., w: 220., h: 200. };
        let mut m = GrowMotion::default();
        m.set(true);
        // The leading edge (the bottom) lands past the menu's; the edge by the button is carried
        // along behind the body, below its place, before it comes back.
        let (mut bottom, mut top) = (0f32, 0f32);
        run(|| {
            let moving = m.step(1. / 60., false);
            let s = m.shape(a, c, 24.);
            bottom = bottom.max(s.cy + s.hy);
            top = top.max(s.cy - s.hy);
            moving
        });
        assert!(bottom > 348. + 10., "{bottom}");
        assert!(top > 148. + 1., "{top}");
        // Turned round half way, it carries on from where it is and still lands in the control.
        m.set(false);
        for _ in 0..10 {
            m.step(1. / 60., false);
        }
        m.set(true);
        for _ in 0..10 {
            m.step(1. / 60., false);
        }
        m.set(false);
        run(|| m.step(1. / 60., false));
        assert!(!m.shown());
    }

    #[test]
    fn a_toast_arrives_past_its_size_and_leaves_growing() {
        let mut t = ToastMotion::arrive();
        let mut most = 0f32;
        run(|| {
            let m = t.step(0., 1. / 60., false);
            most = most.max(t.scale.x);
            m
        });
        assert!(most > 1.005);
        t.leaving = true;
        run(|| t.step(0., 1. / 60., false));
        assert!(t.gone());
        assert!((t.scale.x - toast::LEAVE_SCALE).abs() < 1e-4);
    }

    #[test]
    fn items_come_in_one_after_another() {
        assert_eq!(item_in(0., 0, 4), 0.);
        assert!(item_in(0.3, 0, 4) > item_in(0.3, 3, 4));
        assert!(item_in(1., 3, 4) > 0.999);
    }

    #[test]
    fn a_pane_rises_past_its_size_and_settles() {
        let mut d = DialogMotion::default();
        d.set(true);
        let mut most = 0f32;
        run(|| {
            let m = d.step(1. / 60., false);
            most = most.max(d.scale.x);
            m
        });
        assert!(most > 1.005, "{most}");
        assert_eq!((d.scale.x, d.alpha), (1., 1.));
        d.set(false);
        run(|| d.step(1. / 60., false));
        assert!(!d.shown());
    }

    #[test]
    fn a_popover_is_thrown_then_morphs_out_of_its_control_and_back() {
        let a = Rect { x: 100., y: 100., w: 120., h: 40. };
        let c = Rect { x: 60., y: 60., w: 200., h: 160. };
        let mut m = MorphMotion { way: -1., ..Default::default() };
        let start = m.shape(a, c, 28.);
        assert_eq!((start.hx, start.hy), (60., 20.));
        m.set(true);
        // The press throws the control first; the surface waits a tenth of a second.
        let mut t = 0.;
        while t < 0.08 {
            m.step(1. / 60., false);
            t += 1. / 60.;
        }
        let thrown = m.shape(a, c, 28.);
        assert!(thrown.cy < 120. - 1., "thrown up: {}", thrown.cy);
        assert!(m.open.x == 0. && thrown.label == 1.);
        // Half way out it is carried below its place and still round.
        let mut early = None;
        let mut frames = 0;
        while m.step(1. / 60., false) {
            frames += 1;
            if early.is_none() && m.open.x > 0.9 {
                early = Some(m.shape(a, c, 28.));
            }
            assert!(frames < 2000);
        }
        let early = early.unwrap();
        assert!(early.cy > 140. + 5., "carried below its place: {}", early.cy);
        assert!(early.label == 0.);
        let end = m.shape(a, c, 28.);
        assert_eq!((end.cx, end.cy, end.hx, end.hy, end.r), (160., 140., 100., 80., 28.));
        assert_eq!(end.content, 1.);
        // Closing: the content goes first, then the glass slides back into the control.
        m.set(false);
        m.step(0.1, false);
        assert!(m.out < 0.2 && m.calm.x > 0.5);
        let mut frames = 0;
        while m.step(1. / 60., false) {
            frames += 1;
            assert!(frames < 2000);
        }
        assert!(!m.shown());
    }
}
