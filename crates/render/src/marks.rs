//! What has been done to the walls, for the shader that draws them: which tiles have marks, and on the free ground beside the
//! tile map, what each mark is. Sent when the building says it has changed.

use crate::{gpu::Gpu, level::{Level, MAP}};
use gem_core::building::Building;
use gem_core::tuning::building::{CHIPS_MAX, MARKED_MAX, WALL_STANDS};

/// Walls to a row of the card, `CHIPS_MAX` texels each. The shader has these numbers too.
const ACROSS: usize = 24;
pub const WIDE: usize = ACROSS * CHIPS_MAX;
pub const TALL: usize = MARKED_MAX.div_ceil(ACROSS);

#[derive(Default)]
pub struct Marks { rev: u32, card: Vec<[u8; 4]> }
impl Marks {
    /// Writes the marks into the level's tiles, which have been drawn afresh if `fresh`. Returns whether anything is to be sent.
    fn follow(&mut self, b: &Building, level: &mut Level, fresh: bool) -> bool {
        if b.rev == self.rev && !fresh { return false; }
        self.rev = b.rev;
        self.card.clear();
        self.card.resize(WIDE * TALL, [0; 4]);
        let at = |x: i32, y: i32| y as usize * MAP + x as usize;
        let byte = |v: f32| (v * 255.).round().clamp(0., 255.) as u8;
        // Solid is anything over a half. The rest of the way says whether it is cracked through, and how far gone.
        for w in &b.weak { level.texels[at(w.x, w.y)][0] = 140 + ((1. - w.left / WALL_STANDS).clamp(0., 1.) * 90.) as u8; }
        for (k, m) in b.marked.iter().enumerate() {
            let t = &mut level.texels[at(m.x, m.y)];
            if t[0] < 128 { continue; }
            t[2] = if m.chips.is_empty() { 0 } else { k as u8 + 1 };
            for (j, c) in m.chips.iter().enumerate() { self.card[k / ACROSS * WIDE + k % ACROSS * CHIPS_MAX + j] = [byte(c.along), byte((c.h + 1.) / 8.), byte(c.r * 2.).max(1), c.side * 64 + ((j as u8 * 7) & 63)]; }
        }
        true
    }
    /// `hazy`: the smoke has moved.
    pub fn frame(&mut self, gpu: &Gpu, b: Option<&Building>, level: &mut Level, fresh: bool, hazy: bool) {
        let marked = b.is_some_and(|b| self.follow(b, level, fresh));
        if marked || fresh || hazy { gpu.send_tiles(&level.texels); }
        if marked { gpu.send_marks(&self.card); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{World, building::*};

    #[test]
    fn marks_go_up_once_and_go_with_the_wall() {
        // One byte says which wall it is, and there is no room on the card for more than it can say.
        const { assert!(MARKED_MAX < 255 && WIDE + MAP <= crate::pools::WIDE && TALL <= MAP) };
        let mut w = World::lab(5);
        let (mut l, mut m) = (Level::default(), Marks::default());
        l.build(&w.floor);
        l.update(&w.floor);
        w.building.marked.push(Marked { x: 1, y: 8, chips: vec![Chip { side: 0, along: 0.5, h: 1., r: 0.1 }; 3] });
        w.building.weak.push(Weak { x: 1, y: 8, room: 0, ground: 0., left: WALL_STANDS });
        w.building.rev += 1;
        assert!(m.follow(&w.building, &mut l, false) && !m.follow(&w.building, &mut l, false));
        let t = l.texels[8 * MAP + 1];
        assert!((128..=230).contains(&t[0]) && t[1] == 0 && t[2] == 1, "{t:?}");
        assert_eq!(m.card.iter().filter(|c| c[2] > 0).count(), 3);
        w.building.marked[0].chips.clear();
        w.building.rev += 1;
        assert!(m.follow(&w.building, &mut l, false));
        assert!(l.texels[8 * MAP + 1][2] == 0 && m.card.iter().all(|c| c[2] == 0));
    }
}
