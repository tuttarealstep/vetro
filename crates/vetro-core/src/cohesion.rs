//! Glass that melts into its neighbours (Liquid Glass UI's COHESION): buttons near each other
//! grow a soft bridge and, closer still, become one body. Each glass draws its own side of the
//! bridge, so nothing is drawn twice.

use crate::lens::{MAX_NEARS, Near};
use crate::popup::Rect;

/// How soft the bridge is: REACH × the shorter glass's height, between REACH_MIN and REACH_MAX
/// px. Two glasses begin to melt once the gap between them is under it, and are one body once
/// the gap is under half of it.
pub const REACH: f32 = 1.2;
pub const REACH_MIN: f32 = 2.;
pub const REACH_MAX: f32 = 6.;

/// The bridge's softness between glass of this height and glass as tall or taller.
pub fn softness(height: f32) -> f32 {
    (REACH * height).max(REACH_MIN).min(REACH_MIN.max(REACH_MAX))
}

/// The gap between two boxes (0 when they touch or overlap).
pub fn gap(a: Rect, b: Rect) -> f32 {
    let gx = (a.x.max(b.x) - (a.x + a.w).min(b.x + b.w)).max(0.);
    let gy = (a.y.max(b.y) - (a.y + a.h).min(b.y + b.h)).max(0.);
    gx.hypot(gy)
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The neighbours `body` melts into, among `others` (pills: corner radius half the height), as
/// the lens takes them: relative to the body's centre, nearest first, at most [`MAX_NEARS`].
pub fn nears(body: Rect, others: &[Rect]) -> Vec<Near> {
    let (bx, by) = body.center();
    let mut found: Vec<(f32, Near)> = others
        .iter()
        .filter(|o| **o != body)
        .filter_map(|o| {
            let soft = softness(body.h.min(o.h));
            let g = gap(body, *o);
            // Eases in from a gap of `soft` to half of it.
            let k = soft * (1. - smooth(soft / 2., soft, g));
            (k > 0.05).then(|| {
                let (cx, cy) = o.center();
                (g, Near { x: cx - bx, y: cy - by, hx: o.w / 2., hy: o.h / 2., r: o.w.min(o.h) / 2., k })
            })
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().take(MAX_NEARS).map(|(_, n)| n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_buttons_melt_and_far_ones_do_not() {
        let a = Rect { x: 0., y: 0., w: 100., h: 40. };
        let near = Rect { x: 102., y: 0., w: 80., h: 40. };
        let far = Rect { x: 120., y: 0., w: 80., h: 40. };
        let found = nears(a, &[a, near, far]);
        assert_eq!(found.len(), 1);
        let n = found[0];
        assert_eq!((n.x, n.y, n.hx, n.r), (92., 0., 40., 20.));
        assert!(n.k > 5., "{}", n.k);
        assert_eq!(softness(40.), 6.);
        assert_eq!(gap(a, Rect { x: 103., y: 44., w: 10., h: 10. }), 5.);
    }
}
