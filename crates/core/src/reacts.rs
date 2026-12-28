//! What two stuffs do costs one of them. Here is what is paid for it, wherever they meet: on a creature, on bars, on a trap or on what the
//! player is made of; and what becomes of a loose grain by what it falls into or lies in. Which stuffs do what is in the bank and its laws,
//! and how walls are eaten is in `masonry`, at the same price.

use gem_matter::same::Alike;
use gem_matter::{Meet, Stuff, bank::{ALIGHT, SEARING, brittle, degrees, eats}, meet};
use crate::blame::Spark;
use crate::bond::TILE;
use crate::ether::Grain;
use crate::state::*;
use crate::tuning::{DT, masonry::{BITES, BURNS_EVERY, DISSOLVES}};

/// What one grain costs whatever eats it, in full cells of a pool. It is the same for a grain of a wall and for one of a guard's plates.
pub const A_GRAIN: f32 = BITES / (DISSOLVES * BURNS_EVERY as f32 * DT * (TILE * TILE * TILE) as f32);

impl World {
    /// Something that eats is about to take so many grains. Says how many of them what lies on that tile can still pay for, and takes that
    /// out of it. What is too little for the next grain is spent as well.
    pub(crate) fn acid_bites(&mut self, x: f32, y: f32, by: Stuff, grains: usize) -> usize {
        if grains == 0 { return 0; }
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        let pays = (self.pools.on(tx, ty, |s| s == by) / A_GRAIN) as usize;
        // `drain` writes it into the books.
        self.pools.drain(tx, ty, if pays < grains { f32::MAX } else { A_GRAIN * grains as f32 }, |s| s == by);
        pays.smaller(grains)
    }

    /// A loose grain has come down on what lies there, or lies in it: the two do what the bank says. It is eaten, or cooled at once, or it
    /// lights or melts what is under it. Says whether it is gone.
    pub(crate) fn grain_meets(&mut self, g: &mut Grain) -> bool {
        // What rises lies under the roof, and nothing is spilt there.
        if g.stuff.rises() { return false; }
        let (x, y) = (g.x, g.y);
        // What somebody may still want is let be: ether that has a worth, and splinters.
        let spare = g.spare();
        if spare {
            let sour = self.pools.place(self.pools.cell(x, y)).and_then(|i| self.pools.cells[i].bare(&|s| eats(s, g.stuff)));
            // It has to reach as high as the grain lies.
            if let Some((by, ..)) = sour.filter(|s| s.1 > g.h.larger(0.)) && self.acid_bites(x, y, by, 1) > 0 {
                self.came(by, g.stuff, x, y);
                return true;
            }
        }
        let heat = (g.heat * 255.) as u8;
        if degrees(heat.smaller(ALIGHT)) <= Stuff::Water.row().warmth.boils.unwrap_or(f32::MAX) { return false; }
        if !self.doused_at(x, y) { if heat >= SEARING { self.touch_off(x, y, Spark::Stray); } return false; }
        g.heat = 0.;
        self.hiss(x, y, 0.);
        // What cannot give goes to pieces, as a hot blade or a plate goes brittle. The crumbs of it wait until there is a bed for them. Dust
        // that falls into standing water is gone in it either way.
        if spare && brittle(g.stuff) && meet(g.stuff, Stuff::Water) == Some((Meet::Temper, true)) && (g.stays() || !self.wades(x, y))
            && let Some(into) = crate::crumbs::settles_as(g.stuff) {
            self.came(g.stuff, Stuff::Water, x, y);
            g.stuff = into;
            *g = g.rubble();
        }
        false
    }
}
