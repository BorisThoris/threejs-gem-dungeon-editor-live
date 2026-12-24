//! Every try answers. When the player's own hand brings two stuffs together and nothing comes of it, that is said as well: a
//! short dull ring of the one and then of the other, a line, and a sentence in the handbook. If the bank has something for the
//! two and this was only too cold or too little, it is a wisp or a drop, and the line says what was wanting. What two stuffs
//! do is asked of the bank; whoever knows that nothing happened calls `tries`.

use crate::craft::capital;
use crate::state::*;
use crate::tuning::answers::*;
use gem_matter::{Stuff, bank::{ALIGHT, name, sears}, meet, temper::quenched};

/// What was wanting, if there is something the two could have done.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lacks { /// Warmth. How much of it there was, 0 to 1.
    Heat(f32), /// There was not enough of the second.
    Much }

/// What has been answered on this run.
#[derive(Clone, Debug, Default)]
pub struct Answers { /// Pairs that leave each other alone, as `pair` puts them.
    pub still: Vec<(Stuff, Stuff)>, /// And those that nearly did something.
    nearly: Vec<(Stuff, Stuff)>, /// Not again before this; and what the player has let out runs until that.
    next: f32, pub(crate) runs_until: f32 }
crate::pack::pack!(Answers { still, nearly, next, runs_until });

/// The two in the bank's order, whichever came to the other.
pub fn pair(a: Stuff, b: Stuff) -> (Stuff, Stuff) { if a as usize <= b as usize { (a, b) } else { (b, a) } }
/// Whether nothing ever comes of these two. What is as good as fire does something to all that burns or takes warmth.
pub fn alone(a: Stuff, b: Stuff) -> bool {
    let warms = |hot: Stuff, o: Stuff| sears(hot) && (o.row().tinder > 0. || o.row().warmth.takes > 0.);
    a != b && meet(a, b).is_none() && !bath(a, b) && !warms(a, b) && !warms(b, a) && !crate::wet::kin(a, b)
}
/// One of them, hot, would be tempered in the other.
fn bath(a: Stuff, b: Stuff) -> bool { let t = |a, b| quenched(a, ALIGHT, b).is_some(); t(a, b) || t(b, a) }
impl World {
    /// The player has brought `a` to `b`, there, and nothing came of it.
    pub(crate) fn tries(&mut self, a: Stuff, b: Stuff, lacks: Lacks, x: f32, y: f32) {
        if a == b || !self.beside(x, y) { return; }
        let (nothing, two) = (alone(a, b), pair(a, b));
        if !nothing && meet(a, b).is_none() && !bath(a, b) { return; }
        let had = &self.sim.answers;
        let new = !if nothing { &had.still } else { &had.nearly }.contains(&two);
        // The line comes once; the ring each time, or the same try would have two answers.
        if !new && self.time < had.next { return; }
        self.sim.answers.next = self.time + AGAIN;
        if nothing {
            self.events.push(Event { kind: Ev::Idle, x, y, h: 0.3, n: a as usize as f32, cells: b as u64, mob: None });
            if new { self.sim.answers.still.push(two); self.say(format!("{} and {} leave each other alone.", capital(name(a)), name(b))); }
            return;
        }
        self.events.push(Event { kind: Ev::Nearly, x, y, h: 0.1, n: match lacks { Lacks::Heat(k) => k.clamp(0., 1.), Lacks::Much => 2. }, cells: b as u64, mob: None });
        if let Lacks::Heat(k) = lacks && b == Stuff::Water { self.gas_steam(x, y, crate::tuning::flakes::WISP * k.clamp(0., 1.)); }
        if !new { return; }
        self.sim.answers.nearly.push(two);
        match lacks {
            Lacks::Heat(k) if k > 0. => self.say(format!("The {} is hardly warm. A wisp comes off the {}, and that is all.", name(a), name(b))),
            Lacks::Heat(_) if bath(a, b) => self.say(format!("The {} is cold, and the {} only runs off it.", name(a), name(b))),
            Lacks::Heat(_) => self.say(format!("It is too cold here for {} and {} to do anything.", name(a), name(b))),
            Lacks::Much => self.say(format!("There is too little {} there for anything to come of it.", name(b))),
        }
    }
    /// There is hardly enough of it there to wet a blade.
    pub(crate) fn wets_little(&mut self, s: Stuff, x: f32, y: f32) {
        self.events.push(Event { kind: Ev::Nearly, x, y, h: 0.1, n: 2., cells: s as u64, mob: None });
        let two = (s, s);
        if self.sim.answers.nearly.contains(&two) { return; }
        self.sim.answers.nearly.push(two);
        self.say(format!("There is too little {} there to wet a blade.", name(s)));
    }
    /// The player has holed something, and what is in it runs out now by their doing.
    pub(crate) fn lets_out(&mut self) { self.sim.answers.runs_until = self.time + RUNS; }
    /// Two of what lies on the floor touch, and neither goes on the other or into it.
    pub(crate) fn lies_beside(&mut self, s: Stuff, o: Stuff, x: f32, y: f32) { if self.time < self.sim.answers.runs_until && alone(s, o) && !self.sim.answers.still.contains(&pair(s, o)) { self.tries(s, o, Lacks::Much, x, y); } }
}
