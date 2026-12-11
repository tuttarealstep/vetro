//! The page leans in towards a point, lets go, and a ripple runs out of it (`glass-gather.ts` of
//! Liquid Glass UI, MIT, after GlimmScope of glimm.dev, MIT, Noman Ijaz). What arrives on a page
//! nobody pressed (a toast) is met by the page itself.

/// The length the field is measured by (px): the lean is strongest 0.45 × span from the point.
pub const SPAN: f32 = 420.;
/// The field ends this × span from the point.
pub const REACH: f32 = 1.15;
/// How long the page leans in, lets go, and the crest runs (s); the ring's ramps.
pub const IN: f32 = 0.36;
pub const RELEASE: f32 = 0.22;
pub const RUN: f32 = 1.1;
pub const RAMP: f32 = 0.14;
pub const RING_IN: f32 = 0.12;
/// Where the crest starts (share of the reach), and how narrow it is.
pub const PEEK: f32 = 0.08;
pub const TIGHT: f32 = 28.;
/// The pull at the point and the share of the span it fades over.
pub const PULL: f32 = 0.16;
pub const FALLOFF: f32 = 0.45;
/// The ring of blur (px; a toast asks for 40), the crest, the trough, the wake and the split.
pub const HAZE: f32 = 16.;
pub const CREST: f32 = 22.;
pub const TROUGH: f32 = 8.;
pub const WAKE: f32 = 14.;
pub const SPLIT: f32 = 2.;
/// A toast's own: a wider ring, and it comes up once the page has leant in half way, after
/// `TOAST_LEAD` s (a toast that only passes through has gone by then).
pub const TOAST_HAZE: f32 = 40.;
pub const TOAST_WAIT: f32 = 0.5;
pub const TOAST_LEAD: f32 = 0.048;

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// One frame of a gather: how far in the page is, how soft the ring, where the crest is (px from
/// the point) and how strong.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GatherFrame {
    pub gather: f32,
    pub haze: f32,
    pub front: f32,
    pub ring: f32,
}

/// The gather `t` s after it began, the page `from` of the way in already (a gather that takes
/// over from another), with the field reaching `reach` px. `None` once it is over.
pub fn gather_at(t: f32, from: f32, reach: f32) -> Option<GatherFrame> {
    if t < IN {
        let p = (t / IN).max(0.);
        let g = from + (1. - from) * ease(p) * p;
        return Some(GatherFrame { gather: g, haze: g, front: 0., ring: 0. });
    }
    let since = t - IN;
    let k = (since / RUN).clamp(0., 1.);
    if k >= 1. {
        return None;
    }
    let gather = (1. - since / RELEASE).max(0.).powi(2);
    let front = (PEEK + (1. - PEEK) * (1. - (1. - k).powf(2.4))) * reach;
    let ring = (1. - k).powf(1.2) * ease(since / RAMP) * ease(since / RING_IN);
    Some(GatherFrame { gather, haze: gather, front, ring })
}

/// The numbers the field is drawn with for a span of `span` px: reach, scale and crest width.
pub fn field(span: f32) -> (f32, f32, f32) {
    let span = span.max(120.);
    let reach = REACH * span;
    (reach, (span / 600.).clamp(0.25, 1.), 0.5 * reach / TIGHT.sqrt())
}

/// A page that turns (Sweep): it leans in towards where the wave will come from while the work
/// runs, is struck further in when it is done, and is let go as the wave leaves. `SWEEP` of the
/// original.
pub mod turn {
    /// How far in the page leans while it waits, reached over `GATHER` s.
    pub const HOLD: f32 = 1.35;
    pub const GATHER: f32 = 1.5;
    /// Struck this far in when the work is done, over `SNAP` s; the wave leaves then.
    pub const STRIKE: f32 = 1.8;
    pub const SNAP: f32 = 0.7;
    /// The page lets go of its lean as the wave leaves (`letGo`), and as a turn that failed does.
    pub const LET_GO: f32 = 0.24;
}

