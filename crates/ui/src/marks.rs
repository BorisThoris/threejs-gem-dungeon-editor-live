//! What a blow met, told at the crosshair by shape before colour: ticks for flesh (`sights`), a stop of four flat bars for
//! armour (askew if a point slid off it, broken through in the middle if the weight of it was felt underneath, and then with
//! the ticks as well), and a ring with a piece out of it when a limb gives way. Which limb matters is what the anatomy hangs on it.

use crate::draw::*;
use crate::lessons::{Hints, Lesson};
use crate::sights::arc;
use gem_core::{Ev, Event, Mode, World};
use gem_matter::{Can, anatomy};
use std::f32::consts::PI;

/// Below this much of it a limb hangs loose, and below this it might as well be gone.
const LOOSE: f32 = 0.66;
const GONE: f32 = 0.25;
/// How long each mark stands, in seconds.
const STOP: f32 = 0.24;
const LIMB: f32 = 0.5;
const NEAR: f32 = 10.;

/// By `Can`: 0 as it should be, 1 loose, 2 gone.
type State = [u8; Can::ALL.len()];
/// How armour answered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stop { Dead, Askew, Through }
pub struct Marks { stop: f32, how: Stop, limb: f32, gone: bool, seen: Vec<(u32, State)> }
impl Default for Marks { fn default() -> Marks { Marks { stop: 9., how: Stop::Dead, limb: 9., gone: false, seen: vec![] } } }

impl Marks {
    pub fn events(&mut self, w: &World, events: &[Event]) {
        // Half stopped is half a blow: that still ticks.
        for e in events { if e.kind == Ev::Clang && e.mob.is_some() && e.n > 0.4 && (e.x - w.player.x).hypot(e.y - w.player.y) < NEAR { (self.stop, self.how) = (0., Stop::Dead); } }
        // Said after the `Clang` of the same blow, and makes it another thing.
        for e in events {
            let how = match e.kind { Ev::Skids => Stop::Askew, Ev::Crunch => Stop::Through, _ => continue };
            if e.mob.is_some() && (e.x - w.player.x).hypot(e.y - w.player.y) < NEAR { (self.stop, self.how) = (0., how); }
        }
    }
    /// Looks at everybody for something they could do a moment ago. Whoever was lame when first seen is no news, and what
    /// goes far off is not shown, then or later.
    pub fn watch(&mut self, w: &World, hints: &mut Hints, dt: f32) {
        self.stop += dt;
        self.limb += dt;
        self.seen.retain(|s| w.mobs.iter().any(|m| m.id == s.0 && !m.gone));
        for m in w.mobs.iter().filter(|m| !m.gone && m.mode != Mode::Dead) {
            let mut now = State::default();
            if !m.whole() { for o in anatomy(m.figure()).organs { let k = m.can(o.can); now[o.can as usize] = (k < LOOSE) as u8 + (k < GONE) as u8; } }
            let Some(s) = self.seen.iter_mut().find(|s| s.0 == m.id) else { self.seen.push((m.id, now)); continue };
            let was = std::mem::replace(&mut s.1, now);
            if (m.x - w.player.x).hypot(m.y - w.player.y) >= NEAR { continue; }
            for c in Can::ALL {
                let (a, b) = (was[c as usize], now[c as usize]);
                if b <= a { continue; }
                (self.limb, self.gone) = (0., b == 2);
                match c { Can::Walk => hints.raise(Lesson::Legs), Can::See if m.blind() => hints.raise(Lesson::Eyes), _ => {} }
            }
        }
    }
    /// The bars stand where the ticks would, and in their place unless something got through.
    pub fn stopped(&self) -> bool { self.stop < STOP && self.how != Stop::Through }
    /// The ring is in use.
    pub fn busy(&self) -> bool { self.limb < LIMB }
    pub fn draw(&self, pen: &mut Pen, cx: f32, cy: f32) {
        if self.stop < STOP {
            let k = 1.4 * (1. - self.stop / STOP);
            // Slid along, each its own way round; or in two, with the middle gone.
            let slid = if self.how == Stop::Askew { 5. } else { 0. };
            let bars = [r(cx - 4. + slid, cy - 12., 8., 2.), r(cx - 4. - slid, cy + 10., 8., 2.), r(cx - 12., cy - 4. - slid, 2., 8.), r(cx + 10., cy - 4. + slid, 2., 8.)];
            let halves = bars.map(|b| if b.w > b.h { [r(b.x - 1., b.y, 3., 2.), r(b.x + 6., b.y, 3., 2.)] } else { [r(b.x, b.y - 1., 2., 3.), r(b.x, b.y + 6., 2., 3.)] });
            let marks = if self.how == Stop::Through { halves.as_flattened() } else { &bars[..] };
            for &b in marks { pen.rect(b.inset(-1.), fade(INK, 0.6 * k.min(1.))); pen.rect(b, fade(BLUE, k)); }
        }
        if self.limb < LIMB {
            let k = 1.6 * (1. - self.limb / LIMB);
            // The quarter at the foot of the ring stands off it, or is on its way down.
            let off = if self.gone { 3. + (self.limb / LIMB * 9.).round() } else { 2. };
            for (dot, c) in [(3., fade(INK, 0.45 * k.min(1.))), (1., fade(PALE, k))] {
                arc(pen, (cx, cy), 16., 0., PI * 0.72, dot, c);
                arc(pen, (cx, cy + off), 16., PI, PI * 0.2, dot, c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::Zone;

    /// Whoever it is and whatever hangs on it: losing the zones marks once, and names what the lesson is for.
    #[test]
    fn a_limb_that_goes_is_marked_once() {
        let mut w = World::lab(5);
        (w.player.x, w.player.y) = (9.5, 7.);
        w.mobs[0].set(Mode::Stagger);
        let (mut m, mut h) = (Marks::default(), Hints::default());
        m.watch(&w, &mut h, 0.);
        assert!(m.limb > 1. && h.waiting().is_empty(), "it is whole");
        w.mobs[0].strip(&[Zone::LegL]);
        m.watch(&w, &mut h, 0.);
        assert!(m.limb == 0. && !m.gone, "it hangs on one leg");
        assert_eq!(h.waiting(), [Lesson::Legs]);
        m.watch(&w, &mut h, 1.);
        assert_eq!(m.limb, 1., "and that was that");
        w.mobs[0].strip(&[Zone::LegR]);
        m.watch(&w, &mut h, 0.);
        assert!(m.limb == 0. && m.gone);
        w.mobs[0].strip(&[Zone::Head]);
        m.watch(&w, &mut h, 1.);
        assert_eq!(h.waiting(), [Lesson::Legs, Lesson::Eyes]);
        // To somebody who comes in now, that is how it always was.
        let (mut m, mut h) = (Marks::default(), Hints::default());
        m.watch(&w, &mut h, 0.);
        assert!(m.limb > 1. && h.waiting().is_empty());
    }
}
