//! What a close weapon looks like is what its own grains look like: how light each of them was made, what has been done to it since,
//! and how its stuff lies within a grain. A mesh has a shape and the finish of each piece of it; this lays the grains over that.

use super::{Vertex, draw, firearms, shield};
use gem_core::ether::Body;
use gem_matter::looks::{Lies, State, shown};
use gem_matter::{Act, Figure, Stuff, V, plan, pose};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// In the hand no edge of a face is longer than this, in tiles: about as far as from one grain to the next but one.
const SPAN: f32 = 0.05;
/// How far from a place its grains are looked for, in tiles.
const REACH: f32 = 0.12;
/// What counts for a stuff none of whose grains is within that, by the measure of `ALIKE`.
const FAR: f32 = 0.35;
/// What is this light on a grain is white on a mesh.
const FULL: f32 = 235.;
/// How many of them it lies between.
const ABOUT: usize = 4;
/// So much of how light or dark a grain was made is seen: the eye is nearer than it was made for.
const TONES: f32 = 0.45;
/// So much is added to both sides before a color is held against what it was, or black would be told from nearly black.
const DARK: f32 = 1.;
/// How much farther off, in tiles, a grain may be that is as light, as warm and as glossy as a face, and still be what it is of.
const ALIKE: f32 = 0.5;
/// How raw a place looks that something was knocked out of, of 255.
const BARE: u8 = 110;
/// How many figures are kept as they were cut. A shield that breaks is another one with each piece it loses.
const KEPT: usize = 48;

/// How a stuff lies and how it shines go to the shader as one number, for a face is all of one stuff.
pub(super) fn lying(lies: f32, gloss: f32) -> f32 { lies * 2. + gloss.clamp(0., 1.) }
pub(super) fn told(v: f32) -> (f32, f32) { let lies = (v * 0.5).floor(); (lies, v - lies * 2.) }
/// What most of these grains are.
pub(super) fn most(of: &[Stuff]) -> Stuff {
    Stuff::ALL.into_iter().max_by_key(|s| of.iter().filter(|o| *o == s).count()).unwrap_or(Stuff::Cloth)
}
/// Says of these places that they are of that stuff.
pub(super) fn say(mesh: &mut [Vertex], of: Stuff) {
    for v in mesh { v.color[3] = lying(of.lies() as u8 as f32, told(v.color[3]).1); }
}

/// A corner of a face as it is drawn: which face of the mesh that is a piece of, and how near it is to each of its corners.
struct Place { face: u32, share: [f32; 3], local: [f32; 3], lies: Lies, /// How light its grains were made, against all of the same finish.
    tone: [f32; 3], /// They themselves, by their place in `Cast::grains`, how much each counts, and what they come to.
    near: [(u32, f32); ABOUT], made: [f32; 3], gloss: f32 }
struct Cast { faces: usize, places: Vec<Place>, grains: Vec<u32> }

