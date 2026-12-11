//! The search field (Liquid Glass UI's `GlassSearch`): it looks in several layers at once (apps,
//! files, people) and grows down into its results, one body of glass throughout. Typing ranks
//! what every layer holds; the best match completes the text.

use crate::spring::{Spring, SpringConfig};

/// The field is 48 px tall; its glass is shaded for that height however far it has opened.
pub const HEIGHT: f32 = 48.;
pub const CORNER: f32 = 24.;

/// The field growing into its results (mass 7, stiffness 586, damping 132) and shutting over
/// them (mass 4, stiffness 307, damping 132): shutting is the softer, so an emptied field never
/// snaps.
pub const OPENING: SpringConfig = SpringConfig { omega: 9.150, zeta: 1.031 };
pub const CLOSING: SpringConfig = SpringConfig { omega: 8.761, zeta: 1.883 };

/// One result: which layer, which of its items, how well it matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub layer: usize,
    pub item: usize,
    pub score: u8,
}

/// How well `label` answers `query` (lowercase): 3 starts with it, 2 a word starts with it, 1
/// holds it, 0 not at all.
pub fn score(label: &str, query: &str) -> u8 {
    let label = label.to_lowercase();
    if query.is_empty() {
        return 0;
    }
    if label.starts_with(query) {
        3
    } else if label.split(|c: char| !c.is_alphanumeric()).any(|word| word.starts_with(query)) {
        2
    } else if label.contains(query) {
        1
    } else {
        0
    }
}

/// Every item of `layers` (their labels) that answers `query`, best first, then in the layers'
/// order. `only` keeps one layer.
pub fn rank(query: &str, layers: &[Vec<String>], only: Option<usize>) -> Vec<Hit> {
    let own: Vec<usize> = layers.iter().map(Vec::len).collect();
    rank_found(query, layers, &own, only)
}

/// [`rank`], where the items of layer `l` from `own[l]` on were found by the layer itself (a
/// search of its own that answered later): they have matched already and are only ranked.
pub fn rank_found(query: &str, layers: &[Vec<String>], own: &[usize], only: Option<usize>) -> Vec<Hit> {
    let query = query.trim().to_lowercase();
    let mut hits: Vec<Hit> = layers
        .iter()
        .enumerate()
        .filter(|(layer, _)| only.is_none_or(|o| o == *layer))
        .flat_map(|(layer, items)| items.iter().enumerate().map(move |(item, label)| (layer, item, label)))
        .filter_map(|(layer, item, label)| {
            let found = item >= own.get(layer).copied().unwrap_or(usize::MAX);
            let score = if found { score(label, &query).max(1) } else { score(label, &query) };
            (score > 0).then_some(Hit { layer, item, score })
        })
        .collect();
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.layer.cmp(&b.layer)).then(a.item.cmp(&b.item)));
    hits
}

/// The rest of `label` after what was typed, when the label starts with it.
pub fn completion(query: &str, label: &str) -> Option<String> {
    if query.is_empty() || label.chars().count() <= query.chars().count() {
        return None;
    }
    let head: String = label.chars().take(query.chars().count()).collect();
    (head.to_lowercase() == query.to_lowercase()).then(|| label.chars().skip(query.chars().count()).collect())
}

/// The layers that answered, in their order.
pub fn answered(hits: &[Hit]) -> Vec<usize> {
    let mut layers: Vec<usize> = hits.iter().map(|h| h.layer).collect();
    layers.sort_unstable();
    layers.dedup();
    layers
}

/// The layers budding off the empty field as droplets, and its placeholder flowing through it
/// (`SEARCH`, `BUD` and `SPRINGS.bud*` in Liquid Glass UI).
pub mod buds {
    use crate::spring::SpringConfig;

