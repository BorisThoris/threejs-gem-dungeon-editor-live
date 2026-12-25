//! Says, now and then and when there is nothing better to say, which pages of the handbook have something new on them.

use crate::pages::{Topic, list};
use gem_core::learn::Learnt;

/// Seconds things are left to gather before a word is said, and between two such words; and how many pages it names.
const GATHERS: f32 = 12.;
const RESTS: f32 = 90.;
const NAMES: usize = 3;

#[derive(Default)]
pub struct Grown { had: Option<[usize; 9]>, on: Vec<Topic>, since: f32, rest: f32 }
impl Grown {
    /// What is new is at the end of each list. Where a thing was found is on its page, but nobody needs telling.
    pub fn watch(&mut self, l: &Learnt, dt: f32) {
        self.rest = (self.rest - dt).max(0.);
        self.since += dt;
        let now = l.size();
        let had = self.had.replace(now);
        let Some(had) = had.filter(|h| *h != now && h.iter().zip(&now).all(|(a, b)| a <= b)) else { return };
        let new = l.stuffs[had[0]..].iter().map(|s| Topic::Stuff(*s)).chain(l.did[had[2]..].iter().map(|d| Topic::Stuff(d.0)))
            .chain(l.beasts[had[4]..].iter().map(|b| Topic::Beast(b.0))).chain(l.lost[had[5]..].iter().map(|b| Topic::Beast(b.0))).chain(l.ate[had[6]..].iter().map(|a| Topic::Beast(a.0))).chain(l.gods[had[8]..].iter().map(|g| Topic::God(*g)));
        for t in new {
            if self.on.is_empty() { self.since = 0.; }
            if !self.on.contains(&t) { self.on.push(t); }
        }
    }
    /// The line, if it is time for one. Asking for it uses it up.
    pub fn line(&mut self) -> Option<String> {
        if self.on.is_empty() || self.since < GATHERS || self.rest > 0. { return None; }
        self.rest = RESTS;
        let mut on: Vec<String> = self.on.iter().take(NAMES).map(|t| t.name().to_lowercase()).collect();
        if self.on.len() > NAMES { on.push(format!("{} more", self.on.len() - NAMES)); }
        self.on.clear();
        Some(format!("New in the handbook: {}.", list(&on)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::codex::{Done, Trait};
    use gem_core::map::MobKind;
    use gem_matter::Stuff;

    #[test]
    fn it_gathers_and_says_it_once() {
        let (mut g, mut l) = (Grown::default(), Learnt { stuffs: vec![Stuff::Iron], ..Default::default() });
        for _ in 0..100 { g.watch(&l, 1.); }
        assert_eq!(g.line(), None, "what was there at the start is not new");
        l.stuffs.push(Stuff::Oil);
        l.did.push((Stuff::Oil, Trait::Slick));
        g.watch(&l, 1.);
        assert_eq!(g.line(), None);
        l.beasts.push((MobKind::Rat, Done::Seen));
        for _ in 0..13 { g.watch(&l, 1.); }
        assert_eq!(g.line().as_deref(), Some("New in the handbook: lamp oil and rat."));
        l.beasts.push((MobKind::Rat, Done::Struck));
        for _ in 0..60 { g.watch(&l, 1.); assert_eq!(g.line(), None); }
        for _ in 0..40 { g.watch(&l, 1.); }
        assert_eq!(g.line().as_deref(), Some("New in the handbook: rat."));
        assert_eq!(g.line(), None);
    }
}