impl Cast {
    /// `body` only says which pieces there are.
    fn new(f: Figure, body: &Body, close: bool) -> Cast {
        let (mut parts, mut mesh) = (vec![], vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        let covered = draw(&mut mesh, f, body, &parts, 0., 0.);
        let slots = &plan(f).slots;
        let cell = |v: V| [v.0, v.1, v.2].map(|c| (c / REACH).floor() as i32);
        let (mut near, mut all) = (BTreeMap::<[i32; 3], Vec<(usize, V)>>::new(), [([0f32; 3], 0f32); Stuff::ALL.len()]);
        for (i, s) in slots.iter().enumerate().filter(|(_, s)| u32::from(s.part) < covered && !s.core) {
            let at = parts[s.part as usize].put(s.at);
            near.entry(cell(at)).or_default().push((i, at));
            let sum = &mut all[s.stuff as usize];
            for (sum, c) in sum.0.iter_mut().zip(s.rgb) { *sum += f32::from(c); }
            sum.1 += 1.;
        }
        let about = |at: V| {
            let [x, y, z] = cell(at);
            let near = &near;
            (-1..=1).flat_map(move |i| (-1..=1).flat_map(move |j| (-1..=1).filter_map(move |k| near.get(&[x + i, y + j, z + k])))).flatten()
                .map(move |&(i, p)| (i, (p - at).len())).filter(|g| g.1 < REACH)
        };
        // One finish is one thing, and so of one stuff: the one whose grains are nearest to all of its faces and most like it.
        let finish = |v: &Vertex| v.color.map(f32::to_bits);
        let mut votes = BTreeMap::<[u32; 4], [f32; Stuff::ALL.len()]>::new();
        for face in mesh.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| V(face[i].at[0], face[i].at[1], face[i].at[2]));
            let own = face[0].color;
            let mut least = [FAR; Stuff::ALL.len()];
            for (i, far) in about((a + b + c) * (1. / 3.)).chain(about(a)) {
                let (stuff, rgb) = (slots[i].stuff, slots[i].rgb.map(f32::from));
                least[stuff as usize] = least[stuff as usize].min((far - 2. * plan(f).grain).max(0.) + ALIKE * unlike(own, rgb, stuff));
            }
            for (sum, least) in votes.entry(finish(&face[0])).or_insert([0.; Stuff::ALL.len()]).iter_mut().zip(least) { *sum += least - FAR; }
        }
        let finishes: BTreeMap<_, _> = votes.into_iter().map(|(finish, votes)| {
            // Where the mesh reaches farther than any grain does, it is of what is most like it in the rest of the thing.
            let own = finish.map(f32::from_bits);
            let worth = |s: &Stuff| if votes.iter().any(|v| *v < 0.) { votes[*s as usize] } else {
                let (sum, n) = all[*s as usize];
                unlike(own, sum.map(|c| c / n), *s)
            };
            (finish, Stuff::ALL.into_iter().filter(|s| all[*s as usize].1 > 0.).min_by(|a, b| worth(a).total_cmp(&worth(b))))
        }).collect();
        let mut cast = Cast { faces: mesh.len() / 3, places: vec![], grains: vec![] };
        let mut known = vec![u32::MAX; slots.len()];
        let (mut cut, mut corners_known) = (vec![], HashMap::new());
        for (k, face) in mesh.chunks_exact(3).enumerate() {
            let corners = [0, 1, 2].map(|i| V(face[i].at[0], face[i].at[1], face[i].at[2]));
            let of = finishes.get(&finish(&face[0])).copied().flatten();
            cut.clear();
            split(corners, [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]], if close { SPAN } else { f32::MAX }, &mut cut);
            for &share in &cut {
                let mix = |of: &dyn Fn(usize) -> [f32; 3]| -> [f32; 3] { std::array::from_fn(|c| (0..3).map(|i| of(i)[c] * share[i]).sum()) };
                let at = corners[0] * share[0] + corners[1] * share[1] + corners[2] * share[2];
                let mut place = Place { face: k as u32, share, local: mix(&|i| face[i].local), lies: Lies::Even, tone: [1.; 3], near: [(0, 0.); ABOUT], made: [0.; 3], gloss: 0. };
                if let Some(of) = of {
                    (place.lies, place.gloss) = (of.lies(), f32::from(of.row().gloss) / 15.);
                    (place.near, place.made) = *corners_known.entry((of, [at.0, at.1, at.2].map(f32::to_bits))).or_insert_with(|| {
                        let (mut near, mut made) = ([(0, 0.); ABOUT], [0.; 3]);
                        let mut best = [(f32::MAX, usize::MAX); ABOUT];
                        for (i, far) in about(at).filter(|g| slots[g.0].stuff == of) {
                            let to = best.partition_point(|b| b.0 <= far);
                            if to < ABOUT { best[to..].rotate_right(1); best[to] = (far, i); }
                        }
                        let much = best.map(|b| if b.1 == usize::MAX { 0. } else { 1. / (b.0 / plan(f).grain).powi(2).max(0.1) });
                        let sum: f32 = much.iter().sum();
                        if sum == 0. { return (near, made); }
                        for ((to, b), much) in near.iter_mut().zip(best).zip(much).filter(|n| n.1 > 0.) {
                            if known[b.1] == u32::MAX { known[b.1] = cast.grains.len() as u32; cast.grains.push(b.1 as u32); }
                            *to = (known[b.1], much / sum);
                            for (made, c) in made.iter_mut().zip(slots[b.1].rgb) { *made += f32::from(c) * much / sum; }
                        }
                        (near, made)
                    });
                }
                cast.places.push(place);
            }
        }
        // Lighter or darker than the rest of the same finish, for a red cloth says nothing of how light a brown one is.
        let mut even = BTreeMap::<[u32; 4], ([f32; 3], f32)>::new();
        let of = |p: &Place| finish(&mesh[p.face as usize * 3]);
        for p in cast.places.iter().filter(|p| p.near[0].1 > 0.) {
            let sum = even.entry(of(p)).or_default();
            for (sum, c) in sum.0.iter_mut().zip(p.made) { *sum += c; }
            sum.1 += 1.;
        }
        for p in cast.places.iter_mut().filter(|p| p.near[0].1 > 0.) {
            let (sum, n) = even[&of(p)];
            p.tone = std::array::from_fn(|c| 1. + (p.made[c] / (sum[c] / n).max(1.) - 1.) * TONES);
        }
        cast
    }
}

