//! What the world has left on the first-person arm: blood, soot and rime, from the grains of the same limb. A limb that is
//! something else by now looks it. Nothing here has a color of its own: the grains and `gem_matter::looks` say them all.

use super::{Vertex, flesh::Flesh, glove, own::{lying, told}, spot::{SHEETS, Spot}};
use gem_core::ether::Body;
use gem_matter::looks::{Lies, State, shown};
use gem_core::{battered::{How, Hurt}, tuning::seen::VIOLET};
use gem_matter::{Figure, Stuff, V, Zone, along::{self, Where}, bank::shines, moves, plan};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::OnceLock;

/// The cells a mark's edge is broken up in: so many for each length of the arm and each finger, and so many round it.
/// Two of them are as wide as a grain.
const CELLS: (usize, usize) = (30, 48);
/// How far rime reaches from the middle of its grain on the underside, and how much further where the arm looks up, in grains.
const REACH: (f32, f32) = (0.42, 0.12);
/// Its thickness, and what a mark has left between two grains, go in so many steps.
const STEPS: usize = 8;
/// Beyond this the arm is out of the picture, and its faces stay whole.
const SEEN: f32 = 2.2;
/// A face is cut no more often than this along an edge.
const MOST: usize = 8;
/// What a mesh has as 1 is this bright on a grain.
const FULL: f32 = 235.;
/// So much of what has run over a place is seen, and the rest is what is under it: `gem_core::gear::bloody` has the same.
const WETS: f32 = 0.8;

/// What there is to see on a grain. `own`: what it is seen in without that.
#[derive(Clone, Copy, PartialEq)]
struct Mark { stuff: Stuff, lies: Of, state: State, own: [u8; 3], at: V, i: usize }
#[derive(Clone, Copy, PartialEq)]
enum Of { Nothing, /// This has run over it.
    Wet([f32; 3]), /// It is sick, and so much of it is in this color.
    Sick([f32; 3]), /// It is all of another stuff, in this color.
    Other([f32; 3]) }

/// What becomes of a color and a gloss under a mark: so much of them still shows, and this is added; and the gloss is at least so much.
#[derive(Clone, Copy, PartialEq)]
struct Coat { shows: [f32; 3], adds: [f32; 3], gloss: (f32, f32), /// How it lies, where it is another stuff.
    lies: Option<Lies> }

/// `cells`: which of the coats lies on each cell, counted from 1. `laid`: what each mesh so far looks like with that on it.
#[derive(Default)]
pub(super) struct Marks { cells: Vec<u16>, coats: Vec<Coat>, laid: RefCell<Vec<(usize, Laid)>>, spare: RefCell<Vec<Vertex>>, woven: RefCell<Option<Woven>> }
/// For each face, how often it is cut along an edge, and where its coats begin in `coats`.
struct Laid { faces: Vec<(u8, u32)>, coats: Vec<u16> }
/// An arm before the eye with that on it. `whole`: the place of each corner that lies on one, and `cut`: for the others, between which three and
/// how near to the second and the third. `coats` and `colors` are of all of them, `order` says which of them each face has, and `plain` and
/// `wet` what they were painted from.
#[derive(Default)]
struct Woven { whole: Vec<u32>, cut: Vec<([u32; 3], [f32; 2])>, coats: Vec<u16>, order: Vec<u32>, colors: Vec<[f32; 4]>, plain: Vec<[f32; 4]>, wet: u8 }
/// The same mesh whatever lies on it: how often each face would be cut along an edge, and the cells of its small triangles.
struct Shape { faces: Vec<(u8, u32)>, cells: Vec<u16> }

/// How many grains a cell lies between.
const ABOUT: usize = 4;
/// `about`: the grains nearest to a cell, from the nearest on, and how much each counts there; `rime`: in how many steps of
/// `STEPS` rime lies there, if its grain has it.
#[derive(Clone, Copy)]
struct Cell { about: [(u32, f32); ABOUT], rime: usize }

impl Marks {
    /// `limb`: the player's arm on that side as `gem_core::seen::limb_of` has it, in the same near view.
    pub(super) fn of(limb: &Body, zone: Zone) -> Marks {
        let slots = &plan(Figure::OwnLimbs).slots;
        let marked = |i: usize| { let (s, g) = (&slots[i], &limb.skin[i]); s.zone == zone && !s.core && (!g.held || g.heat > 0 || g.stuff != s.stuff || g.rgb != s.rgb || limb.state(i) != State::default()) };
        // The way over the arm is looked up before anything lies on it, and not in the middle of a fight.
        let cells = cells(zone);
        tiles(usize::from(zone == Zone::ArmR));
        if !(0..slots.len()).any(marked) { return Marks::default(); }
        let on: Vec<Option<Mark>> = (0..slots.len()).map(|i| {
            if !marked(i) { return None; }
            let (s, g) = (&slots[i], &limb.skin[i]);
            // Where a grain is gone the inside of what is beside it is open, and what is hot has the color of that.
            if !g.held { return Some(Mark { stuff: s.stuff, lies: Of::Nothing, state: State { raw: u8::MAX, ..State::default() }, own: s.rgb, at: s.at, i }); }
            if let Some((rgb, _)) = shines(g.rgb, g.heat) { return Some(Mark { stuff: g.stuff, lies: Of::Other(rgb.map(f32::from)), state: State::default(), own: s.rgb, at: s.at, i }); }
            let rgb = g.rgb.map(f32::from);
            let lies = if g.stuff != s.stuff { Of::Other(rgb) }
                else if g.rgb != s.rgb {
                    let by = std::array::from_fn(|c| (rgb[c] - f32::from(s.rgb[c]) * (1. - WETS)) / WETS);
                    if runs(by) { Of::Wet(by) } else { Of::Sick(std::array::from_fn(|c| (rgb[c] - f32::from(s.rgb[c]) * (1. - VIOLET)) / VIOLET)) }
                }
                else { Of::Nothing };
            Some(Mark { stuff: g.stuff, lies, state: limb.state(i), own: s.rgb, at: s.at, i })
        }).collect();
        Marks::seen(&on, cells)
    }

