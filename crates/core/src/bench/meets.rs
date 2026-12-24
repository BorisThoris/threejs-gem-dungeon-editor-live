//! What two stuffs do where they meet, changed for the lab alone. The rules know twelve things that may happen; which stuffs
//! they happen to is the bank's.

use super::{Done, Leaf, meets, turn};
use crate::state::World;
use crate::tries::Aim;
use gem_matter::trial;
use gem_matter::{Meet, Stuff};

/// The first of them, told from its side.
const HOW: [&str; 16] = ["nothing", "puts it out", "burns", "sets into", "eats it", "cracks", "melts", "lives on it", "floats on it", "fouls it",
    "sickens it", "closes it", "undoes it", "makes it tough", "smothers it", "slakes to"];
fn how(i: usize, into: Stuff) -> Option<Meet> { [None, Some(Meet::Quench), Some(Meet::Light), Some(Meet::Set(into)), Some(Meet::Eat), Some(Meet::Temper), Some(Meet::Melt), Some(Meet::Feed), Some(Meet::Float), Some(Meet::Foul),
    Some(Meet::Sicken), Some(Meet::Mend), Some(Meet::Cure), Some(Meet::Toughen), Some(Meet::Smother), Some(Meet::Slake(into))][i] }

pub(super) struct Meets { a: usize, b: usize, into: usize }
impl Default for Meets { fn default() -> Meets { Meets { a: Stuff::Water as usize, b: Stuff::Iron as usize, into: Stuff::Stone as usize } } }
impl Meets {
    fn pair(&self) -> (Stuff, Stuff) { (Stuff::ALL[self.a], Stuff::ALL[self.b]) }
    /// What they do now, and whether that is told from the side of the first.
    fn now(&self, w: &World) -> Option<(Meet, bool)> { let _it = trial::read(w.sim.trial); let (a, b) = self.pair(); gem_matter::bank::meet(a, b) }
}
impl Leaf for Meets {
    fn rows(&self, w: &World) -> Vec<(&'static str, String)> {
        let (a, b) = self.pair();
        let now = self.now(w);
        let mut v = vec![("where", a.row().name.to_string()), ("meets", b.row().name.into())];
        match now {
            Some((_, false)) => v.push(("it", "is told the other way".into())),
            m => { let i = (0..HOW.len()).find(|i| match (how(*i, Stuff::Stone), m) { (None, None) => true, (Some(Meet::Set(_)), Some((Meet::Set(_), _))) | (Some(Meet::Slake(_)), Some((Meet::Slake(_), _))) => true, (x, Some((y, _))) => x == Some(y), _ => false }).unwrap_or(0); v.push(("it", HOW[i].into())); if let Some((Meet::Set(s) | Meet::Slake(s), _)) = m { v.push(("into", s.row().name.into())); } }
        }
        v
    }
    /// Everything the first of them does.
    fn text(&self, w: &World) -> Vec<String> { let _it = trial::read(w.sim.trial); meets(self.pair().0) }
    fn does(&self) -> &'static str { "print it" }
    fn turn(&mut self, w: &mut World, row: usize, by: i32) {
        let n = Stuff::ALL.len();
        match row {
            0 => turn(&mut self.a, by, n),
            1 => turn(&mut self.b, by, n),
            _ => {
                let (a, b) = self.pair();
                let now = self.now(w).map(|m| m.0);
                let into = if let Some(Meet::Set(s) | Meet::Slake(s)) = now { s } else { Stuff::ALL[self.into] };
                // On to the next that the rules know what to do with.
                let mut all: Vec<Option<Meet>> = if row == 2 { (0..HOW.len()).map(|i| how(i, into)).collect() } else { Stuff::ALL.into_iter().map(|s| Some(if matches!(now, Some(Meet::Slake(_))) { Meet::Slake(s) } else { Meet::Set(s) })).collect() };
                all.retain(|h| trial::meeting(w.sim.trial, a, b, *h).is_some());
                let (at, len) = (all.iter().position(|h| *h == now).unwrap_or(0) as i32, all.len() as i32);
                if len == 0 { return; }
                let new = all[(at + by).rem_euclid(len) as usize];
                if let Some(Meet::Set(s) | Meet::Slake(s)) = new { self.into = s as usize; }
                if let Some(rows) = trial::meeting(w.sim.trial, a, b, new) { w.sim.trial = Some(rows); }
            }
        }
    }
    fn act(&mut self, w: &mut World, _aim: &Aim) -> Done {
        let (a, b) = self.pair();
        match self.now(w) { None => Done::Say("They do nothing: there is no row to print".into()), Some((m, true)) => Done::Print(trial::row_of(a, b, m)), Some((m, false)) => Done::Print(trial::row_of(b, a, m)) }
    }
}