/// How little a finish is like a grain of a color: how light it is, how warm, and how much it shines. Its light says least, for the
/// bright edge of a blade is far lighter than any grain of iron.
fn unlike(own: [f32; 4], rgb: [f32; 3], of: Stuff) -> f32 {
    let (light, lit) = ((own[0] + own[1] + own[2]).max(0.01), (rgb[0] + rgb[1] + rgb[2]).max(1.));
    (light - lit / FULL).abs() * 0.6 + (0..3).map(|c| (own[c] / light - rgb[c] / lit).abs()).sum::<f32>() + (own[3] - f32::from(of.row().gloss) / 15.).abs()
}

/// Cuts a face at the middle of its longest edge until none is longer than `span`. Two faces cut the edge they share at the same places.
fn split(at: [V; 3], share: [[f32; 3]; 3], span: f32, to: &mut Vec<[f32; 3]>) {
    let long = [0, 1, 2].map(|i| (at[(i + 1) % 3] - at[i]).len());
    let i = (0..3).max_by(|&a, &b| long[a].total_cmp(&long[b])).unwrap_or(0);
    if long[i] <= span { to.extend(share); return; }
    let (j, k) = ((i + 1) % 3, (i + 2) % 3);
    let (mid, half) = (at[i].lerp(at[j], 0.5), std::array::from_fn(|c| (share[i][c] + share[j][c]) * 0.5));
    split([at[i], mid, at[k]], [share[i], half, share[k]], span, to);
    split([mid, at[j], at[k]], [half, share[j], share[k]], span, to);
}

