//! What is in the player's lantern. Whatever runs and burns can be scooped up off the floor into it, and it then burns as that stuff
//! burns: how far, how long, how dirty and of what colour is in `gem_matter::light`. How much there is of it is `Player::oil`.

use gem_matter::same::Alike;
use crate::sim::Target;
use crate::state::*;
use crate::tuning::gear::OIL_POURS;
use crate::tuning::lantern::*;
use crate::tuning::OIL_MAX;
use gem_matter::Stuff;
use gem_matter::light::{Wick, wick};

impl World {
    /// What is in it, and how full it is, 0 to 1. None when it is empty. Whether it is raised makes no difference.
    pub fn lamp_holds(&self) -> Option<(Stuff, f32)> { let p = &self.player; (p.oil > 0.).then_some((p.gear.fuel, p.oil / OIL_MAX)) }
    /// How it burns.
    pub fn lamp_wick(&self) -> Wick { wick(self.player.gear.fuel).or(wick(Stuff::Oil)).expect("oil burns") }
    /// The smoke it gives, while it is up.
    pub(crate) fn lamp_soots(&self) -> f32 { let p = &self.player; if p.lamp_up && p.oil > 0. { self.lamp_wick().soots * p.raise } else { 0. } }

    /// So much of a stuff goes in on top of what is there. What is mixed burns as what there is most of.
    pub(crate) fn lamp_takes(&mut self, s: Stuff, much: f32) {
        let p = &mut self.player;
        if much > p.oil { p.gear.fuel = s; }
        p.oil = (p.oil + much).smaller(OIL_MAX);
    }

    /// The tiles an arm reaches from where the player stands, their own first.
    fn about_feet(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (x, y) = (self.player.x.floor() as i32, self.player.y.floor() as i32);
        [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)].into_iter().map(move |(a, b)| (x + a, y + b))
    }
    /// What they stand in that would burn in it, how much could be scooped up, and whether what is in it has to go for that.
    fn scoops(&self) -> Option<(Stuff, f32, bool)> {
        let p = &self.player;
        let (s, _) = self.pools.at(p.x, p.y).filter(|(s, _)| wick(*s).is_some())?;
        if self.burns(p.x, p.y) { return None; }
        let other = p.oil > 0. && p.gear.fuel != s;
        let room = if other { OIL_MAX } else { OIL_MAX - p.oil };
        let much = (self.about_feet().map(|(x, y)| self.pools.on(x, y, |o| o == s)).sum::<f32>() / OIL_POURS).smaller(room);
        (much >= WORTH_STOOPING).then_some((s, much, other))
    }
    pub(crate) fn offers_scoop(&self) -> Option<(Target, Prompt)> {
        let (s, _, other) = self.scoops()?;
        let name = s.row().name;
        let text = if other { format!("Tip out the {} and fill the lantern with {name}", self.player.gear.fuel.row().name) } else { format!("Fill the lantern with {name}") };
        Some((Target::Scoop, Prompt { text, x: self.player.x, y: self.player.y, ok: true }))
    }
    pub(crate) fn scoop(&mut self) {
        let Some((s, much, other)) = self.scoops() else { return };
        let (x, y) = (self.player.x, self.player.y);
        let mut left = much * OIL_POURS;
        for (tx, ty) in self.about_feet() { if left > 0. { left -= self.pools.drain(tx, ty, left, |o| o == s); } }
        // Only now, or it would be scooped up with the rest.
        if other {
            let (had, was, at) = (std::mem::take(&mut self.player.oil), self.player.gear.fuel, self.close_by());
            self.pour(was, at.0, at.1, had * OIL_POURS);
        }
        self.lamp_takes(s, much - left.larger(0.) / OIL_POURS);
        self.events.push(Event { kind: Ev::Pour, x, y, h: 0.4, n: s as usize as f32, ..Default::default() });
        let w = self.lamp_wick();
        self.say(if w.soots > 0.05 { format!("The lantern is full of {}. It will burn low, and smoke.", s.row().name) } else if s != Stuff::Oil { format!("There is {} in the lantern now. It burns with a colour no lamp should have.", s.row().name) } else { "Lamp oil, off the floor. It burns as well as any.".into() });
    }
}
