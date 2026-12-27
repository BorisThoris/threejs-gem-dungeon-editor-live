//! Move one of the gate's iron braziers to the meadow without making a second body or blocking the shelter's last way in.

use crate::heights::{CLIMB, Go};
use crate::land::{SKY, Soil, Spot, WEST_BRAZIER};
use crate::map::{SOLID, ThingKind, Tile};
use crate::state::{Ev, Prompt, World};
use gem_matter::Stuff;

const SLED_WOOD: u16 = 24;
const LOOK_DOWN: f32 = -0.75;

impl World {
    fn meadow_brazier(&self, tile: usize) -> Option<Result<usize, &'static str>> {
        let f = &self.floor;
        let p = &self.player;
        if p.motion.bend < 0.5 || self.sim.pitch > LOOK_DOWN || f.deck_over(tile).is_some() { return None; }
        let mut shelters = f.beside(tile).filter(|&i| self.shelter_middle(i)).peekable();
        shelters.peek()?;
        let (x, y) = self.plot_middle(tile);
        if f.tiles[tile] != Tile::Floor || f.soil[tile] != Soil::Meadow || f.flags[tile] & SOLID != 0 || f.room_at[tile] < 0
            || f.ceil[tile] < SKY || self.watery(x, y) || self.doused_at(x, y)
            || (p.z - f.ground_at(x, y)).abs() > CLIMB || !self.sees_plot(x, y, f.ground_at(x, y))
            || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == tile)
            || self.mobs.iter().any(|m| !m.gone && f.idx(m.x, m.y) == tile)
        {
            return Some(Err("Find a clear, dry square beside the shelter"));
        }
        if !shelters.all(|middle| f.beside(middle).any(|i| i != tile && f.flags[i] & SOLID == 0
            && f.feet(middle, i) == Go::Walk && f.feet(i, middle) == Go::Walk)) {
            return Some(Err("Leave a clear way into the shelter"));
        }
        let source = f.things.iter().find(|t| !t.gone && t.kind == ThingKind::Brazier
            && t.room == Spot::Yard as usize && (t.x, t.y) == WEST_BRAZIER);
        Some(match source {
            Some(t) if t.on => Err("Snuff the west brazier in the yard before moving it"),
            Some(t) => Ok(t.id),
            None => Err("There is no spare brazier in the yard"),
        })
    }

    pub(super) fn meadow_brazier_offer(&self, tile: usize) -> Option<Prompt> {
        let (x, y) = self.plot_middle(tile);
        let (text, ok) = match self.meadow_brazier(tile)? {
            Ok(_) => {
                let wood = self.player.craft.store.of(Stuff::Wood);
                (format!("Set the meadow brazier\n{wood}/{SLED_WOOD} loose wood to sled it from the yard"), wood >= SLED_WOOD)
            }
            Err(why) => (format!("Meadow brazier\n{why}"), false),
        };
        Some(Prompt { text, x, y, ok })
    }

    pub(super) fn set_meadow_brazier(&mut self, tile: usize) -> bool {
        let Some(work) = self.meadow_brazier(tile) else { return false };
        let Ok(i) = work else { return true };
        if !self.stock_used(Stuff::Wood, SLED_WOOD) { return true; }
        let (x, y) = self.plot_middle(tile);
        let room = self.floor.room_at[tile] as usize;
        let t = &mut self.floor.things[i];
        (t.x, t.y, t.room) = (x, y, room);
        self.solidify(WEST_BRAZIER.0, WEST_BRAZIER.1, false);
        self.solidify(x, y, true);
        self.emit(Ev::Bar, x, y, 0.);
        self.say("The yard brazier stands beside the shelter. Light it to warm the work area.");
        true
    }
}
