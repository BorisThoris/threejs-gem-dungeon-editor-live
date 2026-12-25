//! What is asked of a thing with limbs. A bough that runs level bends where it leaves the trunk, however thick the trunk
//! is beside it: so its weight goes along the limbs, from the tips to the ground, by the sections its blueprint names, and
//! every section is asked for what lies beyond it, across the way the limb runs there.
//!
//! It grew the way it is and bears that: only what has been cut since counts against it. Sections that nobody has cut and
//! that carry no more than they did are as good as new, and nothing is ever asked of them.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::tuning::shards::{CORE_WEIGHS, LANDS, LEANS_ON, SNAPS, SNAPS_OFF};
use gem_matter::{GRAIN, NONE, Part, Plan, V};

/// One place across a limb, as it was made or as it is.
#[derive(Clone, Copy, Default)]
struct Cut { pressed: f32, pulled: f32, n: f32, mid: V, weighs: f32, over: V }
/// Where a limb gives first.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gives { /// How much of what it bears there is asked of it: over 1 it goes.
    pub share: f32, pub section: usize, /// How much is left of its narrowest place, 0 to 1.
    pub left: f32, /// The middle of what is left there, how far that reaches, which way the rest is drawn, and how far out it leaned of old.
    pub at: V, pub reach: f32, pub to: V, pub out: V }

/// Whether a figure is asked this way, or by level slices.
pub(crate) fn has(p: &Plan) -> bool { !p.sections.is_empty() }

