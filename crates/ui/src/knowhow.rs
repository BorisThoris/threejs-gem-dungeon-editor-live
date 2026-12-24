//! What somebody knows would work, said at the crosshair where it would: one short line over it, and nothing at all to
//! somebody who has not found it out. What would work is the world's to say (`World::codex_here`); this asks what is known.

use crate::draw::*;
use crate::figures::colour;
use crate::handbook::name;
use crate::pages::does;
use crate::satchel::heading;
use crate::sights::arc;
use gem_core::World;
use gem_core::codex::{Trait, Would};
use gem_core::learn::Learnt;
use gem_matter::Can;
use std::f32::consts::PI;

/// Seconds between two looks, how long a thing has to be looked at before a word is said, and how long the word outlasts it.
const EVERY: f32 = 0.12;
const RESTS: f32 = 0.2;
const LASTS: f32 = 0.35;

/// Whether somebody who knows this much would think of it.
pub fn thinks_of(l: &Learnt, h: &Would) -> bool {
    match *h {
        Would::Runs { through, .. } => l.knows(through, Trait::Carries), Would::Eats { by, what } => l.met.contains(&(by, what)),
        Would::Takes(s) => l.knows(s, Trait::Fire), Would::Holds(s) => l.stuffs.contains(&s), Would::Does(k, c) => l.lost.contains(&(k, c)),
    }
}
pub fn words(h: &Would) -> String {
    match *h {
        Would::Runs { through, hits, you } => format!("{} would carry the shot to {}", heading(name(through)), match (hits, you) { (0, _) => "you".into(), (1, false) => "it".into(), (1, true) => "it and you".into(), (n, false) => format!("{n} of them"), (n, true) => format!("{n} of them and you") }),
        Would::Eats { by, what } => format!("{} eats {}", heading(name(by)), name(what)),
        Would::Takes(s) => format!("{} would take the flame", heading(name(s))),
        Would::Holds(s) => format!("{} inside", heading(name(s))),
        Would::Does(_, c) => format!("It {} with this", does(c).0),
    }
}
/// The same whatever the count is, or it would start again whenever somebody takes a step.
fn same(a: &Would, b: &Would) -> bool { match (a, b) { (Would::Runs { through: a, you: p, .. }, Would::Runs { through: b, you: q, .. }) => (a, p) == (b, q), _ => a == b } }

#[derive(Default)]
pub struct Knowhow { up: Option<Would>, /// Since it was first seen, since it was last seen, and until the next look.
    t: f32, gone: f32, next: f32 }
