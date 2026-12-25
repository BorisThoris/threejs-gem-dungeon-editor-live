//! What stays on a body after it was done: burnt, eaten, rusted, frosted. It is kept beside the grains and is not their colour,
//! so that one can go without taking another with it. Nothing is kept for a body that none of it has happened to. It decides
//! nothing: how brittle iron is and how hot is in its `Skin`. What it looks like is in `gem_matter::looks`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, Skin, parts};
use crate::map::ThingKind;
use crate::state::*;
use crate::tuning::heat::{BRITTLE, EVERY};
use crate::tuning::stain::*;
use gem_matter::looks::{Stain, State, shown};
use gem_matter::{NONE, Plan, Slot, plan};

/// `own`: the colour a grain that has left this place had under all of it, for whoever puts it in the same place elsewhere.
#[derive(Clone, Copy, Default, Debug)]
struct Mark { stain: Stain, own: Option<[u8; 3]> }
crate::pack::pack!(Mark { stain, own });
#[derive(Clone, Default, Debug)]
pub struct Stains { marks: Vec<Mark>, /// There may be frost somewhere on it.
    cold: bool }
crate::pack::pack!(Stains { marks, cold });
impl Stains { /// Nothing at all is kept, or something for each place there is.
    pub(crate) fn fits(&self, places: usize) -> bool { self.marks.is_empty() || self.marks.len() == places } }

impl Body {
    pub fn stain(&self, i: usize) -> Stain { self.stains.marks.get(i).map_or(Stain::NONE, |m| m.stain) }
    /// Whether anything at all is kept for it.
    pub fn stained(&self) -> bool { !self.stains.marks.is_empty() }
    /// All that can be seen of a place, but for what is missing round it.
    pub fn state(&self, i: usize) -> State { State { stain: self.stain(i), frail: self.skin[i].frail, raw: 0, damp: if self.damped() && self.skin[i].glow == 0 { self.damp(i).seen(self.skin[i].stuff) } else { Default::default() } } }
    pub(crate) fn stain_with(&mut self, i: usize, to: Stain) {
        if self.stain(i) == to || !self.skin.get(i).is_some_and(|s| s.held) { return; }
        if self.stains.marks.is_empty() { self.stains.marks.resize(self.skin.len(), Mark::default()); }
        self.stains.marks[i].stain = to;
        self.stains.cold |= to.rime > 0;
        self.touch(i);
    }
    /// Something new is in a place, with nothing on it.
    pub(crate) fn unstain(&mut self, i: usize) { if let Some(m) = self.stains.marks.get_mut(i) { *m = Mark::default(); } }
    /// The colour a grain is seen in, which it takes along when it leaves.
    pub(crate) fn seen(&self, slot: &Slot, i: usize) -> [u8; 3] { let s = &self.skin[i]; shown(s.stuff, s.rgb, &self.state(i), slot.at, i).0 }
    /// It is about to leave. What it was under it all is remembered, in case the whole of what it is part of leaves as one.
    pub(crate) fn sees_off(&mut self, slot: &Slot, i: usize) -> [u8; 3] {
        let own = self.skin[i].rgb;
        if self.state(i) == State::default() { return own; }
        let rgb = self.seen(slot, i);
        if self.stains.marks.is_empty() { self.stains.marks.resize(self.skin.len(), Mark::default()); }
        self.stains.marks[i].own = Some(own);
        rgb
    }
    /// A place here has been filled out of the same place of another body: with it comes what was on it.
    pub(crate) fn inherits(&mut self, of: &Body, i: usize) {
        self.stays_damp(of);
        let Some(Mark { stain, own: Some(own) }) = of.stains.marks.get(i).copied() else { return };
        self.skin[i].rgb = own;
        self.stain_with(i, stain);
    }
    /// Every grain it holds, coloured as it is seen.
    pub(crate) fn all_seen(&self, p: &Plan) -> Vec<Skin> { (0..self.skin.len()).filter(|i| self.skin[*i].held).map(|i| Skin { rgb: self.seen(&p.slots[i], i), ..self.skin[i] }).collect() }