/// Every section as it was made and as it is, and how far each reaches to every side of its middle, squared.
fn measured(p: &Plan, b: &Body, parts: &[Part], at: &[V], slice: f32) -> (Vec<Cut>, Vec<Cut>, Vec<f32>) {
    let big = (p.grain / GRAIN).larger(1.);
    let n = p.sections.len();
    let (mut made, mut is) = (vec![Cut::default(); n], vec![Cut::default(); n]);
    for (i, s) in b.skin.iter().enumerate() {
        let (q, slot, k) = (at[i], &p.slots[i], if p.slots[i].core { CORE_WEIGHS } else { 1. });
        let add = |c: &mut Cut, weighs: f32, holds: (f32, f32)| {
            // A leaf hangs on a limb and holds nothing.
            let k = if slot.thin { 0. } else { k };
            let w = weighs * big.raised(3) * k.larger(1.);
            *c = Cut { pressed: c.pressed + holds.0 * k * big * big, pulled: c.pulled + holds.1 * k * big * big, n: c.n + k, mid: c.mid + q * k, weighs: c.weighs + w, over: c.over + q * w };
        };
        add(&mut made[p.of[i] as usize], slot.stuff.weighs(), slot.stuff.holds(0, 0));
        if s.held { add(&mut is[p.of[i] as usize], s.stuff.weighs(), s.stuff.holds(s.heat, s.frail)); }
    }
    // How far each reaches to every side of its middle: as made, for the notch is in what it holds.
    let mut wide = vec![0f32; n];
    for (i, q) in at.iter().enumerate() {
        let (s, c) = (&p.sections[p.of[i] as usize], &made[p.of[i] as usize]);
        if p.slots[i].thin || c.n == 0. { continue; }
        let (r, a) = (*q - c.mid * (1. / c.n), parts[s.part as usize].face(s.axis));
        let r = r - a * r.dot(a);
        wide[p.of[i] as usize] += r.dot(r) / c.n * if p.slots[i].core { CORE_WEIGHS } else { 1. };
    }
    // Sections are as thick as they came to be; what a limb bears goes by a slice as thick as any other thing is asked by.
    for k in 0..n {
        let s = &p.sections[k];
        let on = if s.towards == NONE { continue } else { &made[s.towards as usize] };
        if made[k].n == 0. || on.n == 0. { continue; }
        let long = (made[k].mid * (1. / made[k].n) - on.mid * (1. / on.n)).len().clamp(GRAIN * 0.5, slice * 2.);
        for c in [&mut made, &mut is] { let c = &mut c[k]; (c.pressed, c.pulled) = (c.pressed * slice / long, c.pulled * slice / long); }
    }
    (made, is, wide)
}
/// How much is asked of each section of a body whose grains are at `at`, and where that is most. `slice`: how thick the
/// slices are that anything is asked by; `knock`: a blow, which is felt
/// where it has bitten and nowhere else.
pub(crate) fn asked(p: &Plan, b: &Body, parts: &[Part], at: &[V], slice: f32, knock: f32) -> (Vec<f32>, Gives) {
    let n = p.sections.len();
    let (made, is, wide) = measured(p, b, parts, at, slice);
    let bent = |cuts: &[Cut], knock: f32| {
        let (mut up, mut over) = (vec![0f32; n], vec![V::default(); n]);
        let mut out = vec![(0f32, V::default()); n];
        for k in (0..n).rev() {
            let (s, c) = (&p.sections[k], &cuts[k]);
            if c.n > 0. && c.pressed > 0. && up[k].abs() > 0. && s.towards != NONE {
                let (a, mid) = (parts[s.part as usize].face(s.axis), c.mid * (1. / c.n));
                // What lies beyond it, about the middle of what is left: across the limb it bends, along it it presses or pulls.
                let arm = over[k] - mid * up[k];
                let turn = arm.cross(V(0., 0., -1.));
                let turn = turn - a * turn.dot(a);
                let reach = (wide[k] * 0.5).sqrt().larger(GRAIN * 0.5);
                let (n, bends) = (up[k] * a.2, turn.len() / reach);
                let struck = if made[k].pressed > c.pressed * 1.05 { knock * GRAIN / reach } else { 0. };
                out[k] = (((n + bends) / c.pressed).larger((bends + struck - n) / c.pulled).larger(0.), V(arm.0, arm.1, 0.).norm());
            }
            let on = s.towards;
            if on != NONE { let on = on as usize; up[on] += up[k] + c.weighs; over[on] = over[on] + over[k] + c.over; }
        }
        (out, up, over)
    };
    let ((bore, ..), (now, up, over)) = (bent(&made, 0.), bent(&is, knock));
    let mut worst = Gives { share: 0., section: 0, left: 1., at: V::default(), reach: 0., to: V::default(), out: V::default() };
    let mut shares = vec![0.; n];
    for k in 0..n {
        if made[k].pressed > 0. && up[k] > 0. { worst.left = worst.left.smaller(is[k].pressed / made[k].pressed); }
        // As it grew, or lighter: that it bears.
        if is[k].n == 0. || is[k].pressed >= made[k].pressed && now[k].0 <= bore[k].0 { continue; }
        shares[k] = now[k].0 / (bore[k].0 * LEANS_ON).larger(1.);
        if shares[k] > worst.share {
            let (reach, was) = ((wide[k] * 0.5).sqrt().larger(GRAIN * 0.5), made[k].mid * (1. / made[k].n));
            let o = over[k] * (1. / up[k].larger(1e-3)) - was;
            (worst.share, worst.section, worst.at, worst.reach, worst.to, worst.out) = (shares[k], k, is[k].mid * (1. / is[k].n), reach, now[k].1, V(o.0, o.1, 0.) * (1. / wide[k].sqrt().larger(GRAIN)));
        }
    }
    (shares, worst)
}
/// Where a body snaps that comes down with `speed` on the place `hit`, its grains `held` lying at `at`: everything but that
/// place would go on, and hangs by the limbs that lead there. The worst first, and a few at most.
pub(crate) fn lands(p: &Plan, b: &Body, parts: &[Part], held: &[usize], at: &[V], slice: f32, hit: V, speed: f32) -> Vec<usize> {
    let (n, big) = (p.sections.len(), (p.grain / GRAIN).larger(1.));
    let flat = |v: V| V(v.0, v.1, 0.);
    let mut is = vec![Cut::default(); n];
    let (mut on, mut near) = (0, f32::MAX);
    for (&i, q) in held.iter().zip(at) {
        let (slot, stuff, c) = (&p.slots[i], b.skin[i].stuff, &mut is[p.of[i] as usize]);
        let k = if slot.core { CORE_WEIGHS } else { 1. };
        let w = stuff.weighs() * big.raised(3) * k;
        (c.weighs, c.over) = (c.weighs + w, c.over + *q * w);
        let d = (*q - hit).dot(*q - hit);
        if d < near { (on, near) = (p.of[i] as usize, d); }
        if slot.thin { continue; }
        (c.pulled, c.n, c.mid) = (c.pulled + stuff.holds(b.skin[i].heat, b.skin[i].frail).1 * k * big * big, c.n + k, c.mid + *q * k);
    }
    let mut wide = vec![0f32; n];
    for (&i, q) in held.iter().zip(at).filter(|h| !p.slots[*h.0].thin) {
        let k = p.of[i] as usize;
        let (r, a) = (*q - is[k].mid * (1. / is[k].n), parts[p.sections[k].part as usize].face(p.sections[k].axis));
        let r = r - a * r.dot(a);
        wide[k] += r.dot(r) / is[k].n * if p.slots[i].core { CORE_WEIGHS } else { 1. };
    }
    let (mut weighs, mut over, mut has) = (vec![0f32; n], vec![V::default(); n], vec![false; n]);
    has[on] = true;
    for k in (0..n).rev() {
        (weighs[k], over[k]) = (weighs[k] + is[k].weighs, over[k] + is[k].over);
        let to = p.sections[k].towards;
        if to != NONE { let to = to as usize; (weighs[to], over[to], has[to]) = (weighs[to] + weighs[k], over[to] + over[k], has[to] || has[k]); }
    }
    let all = is.iter().fold((0., V::default()), |a, c| (a.0 + c.weighs, a.1 + c.over));
    // Nothing holds the far end: what is struck at one end turns about its middle, and the rest of it hardly feels that.
    let mid = flat(all.1) * (1. / all.0.larger(1e-3));
    let round = is.iter().filter(|c| c.weighs > 0.).map(|c| { let r = flat(c.over) * (1. / c.weighs) - mid; r.dot(r) * c.weighs }).sum::<f32>() / all.0.larger(1e-3) + GRAIN * GRAIN;
    let struck = flat(hit) - mid;
    let mut out: Vec<(f32, usize)> = (0..n).filter(|k| p.sections[*k].towards != NONE && is[*k].pulled > 0.).filter_map(|k| {
        // The side that did not hit goes on.
        let (w, o) = if has[k] { (all.0 - weighs[k], all.1 - over[k]) } else { (weighs[k], over[k]) };
        // A twig is no matter, on either side.
        if weighs[k].smaller(all.0 - weighs[k]) < SNAPS_OFF * all.0 { return None; }
        let (s, here) = (&p.sections[k], is[k].mid * (1. / is[k].n));
        let a = parts[s.part as usize].face(s.axis);
        let turn = (o - here * w).cross(V(0., 0., -1.));
        let turn = turn - a * turn.dot(a);
        let next = &is[s.towards as usize];
        let long = if next.n > 0. { (here - next.mid * (1. / next.n)).len().clamp(GRAIN * 0.5, slice * 2.) } else { slice };
        let gets = (1. + struck.dot(flat(o) * (1. / w.larger(1e-3)) - mid) / round).abs() / (1. + struck.dot(struck) / round);
        let share = gets * turn.len() / (wide[k] * 0.5).sqrt().larger(GRAIN * 0.5) * (1. + speed * LANDS) / (is[k].pulled * slice / long);
        (share > 1.).then_some((share, k))
    }).collect();
    out.sort_by(|a, b| b.0.against(&a.0).then(a.1.cmp(&b.1)));
    // One break to a limb: beside it the next is as weak, and has nothing left to bear.
    let mut cuts: Vec<usize> = vec![];
    for (_, k) in out { if cuts.len() < SNAPS && cuts.iter().all(|c| p.sections[*c].part != p.sections[k].part) { cuts.push(k); } }
    cuts
}
/// Which sections lie beyond one, that one not among them.
pub(crate) fn beyond(p: &Plan, section: usize) -> Vec<bool> {
    let mut out = vec![false; p.sections.len()];
    for k in section + 1..out.len() { let on = p.sections[k].towards as usize; out[k] = on == section || on < k && out[on]; }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Figure, plan};

    fn tree(f: Figure) -> (&'static Plan, Body, Vec<Part>, Vec<V>) {
        let (p, mut parts) = (plan(f), vec![]);
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let at = p.slots.iter().map(|s| parts[s.part as usize].put(s.at)).collect();
        (p, Body::of(f, true, 0), parts, at)
    }
    /// A tree nobody has touched is asked for nothing, however its boughs lie.
    #[test]
    fn it_bears_what_it_grew() {
        for f in [Figure::Oak, Figure::Oak1, Figure::Oak2, Figure::Pine, Figure::Pine1, Figure::Birch, Figure::Birch1, Figure::Bush] {
            let (p, b, parts, at) = tree(f);
            assert_eq!(asked(p, &b, &parts, &at, GRAIN * 2.5 * p.grain / GRAIN, 0.).1.share, 0., "{f:?}");
        }
    }
    /// Cut half through where it leaves the trunk, the bough is asked for more than a cut near its tip, and what lies beyond
    /// it is that bough and no other.
    #[test]
    fn a_bough_gives_where_it_was_cut() {
        for f in [Figure::Oak, Figure::Birch] {
            let (p, b, parts, at) = tree(f);
            // The heaviest bough: its first section, and one far out on it.
            let first = (1..p.sections.len()).filter(|k| p.sections[*k].part != 0 && p.sections[p.sections[*k].towards as usize].part == 0).max_by_key(|k| beyond(p, *k).iter().filter(|x| **x).count()).expect("it has boughs");
            let far = beyond(p, first);
            let share = |of: usize, keep: f32| {
                let mut b = b.clone();
                let own: Vec<usize> = (0..p.slots.len()).filter(|i| p.of[*i] as usize == of && !p.slots[*i].thin).collect();
                for i in own.iter().take((own.len() as f32 * (1. - keep)) as usize) { b.drop(&p.slots[*i], *i); }
                asked(p, &b, &parts, &at, GRAIN * 2.5 * p.grain / GRAIN, 0.)
            };
            let solid = |k: usize| (0..p.slots.len()).filter(|i| p.of[*i] as usize == k && !p.slots[*i].thin).count();
            let root = (first..p.sections.len()).find(|k| (*k == first || far[*k]) && solid(*k) >= 6).unwrap();
            let shares: Vec<f32> = [0.5, 0.25, 0.1].iter().map(|k| share(root, *k).0[root]).collect();
            println!("{f:?}: bough of {} sections, root {root} with {} grains: {shares:?}", far.iter().filter(|x| **x).count(), solid(root));
            assert!(shares[0] < shares[1] && shares[1] < shares[2], "the less is left, the more is asked: {shares:?}");
            assert!(far.iter().enumerate().filter(|(_, x)| **x).all(|(k, _)| p.sections[k].part != 0), "none of the trunk is beyond it");
        }
    }
}