    #[cfg(test)]
    pub(super) fn none(&self) -> bool { self.coats.is_empty() }

    /// Puts what lost hearts leave on it by its places, since a grain is wider than a finger. An arm of another stuff has none, and what
    /// has run over a place covers it.
    pub(super) fn batter(&mut self, hurts: &[Hurt], zone: Zone) {
        if hurts.is_empty() { return; }
        self.laid.borrow_mut().clear();
        *self.woven.borrow_mut() = None;
        if self.cells.is_empty() { self.cells = vec![0; SHEETS * CELLS.0 * CELLS.1]; }
        let covered: Vec<bool> = self.coats.iter().map(|c| c.lies.is_some() || c.gloss.1 > 0.).collect();
        let (right, limb, about) = (zone == Zone::ArmR, along::arm(Figure::OwnLimbs, zone), cells(zone));
        let hand = tiles(usize::from(right));
        for h in hurts {
            let (at, coat) = (h.at.spot(right), self.coats.len() as u16 + 1);
            let middle = match h.at { Where::Finger(n, down, round) => Spot::digit(n as usize, down, if right { round } else { -round }), Where::Arm(..) => Spot { along: at.0, round: at.1 } };
            // On the hand it is measured from place to place, which goes on from the back of it to the fingers.
            let from = glove::rest(middle, usize::from(right));
            let digit = middle.on_digit().map(|d| d.0);
            let mut any = false;
            for (k, cell) in self.cells.iter_mut().enumerate() {
                if *cell > 0 && covered.get(*cell as usize - 1) != Some(&false) { continue; }
                let s = middle_of(k);
                let (down, across) = if let Some(from) = from {
                    let Some(to) = hand[k] else { continue };
                    // What is on one finger is not on another.
                    if digit.is_some() && s.on_digit().is_some_and(|d| Some(d.0) != digit) { continue; }
                    let V(x, y, z) = to - from;
                    (-x, y.hypot(z) * if (z < 0.) == right { 1. } else { -1. })
                } else {
                    if s.along as usize != at.0 as usize || s.on_digit().is_some() { continue; }
                    let (part, by) = (&limb[at.0 as usize], s.round - at.1);
                    ((s.along - at.0) * part.long, (by - by.round()) * part.girth)
                };
                if h.covers(down, across, 0.) { *cell = coat; any = true; }
            }
            if !any { continue; }
            let by = h.rgb.map(|rgb| rgb.map(f32::from));
            self.coats.push(match by {
                Some(by) => Coat { shows: [1. - h.much; 3], adds: by.map(|c| c * h.much / FULL), gloss: (1., if matches!(h.how, How::Cut | How::Open) { shine(Stuff::Blood.row().gloss) * WETS } else { 0. }), lies: None },
                None => {
                    let i = about[cell(Spot { along: at.0, round: at.1 })].about[0].0 as usize;
                    let s = &plan(Figure::OwnLimbs).slots[i];
                    let open = Coat::of(&Mark { stuff: s.stuff, lies: Of::Nothing, state: State { raw: u8::MAX, ..State::default() }, own: s.rgb, at: s.at, i });
                    Coat { shows: open.shows.map(|k| 1. + (k - 1.) * h.much), adds: open.adds.map(|k| k * h.much), gloss: (1., 0.), lies: None }
                }
            });
        }
    }

    /// `on`: what is on each grain. The edge of a mark is the edge of the grains that have it, and between two of them it is between.
    fn seen(on: &[Option<Mark>], cells: &[Cell]) -> Marks {
        let mut coats: Vec<Coat> = vec![];
        let mut alike = BTreeMap::new();
        // Each grain in every thickness it has been asked for.
        let mut known = vec![0u16; on.len() * STEPS * (STEPS + 1)];
        let cells = cells.iter().map(|cell| {
            let (mut much, mut nearest) = (0., None);
            for (i, near) in cell.about {
                if on[i as usize].is_none() { continue; }
                much += near;
                if nearest.is_none() { nearest = Some(i as usize); }
            }
            let Some(i) = nearest.filter(|_| much > 0.5) else { return 0; };
            let left = ((much - 0.5) * 2. * STEPS as f32).ceil().clamp(1., STEPS as f32) as usize;
            let coat = &mut known[(i * STEPS + left - 1) * (STEPS + 1) + cell.rime];
            if *coat == 0 {
                let mut m = on[i].expect("it is there");
                let left = left as f32 / STEPS as f32;
                let lies = &mut m.state.stain;
                lies.char = (f32::from(lies.char) * (0.55 + 0.45 * left)) as u8;
                lies.rime = (f32::from(lies.rime) * left * cell.rime as f32 / STEPS as f32) as u8;
                if m.lies == Of::Nothing && m.state == State::default() { return 0; }
                // Grains that look alike share a coat, and a face between them stays whole.
                let c = Coat::of(&m);
                *coat = *alike.entry(c.steps()).or_insert_with(|| { coats.push(c); coats.len() as u16 });
            }
            *coat
        }).collect();
        Marks { cells, coats, ..Marks::default() }
    }

