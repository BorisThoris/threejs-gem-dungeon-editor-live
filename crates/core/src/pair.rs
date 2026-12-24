//! Nine and Four: two of the dead who stand guard together, on one floor of a run. They are Bonehands like any other and
//! nobody is added for them: of those who lie about there, two that see each other are up. What they say is no business of the
//! run (crate `gem_talk` reads it off the `World`); here is only who they are, and that they do not lie down.

use crate::map::{MobKind, RoomKind};
use crate::nav::clear;
use crate::rng::Rng;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::pair::*;

impl World {
    /// Whether it is one of the two.
    pub fn paired(&self, m: &Mob) -> bool { self.pair.is_some_and(|p| p.contains(&m.id)) }

    /// Once everybody lies where they are to lie: gets two of them up, if this is the floor for it and there are two.
    pub(crate) fn pair_lays(&mut self) {
        self.pair = None;
        let mut dice = Rng::named(self.seed, &format!("pair:{}", self.cycle));
        if *dice.pick(&FLOORS) != self.depth { return; }
        let lies = |m: &&Mob| m.kind == MobKind::Bonehand && m.mode == Mode::Sleep && !m.gone && usize::try_from(m.room).is_ok_and(|r| self.floor.rooms[r].kind == RoomKind::Normal);
        let there: Vec<&Mob> = self.mobs.iter().filter(lies).collect();
        let mut pairs = vec![];
        for (k, a) in there.iter().enumerate() { for b in &there[k + 1..] {
            if a.room == b.room && (a.x - b.x).hypot(a.y - b.y) < APART && clear(&self.floor, a.x, a.y, b.x, b.y, false) { pairs.push([a.id, b.id]); }
        } }
        if pairs.is_empty() { return; }
        let two = *dice.pick(&pairs);
        let at = two.map(|id| self.mobs.iter().find(|m| m.id == id).map_or((0., 0.), |m| (m.x, m.y)));
        for (k, id) in two.iter().enumerate() {
            let Some(m) = self.mobs.iter_mut().find(|m| m.id == *id) else { continue };
            let to = at[1 - k];
            m.set(Mode::Idle);
            m.face = (to.1 - m.y).atan2(to.0 - m.x);
        }
        self.pair = Some(two);
    }

    /// One of them, up and after nobody: it looks where it looks, and goes for whoever comes into that.
    pub(crate) fn pair_watches(&mut self, m: &mut Mob, d: f32, dir: f32) {
        if d < WATCHES && (d < 1.6 || angle_gap(dir, m.face) < 1.3) && self.sees_player(m, true) { self.pair_wakes(m); }
    }
    pub(crate) fn pair_wakes(&mut self, m: &mut Mob) { m.set(Mode::Chase); m.timer = 6.; self.emit(Ev::BoneRise, m.x, m.y, 0.); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Delver;

    /// The first floor of so many runs on which they are, if there is one.
    fn floor(seed: u32) -> Option<World> {
        let mut w = World::new(seed, Delver::default());
        for d in 1..=3 { if d > 1 { w.enter(d); } if w.pair.is_some() { return Some(w); } }
        None
    }

    #[test]
    fn two_of_those_who_are_there_anyway() {
        let mut had = 0;
        for seed in 0..30 {
            let Some(w) = floor(seed) else { continue };
            had += 1;
            let two: Vec<&Mob> = w.mobs.iter().filter(|m| w.paired(m)).collect();
            assert_eq!(two.len(), 2, "seed {seed}");
            assert!(two.iter().all(|m| m.kind == MobKind::Bonehand && m.mode == Mode::Idle && m.room == two[0].room), "seed {seed}");
            assert!((two[0].x - two[1].x).hypot(two[0].y - two[1].y) < APART);
            let (x, y) = w.floor.start;
            assert!(two.iter().all(|m| (m.x - x).hypot(m.y - y) > 4.), "seed {seed}: at the very door");
        }
        // Most players should meet them, and not everybody.
        assert!((18..30).contains(&had), "in {had} of 30 runs");
    }

    #[test]
    fn they_stand_until_somebody_comes_into_view() {
        let mut w = (0..30).find_map(floor).unwrap();
        w.player.safe_until = 1e9;
        for _ in 0..60 * 20 { w.step(&Input::default()); }
        assert!(w.mobs.iter().filter(|m| w.paired(m)).all(|m| m.mode == Mode::Idle), "nobody came");
        let (x, y, face) = w.mobs.iter().find(|m| w.paired(m)).map(|m| (m.x, m.y, m.face)).unwrap();
        (w.player.x, w.player.y) = (x + face.cos() * 1.2, y + face.sin() * 1.2);
        for _ in 0..60 { w.step(&Input::default()); }
        assert!(w.mobs.iter().any(|m| w.paired(m) && m.mode != Mode::Idle));
    }
}