impl Knowhow {
    pub fn watch(&mut self, w: &World, known: &Learnt, dt: f32) {
        self.t += dt;
        self.gone += dt;
        self.next -= dt;
        if self.next <= 0. {
            self.next = EVERY;
            let now = w.codex_here().into_iter().find(|h| thinks_of(known, h));
            match (now, &self.up) {
                (Some(n), Some(u)) if same(&n, u) => { self.up = Some(n); self.gone = 0.; }
                (Some(n), _) => (self.up, self.t, self.gone) = (Some(n), 0., 0.),
                (None, _) => {}
            }
        }
        if self.gone > LASTS { self.up = None; }
    }
    /// What it says now.
    pub fn up(&self) -> Option<&Would> { self.up.as_ref().filter(|_| self.t > RESTS) }
    pub fn draw(&self, pen: &mut Pen, cx: f32, cy: f32, wide: f32, ring: bool) {
        let Some(h) = self.up() else { return };
        let k = ease((self.t - RESTS) / 0.15) * (1. - smooth((self.gone - EVERY) / (LASTS - EVERY)));
        let text = words(h);
        let (s, you) = match *h { Would::Runs { through, you, .. } => (Some(through), you), Would::Eats { by, .. } => (Some(by), false), Would::Takes(s) | Would::Holds(s) => (Some(s), false), Would::Does(..) => (None, false) };
        let tw = pen.width(&text);
        let lead = if s.is_some() { 11. } else { 0. };
        let x = (cx - (tw + lead) / 2.).round();
        if tw + lead > wide { return; }
        pen.alpha = k;
        // It is read against armour as often as against the dark.
        pen.rect(r(x - 3., cy - 36., tw + lead + 7., 13.), fade(INK, 0.5 * k));
        if let Some(s) = s { let c = colour(s); let b = r(x, cy - 33., 7., 7.); pen.rect(b, INK); pen.rect(b.inset(1.), [c[0], c[1], c[2], 255]); }
        pen.line(r(x + lead, cy - 34., tw + 2., 9.), Al::Left, &text, if you { ORANGE } else { PALE }, On::World);
        pen.alpha = 1.;
        // Where on the ring a limb's mark would be.
        if let Would::Does(_, c) = h && ring {
            for mid in match c { Can::See | Can::Talk => vec![0.], Can::Walk => vec![PI], Can::Grip | Can::Strike => vec![PI / 2.], Can::Fly | Can::Claw => vec![-PI / 2., PI / 2.] } {
                for (dot, c) in [(3., fade(INK, 0.4 * k)), (1., fade(PALE, k))] { arc(pen, (cx, cy), 16., mid, PI * 0.14, dot, c); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Input, Mode, Weapon};
    use gem_matter::Stuff;

    fn says(w: &World, l: &Learnt) -> Option<String> { let mut k = Knowhow::default(); for _ in 0..30 { k.watch(w, l, 1. / 30.); } k.up().map(words) }
    fn looks(w: &mut World, pitch: f32) { w.step(&Input { aim: Some(-PI / 2.), pitch, ..Default::default() }); }
    fn scene(pour: Stuff, x: f32) -> World {
        let mut w = World::lab(5);
        w.mobs.clear();
        (w.player.x, w.player.y) = (9.5, 9.5);
        w.lab_guard(9.4, 6.5, true);
        w.mobs[0].set(Mode::Stagger);
        w.mobs[0].timer = 99.;
        w.lab_pour(pour, x, 6.5);
        w
    }

    /// The same scene says nothing to one who does not know, and the right thing to one who does.
    #[test]
    fn it_is_said_to_whoever_knows_and_to_nobody_else() {
        let nobody = Learnt { stuffs: Stuff::ALL.to_vec(), ..Default::default() };
        let mut w = scene(Stuff::Bile, 11.);
        looks(&mut w, -0.1);
        assert_eq!(says(&w, &nobody), None);
        assert_eq!(says(&w, &Learnt { met: vec![(Stuff::Bile, Stuff::Iron)], ..nobody.clone() }).as_deref(), Some("Bile eats iron"));
        assert_eq!(says(&w, &Learnt { met: vec![(Stuff::Bile, Stuff::Creeper)], ..nobody.clone() }), None);

        let mut w = scene(Stuff::Water, 9.5);
        w.equip(Weapon::Pistol);
        (w.player.charges, w.player.ether) = (0, 90.);
        looks(&mut w, -0.1);
        assert_eq!(says(&w, &nobody), None);
        assert_eq!(says(&w, &Learnt { did: vec![(Stuff::Water, Trait::Carries)], ..nobody.clone() }).as_deref(), Some("Water would carry the shot to it"));
        assert_eq!(says(&w, &Learnt { did: vec![(Stuff::Blood, Trait::Carries)], ..nobody.clone() }), None);
        // What it walks on is the last thing to say, and only of what has been seen to go lame.
        let mut w = scene(Stuff::Oil, 14.);
        let l = Learnt { lost: vec![(w.mobs[0].kind, Can::Walk)], ..nobody.clone() };
        let legs = (0..20).map(|k| { looks(&mut w, -0.2 - k as f32 * 0.02); (says(&w, &nobody), says(&w, &l)) }).collect::<Vec<_>>();
        assert!(legs.iter().all(|s| s.0.is_none()), "{legs:?}");
        assert!(legs.iter().any(|s| s.1.as_deref() == Some("It walks with this")), "{legs:?}");
    }
}