    /// The color and gloss of a place with what lies on it there.
    #[cfg(test)]
    fn stain(&self, at: Spot, finish: [f32; 4]) -> [f32; 4] {
        match self.cells.get(cell(at)) { None | Some(0) => finish, Some(&k) => self.coats[k as usize - 1].on(finish) }
    }

    /// Puts the marks on the triangles of `mesh` from `first` on. `at` says where each of their vertices lies on the arm at rest,
    /// counted from there. A triangle on the edge of a mark comes apart into small ones of one color each.
    /// `which` is one number for each mesh and side that is ever laid, whose places at rest are always the same.
    pub(super) fn lay(&self, which: usize, mesh: &mut Vec<Vertex>, first: usize, at: impl Fn(usize) -> Spot) {
        if self.coats.is_empty() || mesh.len() == first { return; }
        let faces = (mesh.len() - first) / 3;
        let mut all = self.laid.borrow_mut();
        let k = all.iter().position(|l| l.0 == which).unwrap_or_else(|| { all.push((which, self.laid(&shape(which, faces, at)))); all.len() - 1 });
        let laid = &all[k].1;
        assert_eq!(laid.faces.len(), faces, "mesh {which} was another one before");
        let coat = |v: Vertex, k: u16| Vertex { color: self.on(v.color, k), ..v };
        // Whole faces move up in their own list, and the small ones wait beside it and go behind them.
        let mut cut = self.spare.borrow_mut();
        cut.clear();
        let mut to = first;
        let mut grid = [mesh[first]; (MOST + 1) * (MOST + 2) / 2];
        for (i, &(n, from)) in laid.faces.iter().enumerate() {
            let face = [0, 1, 2].map(|k| mesh[first + i * 3 + k]);
            if n == 1 {
                let k = laid.coats[from as usize];
                mesh[to..to + 3].copy_from_slice(&face.map(|v| coat(v, k)));
                to += 3;
                continue;
            }
            let n = n as usize;
            // The corners stay as they were, or the faces beside them would part.
            grid[0] = face[0];
            for a in 0..=n { for b in 0..=n - a { if a + b > 0 { grid[place(n, a, b)] = if a == n { face[1] } else if b == n { face[2] } else { between(&face, n, a, b) }; } } }
            let coats = &laid.coats[from as usize..];
            small(n, |i, corners| cut.extend(corners.map(|(a, b)| coat(grid[place(n, a, b)], coats[i]))));
        }
        mesh.truncate(to);
        mesh.extend_from_slice(&cut);
    }

    fn on(&self, color: [f32; 4], coat: u16) -> [f32; 4] { if coat == 0 { color } else { self.coats[coat as usize - 1].on(color) } }

    /// The same for an arm before the eye, of which each corner is laid once. `places`: where it is in this picture, and `net`: which of them the
    /// corners of its faces have. Which corners there are is only found out again when something else lies on the arm.
    pub(super) fn weave(&self, which: usize, out: &mut Flesh, places: &[Vertex], net: &[u32], wet: u8, at: impl Fn(usize) -> Spot) {
        let mut woven = self.woven.borrow_mut();
        let w = woven.get_or_insert_with(|| self.woven(which, places.len(), net, at));
        if w.colors.is_empty() || w.wet != wet || !w.plain.iter().eq(places.iter().map(|v| &v.color)) {
            w.wet = wet;
            w.plain.clear();
            w.plain.extend(places.iter().map(|v| v.color));
            let Woven { whole, cut, coats, colors, plain, .. } = w;
            let mixed = |&(of, [v, w]): &([u32; 3], [f32; 2])| { let [x, y, z] = of.map(|i| plain[i as usize]); std::array::from_fn(|k| x[k] * (1. - v - w) + y[k] * v + z[k] * w) };
            colors.clear();
            colors.extend(whole.iter().map(|&i| plain[i as usize]).chain(cut.iter().map(mixed)).zip(coats.iter()).map(|(c, &k)| super::worn::wetted(self.on(c, k), wet)));
        }
        let from = out.corners.len() as u32;
        let (whole, cut) = w.colors.split_at(w.whole.len());
        out.corners.extend(w.whole.iter().zip(whole).map(|(&i, &color)| Vertex { color, ..places[i as usize] }));
        out.corners.extend(w.cut.iter().zip(cut).map(|(&(of, [v, w]), &color)| {
            let [x, y, z] = of.map(|i| &places[i as usize]);
            let mix = |x: [f32; 3], y: [f32; 3], z: [f32; 3]| std::array::from_fn(|k| x[k] * (1. - v - w) + y[k] * v + z[k] * w);
            // The shader makes every normal as long as it should be.
            Vertex { at: mix(x.at, y.at, z.at), normal: mix(x.normal, y.normal, z.normal), local: mix(x.local, y.local, z.local), color, depth: x.depth }
        }));
        out.order.extend(w.order.iter().map(|i| from + i));
    }