/// Where a turning page is: the lean's frame, and how long the wave has been running (s), `None`
/// before it leaves. `None` altogether once a failed turn has let the page go; a turn that went
/// on is over when its wave is, which its caller times.
pub fn turn_at(t: f32, done: Option<f32>, failed: Option<f32>, reach: f32) -> Option<(GatherFrame, Option<f32>)> {
    let _ = reach;
    let waiting = |t: f32| turn::HOLD * ease(t / turn::GATHER) * (t / turn::GATHER).clamp(0., 1.);
    let lean = |g: f32| GatherFrame { gather: g, haze: g.min(1.), front: 0., ring: 0. };
    if let Some(f) = failed {
        let g0 = waiting(t - f);
        let g = g0 * (1. - f / turn::LET_GO).max(0.).powi(2);
        return (f < turn::LET_GO).then(|| (lean(g), None));
    }
    // (The page is given the time it takes to lean in, however soon the work is done.)
    let Some(d) = done.map(|d| t - (t - d).max(turn::GATHER)).filter(|&d| d >= 0.) else { return Some((lean(waiting(t)), None)) };
    let g0 = waiting(t - d);
    if d < turn::SNAP {
        // The blow: fastest as it starts, slowing as it lands, the rest of the way in.
        let top = turn::STRIKE.max(g0);
        let length = turn::SNAP * (1. - g0 / top);
        let blow = if length > 0. { (d / length).clamp(0., 1.) } else { 1. };
        if blow < 1. {
            return Some((lean(g0 + (top - g0) * (1. - (1. - blow).powi(3))), None));
        }
    }
    let length = turn::SNAP * (1. - g0.min(turn::STRIKE) / turn::STRIKE);
    let since = (d - length).max(0.);
    let gather = turn::STRIKE * (1. - since / turn::LET_GO).max(0.).powi(2);
    Some((lean(gather), Some(since)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_leans_in_then_lets_go_and_a_crest_runs_out() {
        let (reach, scale, width) = field(SPAN);
        assert!((reach - 483.).abs() < 0.1 && (scale - 0.7).abs() < 1e-4 && width > 45. && width < 46.);
        assert_eq!(gather_at(0., 0., reach).unwrap().gather, 0.);
        let half = gather_at(IN / 2., 0., reach).unwrap();
        assert!(half.gather > 0.2 && half.gather < 0.3, "{}", half.gather);
        let full = gather_at(IN - 1e-4, 0., reach).unwrap();
        assert!(full.gather > 0.99 && full.ring == 0.);
        // Let go within 220 ms, while the crest runs on.
        let after = gather_at(IN + RELEASE, 0., reach).unwrap();
        assert!(after.gather < 1e-6 && after.ring > 0.3 && after.front > PEEK * reach);
        let late = gather_at(IN + RUN * 0.9, 0., reach).unwrap();
        assert!(late.front > 0.95 * reach && late.ring < 0.1);
        assert_eq!(gather_at(IN + RUN, 0., reach), None);
    }

    #[test]
    fn a_turning_page_waits_leaning_in_is_struck_and_let_go_as_the_wave_leaves() {
        let reach = 480.;
        let (w, wave) = turn_at(3., None, None, reach).unwrap();
        assert!((w.gather - turn::HOLD).abs() < 1e-4 && wave.is_none());
        // Done after waiting 3 s: struck from HOLD to STRIKE in a share of SNAP.
        let (struck, wave) = turn_at(3.1, Some(0.1), None, reach).unwrap();
        assert!(struck.gather > turn::HOLD && struck.gather < turn::STRIKE && wave.is_none());
        let (going, wave) = turn_at(3.4, Some(0.4), None, reach).unwrap();
        assert!(going.gather < turn::STRIKE && going.ring == 0. && wave.is_some());
        let (gone, _) = turn_at(3.8, Some(0.8), None, reach).unwrap();
        assert_eq!(gone.gather, 0.);
        // Failed: let go, no wave.
        assert!(turn_at(1., None, Some(0.1), reach).unwrap().1.is_none());
        assert!(turn_at(1., None, Some(0.3), reach).is_none());
    }
}