    /// What eats it has had the grain that was here, and has begun on those round it.
    pub(crate) fn gnawed(&mut self, p: &Plan, i: usize) {
        for (from, by) in std::iter::once((i, GNAWS)).chain(p.near[i].into_iter().filter(|j| *j != NONE).map(|j| (j as usize, GNAWS / 3))) {
            for j in p.near[from].into_iter().filter(|j| *j != NONE).map(|j| j as usize) {
                if j == i || self.skin[j].stuff.looks().eaten.is_none() { continue; }
                let was = self.stain(j);
                self.stain_with(j, Stain { eaten: was.eaten.saturating_add(by).smaller(GNAWED_MOST), ..was });
            }
        }
    }
    /// Whatever on it rusts does, this much more.
    pub(crate) fn rusts(&mut self, by: u8) {
        for i in 0..self.skin.len() {
            if !self.skin[i].held || !self.skin[i].stuff.looks().rusts { continue; }
            let was = self.stain(i);
            self.stain_with(i, Stain { rust: was.rust.saturating_add(by).smaller(RUST_MOST), ..was });
        }
    }
    /// The frost on it goes, so much of it.
    fn thaws(&mut self, by: u8) {
        if !self.stains.cold { return; }
        let mut cold = false;
        for i in 0..self.stains.marks.len() {
            let was = self.stain(i);
            if was.rime == 0 || !self.skin[i].held { continue; }
            let rime = was.rime.saturating_sub(by);
            cold |= rime > 0;
            // Whoever draws it is told now and then.
            if rime / 16 != was.rime / 16 { self.touch(i); }
            self.stains.marks[i].stain.rime = rime;
        }
        self.stains.cold = cold;
    }
}

impl Mob {
    /// It was so wet, and now is so wet: iron rusts with each third of the water that dries.
    pub(crate) fn dries(&mut self, was: f32, is: f32) {
        if (is * 3.).ceil() >= (was * 3.).ceil() { return; }
        let f = self.figure();
        if !parts(self.kind) || !plan(f).slots.iter().any(|s| s.stuff.looks().rusts) { return; }
        if self.body.skin.is_empty() { self.body = Body::of(f, true, self.body.rev); }
        self.body.rusts(RUSTS);
    }
}

impl World {
    /// Frost goes from whatever nobody keeps cold, and iron that lies in water rusts. A door that is frozen shut stays so until it is not.
    pub(crate) fn stain_step(&mut self) {
        let beat = self.sim.beat;
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.body.stains.cold && beat.wrapping_add(m.id * 7).is_multiple_of(EVERY)) { let by = if m.burning() || self.hot(m.x, m.y) { u8::MAX } else { THAWS }; m.body.thaws(by); }
        self.mobs = mobs;
        let mut lost = std::mem::take(&mut self.lost);
        for l in lost.iter_mut().filter(|l| beat.wrapping_add(l.id * 7).is_multiple_of(EVERY)) {
            l.body.thaws(THAWS);
            if l.rests && self.doused_at(l.at.0, l.at.1) { l.body.rusts(SOAKS); }
        }
        self.lost = lost;
    }

    /// For the lab and for pictures: everybody in the room, and furniture near a point, as if this had been done to them, `much` 0 to 1.
    /// False if there is no such thing.
    pub fn lab_stain(&mut self, what: &str, much: f32, at: (f32, f32)) -> bool {
        let n = (much.clamp(0., 1.) * 255.) as u8;
        let on = |b: &mut Body| { for i in 0..b.skin.len() {
            if !b.skin[i].held { continue; }
            let (was, looks) = (b.stain(i), b.skin[i].stuff.looks());
            let to = match what {
                "Frost" if b.skin[i].glow == 0 => Stain { rime: n, ..was }, "Char" if looks.chars => Stain { char: n, ..was },
                "Rust" if looks.rusts => Stain { rust: n, ..was }, "Eaten" if looks.eaten.is_some() => Stain { eaten: n, ..was },
                "Brittle" if looks.snaps => { b.warms(i, 0, (BRITTLE as f32 * much) as u8); continue; }
                _ => continue,
            };
            b.stain_with(i, to);
        } };
        for m in self.mobs.iter_mut().filter(|m| parts(m.kind) && m.mode != Mode::Dead) {
            if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
            on(&mut m.body);
        }
        let near: Vec<usize> = self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && t.kind != ThingKind::Pillar && crate::props::stance(t).is_some() && (t.x - at.0).hypotenuse(t.y - at.1) < 3.).map(|t| t.0).collect();
        for i in near { let mut q = self.unprop(i); on(&mut q.body); self.props.push(q); }
        for l in &mut self.lost { on(&mut l.body); }
        matches!(what, "Frost" | "Char" | "Rust" | "Eaten" | "Brittle")
    }
}

/// As in a line of text: four numbers in steps of 16, nothing if there is nothing.
pub(crate) fn stain_text(s: Stain) -> String { if [s.char, s.eaten, s.rust, s.rime].iter().all(|v| v / 16 == 0) { String::new() } else { format!("~{:x}{:x}{:x}{:x}", s.char / 16, s.eaten / 16, s.rust / 16, s.rime / 16) } }
pub(crate) fn stain_from(t: &str) -> Option<Stain> {
    let v: Vec<u8> = t.chars().map(|c| c.to_digit(16).map(|d| d as u8 * 16)).collect::<Option<_>>()?;
    let [char, eaten, rust, rime] = v[..] else { return None };
    Some(Stain { char, eaten, rust, rime })
}