    fn woven(&self, which: usize, places: usize, net: &[u32], at: impl Fn(usize) -> Spot) -> Woven {
        const NONE: u32 = u32::MAX;
        let faces = net.len() / 3;
        let laid = if self.coats.is_empty() { Laid { faces: vec![(1, 0); faces], coats: vec![0] } } else { self.laid(&shape(which, faces, at)) };
        // A place has a corner of its own for each coat that a face about it has: `first` of a place, and after each the `next`.
        let (mut whole, mut cut) = ((vec![], vec![], vec![]), (vec![], vec![], vec![]));
        fn own<T>((all, coats, next): &mut (Vec<T>, Vec<u16>, Vec<u32>), first: &mut u32, coat: u16, new: impl FnOnce() -> T) -> u32 {
            let mut i = *first;
            while i != NONE { if coats[i as usize] == coat { return i; } i = next[i as usize]; }
            all.push(new()); coats.push(coat); next.push(*first);
            *first = all.len() as u32 - 1;
            *first
        }
        let (mut first, mut order, mut small_ones) = (vec![NONE; places], Vec::with_capacity(net.len()), vec![]);
        for (face, &(n, from)) in net.chunks_exact(3).zip(&laid.faces) {
            if n == 1 {
                let coat = laid.coats[from as usize];
                order.extend([0, 1, 2].map(|k| own(&mut whole, &mut first[face[k] as usize], coat, || face[k])));
                continue;
            }
            let (n, coats) = (n as usize, &laid.coats[from as usize..]);
            let mut first = [NONE; (MOST + 1) * (MOST + 2) / 2];
            small(n, |i, corners| small_ones.extend(corners.map(|(a, b)| own(&mut cut, &mut first[place(n, a, b)], coats[i], || ([face[0], face[1], face[2]], [a as f32 / n as f32, b as f32 / n as f32])))));
        }
        let ((whole, mut coats, _), (cut, more, _)) = (whole, cut);
        coats.extend(more);
        order.extend(small_ones.iter().map(|i| i + whole.len() as u32));
        Woven { whole, cut, coats, order, ..Woven::default() }
    }

    /// Faces that are all under one coat stay whole.
    fn laid(&self, shape: &Shape) -> Laid {
        let mut laid = Laid { faces: Vec::with_capacity(shape.faces.len()), coats: Vec::with_capacity(shape.cells.len()) };
        for &(n, from) in &shape.faces {
            let cells = &shape.cells[from as usize..][..n as usize * n as usize];
            let to = laid.coats.len();
            laid.coats.extend(cells.iter().map(|&c| self.cells[c as usize]));
            let one = laid.coats[to];
            let n = if laid.coats[to + 1..].iter().all(|k| *k == one) { laid.coats.truncate(to + 1); 1 } else { n };
            laid.faces.push((n, to as u32));
        }
        laid
    }
}

impl Coat {
    /// Its own color comes through as much as two tones of it differ under the mark.
    fn of(m: &Mark) -> Coat {
        let own = m.own.map(f32::from);
        let under = |tone: f32| {
            let rgb = own.map(|c| c * tone);
            let rgb = match m.lies { Of::Nothing => rgb, Of::Wet(by) => std::array::from_fn(|c| rgb[c] + (by[c] - rgb[c]) * WETS), Of::Sick(by) => std::array::from_fn(|c| rgb[c] + (by[c] - rgb[c]) * VIOLET), Of::Other(by) => by };
            if m.state == State::default() { return (rgb, 0); }
            let (rgb, glaze) = shown(m.stuff, rgb.map(|c| c.clamp(0., 255.) as u8), &m.state, m.at, m.i);
            (rgb.map(f32::from), glaze)
        };
        let ((light, glaze), (dark, _)) = (under(1.), under(0.5));
        let shows: [f32; 3] = std::array::from_fn(|c| ((light[c] - dark[c]) / (own[c] * 0.5).max(1.)).max(0.));
        // Soot is matt, whatever is under it.
        let left = 1. - f32::from(m.state.stain.char) / 255.;
        let (keeps, least) = match m.lies {
            Of::Nothing | Of::Sick(_) => (left, 0.),
            Of::Wet(_) => (left, shine(Stuff::Blood.row().gloss) * WETS * left),
            Of::Other(_) => (0., shine(m.stuff.row().gloss) * left),
        };
        Coat { shows, adds: std::array::from_fn(|c| (light[c] - own[c] * shows[c]) / FULL), gloss: (keeps, least.max(shine(glaze))),
            lies: matches!(m.lies, Of::Other(_)).then(|| m.stuff.lies()) }
    }

    /// The same for two that no eye tells apart.
    fn steps(&self) -> [i16; 9] {
        let [[a, b, c], [d, e, f]] = [self.shows, self.adds];
        let lies = self.lies.map_or(-1., |l| l as u8 as f32);
        [a, b, c, d, e, f, self.gloss.0, self.gloss.1, lies].map(|v| (v * 32.).round() as i16)
    }

