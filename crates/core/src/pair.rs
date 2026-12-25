//! Nine and Four: two of the dead who stand guard together, on one floor of a run. They are Bonehands like any other and
//! nobody is added for them: of those who lie about there, two are up, by the way that most will take. What they say is no business of the
//! run (crate `gem_talk` reads it off the `World`); here is only who they are, and that they do not lie down.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::{MobKind, RoomKind, SOLID};
use crate::nav::{FAR, Field, bumps, clear};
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
        let is = |room: i32| usize::try_from(room).ok().map(|r| self.floor.rooms[r].kind);
        // Not out of a fight that is laid for somebody, and a smith stays with the forge.
        let smiths: Vec<u32> = self.floor.made.iter().filter_map(|m| self.mobs.get(m.smith?)).map(|m| m.id).collect();
        let lies = |m: &&Mob| m.kind == MobKind::Bonehand && m.mode == Mode::Sleep && !m.gone && is(m.room) != Some(RoomKind::Arena) && !smiths.contains(&m.id);
        let there: Vec<&Mob> = self.mobs.iter().filter(lies).collect();
        let off = self.pair_off_way(&there.iter().map(|m| (m.x, m.y)).collect::<Vec<_>>());
        let mut pairs = vec![];
        for (k, a) in there.iter().enumerate() { for (l, b) in there.iter().enumerate().skip(k + 1) {
            if a.room == b.room && is(a.room) == Some(RoomKind::Normal) && off[k].smaller(off[l]) <= OFF_WAY && (a.x - b.x).hypotenuse(a.y - b.y) < APART && clear(&self.floor, a.x, a.y, b.x, b.y, false) { pairs.push([a.id, b.id]); }
        } }
        // Where no two lie together by the way, whoever lies nearest to it has company of the next; and if that is far from it,
        // they lie in one of the rooms that are not.
        let two = if pairs.is_empty() {
            let mut by: Vec<usize> = (0..there.len()).collect();
            by.sort_by_key(|k| (off[*k], there[*k].id));
            let [a, b, ..] = by[..] else { return };
            let (far, two, mut at) = (off[a] > OFF_WAY || is(there[a].room) != Some(RoomKind::Normal), [there[a].id, there[b].id], (there[a].x, there[a].y));
            if far {
                let mids: Vec<(f32, f32)> = self.floor.rooms.iter().filter(|r| r.kind == RoomKind::Normal).map(|r| self.free_near(r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.)).collect();
                let off = self.pair_off_way(&mids);
                let fit: Vec<_> = mids.into_iter().zip(off).filter(|(p, _)| (p.0 - self.floor.start.0).hypotenuse(p.1 - self.floor.start.1) > FROM_START && self.pair_beside(*p).is_some()).collect();
                let least = fit.iter().map(|m| m.1).min().unwrap_or(FAR).larger(OFF_WAY);
                let near: Vec<(f32, f32)> = fit.into_iter().filter(|m| m.1 <= least).map(|m| m.0).collect();
                if !near.is_empty() { at = *dice.pick(&near); self.pair_lies(two[0], at); }
            }
            let Some(by) = self.pair_beside(at) else { return };
            self.pair_lies(two[1], by);
            two
        } else { *dice.pick(&pairs) };
        let at = two.map(|id| self.mobs.iter().find(|m| m.id == id).map_or((0., 0.), |m| (m.x, m.y)));
        for (k, id) in two.iter().enumerate() {
            let Some(m) = self.mobs.iter_mut().find(|m| m.id == *id) else { continue };
            let to = at[1 - k];
            m.set(Mode::Idle);
            m.face = (to.1 - m.y).arctangent2(to.0 - m.x);
        }
        self.pair = Some(two);
    }

    /// How many tiles each of those places lies off the shortest way from where one comes in to the way down.
    fn pair_off_way(&self, of: &[(f32, f32)]) -> Vec<u16> {
        let f = &self.floor;
        let shut: Vec<bool> = f.flags.iter().zip(&f.door_at).map(|(g, d)| g & SOLID != 0 && *d < 0).collect();
        let (mut from, mut to) = (Field::new(f), Field::new(f));
        from.flood(f.start.0, f.start.1, &shut, FAR - 1);
        to.flood(f.exit.0, f.exit.1, &shut, FAR - 1);
        let all = from.at(f.exit.0, f.exit.1);
        of.iter().map(|p| match (from.at(p.0, p.1), to.at(p.0, p.1)) { (FAR, _) => FAR, (a, b) if b == FAR || all == FAR => a, (a, b) => (a + b).saturating_sub(all) / 2 }).collect()
    }
    /// Somewhere to stand and talk to one who stands there, in the same room.
    fn pair_beside(&self, a: (f32, f32)) -> Option<(f32, f32)> {
        let free = vec![false; self.floor.tiles.len()];
        let stands = |p: &(f32, f32)| self.floor.things.iter().any(|t| !t.gone && (t.x - p.0).abs().larger((t.y - p.1).abs()) < 0.8);
        let room = self.floor.room_of(a.0, a.1);
        let good = |p: &(f32, f32)| self.floor.room_of(p.0, p.1) == room && !bumps(&self.floor, p.0, p.1, 0.35, &free) && !stands(p) && clear(&self.floor, a.0, a.1, p.0, p.1, true)
            && (self.floor.ground_at(p.0, p.1) - self.floor.ground_at(a.0, a.1)).abs() < 0.2 && !self.mobs.iter().any(|m| (m.x - p.0).hypotenuse(m.y - p.1) < 0.8);
        [1.6, 2.2, 1.2, 3.].into_iter().flat_map(|r| (0..8).map(move |k| (k as f32 * std::f32::consts::FRAC_PI_4).sine_cosine()).map(move |(s, c)| (c * r, s * r))).map(|(x, y)| (a.0 + x, a.1 + y)).find(good)
    }
    fn pair_lies(&mut self, id: u32, (x, y): (f32, f32)) {
        let (z, room) = (self.floor.ground_at(x, y), self.floor.room_of(x, y));
        let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) else { return };
        (m.x, m.y, m.px, m.py, m.tx, m.ty) = (x, y, x, y, x, y);
        (m.z, m.pz, m.stood, m.room) = (z, z, (x, y), room);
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
    use crate::Delver;

    /// The first floor of so many runs on which they are, if there is one.
    fn floor(seed: u32) -> Option<World> {
        let mut w = World::new(seed, Delver::default());
        for d in 1..=3 { if d > 1 { w.enter(d); } if w.pair.is_some() { return Some(w); } }
        None
    }

    #[test]
    fn two_of_those_who_are_there_anyway() {
        let (mut had, mut by_the_way) = (0, 0);
        for seed in gem_asked::seeds(30) {
            let Some(w) = floor(seed) else { continue };
            had += 1;
            let two: Vec<&Mob> = w.mobs.iter().filter(|m| w.paired(m)).collect();
            assert_eq!(two.len(), 2, "seed {seed}");
            assert!(two.iter().all(|m| m.kind == MobKind::Bonehand && m.mode == Mode::Idle && m.room == two[0].room), "seed {seed}");
            assert!((two[0].x - two[1].x).hypotenuse(two[0].y - two[1].y) < APART);
            by_the_way += (w.pair_off_way(&two.iter().map(|m| (m.x, m.y)).collect::<Vec<_>>()).iter().min() <= Some(&OFF_WAY)) as u32;
            let (x, y) = w.floor.start;
            assert!(two.iter().all(|m| (m.x - x).hypotenuse(m.y - y) > 4.), "seed {seed}: at the very door");
        }
        if gem_asked::all("how many there are of all the seeds") { assert!(had >= 28 && by_the_way >= 25, "in {had} of 30 runs, by the way in {by_the_way}"); }
    }

    #[test]
    fn they_stand_until_somebody_comes_into_view() {
        let mut w = (0..30).find_map(floor).unwrap();
        w.player.safe_until = 1e9;
        for _ in 0..60 * 20 { w.step(&Input::default()); }
        assert!(w.mobs.iter().filter(|m| w.paired(m)).all(|m| m.mode == Mode::Idle), "nobody came");
        let (x, y, face) = w.mobs.iter().find(|m| w.paired(m)).map(|m| (m.x, m.y, m.face)).unwrap();
        (w.player.x, w.player.y) = (x + face.cosine() * 1.2, y + face.sine() * 1.2);
        for _ in 0..60 { w.step(&Input::default()); }
        assert!(w.mobs.iter().any(|m| w.paired(m) && m.mode != Mode::Idle));
    }
}
