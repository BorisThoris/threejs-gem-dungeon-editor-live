//! What a close weapon looks like is what its own grains look like: how light each of them was made, what has been done to it since,
//! and how its stuff lies within a grain. A mesh has a shape and the finish of each piece of it; this lays the grains over that.

use super::{Vertex, cut::{Cuts, Fine}, finish::{self, Finish, Of}, firearms, lay, shield};
use gem_core::ether::Body;
use gem_matter::looks::{Lies, State, shown};
use gem_matter::{Act, Figure, Stuff, V, plan, pose};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// In the hand no edge of a face is longer than this, in tiles: about as far as from one grain to the next but one.
const SPAN: f32 = 0.05;
/// How far from a place its grains are looked for, in tiles.
const REACH: f32 = 0.12;
/// What is this light on a grain is white on a mesh.
const FULL: f32 = 235.;
/// How many of them it lies between.
const ABOUT: usize = 4;
/// So much of how light or dark a grain was made is seen: the eye is nearer than it was made for.
const TONES: f32 = 0.45;
/// So much is added to both sides before a color is held against what it was, or black would be told from nearly black.
const DARK: f32 = 1.;
/// How raw a place looks that something was knocked out of, of 255.
const BARE: u8 = 110;
/// How many weapons are kept as they were cut. The one that was not drawn for the longest time goes first.
const KEPT: usize = 24;
/// So many corners are given their grains at once. A weapon is seen in its plain finish until all have them, which is over before it is up.
const AT_ONCE: usize = if cfg!(test) { usize::MAX } else { 500 };
/// The glove tells its places five times as large as they are, and a hide has one measure wherever it is.
const HIDES: f32 = 5.;

/// How a stuff lies and how it shines go to the shader as one number, for a face is all of one stuff.
pub(super) fn lying(lies: f32, gloss: f32) -> f32 { lies * 2. + gloss.clamp(0., 1.) }
pub(super) fn told(v: f32) -> (f32, f32) { let lies = (v * 0.5).floor(); (lies, v - lies * 2.) }
/// What most of these grains are.
pub(super) fn most(of: &[Stuff]) -> Stuff {
    Stuff::ALL.into_iter().max_by_key(|s| of.iter().filter(|o| *o == s).count()).unwrap_or(Stuff::Cloth)
}
/// Says of these places that they are of that stuff. A sleeve says itself that it has threads: what is said here to be cloth is a glove or
/// a strap, and those are leather.
pub(super) fn say(mesh: &mut [Vertex], of: Stuff) {
    let of = if of == Stuff::Cloth { Of::Leather } else { Of::Is(of) };
    let lies = of.lies() as u8 as f32;
    for v in mesh { v.color[3] = lying(lies, told(v.color[3]).1); }
}

fn at(v: &Vertex) -> V { V(v.at[0], v.at[1], v.at[2]) }

/// Grains by where they are: the one in the middle parts the others along one axis, those before it from those behind, and so on with
/// the next axis in either half.
struct Tree(Vec<(V, u32)>);
/// The nearest so far, and the square of how far each is.
type Best = [(f32, u32); ABOUT];
const NONE: Best = [(REACH * REACH, u32::MAX); ABOUT];

fn along(V(x, y, z): V, axis: usize) -> f32 { [x, y, z][axis] }
impl Tree {
    fn new(mut of: Vec<(V, u32)>) -> Tree {
        fn part(of: &mut [(V, u32)], axis: usize) {
            if of.len() < 2 { return; }
            let mid = of.len() / 2;
            of.select_nth_unstable_by(mid, |a, b| along(a.0, axis).total_cmp(&along(b.0, axis)).then(a.1.cmp(&b.1)));
            let (low, high) = of.split_at_mut(mid);
            part(low, (axis + 1) % 3);
            part(&mut high[1..], (axis + 1) % 3);
        }
        part(&mut of, 0);
        Tree(of)
    }
    fn near(&self, at: V, best: &mut Best) {
        fn look(of: &[(V, u32)], axis: usize, at: V, best: &mut Best) {
            let mid = of.len() / 2;
            let Some(&(p, i)) = of.get(mid) else { return; };
            let off = p - at;
            let far = off.dot(off);
            let to = best.partition_point(|b| b.0 <= far);
            if to < ABOUT { best[to..].rotate_right(1); best[to] = (far, i); }
            let past = along(at, axis) - along(p, axis);
            let (low, high) = (&of[..mid], &of[mid + 1..]);
            let (first, then) = if past < 0. { (low, high) } else { (high, low) };
            look(first, (axis + 1) % 3, at, best);
            if past * past < best[ABOUT - 1].0 { look(then, (axis + 1) % 3, at, best); }
        }
        look(&self.0, 0, at, best);
    }
}