    fn on(&self, [r, g, b, gloss]: [f32; 4]) -> [f32; 4] {
        let (k, a) = (self.shows, self.adds);
        let (under, gloss) = told(gloss);
        [(r * k[0] + a[0]).max(0.), (g * k[1] + a[1]).max(0.), (b * k[2] + a[2]).max(0.),
            lying(self.lies.map_or(under, |l| l as u8 as f32), (gloss * self.gloss.0).max(self.gloss.1))]
    }
}

/// Where a place on a cut face is among all of them: `a` of `n` steps to its second corner and `b` to its third.
fn place(n: usize, a: usize, b: usize) -> usize { a * (n + 1) - a * a.saturating_sub(1) / 2 + b }

/// The small triangles of a face that is cut `n` times along each edge, with the steps to their corners.
fn small(n: usize, mut each: impl FnMut(usize, [(usize, usize); 3])) {
    let mut i = 0;
    for a in 0..n { for b in 0..n - a {
        each(i, [(a, b), (a + 1, b), (a, b + 1)]);
        i += 1;
        if a + b + 1 < n { each(i, [(a + 1, b), (a + 1, b + 1), (a, b + 1)]); i += 1; }
    } }
}

fn between(face: &[Vertex; 3], n: usize, a: usize, b: usize) -> Vertex {
    let (v, w) = (a as f32 / n as f32, b as f32 / n as f32);
    let u = 1. - v - w;
    let of = |x: [f32; 3], y: [f32; 3], z: [f32; 3]| std::array::from_fn(|k| x[k] * u + y[k] * v + z[k] * w);
    let [x, y, z] = face;
    // The shader makes every normal as long as it should be.
    Vertex {
        at: of(x.at, y.at, z.at), normal: of(x.normal, y.normal, z.normal), local: of(x.local, y.local, z.local),
        color: std::array::from_fn(|k| x.color[k] * u + y.color[k] * v + z.color[k] * w), depth: x.depth
    }
}

/// How a mesh of so many faces comes apart. It is asked once for each, for as long as the game runs.
fn shape(which: usize, faces: usize, at: impl Fn(usize) -> Spot) -> Rc<Shape> {
    thread_local! { static SHAPES: RefCell<Vec<(usize, Rc<Shape>)>> = const { RefCell::new(vec![]) }; }
    SHAPES.with_borrow_mut(|all| {
        if let Some((_, s)) = all.iter().find(|s| s.0 == which && s.1.faces.len() == faces) { return s.clone(); }
        let mut shape = Shape { faces: Vec::with_capacity(faces), cells: vec![] };
        for k in 0..faces {
            let on = [0, 1, 2].map(|i| at(k * 3 + i));
            // The short way round from the first of them.
            let on = on.map(|s| { let by = s.round - on[0].round; Spot { along: s.along, round: on[0].round + by - by.round() } });
            let far = |a: Spot, b: Spot| ((a.along - b.along) * CELLS.0 as f32).hypot((a.round - b.round) * CELLS.1 as f32);
            let long = far(on[0], on[1]).max(far(on[1], on[2])).max(far(on[2], on[0]));
            // A finger and the back of the hand are counted apart, and between two of them there is no way to count.
            let n = if on.iter().all(|s| s.along > SEEN && s.on_digit().is_none()) || on.iter().any(|s| s.along as usize != on[0].along as usize) && on.iter().any(|s| s.on_digit().is_some()) { 1 } else { (long * 0.55).ceil().clamp(1., MOST as f32) as usize };
            shape.faces.push((n as u8, shape.cells.len() as u32));
            small(n, |_, corners| {
                let [a, b, c] = corners.map(|(a, b)| {
                    let (v, w) = (a as f32 / n as f32, b as f32 / n as f32);
                    let mix = |of: fn(&Spot) -> f32| of(&on[0]) * (1. - v - w) + of(&on[1]) * v + of(&on[2]) * w;
                    Spot { along: mix(|s| s.along), round: mix(|s| s.round) }
                });
                // Two of them are a small square, and what lies in the middle of their longest side is on both, or the edge has teeth.
                let (x, y) = [(b, c), (c, a)].into_iter().fold((a, b), |m, s| if far(s.0, s.1) > far(m.0, m.1) { s } else { m });
                shape.cells.push(cell(Spot { along: (x.along + y.along) * 0.5, round: (x.round + y.round) * 0.5 }) as u16);
            });
        }
        let shape = Rc::new(shape);
        all.push((which, shape.clone()));
        shape
    })
}

/// Which cell a place is in.
pub(super) fn cell(at: Spot) -> usize {
    ((at.along.max(0.) * CELLS.0 as f32) as usize).min(SHEETS * CELLS.0 - 1) * CELLS.1 + (at.round.rem_euclid(1.) * CELLS.1 as f32) as usize % CELLS.1
}

fn middle_of(cell: usize) -> Spot { Spot { along: ((cell / CELLS.1) as f32 + 0.5) / CELLS.0 as f32, round: ((cell % CELLS.1) as f32 + 0.5) / CELLS.1 as f32 } }

