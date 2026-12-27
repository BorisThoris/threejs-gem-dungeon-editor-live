//! The wall before a way that is hidden: thin stones laid dry, one before the other's joint, that never had any mortar. The dust of years
//! fills the joints, and then it is a wall like any other. Whoever has found it has swept them out, and so has the draught for whoever
//! holds his lamp so low that nothing outshines what comes through: ether, a few grains at a time, and dust.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::bond::{TILE, dice};
use crate::flakes::{Flakes, How, colour};
use crate::map::{Door, DoorKind, Floor};
use crate::state::World;
use crate::tuning::cracks::*;
use gem_matter::{GRAIN, Stuff};

/// One stone, in grains of the world: from where to where along the wall and up it, and how far it sits back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thin { pub along: (i32, i32), pub high: (i32, i32), pub back: i32 }

/// The stones between two points along a wall and two heights. `own` is the number of whoever laid them: a wall is the same on every day.
pub fn stones(own: u32, along: (i32, i32), high: (i32, i32)) -> Vec<Thin> {
    let mut out = vec![];
    let (mut low, mut n) = (high.0, 0);
    while low < high.1 {
        let tall = COURSE.0 + dice(own, n * 64, COURSE.1 - COURSE.0 + 1);
        // What is too little for a course of its own goes to the last.
        let top = if high.1 - low - tall < COURSE.0 { high.1 } else { low + tall };
        let (mut at, mut k) = (along.0, 0);
        while at < along.1 {
            let long = if k == 0 && n % 2 == 1 { LONG.0 / 2 + 1 } else { LONG.0 + dice(own, n * 64 + k * 2 + 1, LONG.1 - LONG.0 + 1) };
            let to = if along.1 - at - long < LONG.0 / 2 { along.1 } else { at + long };
            out.push(Thin { along: (at, to), high: (low, top), back: dice(own, n * 64 + k * 2 + 2, BACK + 1) });
            (at, k) = (to, k + 1);
        }
        (low, n) = (top, n + 1);
    }
    out
}
impl Floor {
    /// The stones of such a door on the side of it that looks along `out`, over the ground there and up to the roof.
    pub fn thin_stones(&self, door: usize, out: (i32, i32)) -> Vec<Thin> {
        let d = &self.doors[door];
        let k = (out.0 != 0) as usize;
        let (mut along, mut high) = ((i32::MAX, i32::MIN), (i32::MAX, i32::MIN));
        for (x, y) in d.tiles() {
            let at = [x, y][k] * TILE;
            let i = ((y + out.1) * self.w + x + out.0) as usize;
            let grains = |h: f32| (h / GRAIN).round() as i32;
            along = (along.0.smaller(at), along.1.larger(at + TILE));
            high = (high.0.smaller(grains(self.ground[i])), high.1.larger(grains(self.ceil[i])));
        }
        stones(door as u32 * 31 + (out.0 + 2 * out.1 + 2) as u32, along, high)
    }
}
impl World {
    /// Whether the joints of a hidden way are open to be seen.
    pub fn crack_shows(&self, d: &Door) -> bool { d.kind == DoorKind::Crack && d.open == 0. && (d.seen || self.sees_cracks()) && !self.door_overgrown(d) }
    /// What comes through the joints while the lamp is low, on the side he is on.
    pub(crate) fn cracks_step(&mut self) {
        if !self.anybody(|p| self.band_of(p) >= 4) { return; }
        for i in 0..self.floor.doors.len() {
            let d = &self.floor.doors[i];
            let turn = self.sim.beat.wrapping_add(i as u32 * 37);
            if !turn.is_multiple_of(EVERY) || d.kind != DoorKind::Crack || d.open > 0. || self.door_overgrown(d) { continue; }
            let (x, y) = d.center();
            // Emit once from a joint, even if several lamps are lowered beside it.
            let Some((dx, dy)) = self.everybody().filter(|(_, p)| self.band_of(p) >= 4)
                .map(|(_, p)| (p.x - x, p.y - y)).find(|(dx, dy)| dx.hypotenuse(*dy) <= SEEPS_TO) else { continue };
            let side = if (if d.across { dx } else { dy }) < 0. { -1 } else { 1 };
            let out = if d.across { (side, 0) } else { (0, side) };
            let all = self.floor.thin_stones(i, out);
            // Out of the upper corner of one stone or another, no higher than he can reach.
            let ground = self.floor.ground_at(x + out.0 as f32, y + out.1 as f32);
            let near: Vec<&Thin> = all.iter().filter(|s| { let h = s.high.1 as f32 * GRAIN - ground; (0.5..2.).contains(&h) }).collect();
            if near.is_empty() { continue; }
            let s = near[dice(turn / EVERY, i as i32, near.len() as i32) as usize];
            let (along, h) = (s.along.0 as f32 * GRAIN, s.high.1 as f32 * GRAIN - ground);
            let at = if d.across { (x + side as f32 * 0.54, along.larger(y - 0.9), h) } else { (along.larger(x - 0.9), y + side as f32 * 0.54, h) };
            let way = Some((out.1 as f32).arctangent2(out.0 as f32));
            self.off(Flakes { of: Stuff::Ether, rgb: colour(Stuff::Ether), lost: SEEPS, speed: 0.5, up: 0.2, how: How::Broken }, at, way);
            self.off(Flakes { of: Stuff::Stone, rgb: colour(Stuff::Stone), lost: DUST, speed: 0.3, up: 0., how: How::Raised }, at, way);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_lamp_can_find_the_joint_and_two_lamps_do_not_double_the_dust() {
        let (mut w, i) = (0..64).find_map(|seed| {
            let w = World::lab_on(Floor::generate(seed, 2, Default::default()));
            let i = w.floor.doors.iter().position(|d| d.kind == DoorKind::Crack && d.open == 0. && !w.door_overgrown(d))?;
            Some((w, i))
        }).expect("a dry-laid wall");
        assert_eq!(w.joins(crate::Delver::ALL[1]), Some(1));
        let d = &w.floor.doors[i];
        let (x, y) = d.center();
        let out = if d.across { (1, 0) } else { (0, 1) };
        let (a, b) = (x + out.0 as f32, y + out.1 as f32);
        for k in 0..2 {
            w.by(k, |w| (w.player.x, w.player.y, w.player.oil, w.player.lamp_up, w.player.raise) = (a, b, 90., true, 1.));
        }
        w.sim.beat = (EVERY - i as u32 * 37 % EVERY) % EVERY;
        let off = |w: &mut World| {
            w.events.clear();
            w.cracks_step();
            w.events.iter().filter(|e| e.kind == crate::Ev::Off).filter_map(|e| Flakes::of(e.cells)).map(|f| (f.of, f.lost)).collect::<Vec<_>>()
        };
        assert!(off(&mut w).is_empty());
        w.by(1, |w| w.player.lamp_up = false);
        let emitted = off(&mut w);
        assert_eq!(emitted, [(Stuff::Ether, SEEPS), (Stuff::Stone, DUST)]);
        w.player.lamp_up = false;
        assert_eq!(off(&mut w), emitted);
    }

    #[test]
    fn thin_stones_fill_the_wall_and_leave_nothing_out() {
        for own in 0..200 {
            let (along, high) = ((48, 96), (-3, 62));
            let all = stones(own, along, high);
            assert_eq!(all.iter().map(|s| (s.along.1 - s.along.0) * (s.high.1 - s.high.0)).sum::<i32>(), 48 * 65, "{own}: a gap, or two in one place");
            assert!(all.iter().all(|s| s.along.0 >= along.0 && s.along.1 <= along.1 && s.high.0 >= high.0 && s.high.1 <= high.1 && s.along.1 - s.along.0 > 3 && s.high.1 - s.high.0 >= COURSE.0), "{own}");
            assert_eq!(all, stones(own, along, high));
        }
    }
}
