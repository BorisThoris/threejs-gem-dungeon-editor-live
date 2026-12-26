//! Where the bare face of a cave cuts through a bed of the hill.
use crate::layers::Layers;
use crate::map::Floor;
use crate::tuning::{layers::{ABOUT, YARD}, lie::CELLS};
use gem_matter::Stuff;

/// In tiles below the yard for a floor drawn by itself. A floor hung in the world knows its own height.
const DOWN: [i32; 3] = [13, 22, 34];

impl Floor {
    /// Rock is asked about often. Each floor draws the hill only on first contact.
    pub fn rock_at(&self, x: f32, y: f32, h: f32) -> Stuff {
        let p = if let Some(lie) = self.rock_lie { lie.world_of([x, y, h]) } else {
            let at = [ABOUT[0] - self.start.0 as i32, ABOUT[1] - self.start.1 as i32];
            let down = DOWN[(self.depth as usize).clamp(1, DOWN.len()) - 1];
            [x + at[0] as f32, y + at[1] as f32, h + YARD as f32 / 64. - down as f32]
        };
        let [a, b, z] = p.map(|x| (x * CELLS as f32).floor() as i32);
        self.layers.get_or_init(|| Layers::new(self.seed)).ground_of(a, b, z).bed.stuff()
    }
}