/// Where every cell of the hand lies on the open right hand, in tiles. Those of the arm lie nowhere there.
fn tiles(side: usize) -> &'static [Option<V>] {
    static ALL: [OnceLock<Vec<Option<V>>>; 2] = [const { OnceLock::new() }; 2];
    ALL[side].get_or_init(|| (0..SHEETS * CELLS.0 * CELLS.1).map(|k| glove::rest(middle_of(k), side)).collect())
}

/// The grains about every cell of an arm, of whoever the near view is of.
fn cells(zone: Zone) -> &'static [Cell] {
    static ALL: [[OnceLock<Vec<Cell>>; 2]; Figure::ALL.len()] = [const { [const { OnceLock::new() }; 2] }; Figure::ALL.len()];
    ALL[moves::own_class() as usize][usize::from(zone == Zone::ArmR)].get_or_init(|| {
        let (limb, side) = (places(zone), usize::from(zone == Zone::ArmR));
        let (grain, hand) = (plan(Figure::OwnLimbs).grain, tiles(side));
        let mut all: Vec<(usize, Spot)> = limb.iter().flat_map(|p| p.grains.iter().copied()).collect();
        all.sort_by(|a, b| a.1.along.total_cmp(&b.1.along).then(a.0.cmp(&b.0)));
        if all.len() < ABOUT { return vec![Cell { about: [(0, 0.); ABOUT], rime: 0 }; SHEETS * CELLS.0 * CELLS.1]; }
        (0..SHEETS * CELLS.0 * CELLS.1).map(|k| {
            let s = middle_of(k);
            // The grains know no fingers: under one lies what is under its place on the whole hand.
            let s = if s.on_digit().is_some() { hand[k].map_or(s, |at| glove::on_hand(at, side)) } else { s };
            let part = &limb[(s.along as usize).min(2)];
            // The way over the arm, in tiles.
            let down = |o: Spot| (o.along - s.along) * part.long;
            let far = |o: Spot| { let by = o.round - s.round; down(o).hypot((by - by.round()) * part.girth) };
            let mut about = [(f32::INFINITY, 0); ABOUT];
            let mut meet = |&(i, o): &(usize, Spot)| {
                if down(o).abs() > about[ABOUT - 1].0 { return false; }
                let to = about.partition_point(|a| a.0 <= far(o));
                if to < ABOUT { about[to..].rotate_right(1); about[to] = (far(o), i as u32); }
                true
            };
            let from = all.partition_point(|a| a.1.along < s.along);
            for a in &all[from..] { if !meet(a) { break; } }
            for a in all[..from].iter().rev() { if !meet(a) { break; } }
            let near = about.map(|a| 1. / (a.0 / grain).powi(2).max(0.01));
            let sum: f32 = near.iter().sum();
            // Rime sits on the grains, with the cloth between them, and more of it on the upper side, which is between the back of
            // the hand and the thumb.
            let up = 0.5 + 0.5 * (TAU * (s.round + 0.125)).cos();
            let bare = about[0].0 / (grain * (REACH.0 + REACH.1 * up));
            let rime = if bare < 1. { (0.35 + 0.35 * up + 0.30 * (1. - bare)) * STEPS as f32 } else { 0. };
            Cell { about: std::array::from_fn(|n| (about[n].1, near[n] / sum)), rime: rime.round() as usize }
        }).collect()
    })
}

/// Whether that is the color of something that runs, but for what rounding takes.
fn runs(by: [f32; 3]) -> bool { Stuff::ALL.into_iter().filter_map(|s| s.row().flow).any(|f| (0..3).all(|c| (by[c] - f32::from(f.rgb[c])).abs() < 3.)) }

fn shine(gloss: u8) -> f32 { f32::from(gloss) / 15. }

/// The grains of a part, how long it is and how far it is round it, in tiles.
#[derive(Default)]
struct Outside { grains: Vec<(usize, Spot)>, long: f32, girth: f32 }