    /// At most this many droplets, each as tall as the field.
    pub const DROPLETS: usize = 4;
    /// The gap between droplets, and between the field and the first one (px).
    pub const GAP: f32 = 8.;
    /// The field keeps at least this much of itself when its droplets are out (px).
    pub const BODY_MIN: f32 = 120.;
    /// How long the empty field waits, under focus or the pointer, before its layers bud off (s).
    pub const LAYERS_AFTER: f32 = 2.;
    /// Typed in while its droplets are out, the field takes them back in first: it opens this much later (s).
    pub const MELT: f32 = 0.091;
    /// The text's room follows the field's end: over this long as the droplets come out, and back (s).
    pub const ROW: f32 = 0.5;
    pub const ROW_BACK: f32 = 0.248;
    /// A droplet's icon begins to show this far out (0–1) and is all there here; it grows from
    /// this share of its size and clears out of this much blur (px).
    pub const ICON_FROM: f32 = 0.7;
    pub const ICON_TO: f32 = 0.99;
    pub const ICON_SCALE: f32 = 0.4;
    pub const ICON_BLUR: f32 = 7.;
    /// A placeholder too long for the field flows through it at this speed (px/s), its two
    /// copies this far apart (px), fading out over this much at both ends of its room (px).
    pub const FLOW_SPEED: f32 = 44.;
    pub const FLOW_GAP: f32 = 40.;
    pub const FLOW_FADE: f32 = 14.;

    /// The body has pulled back this long before the first droplet shows; the others follow
    /// together `LEAD` later, each `STAGGER` after the one before (s).
    pub const WAIT: f32 = 0.117;
    pub const LEAD: f32 = 0.05;
    pub const STAGGER: f32 = 0.02;
    /// Where the others start from: this share of the way from the first droplet's place to their own.
    pub const FROM: f32 = 0.5;
    /// A droplet's size as it comes out (× its own); full size this far along (0–1), each one after the first that much later.
    pub const SEED: f32 = 0.35;
    pub const GROWN: f32 = 0.55;
    pub const GROWN_STEP: f32 = 0.05;
    /// The furthest a droplet swings past its place (× its way there).
    pub const OVERSHOOT: f32 = 0.06;
    /// The bridge between a droplet and what it buds from, at most (× the field's height).
    pub const SOFTNESS: f32 = 0.26;

    /// The body pulling back, a droplet on its way out, and all of it going back in.
    pub const BODY: SpringConfig = SpringConfig { omega: 9., zeta: 0.6 };
    pub const OUT: SpringConfig = SpringConfig { omega: 10.8, zeta: 0.75 };
    pub const IN: SpringConfig = SpringConfig { omega: 31.46, zeta: 1. };
}

/// How many droplets a field `width` px wide lets out for `layers` layers: as many as leave it
/// room to type in, and fewer than two are none.
pub fn droplet_count(width: f32, layers: usize) -> usize {
    let fit = ((width - buds::BODY_MIN) / (HEIGHT + buds::GAP)).floor().max(0.) as usize;
    let fit = fit.min(buds::DROPLETS);
    if layers > 1 && fit > 1 { fit.min(layers) } else { 0 }
}

/// Where a droplet is drawn and how its button rides with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bud {
    /// The glass's droplet: centre relative to the field's, radius, bridge softness.
    pub drop: Option<crate::lens::Droplet>,
    /// How far it is from its place (px), its size (× its own), how far out it is (0–1).
    pub dx: f32,
    pub size: f32,
    pub out: f32,
}

/// A droplet's icon: opacity, size (× its own) and blur (px), from how far out its droplet is.
pub fn icon_in(out: f32) -> (f32, f32, f32) {
    let f = ((out - buds::ICON_FROM) / (buds::ICON_TO - buds::ICON_FROM).max(0.01)).clamp(0., 1.);
    (f, buds::ICON_SCALE + (1. - buds::ICON_SCALE) * f, (1. - f) * buds::ICON_BLUR)
}

