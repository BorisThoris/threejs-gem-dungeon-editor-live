//! Creatures made without programming: one text file each in `sheets/`, a fact to a line. A sheet borrows a figure's shape
//! and moves and says what is different: what its grains are of, what is worn over them, which part they belong to, what it
//! carries, what it can do and what it needs for it. Where paint goes is said as a place on the figure standing still,
//! never as a number of a grain, so a figure can be drawn anew under it. The rules' own numbers (`RULES`) are kept here as
//! they are written; `gem_core::kept` reads them. Rust only knows the name: see `kept!`.

use crate::same::Same;
use crate::same::Alike;
use crate::grain::{self, Blueprint};
use crate::anatomy::{Anatomy, Organ};
use crate::{Can, Figure, Part, Slot, Stuff, V, Zone, anatomy, palette, pitch, pose, roll, yaw};
use std::any::Any;
use std::cell::Cell;
use crate::slow::breath;
use std::sync::OnceLock;

macro_rules! kept {
    ($($(#[$m:meta])* $f:ident $file:literal)+) => {
        /// Every figure that is a sheet, and the name of its file. The first is the lab's.
        pub const KEPT: &[(Figure, &str)] = &[$((Figure::$f, $file)),+];
        /// The sheet of a figure that has one, as its file has it.
        #[inline]
        pub(crate) fn file(f: Figure) -> Option<&'static Sheet> {
            match f {
                $(Figure::$f => { static IT: OnceLock<Sheet> = OnceLock::new(); Some(IT.get_or_init(|| filed(f, $file, include_str!(concat!("../sheets/", $file, ".txt"))))) })+
                _ => None,
            }
        }
    };
}
mod list {
    use super::*;
    // Whatever is new goes at the end, on a line of its own.
    kept! {
        Draft "draft"
        Wick "wick"
    }
}
pub use list::KEPT;
pub(crate) use list::file;
/// The sheet of a figure that has one.
#[inline]
pub fn of(f: Figure) -> Option<&'static Sheet> { shown().filter(|_| f == Figure::Draft).or_else(|| file(f)) }
/// Its body is not built with it: that is done with everybody else's, a breath at a time.
fn filed(f: Figure, file: &str, text: &str) -> Sheet { Sheet { file: Some(f), ..Sheet::parse(text).unwrap_or_else(|e| panic!("sheets/{file}.txt, {e}")) } }
/// What the draft is before anybody has changed it.
pub const DRAFT: &str = include_str!("../sheets/draft.txt");

thread_local! { static NOW: Cell<Option<&'static Sheet>> = const { Cell::new(None) }; }
/// The draft of whichever world is being run or drawn: it says so itself, each time.
pub fn show(s: Option<&'static Sheet>) { NOW.set(s); }
pub(crate) fn shown() -> Option<&'static Sheet> { NOW.get() }
/// Whose shape and moves a figure has: its own, for all that are not sheets.
#[inline]
pub fn like(f: Figure) -> Figure { of(f).map_or(f, |s| s.like) }

/// Which grains a line is about: a part of the body, or a ball about a place, and its mirror image if both sides are meant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On { Part(Zone), Spot { at: V, r: f32, both: bool } }
/// One line that changes the body. They are done in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke { /// Is made of this instead, where it can be seen.
    Paint(Stuff, On), /// Has this over it, and the body goes on underneath.
    Wear(Stuff, On), /// Has nothing over it.
    Bare(On), /// Belongs to this part.
    Belong(Zone, On), /// Is not there.
    Cut(On),
    /// Carries another figure, so much bigger or smaller, turned (yaw, pitch, roll, in degrees), as this part of itself. It is
    /// fixed to whatever part of the body is nearest `at`.
    Bear { what: Figure, zone: Zone, at: V, turn: V, size: f32 } }

pub struct Sheet {
    /// As it was written.
    pub text: String, pub like: Figure, pub size: f32, pub strokes: Vec<(usize, Stroke)>, pub anatomy: Anatomy, /// None: as the figure it is like.
    pub chills: Option<f32>,
    /// Lines that are the rules' business: which line, the word, and what is said.
    pub rules: Vec<(usize, String, String)>,
    /// Whose file it is out of, if it is out of one. Any other has its body with it.
    file: Option<Figure>, made: OnceLock<Blueprint>, store: [OnceLock<Box<dyn Any + Send + Sync>>; 16],
}
/// Words that `gem_core` reads.
pub const RULES: [&str; 15] = ["name", "who", "hp", "speed", "slow", "reach", "flinch", "stride", "voice", "sleeps", "splits", "homes", "most", "worth", "wide"];
const HOW: &str = "like, size, paint, wear, bare, belong, cut, bear, can, cannot, bleeds, mends, hard, drinks, fuel, shorts, straps, chills, or a number of the rules";

pub fn zone(w: &str) -> Option<Zone> { Zone::ALL.into_iter().find(|z| format!("{z:?}").eq_ignore_ascii_case(w)) }
/// A stuff by its name in the bank, in one word.
pub fn stuff(w: &str) -> Option<Stuff> { Stuff::ALL.into_iter().find(|s| s.written().name.replace(' ', "_") == w) }
pub fn figure(w: &str) -> Option<Figure> { Figure::ALL.iter().copied().find(|f| format!("{f:?}") == w) }
fn at(w: &str) -> Result<V, String> {
    let n: Vec<f32> = w.split(',').filter_map(|n| n.parse().ok()).filter(|n: &f32| n.is_finite() && n.abs() < 400.).collect();
    if let [x, y, z] = n[..] { Ok(V(x, y, z)) } else { Err(format!("three numbers with commas between them, not {w:?}")) }
}
fn number(w: Option<&&str>, low: f32, high: f32) -> Result<f32, String> { w.and_then(|w| w.parse::<f32>().ok()).filter(|n| (low..=high).contains(n)).ok_or(format!("a number from {low} to {high}")) }
fn on(w: &[&str]) -> Result<On, String> {
    match w {
        ["on", z] => zone(z).map(On::Part).ok_or(format!("a part of a body, not {z:?}")),
        ["at", p, "r", r, rest @ ..] if rest.is_empty() || rest == ["both"] => Ok(On::Spot { at: at(p)?, r: number(Some(r), 0.01, 2.)?, both: !rest.is_empty() }),
        _ => Err("where: `on Torso`, or `at x,y,z r 0.1`, and `both` for the other side too".into()),
    }
}
/// From how much of its parts it can do it a little, and from how much fully, when nobody says.
fn usual(c: Can) -> (f32, f32) { match c { Can::See | Can::Strike => (0.25, 0.7), Can::Walk => (0., 0.8), Can::Grip | Can::Claw => (0.3, 0.8), Can::Fly => (0.2, 0.7), #[allow(unreachable_patterns)] _ => (0.25, 0.75) } }

impl Sheet {
    /// What a text says, or which line of it cannot be and what was wanted there.
    pub fn read(text: &str) -> Result<Sheet, String> {
        let s = Sheet::parse(text)?;
        let b = crate::slow::now(s.build())?;
        Ok(Sheet { made: OnceLock::from(b), ..s })
    }
    /// Everything but the body.
    fn parse(text: &str) -> Result<Sheet, String> {
        let lines = || text.lines().enumerate().map(|(i, l)| (i + 1, l.split('#').next().unwrap_or("").split_whitespace().collect::<Vec<_>>())).filter(|l| !l.1.is_empty());
        let like = lines().find(|l| l.1[0] == "like").ok_or("line 1: it has to be `like` some figure")?;
        let base = like.1.get(1).and_then(|w| figure(w)).filter(|f| !KEPT.iter().any(|k| k.0 == *f)).ok_or(format!("line {}: a figure that is drawn, as `like Bonehand`", like.0))?;
        let was = anatomy(base);
        let mut organs: Vec<Organ> = was.organs.to_vec();
        let mut s = Sheet { text: text.into(), like: base, size: 1., strokes: vec![], anatomy: Anatomy { organs: &[], apart: true, sheds: false, fired: false, ..*was }, chills: None, rules: vec![], file: None, made: OnceLock::new(), store: [const { OnceLock::new() }; 16] };
        for (i, w) in lines() {
            let mut one = || -> Result<(), String> {
                let of = |w: Option<&&str>| w.and_then(|w| stuff(w)).ok_or("a stuff of the bank".to_string());
                let may = |w: Option<&&str>| if w == Some(&"nothing") { Ok(None) } else { of(w).map(Some) };
                let yes = |w: Option<&&str>| match w { Some(&"yes") => Ok(true), Some(&"no") => Ok(false), _ => Err("yes or no".to_string()) };
                let can = |w: Option<&&str>| w.and_then(|w| Can::ALL.into_iter().find(|c| c.name() == *w)).ok_or(format!("one of {}", Can::ALL.map(|c| c.name()).join(", ")));
                let rest = |n: usize| on(w.get(n..).unwrap_or(&[]));
                match w[0] {
                    "like" => {}
                    "size" => s.size = number(w.get(1), 0.7, 1.3)?,
                    "paint" => s.strokes.push((i, Stroke::Paint(of(w.get(1))?, rest(2)?))),
                    "wear" => s.strokes.push((i, Stroke::Wear(of(w.get(1))?, rest(2)?))),
                    "bare" => s.strokes.push((i, Stroke::Bare(rest(1)?))),
                    "belong" => s.strokes.push((i, Stroke::Belong(w.get(1).and_then(|z| zone(z)).ok_or("a part of a body")?, rest(2)?))),
                    "cut" => s.strokes.push((i, Stroke::Cut(rest(1)?))),
                    "bear" => {
                        let ["bear", what, "as", z, "at", p, more @ ..] = &w[..] else { return Err("`bear WAxe as Held at x,y,z`, and then `turn yaw,pitch,roll` and `size 1` if need be".into()) };
                        let what = figure(what).filter(|f| !KEPT.iter().any(|k| k.0 == *f)).ok_or(format!("a figure that is drawn, not {what:?}"))?;
                        let (mut turn, mut size) = (V::default(), 1.);
                        for k in more.chunks(2) { match k { ["turn", t] => turn = at(t)?, ["size", n] => size = number(Some(n), 0.2, 2.)?, _ => return Err("only `turn` and `size` come after that".into()) } }
                        s.strokes.push((i, Stroke::Bear { what, zone: zone(z).ok_or(format!("a part of a body, not {z:?}"))?, at: at(p)?, turn, size }));
                    }
                    "can" => {
                        let c = can(w.get(1))?;
                        let of: Vec<Zone> = w.get(2).ok_or("the parts it needs for that")?.split(',').map(|z| zone(z).ok_or(format!("a part of a body, not {z:?}"))).collect::<Result<_, _>>()?;
                        let (none, full) = if w.len() > 3 { (number(w.get(3), 0., 0.95)?, number(w.get(4), 0.05, 1.)?) } else { usual(c) };
                        if none >= full { return Err("less to begin with than to do it fully".into()); }
                        organs.retain(|o| o.can != c);
                        organs.push(Organ { can: c, of: of.leak(), none, full });
                    }
                    "cannot" => { let c = can(w.get(1))?; organs.retain(|o| o.can != c); }
                    "bleeds" => s.anatomy.bleeds = may(w.get(1))?,
                    "mends" => s.anatomy.mends = may(w.get(1))?,
                    "hard" => s.anatomy.hard = yes(w.get(1))?,
                    "drinks" => s.anatomy.drinks = yes(w.get(1))?,
                    "fuel" => s.anatomy.runs_on = number(w.get(1), 0., 2000.)?,
                    "shorts" => s.anatomy.shorts = number(w.get(1), 0., 20.)?,
                    "straps" => s.anatomy.straps = number(w.get(1), 0., 0.95)?,
                    "chills" => s.chills = Some(number(w.get(1), 0., 3.)?),
                    k if RULES.contains(&k) => { if s.rules.iter().any(|r| r.1 == k) { return Err(format!("{k} is said once already")); } s.rules.push((i, k.into(), w[1..].join(" "))); }
                    k => return Err(format!("{k:?} is none of {HOW}")),
                }
                Ok(())
            };
            one().map_err(|e| format!("line {i}: {e}"))?;
        }
        if s.anatomy.bleeds.is_some_and(|b| b.written().flow.is_none()) { return Err("what it bleeds has to run".into()); }
        if s.anatomy.runs_on > 0. && s.anatomy.bleeds.is_none() { return Err("it has `fuel`, so it has to bleed something".into()); }
        s.anatomy.organs = organs.leak();
        Ok(s)
    }
    pub(crate) fn blueprint(&self) -> &Blueprint { match self.file { Some(f) => crate::kept(f), None => self.made.get().expect("built when it was read") } }
    /// What some other crate has worked out from this sheet, once: `n` is a drawer of its own for each kind of thing.
    pub fn keep<T: Any + Send + Sync>(&'static self, n: usize, make: impl FnOnce() -> T) -> &'static T { self.store[n].get_or_init(|| Box::new(make())).downcast_ref().expect("a drawer for each") }
    /// Where each of its grains is while it stands still: the places that lines name.
    pub fn spots(&self) -> Vec<V> { let mut p = vec![]; grain::at_rest(crate::made(self.like), self.like, &mut p); self.blueprint().plan.slots.iter().map(|s| p[s.part as usize].put(s.at * (1. / self.size))).collect() }

    pub(crate) async fn build(&self) -> Result<Blueprint, String> {
        let base = crate::made(self.like);
        let mut parts: Vec<Part> = vec![];
        grain::at_rest(base, self.like, &mut parts);
        let gap = base.plan.grain * grain::SPACING;
        let mut b = Clay { slots: base.plan.slots.clone(), spots: vec![], plate: plates(&base.plan), gap, near: Some(base.plan.near.clone()) };
        b.spots = b.slots.iter().map(|s| parts[s.part as usize].put(s.at)).collect();
        for (i, k) in &self.strokes { breath().await; b.stroke(k, &parts).await.map_err(|e| format!("line {i}: {e}"))?; if b.slots.len() > MOST { return Err(format!("line {i}: that is {} grains, and {MOST} is the most", b.slots.len())); } }
        if !b.slots.iter().any(|s| s.zone == Zone::Heart) { return Err("it has no heart left".into()); }
        for o in self.anatomy.organs { for z in o.of { if !b.slots.iter().any(|s| s.zone == *z) { return Err(format!("it is to {} with its {z:?}, and has none", o.can.name())); } } }
        let near = match b.near.take() { Some(n) => n, None => { let n = grain::neighbours(&b.spots, &b.plate, gap, &[]).await; one_piece(&b.spots, &n)?; n } };
        // What it wears may be of the same part as what is under it, and comes off: neither covers the other.
        let of: Vec<Option<u16>> = b.slots.iter().map(|s| (!s.core).then_some(s.part * 2 + s.worn as u16)).collect();
        let faces: Vec<V> = b.slots.iter().map(|s| parts[s.part as usize].face(s.normal)).collect();
        let thin = crate::thin::thin(&b.spots, &faces, &of, gap).await;
        let mut plan = crate::Plan { slots: b.slots, parts: base.plan.parts, size: base.plan.size, grain: base.plan.grain, flame: None, near, thin, of: vec![], sections: vec![] };
        let fire = |s: &&Slot| s.stuff == Stuff::Ember && s.glow > 200;
        plan.flame = plan.slots.iter().filter(fire).map(|s| s.part).max_by_key(|p| (plan.slots.iter().filter(fire).filter(|s| s.part == *p).count(), std::cmp::Reverse(*p))).map(|p| { let of: Vec<V> = plan.slots.iter().filter(fire).filter(|s| s.part == p).map(|s| s.at).collect(); (p, of.iter().fold(V::default(), |a, s| a + *s) * (self.size / of.len() as f32)) });
        let wide = if plan.slots.len() == base.plan.slots.len() { (base.plan.size.0 / 2., base.plan.size.1) } else { b.spots.iter().fold((0f32, 0f32), |a, p| (a.0.larger(p.1.abs()), a.1.larger(p.2))) };
        plan.size = (wide.0 * 2. * self.size, wide.1 * self.size);
        for s in &mut plan.slots { s.at = s.at * self.size; }
        Ok(Blueprint { plan, rest: base.rest.clone() })
    }
    /// What the borrowed figure's parts are for this one.
    pub(crate) fn pose(&self, act: crate::Act, t: f32, out: &mut Vec<Part>) { pose(self.like, act, t, out); if self.size != 1. { for p in out { p.at = p.at * self.size; } } }
}

/// The most grains one creature may have.
const MOST: usize = 20000;
/// How far a layer stands off what is under it. One that has a layer over it is this near to some of it.
const LAYER: f32 = 0.034;
const UNDER: f32 = 0.075;
/// Two places further apart than this do not hold each other.
const APART: f32 = 0.2;

struct Clay { slots: Vec<Slot>, spots: Vec<V>, plate: Vec<u16>, gap: f32, /// Gone as soon as there are more grains or fewer.
    near: Option<Vec<[u16; 6]>> }
impl Clay {
    fn picked(&self, on: On) -> Vec<usize> {
        (0..self.slots.len()).filter(|&i| match on {
            On::Part(z) => self.slots[i].zone == z,
            On::Spot { at, r, both } => { let p = self.spots[i]; (p - at).len() < r || both && (p - V(at.0, -at.1, at.2)).len() < r }
        }).collect()
    }
    /// Those that nothing is worn over.
    async fn seen(&self, of: Vec<usize>) -> Vec<usize> {
        let worn: Vec<V> = (0..self.slots.len()).filter(|i| self.slots[*i].worn).map(|i| self.spots[i]).collect();
        let mut seen = vec![];
        for (k, i) in of.into_iter().enumerate() {
            if k % 64 == 0 { breath().await; }
            if self.slots[i].worn || !worn.iter().any(|w| (*w - self.spots[i]).len() < UNDER) { seen.push(i); }
        }
        seen
    }
    async fn stroke(&mut self, k: &Stroke, parts: &[Part]) -> Result<(), String> {
        let some = |v: Vec<usize>| if v.is_empty() { Err("there is nothing of it there".to_string()) } else { Ok(v) };
        match *k {
            Stroke::Paint(s, on) => for i in some(self.seen(self.picked(on)).await)? { let k = &mut self.slots[i]; (k.rgb, k.stuff, k.glow) = (coloured(s, k.rgb, i), s, if s == Stuff::Ember { 230 } else { s.written().glow }); },
            Stroke::Belong(z, on) => for i in some(self.picked(on))? { self.slots[i].zone = z; },
            Stroke::Bare(on) => { let of = some(self.picked(on).into_iter().filter(|i| self.slots[*i].worn).collect())?; self.drop(&of); }
            Stroke::Cut(on) => { let of = some(self.picked(on))?; self.drop(&of); }
            Stroke::Wear(s, on) => {
                let of = some(self.seen(self.picked(on)).await.into_iter().filter(|i| !self.slots[*i].worn).collect())?;
                // Each side hangs by itself.
                let sides: &[f32] = if matches!(on, On::Spot { both: true, .. }) { &[-1., 1.] } else { &[0.] };
                for side in sides {
                    let of: Vec<usize> = of.iter().copied().filter(|&i| *side == 0. || (self.spots[i].1 >= 0.) == (*side > 0.)).collect();
                    let id = self.plate.iter().max().map_or(1, |p| p + 1);
                    let over = |c: &Clay, i: usize| { let s = c.slots[i]; Slot { at: s.at + s.normal * LAYER, ..s } };
                    let mut new: Vec<Slot> = of.iter().map(|&i| over(self, i)).collect();
                    // Further out there is more to cover.
                    for (k, &i) in of.iter().enumerate() { if k % 16 == 0 { breath().await; } for &j in &of[k + 1..] {
                        if self.slots[i].part != self.slots[j].part || (self.spots[i] - self.spots[j]).len() > self.gap * 1.7 { continue; }
                        let (a, b) = (over(self, i), over(self, j));
                        if (a.at - b.at).len() > self.gap * 1.2 { new.push(Slot { at: (a.at + b.at) * 0.5, normal: (a.normal + b.normal).norm(), ..a }); }
                    } }
                    for (k, n) in new.into_iter().enumerate() { self.add(Slot { rgb: coloured(s, n.rgb, k), stuff: s, glow: s.written().glow, worn: true, ..n }, parts, id); }
                }
            }
            Stroke::Bear { what, zone, at, turn, size } => {
                let from = crate::made(what);
                let mut theirs = vec![];
                grain::at_rest(from, what, &mut theirs);
                let (near, far) = self.spots.iter().enumerate().filter(|(i, _)| !self.slots[*i].worn).map(|(i, p)| (i, (*p - at).len())).min_by(|a, b| a.1.against(&b.1)).ok_or("there is nobody to bear it")?;
                if far > APART { return Err(format!("nothing of it is near enough to hold that: the nearest is {far:.2} off")); }
                let (part, to) = (self.slots[near].part, turn * (std::f32::consts::PI / 180.));
                let (p, r) = (parts[part as usize], yaw(to.0).then(pitch(to.1)).then(roll(to.2)));
                for s in &from.plan.slots {
                    let q = &theirs[s.part as usize];
                    let (spot, n) = (at + r.go(q.put(s.at) * size), r.go(q.face(s.normal)));
                    self.add(Slot { part, at: p.turn.back(spot - p.at), normal: p.turn.back(n), zone, worn: false, ..*s }, parts, 0);
                }
            }
        }
        Ok(())
    }
    fn add(&mut self, s: Slot, parts: &[Part], plate: u16) { self.near = None; self.spots.push(parts[s.part as usize].put(s.at)); self.slots.push(s); self.plate.push(plate); }
    fn drop(&mut self, of: &[usize]) {
        self.near = None;
        let mut gone = vec![false; self.slots.len()];
        for i in of { gone[*i] = true; }
        let keep = |i: &mut usize| { *i += 1; !gone[*i - 1] };
        let mut i = 0; self.slots.retain(|_| keep(&mut i));
        let mut i = 0; self.spots.retain(|_| keep(&mut i));
        let mut i = 0; self.plate.retain(|_| keep(&mut i));
    }
}
/// Which plate each place is of, 0 for the body.
fn plates(p: &crate::Plan) -> Vec<u16> {
    let (mut of, mut n) = (vec![0; p.slots.len()], 0);
    for i in 0..of.len() {
        if !p.slots[i].worn || of[i] > 0 { continue; }
        n += 1;
        of[i] = n;
        let mut todo = vec![i];
        while let Some(i) = todo.pop() { for &j in p.near[i].iter().filter(|j| **j != crate::NONE) { let j = j as usize; if p.slots[j].worn && of[j] == 0 { of[j] = n; todo.push(j); } } }
    }
    of
}
fn one_piece(spots: &[V], near: &[[u16; 6]]) -> Result<(), String> {
    let (mut seen, mut todo, mut n) = (vec![false; spots.len()], vec![0], 1);
    seen[0] = true;
    while let Some(i) = todo.pop() { for &j in near[i].iter().filter(|j| **j != crate::NONE) { let j = j as usize; if !seen[j] && (spots[i] - spots[j]).len() < APART { seen[j] = true; n += 1; todo.push(j); } } }
    let lost = spots.len() - n;
    if lost > 0 { let i = seen.iter().position(|s| !s).unwrap_or(0); let p = spots[i]; return Err(format!("it is in more than one piece: {} grains near {:.2},{:.2},{:.2} hold on to nothing", lost.smaller(n), p.0, p.1, p.2)); }
    Ok(())
}
/// What a grain looks like once it is of this: a colour of that stuff, as light or as dark as it was.
pub fn coloured(s: Stuff, was: [u8; 3], i: usize) -> [u8; 3] {
    let light = was.iter().map(|c| *c as f32).sum::<f32>() / 3.;
    let row = s.written();
    if let Some(rgb) = row.flow.map(|f| f.rgb).or(row.grows.map(|g| g.rgb)) { let k = (0.55 + light / 160. + (i % 5) as f32 * 0.03).smaller(1.5); return rgb.map(|c| (c as f32 * k).smaller(255.) as u8); }
    const RAMPS: [palette::Ramp; 10] = [palette::BONE, palette::IRON, palette::SKIN, palette::LINEN, palette::WOOD, palette::STONE, palette::GOLD, palette::GEM, palette::FIRE, palette::ETHER];
    let ramp = RAMPS.into_iter().find(|r| palette::stuff_of(r) == Some(s)).unwrap_or(palette::BLACK);
    let k = ((light / 215.).power_of(0.8) * ramp.len() as f32 + (i * 7 % 3) as f32 * 0.2) as usize;
    let c = ramp[k.smaller(ramp.len() - 1)];
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Act, NONE, able, has, plan};
    const MAN: &str = "like Bonehand\n";
    fn made(more: &str) -> Sheet { Sheet::read(&format!("{MAN}{more}")).unwrap_or_else(|e| panic!("{more}: {e}")) }
    fn wrong(more: &str) -> String { match Sheet::read(&format!("{MAN}{more}")) { Ok(_) => panic!("{more:?} passed"), Err(e) => e } }

    #[test]
    fn every_sheet_in_the_folder_is_read_and_named_once() {
        let mut files: Vec<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/sheets")).unwrap().map(|f| f.unwrap().path().file_stem().unwrap().to_str().unwrap().to_string()).collect();
        files.sort();
        let mut names: Vec<String> = KEPT.iter().map(|k| k.1.to_string()).collect();
        names.sort();
        assert_eq!(files, names, "a file without a name in `kept!`, or the other way round");
        for (f, _) in KEPT { assert!(of(*f).is_some() && plan(*f).slots.len() > 100); }
    }
    /// It is put on the shelf with all the others, in as small steps as they are.
    #[test]
    fn a_kept_one_is_made_a_breath_at_a_time() {
        for (f, _) in KEPT {
            let _ = plan(like(*f));
            let mut work = crate::slow::Slow::new(grain::blueprint(*f));
            let (mut n, mut most) = (1, 0f32);
            let b = loop { let from = std::time::Instant::now(); let b = work.step(); most = most.larger(from.elapsed().as_secs_f32() * 1000.); if let Some(b) = b { break b; } n += 1; };
            println!("{f:?}: {n} breaths, the longest {most:.2} ms");
            // One before every line that changes it.
            assert!(n > of(*f).unwrap().strokes.len(), "{f:?} in {n}");
            assert!(b.plan.slots == plan(*f).slots && b.plan.near == plan(*f).near);
        }
    }
    #[test]
    fn a_sheet_that_says_nothing_is_the_figure_it_is_like() {
        let (s, was) = (made(""), plan(Figure::Bonehand));
        let p = &s.blueprint().plan;
        assert!(p.slots == was.slots && p.near == was.near && p.size == was.size);
        let (mut a, mut b) = (vec![], vec![]);
        s.pose(Act::Attack, 0.4, &mut a);
        pose(Figure::Bonehand, Act::Attack, 0.4, &mut b);
        assert_eq!(a, b);
    }
    #[test]
    fn paint_changes_the_stuff_and_a_layer_leaves_what_is_under_it() {
        let n = |s: &Sheet, z: Zone, of: Stuff, worn: bool| s.blueprint().plan.slots.iter().filter(|s| s.zone == z && s.stuff == of && s.worn == worn).count();
        let was = made("");
        let s = made("paint wood on ArmL\nwear iron on Torso\n");
        assert_eq!((n(&s, Zone::ArmL, Stuff::Bone, false), n(&s, Zone::ArmR, Stuff::Bone, false)), (0, n(&was, Zone::ArmR, Stuff::Bone, false)));
        assert!(n(&s, Zone::Torso, Stuff::Iron, true) >= was.blueprint().plan.slots.iter().filter(|s| s.zone == Zone::Torso).count());
        assert_eq!(s.blueprint().plan.slots.iter().filter(|s| !s.worn).count(), was.blueprint().plan.slots.len());
        // Painted over, it is the layer that is painted; bared, it is as it was.
        let s = made("wear iron on Torso\npaint wood on Torso\n");
        assert_eq!((n(&s, Zone::Torso, Stuff::Iron, true), n(&s, Zone::Torso, Stuff::Wood, false)), (0, 0));
        assert_eq!(made("wear iron on Torso\nbare on Torso\n").blueprint().plan.slots, was.blueprint().plan.slots);
        // One side, and both.
        let head = |both: &str| made(&format!("paint wood at 0,0.3,1.2 r 0.25{both}\n")).blueprint().plan.slots.iter().filter(|s| s.stuff == Stuff::Wood).count() as f32;
        assert!(head(" both") > head("") * 1.2, "{} {}", head(""), head(" both"));
    }
    /// The layer hides its own body as the hand-made armour does: seen from anywhere, no hole wider than a grain.
    #[test]
    fn a_layer_has_no_holes() {
        let s = made("wear iron on Torso\n");
        let (p, at) = (&s.blueprint().plan, s.spots());
        let over: Vec<V> = (0..at.len()).filter(|i| p.slots[*i].worn).map(|i| at[i]).collect();
        let gap = p.grain * grain::SPACING;
        let bare = (0..at.len()).filter(|&i| !p.slots[i].worn && p.slots[i].zone == Zone::Torso).filter(|&i| !over.iter().any(|o| (*o - at[i]).len() < LAYER + gap * 0.5)).count();
        assert_eq!(bare, 0);
    }
    #[test]
    fn what_it_bears_goes_where_the_part_goes() {
        let hand = made("").spots().iter().zip(&made("").blueprint().plan.slots).filter(|(_, s)| s.zone == Zone::ArmR).map(|(p, _)| *p).min_by(|a, b| a.2.against(&b.2)).unwrap();
        let s = made(&format!("cut on Held\nbear WAxe as Held at {:.2},{:.2},{:.2} turn 0,90,0\n", hand.0, hand.1, hand.2));
        let p = &s.blueprint().plan;
        let axe: Vec<&Slot> = p.slots.iter().filter(|s| s.zone == Zone::Held).collect();
        assert!(axe.len() == plan(Figure::WAxe).slots.len() && axe.iter().all(|a| a.part == axe[0].part));
        let (mut a, mut b) = (vec![], vec![]);
        s.pose(Act::Idle, 0., &mut a);
        s.pose(Act::Attack, 0.45, &mut b);
        let k = axe[0].part as usize;
        assert!((a[k].put(axe[0].at) - b[k].put(axe[0].at)).len() > 0.2, "it swings with the arm");
    }
    #[test]
    fn it_is_whole_whatever_is_done_to_it() {
        for more in ["wear cloth on ArmL\nwear iron at 0.1,0.2,1.0 r 0.2 both\n", "cut on ArmL\ncannot claw\n", "size 1.2\nwear wood on Head\nbelong Loose at 0,0,0.9 r 0.1\n"] {
            let s = made(more);
            let p = &s.blueprint().plan;
            let (mut seen, mut todo) = (vec![false; p.slots.len()], vec![0usize]);
            seen[0] = true;
            while let Some(i) = todo.pop() { for &j in p.near[i].iter().filter(|j| **j != NONE) { assert!(p.near[j as usize].contains(&(i as u16))); if !std::mem::replace(&mut seen[j as usize], true) { todo.push(j as usize); } } }
            assert!(seen.iter().all(|s| *s), "{more}");
        }
    }
    /// Whatever somebody writes, it is read or refused, and that soon: all of these once had no end or no place to tie to.
    #[test]
    fn no_sheet_is_read_for_ever() {
        let cores = [Figure::Bonehand, Figure::Golem, Figure::Slime, Figure::Clockwork, Figure::Gob, Figure::Husk];
        let all = "wear iron on Head\nwear iron on Torso\nwear cloth on ArmL\nwear cloth on ArmR\nwear cloth on LegL\nwear cloth on LegR\nwear cloth on Loose\nwear cloth on Heart\n";
        let mut texts: Vec<String> = cores.iter().map(|f| format!("like {f:?}\n") + &all.lines().filter(|l| Sheet::read(&format!("like {f:?}\n{l}")).is_ok()).collect::<Vec<_>>().join("\n")).collect();
        texts.push(format!("{MAN}cut at 0,0,0.45 r 0.25\n{all}"));
        // Hardly any body, and all of it worn.
        texts.push(format!("{MAN}cut on ArmL\ncut on ArmR\ncut on LegL\ncut on LegR\ncut on Held\ncut on Loose\nwear iron on Torso\nwear iron on Head\n"));
        texts.push(MAN.to_string() + &"bear WAxe as Loose at 0,0,1 size 0.2\n".repeat(40));
        let (to, done) = std::sync::mpsc::channel();
        let n = texts.len();
        std::thread::spawn(move || for t in texts { let _ = to.send(Sheet::read(&t).map(|s| s.blueprint().plan.slots.len())); });
        for k in 0..n { let said = done.recv_timeout(std::time::Duration::from_secs(60)).unwrap_or_else(|_| panic!("number {k} is still being read")); println!("{k}: {said:?}"); }
        // As many in one place as there are seats, and not one left to hang the rest by.
        let spots: Vec<V> = (0..7).map(|_| V::default()).chain([V(9., 0., 0.)]).collect();
        let near = crate::slow::now(grain::neighbours(&spots, &[0, 0, 0, 0, 0, 0, 0, 1], 0.05, &[]));
        assert_eq!(near.len(), 8);
        let near = crate::slow::now(grain::neighbours(&spots, &[1; 8], 0.05, &[]));
        assert!(one_piece(&spots, &near).is_err());
    }
    #[test]
    fn what_it_can_do_is_said_in_words() {
        show(Some(Box::leak(Box::new(made("can strike ArmL,ArmR\ncannot grip\nbleeds slag\nhard yes\nchills 1.2\n")))));
        let f = Figure::Draft;
        assert!(!has(f, Can::Grip) && !crate::wields(f) && has(f, Can::See) && anatomy(f).hard && anatomy(f).bleeds == Some(Stuff::Slag) && crate::chills(f) == 1.2);
        assert_eq!(able(f, Can::Strike, |z| if z == Zone::ArmL { 1. } else { 0. }), 0.5);
        show(None);
        assert!(!anatomy(f).hard && crate::wields(f));
    }
    /// Every mistake is told, with its line, and none is swallowed.
    #[test]
    fn what_is_wrong_is_told_by_its_line() {
        for (more, says) in [("paint irn on Torso", "line 2: a stuff"), ("\n\nwear iron on Bodice", "line 4: a part"), ("wear iron at 1,2 r 0.1", "line 2: three numbers"), ("paint iron at 9,9,9 r 0.1", "line 2: there is nothing"), ("hp 3\nhp 4", "line 3: hp is said once"), ("sped 3", "line 2: \"sped\" is none"),
            ("bleeds iron", "has to run"), ("bleeds nothing\nfuel 100", "has to bleed"), ("cut on Head", "it is to see with its Head"), ("can walk LegL 0.8 0.2", "line 2: less"), ("bear WAxe as Held at 3,3,3", "line 2: nothing of it is near"), ("cut at 0,0,0.45 r 0.25", "it is in more than one piece")] {
            let e = wrong(more);
            assert!(e.contains(says), "{more:?}: {e}");
        }
        assert!(Sheet::read("hp 3").is_err_and(|e| e.contains("like")));
        assert!(Sheet::read("like Draft").is_err());
    }
}