/// Where the grains on the outside of an arm lie: on the hand, the forearm and the upper arm.
fn places(zone: Zone) -> [Outside; 3] {
    along::arm(Figure::OwnLimbs, zone).each_ref().map(|p| Outside {
        grains: p.grains.iter().map(|g| (g.i, Spot { along: g.along, round: g.round })).collect(), long: p.long, girth: p.girth,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::vector;
    use gem_core::{World, seen, wounds::Ail};
    use gem_matter::moves;

    /// The number of the flat sleeve, which no drawn mesh has.
    const FLAT: usize = 1 << 20;
    const CLOTH: [f32; 4] = [0.5, 0.4, 0.35, 0.14];
    const ZONES: [Zone; 2] = [Zone::ArmL, Zone::ArmR];

    fn arm(wounds: &[(Ail, f32)], zone: Zone) -> Marks {
        let mut w = World::lab(5);
        for (a, much) in wounds { w.lab_wound(*a, *much); }
        let _view = moves::near_view(seen::figure(w.delver));
        Marks::of(&seen::limb_of(w.delver, &w.player, 0, zone), zone)
    }
    fn spots() -> impl Iterator<Item = Spot> {
        (0..90).flat_map(|i| (0..40).map(move |j| Spot { along: (i as f32 + 0.5) / 30., round: (j as f32 + 0.5) / 40. }))
    }
    fn light(c: [f32; 4]) -> f32 { c[0] + c[1] + c[2] }

    #[test]
    fn what_lies_on_the_arm_grows_with_the_wound_and_never_covers_it_at_first() {
        for zone in [Zone::ArmL, Zone::ArmR] { for a in [Ail::Bleed, Ail::Burn, Ail::Chill] {
            let mut was = vec![false; 90 * 40];
            let mut shares = vec![];
            for eighths in 0..=8 {
                let marks = arm(&[(a, eighths as f32 / 8.)], zone);
                let now: Vec<bool> = spots().map(|s| marks.stain(s, CLOTH) != CLOTH).collect();
                assert!(was.iter().zip(&now).all(|(was, now)| *now || !was), "{zone:?} {a:?}: a mark goes at {eighths} eighths");
                shares.push(now.iter().filter(|n| **n).count() as f32 / now.len() as f32);
                was = now;
            }
            println!("{zone:?} {a:?} {shares:.2?}");
            assert_eq!(shares[0], 0.);
            assert!(shares[1] < 0.2 && shares[3] > 0., "{zone:?} {a:?}: {shares:?}");
            assert!(shares[8] > 0.2 && shares[8] < 0.9, "{zone:?} {a:?}: {shares:?}");
        } }
    }

    #[test]
    fn soot_is_black_and_matt_rime_is_pale_and_blood_is_dark_and_shines() {
        let on = |a| {
            let marks = arm(&[(a, 1.)], Zone::ArmR);
            let all: Vec<[f32; 4]> = spots().map(|s| marks.stain(s, CLOTH)).filter(|c| *c != CLOTH).collect();
            let n = all.len() as f32;
            all.iter().fold([0.; 4], |sum, c| std::array::from_fn(|k| sum[k] + c[k] / n))
        };
        let [soot, rime, blood] = [Ail::Burn, Ail::Chill, Ail::Bleed].map(on);
        assert!(light(soot) < light(CLOTH) * 0.6 && soot[3] < CLOTH[3] * 0.5, "{soot:?}");
        assert!(light(rime) > light(CLOTH) * 1.1 && rime[2] / rime[0] > CLOTH[2] / CLOTH[0] * 1.15, "{rime:?}");
        assert!(light(blood) < light(CLOTH) * 0.8 && blood[0] > blood[1] * 2. && blood[3] > CLOTH[3], "{blood:?}");
    }

    #[test]
    fn an_arm_of_iron_looks_it() {
        let mut w = World::lab(5);
        w.lab_limb(gem_core::limbs::Place::Hands, Stuff::Iron, 1.);
        let _view = moves::near_view(seen::figure(w.delver));
        let of = |zone| Marks::of(&seen::limb_of(w.delver, &w.player, 0, zone), zone);
        let (left, right) = (of(Zone::ArmL), of(Zone::ArmR));
        assert!(spots().filter(|s| (told(left.stain(*s, CLOTH)[3]).1 - shine(Stuff::Iron.row().gloss)).abs() < 0.001).count() > 90 * 40 * 9 / 10);
        assert!(spots().all(|s| right.stain(s, CLOTH) == CLOTH));
    }

    #[test]
    fn a_cut_shines_and_a_bruise_does_not() {
        let mut w = World::lab(5);
        let _view = moves::near_view(seen::figure(w.delver));
        let of = |w: &World| ZONES.map(|zone| {
            let mut m = Marks::of(&seen::limb_of(w.delver, &w.player, 0, zone), zone);
            m.batter(&gem_core::battered::hurts(&w.player, zone == Zone::ArmR), zone);
            m
        });
        // A scrape on a finger is on that one.
        w.player.lives = 8;
        let [_, right] = of(&w);
        let on = |n: usize| (0..CELLS.0 * CELLS.1).filter(|k| right.cells[(4 + n) * CELLS.0 * CELLS.1 + k] > 0).count();
        assert!(on(1) > 5 && [0, 2, 3, 4].iter().all(|n| on(*n) == 0), "{:?}", [0, 1, 2, 3, 4].map(on));
        w.player.lives = 9;
        assert!(of(&w).iter().all(|m| spots().all(|s| m.stain(s, CLOTH) == CLOTH)), "with all their hearts nothing is on them");
        w.player.lives = 2;
        let all: Vec<[f32; 4]> = of(&w).iter().flat_map(|m| spots().map(|s| m.stain(s, CLOTH)).collect::<Vec<_>>()).filter(|c| *c != CLOTH).collect();
        let glossy = all.iter().filter(|c| told(c[3]).1 > told(CLOTH[3]).1 + 0.1).count();
        println!("{} places, {glossy} of them wet", all.len());
        assert!(glossy > 0 && glossy < all.len() && all.len() < 2 * 90 * 40 / 4, "{glossy} of {}", all.len());
    }

    /// A sleeve of large faces, flat, as a mesh and as the places on it.
    fn sleeve() -> (Vec<Vertex>, Vec<Spot>) {
        let on: Vec<Spot> = (0..8 * 12).flat_map(|k| [(0, 0), (0, 1), (1, 1), (0, 0), (1, 1), (1, 0)]
            .map(|(a, b)| Spot { along: 1. + (k / 12 + a) as f32 / 8., round: (k % 12 + b) as f32 / 12. })).collect();
        (on.iter().map(|s| Vertex { at: [s.along, s.round, 0.], normal: [0., 0., 1.], local: [0.; 3], color: CLOTH, depth: 1. }).collect(), on)
    }

    #[test]
    fn a_mark_ends_in_small_steps_and_leaves_no_gap_in_the_sleeve() {
        let area = |m: &[Vertex]| m.chunks(3).map(|t| (vector(t[1].at) - vector(t[0].at)).cross(vector(t[2].at) - vector(t[0].at)).len() * 0.5).sum::<f32>();
        let same = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        for a in [Ail::Bleed, Ail::Burn, Ail::Chill] {
            let (mut mesh, on) = sleeve();
            let whole = area(&mesh);
            let marks = arm(&[(a, 1.)], Zone::ArmL);
            marks.lay(FLAT, &mut mesh, 0, |i| on[i]);
            let once: Vec<_> = mesh.iter().map(|v| (v.at, v.color)).collect();
            let (mut again, _) = sleeve();
            marks.lay(FLAT, &mut again, 0, |_| panic!("it is known by now"));
            assert!(again.iter().map(|v| (v.at, v.color)).eq(once));
            assert!((area(&mesh) - whole).abs() < whole * 1e-4);
            assert!(mesh.chunks(3).all(|t| same(t[0].color, t[1].color) && same(t[1].color, t[2].color)), "{a:?}");
            assert!(mesh.iter().any(|v| same(v.color, CLOTH)) && mesh.iter().any(|v| !same(v.color, CLOTH)), "{a:?}");
            assert!(mesh.len() < 15_000, "{a:?}: {} vertices", mesh.len());
        }
        let (mut mesh, on) = sleeve();
        arm(&[], Zone::ArmL).lay(FLAT, &mut mesh, 0, |i| on[i]);
        assert_eq!(mesh.len(), on.len());
    }

    /// An arm that is woven looks as one whose faces are laid one by one, wherever it is, and is only found out about again when something else
    /// lies on it.
    #[test]
    fn a_woven_arm_has_the_faces_of_one_that_is_laid_and_each_corner_once() {
        let (mesh, on) = sleeve();
        // Each place once, as a net has it.
        let (mut places, mut net) = (vec![], vec![]);
        for v in &mesh {
            let i = places.iter().position(|p: &Vertex| p.at == v.at).unwrap_or_else(|| { places.push(*v); places.len() - 1 });
            net.push(i as u32);
        }
        for (k, wounds) in [&[][..], &[(Ail::Bleed, 1.)], &[(Ail::Burn, 1.), (Ail::Chill, 1.)]].into_iter().enumerate() {
            let marks = arm(wounds, Zone::ArmL);
            for (high, wet) in [(0., 0), (0.3, 0), (0.3, 5)] {
                let lift = |v: &Vertex| Vertex { at: [v.at[0], v.at[1], high * v.at[0]], ..*v };
                let mut laid: Vec<Vertex> = mesh.iter().map(lift).collect();
                marks.lay(FLAT, &mut laid, 0, |i| on[i]);
                super::super::worn::soak(&mut laid, wet);
                let now: Vec<Vertex> = places.iter().map(lift).collect();
                let mut flesh = Flesh::default();
                marks.weave(FLAT, &mut flesh, &now, &net, wet, |i| on[i]);
                let faces = flesh.faces();
                assert_eq!(faces.len(), laid.len());
                for (a, b) in faces.iter().zip(&laid) {
                    let off = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
                    assert!(off(&a.at, &b.at).max(off(&a.normal, &b.normal)).max(off(&a.color, &b.color)) < 1e-5, "{k}: {:?} {:?} is {:?} {:?}", b.at, b.color, a.at, a.color);
                }
                assert!(flesh.corners.len() * 3 < faces.len() * 2, "{k}: {} corners for {}", flesh.corners.len(), faces.len());
                // From now on nobody asks where its places are.
                marks.weave(FLAT, &mut flesh, &now, &net, wet, |_| panic!("it is known by now"));
                assert!(flesh.faces()[faces.len()..].iter().zip(&faces).all(|(a, b)| a.at == b.at && a.color == b.color));
            }
        }
    }

    #[test]
    fn rime_lets_the_cloth_through_and_lies_thickest_on_the_upper_side() {
        // Rime on every grain, so that only how it lies is asked.
        let mut state = State::default();
        state.stain.rime = 255;
        let _view = moves::near_view(seen::figure(World::lab(5).delver));
        let on: Vec<_> = plan(Figure::OwnLimbs).slots.iter().enumerate().map(|(i, s)| Some(Mark { stuff: s.stuff, lies: Of::Nothing, state, own: s.rgb, at: s.at, i })).collect();
        let all = Marks::seen(&on, cells(Zone::ArmL));
        let share = |round: f32| spots().filter(|s| (s.round - round).abs() < 0.1).fold((0, 0), |(on, n), s| (on + usize::from(all.stain(s, CLOTH) != CLOTH), n + 1));
        let [(up, n), (down, m)] = [0.875, 0.375].map(share);
        assert!(up * 10 > n * 7 && up < n && down * 10 < m * 7 && down > 0, "{up} of {n} above, {down} of {m} below");
    }
}