/// The row of droplets of one field.
#[derive(Clone, Debug, Default)]
pub struct BudMotion {
    pub body: Spring,
    pub each: Vec<Spring>,
    clock: f32,
    /// How much they are on their way in (0–1): their bridges let go sooner then.
    closing: f32,
}

impl BudMotion {
    /// Advances `n` droplets by `dt`, out while `apart`. Returns whether anything still moves.
    pub fn step(&mut self, n: usize, apart: bool, dt: f32) -> bool {
        self.each.resize(n, Spring::default());
        let mut moving = self.body.step(if apart { 1. } else { 0. }, if apart { buds::BODY } else { buds::IN }, dt);
        self.clock = if apart { self.clock + dt } else { 0. };
        for (i, s) in self.each.iter_mut().enumerate() {
            let at = buds::WAIT + if i == 0 { 0. } else { buds::LEAD + (i - 1) as f32 * buds::STAGGER };
            let out = apart && self.clock >= at;
            if s.step(if out { 1. } else { 0. }, if out { buds::OUT } else { buds::IN }, dt) || (apart && !out) {
                moving = true;
            }
        }
        let way = if apart { -12. } else { 12. };
        self.closing = (self.closing + way * dt).clamp(0., 1.);
        moving
    }

    /// Jumps to out or in and stops (reduced motion).
    pub fn settle(&mut self, n: usize, apart: bool) {
        self.each.resize(n, Spring::default());
        let x = if apart { 1. } else { 0. };
        self.body.settle(x);
        self.each.iter_mut().for_each(|s| s.settle(x));
        self.closing = 1. - x;
    }

    /// The body is not whole: some of it is out, or on its way.
    pub fn out(&self) -> bool {
        self.body.x.abs() > 1e-3 || self.each.iter().any(|s| s.x.abs() > 1e-3)
    }

    /// The field `w` × `h` px with its droplets resting at its top right: how far the body has
    /// pulled back (px), and each droplet.
    pub fn shape(&self, w: f32, h: f32) -> (f32, Vec<Bud>) {
        let n = self.each.len();
        if n == 0 {
            return (0., vec![]);
        }
        let r = HEIGHT / 2.;
        let rest = |i: usize| w / 2. - r - (n - 1 - i) as f32 * (HEIGHT + buds::GAP);
        let y = r - h / 2.;
        let first = rest(0);
        // The body ends as far before the first droplet as the droplets are from each other.
        let pull = (w / 2. - (first - r - buds::GAP)).max(0.) * self.body.x.clamp(0., 1.2);
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let bud = self
            .each
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let d = s.x.min(1. + buds::OVERSHOOT);
                let size = lerp(buds::SEED, 1., smooth(0., (buds::GROWN + i as f32 * buds::GROWN_STEP).min(1.), d));
                let x = lerp(lerp(first, rest(i), buds::FROM), rest(i), d);
                let soft = HEIGHT * buds::SOFTNESS * smooth(0., 0.15, d) * (1. - smooth(0.8, 1., d));
                let drop = (d > 1e-3).then_some(crate::lens::Droplet { x, y, r: r * size, k: soft * (1. - 0.6 * self.closing) });
                Bud { drop, dx: x - rest(i), size, out: d.clamp(0., 1.) }
            })
            .collect();
        (pull, bud)
    }
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Where a placeholder `width` px wide that flows through its room is, `t` seconds in: the
/// offset of its first copy (px, ≤ 0). The second follows `width + FLOW_GAP` after it.
pub fn flow_offset(width: f32, t: f32) -> f32 {
    let lap = width + buds::FLOW_GAP;
    -((t * buds::FLOW_SPEED) % lap)
}