/// Lays its grains over the mesh of a figure, which begins at `from`. `covered`: how many of its parts that stands for. What is
/// `close` is cut as fine as its grains lie; the rest keeps its faces.
pub(super) fn dress(out: &mut Vec<Vertex>, from: usize, f: Figure, body: &Body, covered: u32, close: bool) {
    type Known = Vec<((Figure, u64, bool), Rc<Cast>)>;
    thread_local! { static KNOWN: RefCell<(Known, Vec<Vertex>, Vec<([f32; 3], f32)>)> = const { RefCell::new((vec![], vec![], vec![])) }; }
    if covered == 0 || out.len() == from { return; }
    let key = (f, if f == Figure::ArmShield { shield::gaps(body) } else { firearms::gaps(f, body) }, close);
    KNOWN.with_borrow_mut(|(all, mesh, now)| {
        let cast = all.iter().find(|c| c.0 == key).map(|c| c.1.clone()).unwrap_or_else(|| {
            let cast = Rc::new(Cast::new(f, body, close));
            if all.len() == KEPT { all.remove(0); }
            all.push((key, cast.clone()));
            cast
        });
        if cast.faces * 3 != out.len() - from { return; }
        let slots = &plan(f).slots;
        now.clear();
        let mut changed = false;
        now.extend(cast.grains.iter().map(|&i| {
            let i = i as usize;
            let s = &slots[i];
            let as_made = (s.rgb.map(f32::from), f32::from(s.stuff.row().gloss) / 15.);
            let Some(g) = body.skin.get(i) else { return as_made; };
            // Whoever draws it knows already that it is another stuff.
            if g.held && g.stuff != s.stuff { return as_made; }
            let is = if g.held { body.state(i) } else { State { raw: BARE, ..State::default() } };
            if g.held && g.rgb == s.rgb && is == State::default() { return as_made; }
            changed = true;
            let (rgb, gloss) = shown(s.stuff, if g.held { g.rgb } else { s.rgb }, &is, s.at, i);
            (rgb.map(f32::from), f32::from(gloss) / 15.)
        }));
        mesh.clear();
        mesh.extend(out.drain(from..));
        out.extend(cast.places.iter().map(|p| {
            let k = p.face as usize * 3;
            let [a, b, c] = [mesh[k], mesh[k + 1], mesh[k + 2]];
            let [u, v, w] = p.share;
            let of = |a: f32, b: f32, c: f32| a * u + b * v + c * w;
            let mut color: [f32; 4] = std::array::from_fn(|i| of(a.color[i], b.color[i], c.color[i]) * p.tone.get(i).unwrap_or(&1.));
            if changed && p.near[0].1 > 0. {
                let (mut rgb, mut gloss) = ([0.; 3], 0.);
                for (i, much) in p.near {
                    let (c, g) = now[i as usize];
                    for (sum, c) in rgb.iter_mut().zip(c) { *sum += c * much; }
                    gloss += g * much;
                }
                // Nothing is lighter for it than the grains are that make it so, and what has lost most of a color has lost its polish too.
                for i in 0..3 {
                    let (left, own) = ((rgb[i] + DARK) / (p.made[i] + DARK), rgb[i] / FULL);
                    let to = (color[i] * left).min(color[i].max(own));
                    color[i] = to + (to.min(own) - to) * (1. - left).max(0.);
                }
                color[3] = if gloss < p.gloss { color[3] * gloss / p.gloss } else { color[3] + (1. - color[3]).max(0.) * (gloss - p.gloss) };
            }
            color[3] = lying(p.lies as u8 as f32, color[3]);
            Vertex { at: std::array::from_fn(|i| of(a.at[i], b.at[i], c.at[i])), normal: std::array::from_fn(|i| of(a.normal[i], b.normal[i], c.normal[i])),
                local: p.local, color, depth: a.depth }
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::gear;

    fn seen(f: Figure, body: &Body) -> Vec<Vertex> {
        let (mut parts, mut out) = (vec![], vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        let covered = draw(&mut out, f, body, &parts, 0., 0.);
        dress(&mut out, 0, f, body, covered, true);
        out
    }

    #[test]
    fn a_haft_has_fibres_its_wrap_has_threads_and_its_head_was_drawn_out() {
        let f = Figure::ArmAxe;
        let axe = seen(f, &gear::hand(f, None, &Default::default(), 0));
        for lies in [Lies::Fibres, Lies::Threads, Lies::Drawn] {
            assert!(axe.iter().any(|v| told(v.color[3]).0 == lies as u8 as f32), "nothing on an axe is {lies:?}");
        }
        assert!(axe.iter().all(|v| told(v.color[3]).0 != Lies::Even as u8 as f32), "a part of it is of no stuff");
        let shader = include_str!("../shaders/weapon_mesh.wgsl");
        for lies in [Lies::Threads, Lies::Fibres, Lies::Drawn, Lies::Creased] {
            let line = format!("const {}: f32 = {}.0;", format!("{lies:?}").to_uppercase(), lies as u8);
            assert!(shader.contains(&line), "the shader has another number for {lies:?}");
        }
    }

    #[test]
    fn whatever_it_does_a_weapon_keeps_what_it_is_made_of() {
        let mut some = 0;
        for &f in Figure::ALL {
            for body in [gear::hand(f, None, &Default::default(), 0), Body::whole(f)] {
                for act in [Act::Idle, Act::Attack, Act::Open, Act::Charge, Act::Reap, Act::Fell, Act::Walk] { for step in [0., 0.3, 0.55, 0.9] {
                    let (mut parts, mut out) = (vec![], vec![]);
                    pose(f, act, step, &mut parts);
                    if super::super::draw_near(&mut out, f, &body, &parts, 0., 0.) == 0 { continue; }
                    some += 1;
                    assert!(out.iter().any(|v| told(v.color[3]).0 != Lies::Even as u8 as f32), "{f:?} {act:?} at {step} is of no stuff");
                } }
            }
        }
        assert!(some > 300, "only {some} were drawn");
    }

    #[test]
    fn no_steel_is_woven_and_every_haft_has_fibres() {
        use super::super::handheld::{BRASS, EDGE, OAK, STEEL};
        let mut hafts = 0;
        for &f in Figure::ALL {
            let body = gear::hand(f, None, &Default::default(), 0);
            let (mut parts, mut mesh) = (vec![], vec![]);
            pose(f, Act::Idle, 0., &mut parts);
            if draw(&mut mesh, f, &body, &parts, 0., 0.) == 0 { continue; }
            let hafted = matches!(f, Figure::ArmAxe | Figure::ArmSpear | Figure::ArmBill | Figure::ArmPick | Figure::ArmStaff | Figure::ArmFlail);
            for p in &Cast::new(f, &body, false).places {
                let finish = mesh[p.face as usize * 3].color;
                if [STEEL, EDGE, BRASS].contains(&finish) { assert!(!matches!(p.lies, Lies::Threads | Lies::Fibres), "{f:?} has metal that is {:?}", p.lies); }
                if hafted && finish == OAK { hafts += 1; assert_eq!(p.lies, Lies::Fibres, "{f:?}"); }
            }
        }
        assert!(hafts > 0);
    }

    #[test]
    fn what_becomes_of_a_grain_is_seen_where_it_is_and_nowhere_else() {
        for f in [Figure::ArmSword, Figure::ArmAxe, Figure::ArmGreatsword] {
            let mut body = gear::hand(f, None, &Default::default(), 0);
            let clean = seen(f, &body);
            let near = Cast::new(f, &body, true).grains[0] as usize;
            let mut parts = vec![];
            pose(f, Act::Idle, 0., &mut parts);
            let at = parts[plan(f).slots[near].part as usize].put(plan(f).slots[near].at);
            body.skin[near].rgb = [30, 90, 20];
            let now = seen(f, &body);
            assert_eq!(now.len(), clean.len());
            let changed: Vec<_> = now.iter().zip(&clean).filter(|(a, b)| a.color.iter().zip(b.color).any(|(a, b)| (a - b).abs() > 0.001)).collect();
            assert!(!changed.is_empty(), "nothing is seen of it on {f:?}");
            assert!(changed.iter().all(|(v, _)| (V(v.at[0], v.at[1], v.at[2]) - at).len() < REACH), "{f:?} changed far from it");
        }
    }
}
