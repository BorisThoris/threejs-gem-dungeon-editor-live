//! Many points, by the boxes that they lie in, so that whoever looks for one of them asks only the boxes it could be in. The answer is to
//! the last bit what asking every point would give: a box says no more than any point in it could, by the same sums in the same order.

use gem_matter::V;
use gem_matter::same::{Alike, Same};
use std::collections::BTreeMap;

pub(crate) struct Lump { lo: V, hi: V, pub of: Vec<(V, u16)> }

/// Those points with their numbers, in boxes so wide.
pub(crate) fn lumps(points: impl Iterator<Item = (V, u16)>, wide: f32) -> Vec<Lump> {
    let mut all = BTreeMap::<[i32; 3], Lump>::new();
    for (p, i) in points {
        let l = all.entry([p.0, p.1, p.2].map(|v| (v / wide).floor() as i32)).or_insert(Lump { lo: p, hi: p, of: vec![] });
        l.lo = V(l.lo.0.smaller(p.0), l.lo.1.smaller(p.1), l.lo.2.smaller(p.2));
        l.hi = V(l.hi.0.larger(p.0), l.hi.1.larger(p.1), l.hi.2.larger(p.2));
        l.of.push((p, i));
    }
    all.into_values().collect()
}
impl Lump {
    /// No point in it is further along `d`.
    fn most(&self, d: V) -> f32 {
        let V(x, y, z) = d;
        V(if x > 0. { self.hi.0 } else { self.lo.0 }, if y > 0. { self.hi.1 } else { self.lo.1 }, if z > 0. { self.hi.2 } else { self.lo.2 }).dot(d)
    }
    /// No point in it is nearer to any in a box than this, squared.
    pub fn least(&self, lo: V, hi: V) -> f32 {
        let gap = |a: f32, b: f32, c: f32, d: f32| if a > d { a - d } else if c > b { c - b } else { 0. };
        let g = V(gap(self.lo.0, self.hi.0, lo.0, hi.0), gap(self.lo.1, self.hi.1, lo.1, hi.1), gap(self.lo.2, self.hi.2, lo.2, hi.2));
        g.dot(g)
    }
    /// Those of `all` that anything nearer than `within` to a point in this one can be in, the nearest first, and how near each is, squared.
    pub fn near<'a>(&self, all: impl IntoIterator<Item = &'a Lump>, within: f32) -> Vec<(f32, &'a Lump)> {
        let mut near: Vec<_> = all.into_iter().map(|o| (o.least(self.lo, self.hi), o)).filter(|o| o.0 < within * within).collect();
        near.sort_by(|a, b| a.0.against(&b.0));
        near
    }
}
/// How far the furthest of them all is along `d`.
pub(crate) fn furthest(all: &[Lump], d: V) -> f32 {
    let far = |l: &Lump, most: f32| l.of.iter().fold(most, |most, q| { let k = q.0.dot(d); if k > most { k } else { most } });
    let (mut first, mut at) = (f32::MIN, None);
    for l in all { let m = l.most(d); if m > first { (first, at) = (m, Some(l)); } }
    let most = at.map_or(f32::MIN, |l| far(l, f32::MIN));
    all.iter().fold(most, |most, l| if l.most(d) > most { far(l, most) } else { most })
}
/// The one nearest to a point and nearer than `within`, of what is `near` the box the point is in; of several as near the first by `order`.
pub(crate) fn nearest<K: Ord>(near: &[(f32, &Lump)], p: V, within: f32, order: impl Fn(V, u16) -> K) -> Option<u16> {
    let (mut best, mut found) = (within * within, None::<(V, u16)>);
    for (least, l) in near {
        if *least > best { break; }
        if l.least(p, p) > best { continue; }
        for &(q, i) in &l.of {
            let d = q - p;
            let d = d.dot(d);
            if d < best || d == best && found.is_some_and(|(o, j)| order(q, i) < order(o, j)) { (best, found) = (d, Some((q, i))); }
        }
    }
    found.map(|f| f.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Act, Figure, NONE, plan, pose};

    fn stands(f: Figure) -> Vec<V> { let mut parts = vec![]; pose(f, Act::Idle, 0., &mut parts); plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at)).collect() }

    #[test]
    fn what_is_furthest_out_is_what_asking_every_place_says() {
        for (n, &f) in Figure::ALL.iter().enumerate() {
            let mid = crate::lying::middle(f);
            let at: Vec<V> = stands(f).into_iter().map(|p| p - mid).collect();
            let boxes = lumps(at.iter().copied().zip(0..), 0.15);
            assert_eq!(boxes.iter().map(|l| l.of.len()).sum::<usize>(), at.len(), "{f:?}");
            for k in (n % 9..700).step_by(9) {
                let z = 1. - (2. * k as f32 + 1.) / 700.;
                let ((s, c), r) = ((k as f32 * 2.399_963).sine_cosine(), (1. - z * z).sqrt());
                let d = V(r * c, r * s, z);
                assert_eq!(furthest(&boxes, d).to_bits(), at.iter().map(|q| q.dot(d)).fold(f32::MIN, Alike::larger).to_bits(), "{f:?} along {d:?}");
            }
        }
    }
    #[test]
    fn what_lies_under_what_is_worn_is_what_asking_every_place_near_it_says() {
        const NEAR: f32 = 0.12;
        let mut n = 0;
        for &f in Figure::ALL {
            let (slots, at, says) = (&plan(f).slots, stands(f), crate::heat::under(f));
            if !slots.iter().any(|s| s.worn) { assert!(says.is_empty(), "{f:?}"); continue; }
            let cell = |p: V| [p.0, p.1, p.2].map(|v| (v / NEAR).floor() as i32);
            let mut own: Vec<([i32; 3], usize)> = (0..slots.len()).filter(|i| !slots[*i].worn).map(|i| (cell(at[i]), i)).collect();
            own.sort();
            for i in (n % 5..slots.len()).step_by(5) {
                let want = own.iter().map(|o| { let d = at[o.1] - at[i]; (d.dot(d), o.1 as u16) }).filter(|d| slots[i].worn && d.0 < NEAR * NEAR).min_by(|a, b| a.0.against(&b.0)).map_or(NONE, |d| d.1);
                assert_eq!(says[i], want, "{f:?}, place {i}");
            }
            n += 1;
        }
        assert!(n > 10, "{n} wear anything");
    }
}