/// How much of a glyph at `x` in a room `room` px wide shows: it fades out at both ends.
pub fn flow_fade(x: f32, room: f32) -> f32 {
    let f = buds::FLOW_FADE;
    (x / f).min((room - x) / f).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layers() -> Vec<Vec<String>> {
        vec![
            vec!["Note".into(), "Calendario".into(), "Mappe".into()],
            vec!["Note della riunione.pdf".into(), "Bozza".into()],
            vec!["Anna Notari".into()],
        ]
    }

    #[test]
    fn best_matches_first() {
        let hits = rank("no", &layers(), None);
        let labels: Vec<(usize, usize)> = hits.iter().map(|h| (h.layer, h.item)).collect();
        assert_eq!(labels, vec![(0, 0), (1, 0), (2, 0)]);
        assert_eq!(hits[2].score, 2, "a word of Anna Notari starts with it");
        assert!(rank("", &layers(), None).is_empty());
        assert_eq!(rank("no", &layers(), Some(1)).len(), 1);
        assert_eq!(answered(&hits), vec![0, 1, 2]);
    }

    #[test]
    fn the_best_match_completes_the_text() {
        assert_eq!(completion("cal", "Calendario").as_deref(), Some("endario"));
        assert_eq!(completion("Note", "Note"), None);
        assert_eq!(completion("ap", "Mappe"), None);
    }

    #[test]
    fn what_a_layer_found_itself_is_ranked_but_not_filtered() {
        let layers = vec![vec!["Note".into()], vec!["Verbale del 3 marzo".into(), "Note spese".into()]];
        let hits = rank_found("not", &layers, &[1, 0], None);
        // Both found items stay, the one that starts with the text first.
        assert_eq!(hits.len(), 3);
        assert_eq!((hits[0].layer, hits[0].score), (0, 3));
        assert_eq!((hits[1].layer, hits[1].item), (1, 1));
        assert_eq!((hits[2].layer, hits[2].item, hits[2].score), (1, 0, 1));
    }
    #[test]
    fn the_layers_bud_off_as_many_as_fit() {
        assert_eq!(droplet_count(384., 3), 3);
        assert_eq!(droplet_count(384., 6), 4);
        assert_eq!(droplet_count(240., 3), 2);
        assert_eq!(droplet_count(200., 3), 0, "one would fit: none");
        assert_eq!(droplet_count(384., 1), 0);
    }

    #[test]
    fn the_body_pulls_back_and_the_droplets_come_out_in_turn() {
        let mut m = BudMotion::default();
        m.step(3, true, 0.1);
        assert!(m.body.x > 0. && m.each.iter().all(|s| s.x == 0.), "the body first");
        for _ in 0..120 {
            m.step(3, true, 1. / 60.);
        }
        let (pull, buds) = m.shape(384., 48.);
        // Out: each droplet rests in its place at the field's end, the body ends 8 px before the first.
        assert!((pull - (3. * 56.)).abs() < 0.5, "{pull}");
        let rests: Vec<f32> = buds.iter().map(|b| b.drop.unwrap().x).collect();
        assert!((rests[2] - 168.).abs() < 0.5 && (rests[0] - 56.).abs() < 0.5, "{rests:?}");
        assert!(buds.iter().all(|b| (b.size - 1.).abs() < 1e-3 && b.out > 0.99));
        assert_eq!(icon_in(1.).0, 1.);
        assert_eq!(icon_in(0.5).0, 0.);
        for _ in 0..60 {
            m.step(3, false, 1. / 60.);
        }
        assert!(!m.out(), "back in");
        assert!(m.shape(384., 48.).1.iter().all(|b| b.drop.is_none()));
    }

    #[test]
    fn a_long_placeholder_flows_round() {
        assert_eq!(flow_offset(100., 0.), 0.);
        assert!((flow_offset(100., 1.) + 44.).abs() < 1e-3);
        assert!(flow_offset(100., 140. / 44.).abs() < 1e-3, "one lap later it is where it began");
        assert_eq!(flow_fade(0., 200.), 0.);
        assert_eq!(flow_fade(100., 200.), 1.);
        assert!((flow_fade(7., 200.) - 0.5).abs() < 1e-3);
    }
}