/// What a corner is seen by: the grains, by their place in `Cast::grains`, how much each counts, and what they come to as they were made.
/// `own`: they are of the stuff its finish is.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Near { grains: [(u32, f32); ABOUT], made: [f32; 3], gloss: f32, own: bool }
/// A corner of a piece of a face: how near it is to each corner of that, and how light its grains were made, against all of one finish.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place { share: [f32; 3], local: [f32; 3], corner: u32, tone: f32 }

/// A weapon as it was made, with nothing missing. `ends`: where the places of each face end.
struct Cast { mesh: Vec<Vertex>, of: Vec<Option<Of>>, close: bool, ends: Vec<u32>, places: Vec<Place>, corners: Vec<Near>, grains: Vec<u32>, todo: Option<Todo> }
/// What is only needed until every face has its places.
struct Todo { trees: Vec<Tree>, corners: HashMap<(u8, [u32; 3]), u32>, grains: Vec<u32> }

/// It at rest, in the finishes its mesh was given.
fn plain(f: Figure, body: &Body) -> (Vec<Vertex>, Vec<gem_matter::Part>, u32) {
    let (mut parts, mut mesh) = (vec![], vec![]);
    pose(f, Act::Idle, 0., &mut parts);
    let covered = lay(&mut mesh, f, body, &parts, (0., 0.), false);
    (mesh, parts, covered)
}

impl Cast {
    fn new(f: Figure, close: bool) -> Cast {
        let (mesh, parts, covered) = plain(f, &Body::whole(f));
        let mut by = vec![vec![]; Stuff::ALL.len()];
        for (i, s) in plan(f).slots.iter().enumerate().filter(|(_, s)| u32::from(s.part) < covered && !s.core) {
            by[s.stuff as usize].push((parts[s.part as usize].put(s.at), i as u32));
        }
        let trees: Vec<_> = by.into_iter().map(Tree::new).collect();
        let mut known: Vec<([u32; 4], Option<Of>)> = vec![];
        let of = mesh.chunks_exact(3).map(|face| {
            let key = face[0].color.map(f32::to_bits);
            let said = known.iter().find(|k| k.0 == key).map(|k| k.1).unwrap_or_else(|| {
                let said = finish::of(face[0].color);
                known.push((key, said));
                said
            });
            said.or_else(|| {
                let mut best = NONE;
                for tree in &trees { tree.near(at(&face[0]), &mut best); }
                plan(f).slots.get(best[0].1 as usize).map(|s| Of::Is(s.stuff))
            })
        }).collect();
        let todo = Todo { trees, corners: HashMap::new(), grains: vec![u32::MAX; plan(f).slots.len()] };
        Cast { mesh, of, close, ends: vec![], places: vec![], corners: vec![], grains: vec![], todo: Some(todo) }
    }

    /// Gives the next faces their places, until so many corners have been looked up or none is left. Says whether all was known before.
    fn learn(&mut self, f: Figure, most: usize) -> bool {
        let Some(todo) = &mut self.todo else { return true; };
        let (slots, grain) = (&plan(f).slots, plan(f).grain);
        let until = self.corners.len().saturating_add(most);
        let mut cut = vec![];
        for (k, face) in self.mesh.chunks_exact(3).enumerate().skip(self.ends.len()) {
            if self.corners.len() >= until { return false; }
            let ends = [0, 1, 2].map(|i| at(&face[i]));
            cut.clear();
            split(ends, [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]], if self.close { SPAN } else { f32::MAX }, &mut cut);
            let hide = if self.of[k] == Some(Of::Leather) { HIDES } else { 1. };
            for &share in &cut {
                let local = std::array::from_fn(|c| (0..3).map(|i| face[i].local[c] * share[i]).sum::<f32>() * hide);
                let at = ends[0] * share[0] + ends[1] * share[1] + ends[2] * share[2];
                let stuff = self.of[k].map_or(0, |of| of.stuff() as u8);
                let corner = *todo.corners.entry((stuff, [at.0, at.1, at.2].map(f32::to_bits))).or_insert_with(|| {
                    let mut best = NONE;
                    todo.trees[stuff as usize].near(at, &mut best);
                    let own = best[0].1 != u32::MAX;
                    // Where there is none of it, what becomes of the grains that are there is seen all the same.
                    if !own { for tree in &todo.trees { tree.near(at, &mut best); } }
                    let much = best.map(|b| if b.1 == u32::MAX { 0. } else { 1. / (b.0 / (grain * grain)).max(0.1) });
                    let sum = much.iter().sum::<f32>().max(f32::MIN_POSITIVE);
                    let mut near = Near { own, ..Near::default() };
                    for ((to, b), much) in near.grains.iter_mut().zip(best).zip(much).filter(|n| n.1 > 0.) {
                        let (i, much) = (b.1 as usize, much / sum);
                        if todo.grains[i] == u32::MAX { todo.grains[i] = self.grains.len() as u32; self.grains.push(b.1); }
                        *to = (todo.grains[i], much);
                        for (made, c) in near.made.iter_mut().zip(slots[i].rgb) { *made += f32::from(c) * much; }
                        near.gloss += f32::from(slots[i].stuff.row().gloss) / 15. * much;
                    }
                    self.corners.push(near);
                    self.corners.len() as u32 - 1
                });
                self.places.push(Place { share, local, corner, tone: 1. });
            }
            self.ends.push(self.places.len() as u32);
        }
        self.todo = None;
        self.tones();
        // That was enough for one frame, and it is dressed from the next on.
        most == usize::MAX
    }

    /// Lighter or darker than the rest of the same finish, for a red cloth says nothing of how light a brown one is. Never warmer or colder:
    /// the brown iron of a barrel would turn the blue steel beside it pink. Grains of another stuff say nothing of it at all.
    fn tones(&mut self) {
        let mut even: Vec<(Finish, f32, f32)> = vec![];
        let mut from = 0;
        let mut each = vec![];
        for (k, end) in self.ends.iter().enumerate() {
            let own = self.mesh[k * 3].color;
            let i = even.iter().position(|e| e.0 == own).unwrap_or_else(|| { even.push((own, 0., 0.)); even.len() - 1 });
            for p in from..*end {
                let near = &self.corners[self.places[p as usize].corner as usize];
                if near.own { even[i].1 += near.made.iter().sum::<f32>(); even[i].2 += 1.; each.push((p, i)); }
            }
            from = *end;
        }
        for (p, i) in each {
            let p = &mut self.places[p as usize];
            let (_, sum, n) = even[i];
            p.tone = 1. + (self.corners[p.corner as usize].made.iter().sum::<f32>() / (sum / n).max(1.) - 1.) * TONES;
        }
    }

    /// Which of its faces a mesh has that some are missing from, in the order both have them.
    fn left(&self, mesh: &[Vertex]) -> Vec<u32> {
        let mut all = self.mesh.chunks_exact(3).enumerate();
        mesh.chunks_exact(3).map_while(|face| all.find(|(_, own)| own.iter().zip(face).all(|(a, b)| a.at == b.at)).map(|(k, _)| k as u32)).collect()
    }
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

/// A body that stays as it is for as long as it is here, with a number that no other ever has. Whoever makes the weapon again, in this game
/// or in the next, gets another number, and by that alone it is told that there may be something else to see.
pub(crate) struct Stamped { body: Body, stamp: u64 }
impl Stamped {
    pub(crate) fn new(body: Body) -> Stamped {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Stamped { body, stamp: NEXT.fetch_add(1, Ordering::Relaxed) }
    }
}
impl Deref for Stamped { type Target = Body; fn deref(&self) -> &Body { &self.body } }

/// A body as it is given to be drawn. One without a number may be another one in every picture, and all its grains are looked at.
#[derive(Clone, Copy)]
pub struct Skin<'a> { body: &'a Body, stamp: Option<u64> }
impl<'a> From<&'a Body> for Skin<'a> { fn from(body: &'a Body) -> Self { Skin { body, stamp: None } } }
impl<'a> From<&'a Stamped> for Skin<'a> { fn from(of: &'a Stamped) -> Self { Skin { body: &of.body, stamp: Some(of.stamp) } } }
impl Deref for Skin<'_> { type Target = Body; fn deref(&self) -> &Body { self.body } }

/// A weapon that was drawn, and which of its faces it had then. `gaps`: which of its pieces were gone.
struct Known { f: Figure, close: bool, cast: Cast, gaps: u64, faces: Vec<u32>, kept: Option<Kept> }
/// How it was when it last went to the card, and what it was seen by. `stamp`: of the body that was so.
struct Kept { fine: Rc<Fine>, stamp: Option<u64>, gaps: u64, now: Vec<([f32; 3], f32)>, colors: Vec<[f32; 4]> }

/// Lays its grains over the mesh of a figure, which begins at `from`. `covered`: how many of its parts that stands for. What is
/// `close` is cut as fine as its grains lie; the rest keeps its faces. With `cuts` that is left to the card.
pub(super) fn dress(out: &mut Vec<Vertex>, cuts: Option<&mut Cuts>, from: usize, f: Figure, body: Skin, covered: u32, close: bool) {
    thread_local! { static KNOWN: RefCell<(Vec<Known>, Vec<Vertex>, Vec<([f32; 3], f32)>)> = const { RefCell::new((vec![], vec![], vec![])) }; }
    if covered == 0 || out.len() == from { return; }
    let gaps = if f == Figure::ArmShield { shield::gaps(&body) } else { firearms::gaps(f, &body) };
    KNOWN.with_borrow_mut(|(all, mesh, now)| {
        let mut known = match all.iter().position(|k| (k.f, k.close) == (f, close)) {
            Some(i) => all.remove(i),
            None => {
                let cast = Cast::new(f, close);
                let faces = (0..cast.of.len() as u32).collect();
                Known { f, close, cast, gaps: 0, faces, kept: None }
            }
        };
        if known.gaps != gaps {
            known.faces = known.cast.left(&plain(f, &body).0);
            known.gaps = gaps;
        }
        let all_known = known.cast.learn(f, AT_ONCE);
        if all.len() == KEPT { all.remove(0); }
        all.push(known);
        let Some(Known { cast, faces, kept, .. }) = all.last_mut() else { return; };
        if faces.len() * 3 != out.len() - from { return; }
        let lies = |k: u32| cast.of[k as usize].map_or(Lies::Even, Of::lies) as u8 as f32;
        if !all_known {
            for (face, &k) in out[from..].chunks_exact_mut(3).zip(faces.iter()) {
                let hide = if cast.of[k as usize] == Some(Of::Leather) { HIDES } else { 1. };
                for v in face { v.color[3] = lying(lies(k), v.color[3]); v.local = v.local.map(|c| c * hide); }
            }
            return;
        }
        let cuts = cuts.filter(|_| close);
        let looks = |k: &Kept| k.gaps == gaps && k.colors.iter().zip(&out[from..]).all(|(c, v)| *c == v.color);
        // The same body in the same finish: none of its grains has to be asked.
        if cuts.is_some() && body.stamp.is_some() && let Some(k) = kept.as_ref().filter(|k| k.stamp == body.stamp && looks(k)) {
            let fine = k.fine.clone();
            if let Some(cuts) = cuts { cuts.push(fine, out.drain(from..)); }
            return;
        }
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
        // What a place is seen in, by the color of its face there.
        let seen = |k: u32, p: &Place, face: &[Vertex]| {
            let [u, v, w] = p.share;
            let mut color: [f32; 4] = std::array::from_fn(|i| (face[0].color[i] * u + face[1].color[i] * v + face[2].color[i] * w) * if i < 3 { p.tone } else { 1. });
            let near = &cast.corners[p.corner as usize];
            if changed && near.grains[0].1 > 0. {
                let (mut rgb, mut gloss) = ([0.; 3], 0.);
                for (i, much) in near.grains {
                    let (c, g) = now[i as usize];
                    for (sum, c) in rgb.iter_mut().zip(c) { *sum += c * much; }
                    gloss += g * much;
                }
                // Nothing is lighter for it than the grains are that make it so, and what has lost most of a color has lost its polish too.
                for i in 0..3 {
                    let (left, own) = ((rgb[i] + DARK) / (near.made[i] + DARK), rgb[i] / FULL);
                    let to = (color[i] * left).min(color[i].max(own));
                    color[i] = to + (to.min(own) - to) * (1. - left).max(0.);
                }
                color[3] = if gloss < near.gloss { color[3] * gloss / near.gloss } else { color[3] + (1. - color[3]).max(0.) * (gloss - near.gloss) };
            }
            color[3] = lying(lies(k), color[3]);
            color
        };
        let places = |k: u32| &cast.places[if k == 0 { 0 } else { cast.ends[k as usize - 1] } as usize..cast.ends[k as usize] as usize];
        if let Some(cuts) = cuts {
            // On the card it stays as it is until something else is seen on it, or some of it is gone.
            let same = kept.as_mut().filter(|k| k.now == *now && looks(k));
            let fine = same.map(|k| { k.stamp = body.stamp; k.fine.clone() }).unwrap_or_else(|| {
                let mut fine = Fine::new();
                for (face, &k) in out[from..].chunks_exact(3).zip(faces.iter()) { fine.face(places(k).iter().map(|p| (p.share, p.local, seen(k, p, face)))); }
                let fine = Rc::new(fine);
                *kept = Some(Kept { fine: fine.clone(), stamp: body.stamp, gaps, now: now.clone(), colors: out[from..].iter().map(|v| v.color).collect() });
                fine
            });
            cuts.push(fine, out.drain(from..));
            return;
        }
        mesh.clear();
        mesh.extend(out.drain(from..));
        for (face, &k) in mesh.chunks_exact(3).zip(faces.iter()) {
            out.extend(places(k).iter().map(|p| {
                let [a, b, c] = [face[0], face[1], face[2]];
                let [u, v, w] = p.share;
                let of = |a: f32, b: f32, c: f32| a * u + b * v + c * w;
                Vertex { at: std::array::from_fn(|i| of(a.at[i], b.at[i], c.at[i])), normal: std::array::from_fn(|i| of(a.normal[i], b.normal[i], c.normal[i])),
                    local: p.local, color: seen(k, p, face), depth: a.depth }
            }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{draw, finish::*};
    use gem_core::gear;

    fn seen(f: Figure, body: &Body) -> Vec<Vertex> {
        let (mut parts, mut out) = (vec![], vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        let covered = draw(&mut out, f, body, &parts, 0., 0.);
        dress(&mut out, None, 0, f, body.into(), covered, true);
        out
    }
    fn cast(f: Figure, close: bool) -> Cast { let mut cast = Cast::new(f, close); assert!(cast.learn(f, usize::MAX)); cast }
    fn meshed() -> impl Iterator<Item = Figure> { Figure::ALL.iter().copied().filter(|&f| f != Figure::OwnLimbs && !plain(f, &Body::whole(f)).0.is_empty()) }

    #[test]
    fn a_haft_has_fibres_its_wrap_is_a_hide_and_its_head_was_drawn_out() {
        let f = Figure::ArmAxe;
        let axe = seen(f, &gear::hand(f, None, &Default::default(), 0));
        for lies in [Lies::Fibres, Lies::Creased, Lies::Drawn] {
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
    fn a_glove_is_a_hide_whether_it_is_skin_or_leather() {
        for of in [Stuff::Flesh, Stuff::Cloth] {
            let mut hand = [Vertex { at: [0.; 3], normal: [0.; 3], local: [0.; 3], color: [0.2, 0.1, 0.1, 0.25], depth: 1. }];
            say(&mut hand, of);
            assert_eq!(told(hand[0].color[3]), (Lies::Creased as u8 as f32, 0.25), "{of:?}");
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
                    if super::super::draw_near(&mut out, None, f, &body, &parts, 0., 0.) == 0 { continue; }
                    some += 1;
                    assert!(out.iter().any(|v| told(v.color[3]).0 != Lies::Even as u8 as f32), "{f:?} {act:?} at {step} is of no stuff");
                } }
            }
        }
        assert!(some > 300, "only {some} were drawn");
    }

    /// The stuff every finish of a weapon must be of, said here once more by hand and not read from the table.
    #[test]
    fn every_finish_on_every_weapon_is_the_stuff_it_must_be() {
        use Figure::*;
        let guns = [ArmPistol, ArmBlunderbuss, ArmBailiff, ArmSurveyor, ArmRam, ArmCaster];
        let wood = [OAK, CORE, WALNUT, STOCK, ASH, NOCK, STAVE[0], STAVE[1], BRAND[0], BRAND[1]];
        let hides = [HIDE[0], HIDE[1], HIDE[2], BAND[0], BAND[1], RIBS[0], RIBS[1], RIBS[2], BOW_GRIP, TILLER_GRIP, WHIPPING];
        let cloth = [CORD, STRING[0], STRING[1], TASSEL[0], TASSEL[1], TASSEL[2], VANES[0], VANES[1], TOW[0], TOW[1], TOW[2]];
        let iron = [STEEL, EDGE, FULLER, IRON, BLADE[0], BLADE[1], BLADE[2], HILT[0], HILT[1], BLOCK, STRIKES, BORE];
        let mut met = std::collections::BTreeMap::<String, Vec<Finish>>::new();
        for f in meshed() {
            let cast = Cast::new(f, false);
            for (face, of) in cast.mesh.chunks_exact(3).zip(&cast.of) {
                let own = face[0].color;
                let must = if wood.contains(&own) { Of::Is(Stuff::Wood) } else if hides.contains(&own) { Of::Leather } else if cloth.contains(&own) { Of::Is(Stuff::Cloth) }
                    else if iron.contains(&own) { Of::Is(Stuff::Iron) } else if [BRASS, KNOB, BRACE].contains(&own) { Of::Is(Stuff::Gold) } else if own == HORN { Of::Is(Stuff::Bone) }
                    else if own == WATER { Of::Is(Stuff::Water) } else if own == BILE { Of::Is(Stuff::Bile) } else if own == BALM { Of::Is(Stuff::Balm) }
                    // The planks of a shield and the ribs of a feather are lighter and darker ones, and a gun is loaded with whatever it is.
                    else if f == ArmShield { Of::Is(Stuff::Wood) } else if own[3] == VANES[0][3] { Of::Is(Stuff::Cloth) }
                    else { assert!(guns.contains(&f), "{f:?} has {own:?}, and nobody said what that is"); assert!(of.is_some(), "{f:?} is loaded with nothing"); continue; };
                assert_eq!(*of, Some(must), "{f:?} {own:?}");
                let met = met.entry(format!("{f:?}")).or_default();
                if !met.contains(&own) { met.push(own); }
            }
        }
        for (f, finish) in [(ArmPick, HIDE[0]), (ArmMaul, RIBS[0]), (ArmBailiff, OAK), (ArmBailiff, WALNUT), (WCrossbow, STOCK), (WCrossbow, CORD), (ArmCrossbow, CORD), (ArmBow, STRING[0])] {
            assert!(met[&format!("{f:?}")].contains(&finish), "{f:?} has no {finish:?}");
        }
    }

    #[test]
    fn steel_takes_no_color_from_what_lies_beside_it() {
        let mut steel = 0;
        for f in meshed() {
            let body = gear::hand(f, None, &Default::default(), 0);
            let (mut parts, mut mesh) = (vec![], vec![]);
            pose(f, Act::Idle, 0., &mut parts);
            let covered = draw(&mut mesh, f, &body, &parts, 0., 0.);
            if covered == 0 { continue; }
            let own = mesh.clone();
            dress(&mut mesh, None, 0, f, (&body).into(), covered, false);
            assert_eq!(own.len(), mesh.len(), "{f:?}");
            for (v, own) in mesh.iter().zip(&own).filter(|(_, own)| [STEEL, EDGE].contains(&own.color)) {
                steel += 1;
                let left = [0, 1, 2].map(|c| v.color[c] / own.color[c]);
                assert!(left.iter().all(|k| (k - left[0]).abs() < 0.001), "{f:?}: {:?} is seen as {:?}", own.color, v.color);
            }
            let cast = cast(f, false);
            for (k, end) in cast.ends.iter().enumerate() {
                let Some(of) = cast.of[k] else { continue; };
                for p in &cast.places[*end as usize - 3..*end as usize] {
                    let near = &cast.corners[p.corner as usize];
                    let others = near.grains.iter().filter(|n| n.1 > 0.).any(|n| plan(f).slots[cast.grains[n.0 as usize] as usize].stuff != of.stuff());
                    assert_eq!(others, !near.own && near.grains[0].1 > 0., "{f:?} {of:?}");
                    assert!(near.own || p.tone == 1., "{f:?} has {of:?} as light as another stuff");
                }
            }
        }
        assert!(steel > 0);
    }

    #[test]
    fn the_nearest_grains_are_the_nearest() {
        let f = Figure::ArmAxe;
        let (mesh, parts, covered) = plain(f, &Body::whole(f));
        let of: Vec<_> = plan(f).slots.iter().enumerate().filter(|(_, s)| u32::from(s.part) < covered).map(|(i, s)| (parts[s.part as usize].put(s.at), i as u32)).collect();
        let tree = Tree::new(of.clone());
        for v in mesh.iter().step_by(97) {
            let mut best = NONE;
            tree.near(at(v), &mut best);
            let mut far: Vec<f32> = of.iter().map(|g| { let d = g.0 - at(v); d.dot(d) }).filter(|d| *d < REACH * REACH).collect();
            far.sort_by(f32::total_cmp);
            far.resize(ABOUT, REACH * REACH);
            assert_eq!(best.map(|b| b.0)[..], far[..ABOUT]);
        }
    }

    #[test]
    fn a_weapon_learned_a_little_at_a_time_is_the_same_weapon() {
        for f in [Figure::ArmGreatsword, Figure::ArmShield, Figure::ArmBailiff] {
            let (at_once, mut slowly) = (cast(f, true), Cast::new(f, true));
            let mut last = 0;
            while !slowly.learn(f, 500) {
                // One face more than that is begun at the most.
                assert!(slowly.corners.len() - last < 1000, "{f:?} learned {} at once", slowly.corners.len() - last);
                last = slowly.corners.len();
            }
            assert_eq!((&at_once.places, &at_once.corners, &at_once.grains, &at_once.ends), (&slowly.places, &slowly.corners, &slowly.grains, &slowly.ends), "{f:?}");
            assert!(slowly.todo.is_none(), "{f:?} keeps what it needs no more");
        }
    }

    #[test]
    fn a_shield_that_loses_boards_is_not_learned_anew() {
        let f = Figure::ArmShield;
        let mut body = Body::whole(f);
        let whole = cast(f, true);
        let (all, ..) = plain(f, &body);
        let hole = plan(f).slots.iter().find(|s| s.part == 0 && s.stuff == Stuff::Wood).map(|s| s.at).unwrap();
        for (g, s) in body.skin.iter_mut().zip(&plan(f).slots) { if s.part == 0 && s.stuff == Stuff::Wood && (s.at - hole).len() < 0.12 { g.held = false; } }
        body.left = body.skin.iter().filter(|g| g.held).count() as _;
        let (less, ..) = plain(f, &body);
        assert!(!less.is_empty() && less.len() < all.len(), "{} of {} are left", less.len(), all.len());
        let faces = whole.left(&less);
        assert_eq!(faces.len() * 3, less.len());
        for (face, k) in less.chunks_exact(3).zip(faces) { for i in 0..3 { assert_eq!(face[i].at, all[k as usize * 3 + i].at); } }
    }

    #[test]
    fn what_becomes_of_a_grain_is_seen_where_it_is_and_nowhere_else() {
        for f in [Figure::ArmSword, Figure::ArmAxe, Figure::ArmGreatsword] {
            let mut body = gear::hand(f, None, &Default::default(), 0);
            let clean = seen(f, &body);
            let near = cast(f, true).grains[0] as usize;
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

    /// On the card a weapon is what it is without it, corner by corner: at rest and in every stroke, longer and bent, with an edge as deep as it
    /// strikes, and with blood on it. And little of it has to go there in a picture.
    #[test]
    fn a_weapon_cut_on_the_card_is_the_same_weapon() {
        use super::super::{Grown, Strike, cut::Cuts};
        let cam = crate::camera::Camera::default();
        let eye = crate::weapon_mesh::vector(cam.eye);
        let mut some = 0;
        for f in [Figure::ArmSword, Figure::ArmKnife, Figure::ArmGreatsword, Figure::ArmMaul, Figure::ArmAxe, Figure::ArmBow, Figure::ArmCrossbow, Figure::ArmPistol, Figure::ArmShield, Figure::ArmFlail] {
            let mut body = gear::hand(f, None, &Default::default(), 0);
            for bloody in [false, true] {
                if bloody { for g in body.skin.iter_mut().skip(40).step_by(3) { g.rgb = [110, 8, 6]; } }
                for (act, step) in [(Act::Idle, 0.), (Act::Attack, 0.3), (Act::Attack, 0.55), (Act::Stir, 0.5)] { for struck in [false, true] {
                    let mut parts = vec![];
                    pose(f, act, step, &mut parts);
                    // Before the eye, as whoever holds it has it.
                    for p in &mut parts { p.at = p.at + eye + crate::weapon_mesh::vector(cam.fwd) * 1.2; }
                    let (mut all, mut arms, mut cuts) = (vec![], vec![], Cuts::default());
                    let hidden = super::super::draw_near(&mut all, None, f, &body, &parts, 0., 0.);
                    assert_eq!(super::super::draw_near(&mut arms, Some(&mut cuts), f, &body, &parts, 0., 0.), hidden);
                    if hidden == 0 { continue; }
                    assert!(arms.is_empty() && cuts.len() == 1, "{f:?} goes with the arms");
                    if struck {
                        let grip = gem_matter::hands::grip(f, act, step);
                        let strike = Strike::of(f, act, (grip.0 + eye, grip.1), 1., 1.6, 0.8).expect("it strikes");
                        strike.sink(&mut all, &cam);
                        cuts.sink(0, strike, &cam);
                    }
                    let own = cuts.corners(&cam);
                    assert_eq!(own.len(), all.len(), "{f:?} {act:?}");
                    for (a, b) in all.iter().zip(&own) {
                        let off = (at(a) - at(b)).len() + (crate::weapon_mesh::vector(a.normal) - crate::weapon_mesh::vector(b.normal)).len() + (a.depth - b.depth).abs() * 10.;
                        assert!(off < 1e-4 && a.local == b.local && a.color == b.color, "{f:?} {act:?} at {step}, struck {struck}: {off}");
                    }
                    let (sent, stays) = cuts.weighs();
                    if some == 0 || act == Act::Idle && !struck && !bloody { println!("{f:?}: {} corners of {} KB, now {} KB in a picture and {} that stay", all.len(), all.len() * size_of::<Vertex>() / 1024, sent / 1024, stays / 1024); }
                    assert!(sent * 2 < all.len() * size_of::<Vertex>(), "{f:?}: {sent} bytes for {} corners", all.len());
                    some += 1;
                } }
            }
        }
        assert!(some > 60, "only {some} were looked at");
        // One that a worked-out arm holds, with a longer blade that bends: where no face is seen just from its edge both have the same corners.
        let (f, body) = (Figure::ArmSword, gear::hand(Figure::ArmSword, None, &Default::default(), 0));
        let mut parts = vec![];
        pose(f, Act::Attack, 0.5, &mut parts);
        let (hold, turn) = gem_matter::hands::grip(f, Act::Attack, 0.5);
        let grown = Grown { at: hold + turn.2 * 0.2, way: turn.2, by: 0.15, side: turn.0, bent: turn.1 * 0.05, long: 1. };
        let (mut all, mut arms, mut cuts) = (vec![], vec![], Cuts::default());
        super::super::draw_near(&mut all, None, f, &body, &parts, 0., 0.);
        super::super::draw_near(&mut arms, Some(&mut cuts), f, &body, &parts, 0., 0.);
        let mut unmoved = vec![];
        grown.grow(&mut unmoved, &mut all, 0, eye);
        cuts.grow(0, grown);
        let own = cuts.corners(&cam);
        assert!(own.len().abs_diff(all.len()) * 50 < all.len(), "{} corners of it are seen, and {} on the card", all.len(), own.len());
        let near = |v: &Vertex, of: &[Vertex]| of.iter().map(|o| (at(o) - at(v)).len()).fold(f32::MAX, f32::min);
        assert!(own.iter().step_by(37).all(|v| near(v, &all) < 0.02) && all.iter().step_by(37).all(|v| near(v, &own) < 0.02));
    }

    /// However near the eye a blow is drawn, of two places in one line of sight the further one is the deeper one, so that nothing of a weapon
    /// shows through what is before it.
    #[test]
    fn what_lies_behind_something_of_a_weapon_stays_behind_it_in_a_blow() {
        use super::super::{CLOSE, Line};
        use crate::camera::NEAR;
        let cam = crate::camera::Camera::default();
        let [eye, right, up, ahead] = [cam.eye, cam.right, cam.up, cam.fwd].map(crate::weapon_mesh::vector);
        let mut at_the_eye = 0;
        for share in [0.3, 1.] { for tip in [0.6, 1.2, 2.] {
            let line = Line { hand: (0.4, -0.5, 0.6), tip: (-0.3, -0.2, tip), reach: 1., share };
            for (a, b) in [(0.4, -0.5), (0.2, -0.4), (0., -0.3), (-0.2, -0.25), (-0.3, -0.2)] {
                let mut last = 0.;
                for step in 0..150 {
                    let z = 0.15 + step as f32 * 0.01;
                    let p = eye + (ahead + right * a + up * b) * z;
                    let mut v = Vertex { at: [p.0, p.1, p.2], normal: [0.; 3], local: [0.; 3], color: [0.; 4], depth: CLOSE };
                    line.sinks(&mut v, &cam);
                    let deep = v.depth * (1. - NEAR / z);
                    // Told apart by a card that keeps 24 bits of it.
                    assert!(deep > last + 1e-6, "{z:.2} off at ({a}, {b}), its end {tip} off, share {share}: {deep} after {last}");
                    at_the_eye += usize::from(share == 1. && a < 0.4 && v.depth == CLOSE);
                    last = deep;
                }
            }
        } }
        assert!(at_the_eye > 50, "only {at_the_eye} of them came as near as at rest");
    }

    /// What the shader does to a corner is what is done to it here, by the same numbers.
    #[test]
    fn the_shader_has_the_measures_of_a_blow_and_of_a_longer_blade() {
        use super::super::{ARM, BEFORE, BLADE_LONG, GIVES, ROOT, TAPER};
        let shader = include_str!("../shaders/weapon_mesh.wgsl");
        for (name, n) in [("ARM", ARM), ("GIVES", GIVES), ("BEFORE", BEFORE), ("ROOT", ROOT), ("BLADE_LONG", BLADE_LONG)] {
            assert!(shader.contains(&format!("const {name}: f32 = {n:?};")), "{name} is {n:?}");
        }
        assert!(shader.contains(&format!("const HEAD: u32 = {}u;", super::super::cut::HEAD)));
        let taper = TAPER.map(|(at, much)| format!("vec2f({at:?}, {much:?})")).join(", ");
        assert!(shader.contains(&taper), "a blade tapers by {taper}");
    }
}
