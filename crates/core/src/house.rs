//! A house in the old village that is whoever's goes down. Nobody builds at it by hand and nothing is paid for it: it is a
//! ruin, and stands up again as more is known of what the world is made of. On its walls stands one thing for each deed. All of it
//! follows from the machine's records and is never written down a second time, and none of it does anything below.

use crate::data::Deed;
use crate::land::Spot;
use crate::map::*;
use crate::state::*;
use gem_matter::Figure;

/// Its walls: x, y, width, depth. And its door, in the south one.
pub const HOUSE: (i32, i32, i32, i32) = (90, 76, 6, 5);
pub const DOOR: (i32, i32) = (93, 80);
/// So many stuffs known, and the walls are up; they are as high as they were; there is a roof on it.
pub const STANDS: [usize; 3] = [4, 8, 12];

/// What there is to show for everything that was ever done.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Shown { pub stuffs: usize, pub deeds: Vec<Deed> }
crate::pack::pack!(Shown { stuffs, deeds });
impl Shown {
    pub fn of(r: &Records) -> Shown { Shown { stuffs: r.learnt.stuffs.len(), deeds: r.deeds.clone() } }
    /// How far the house has come, 0 to 3.
    pub fn stage(&self) -> usize { STANDS.iter().filter(|n| self.stuffs >= **n).count() }
}
/// What stands there for a deed: something a hand could have carried up.
pub fn keepsake(d: Deed) -> Figure {
    use Deed::*;
    match d {
        Escape => Figure::Key, Haul => Figure::Gem, Routed => Figure::RCut, Wirework => Figure::Snare, NotToday => Figure::RChit, Reclaimed => Figure::Charges, ShutOut => Figure::RHook, DarkRunner => Figure::RGlove,
        Unspent => Figure::Potion1, EveryDelver => Figure::RFlint, ThroughWall => Figure::Scroll, Bombed => Figure::Bomb, LastBreath => Figure::Rattle, Spiked => Figure::DartBolt, Slipped => Figure::RCant,
        EveryDraught => Figure::Potion3, Crowned => Figure::Ward,
        Unscathed => Figure::Bones0, ThreeWays => Figure::Potion2, Conductor => Figure::Oil, Doused => Figure::TorchStub, Assayer => Figure::Potion0,
    }
}
/// How big one is there, beside what it was below: what lies about down there is made to be seen from across a room.
pub const SMALL: f32 = 0.34;
/// So many stand side by side on a ledge.
pub const ABREAST: usize = 3;
/// Where the `n`th ledge hangs, and which way it faces: along the wall across from the door, over the bed, over the table and
/// beside the shelf.
pub fn ledge(n: usize) -> (f32, f32, f32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let ((x0, y0, w, deep), n) = (HOUSE, n as f32);
    let (x0, y0, far, low) = (x0 as f32, y0 as f32, (x0 + w) as f32 - 1.02, (y0 + deep) as f32 - 1.02);
    if n < 4. { (x0 + 1.5 + n, y0 + 1.02, FRAC_PI_2) } else if n < 6. { (far, y0 + 1.6 + (n - 4.), PI) } else if n < 7. { (x0 + 4.5, low, -FRAC_PI_2) } else { (x0 + 1.02, y0 + 2.5, 0.) }
}
/// Where the `k`th stands.
pub fn stands(k: usize) -> (f32, f32, f32) {
    let (x, y, face) = ledge(k / ABREAST);
    let (out, along) = ((face.cos(), face.sin()), ((k % ABREAST) as f32 - 1.) * 0.3);
    (x + out.0 * 0.11 - out.1 * along, y + out.1 * 0.11 + out.0 * along, face)
}

impl Floor {
    pub(crate) fn raise_house(&mut self, s: &Shown) {
        let (x0, y0, w, h) = HOUSE;
        let stage = s.stage();
        if stage > 0 {
            let top = [0., 1.4, 2.8, 2.8][stage];
            let at = |x: i32, y: i32| (y * W + x) as usize;
            const W: i32 = crate::land::W;
            let floor = self.ground[at(DOOR.0, DOOR.1)];
            for y in y0..y0 + h { for x in x0..x0 + w {
                let i = at(x, y);
                let side = x == x0 || x == x0 + w - 1 || y == y0 || y == y0 + h - 1;
                if side && (x, y) != DOOR { self.wall(x, y, self.ground[i].min(floor) - 0.25, floor + top); }
                else if stage > 2 { let g = self.ground[i]; self.plot(x, y, Spot::Village, g, floor + 2.5); }
            } }
            let room = Spot::Village as usize;
            self.add_thing(ThingKind::Brazier, x0 as f32 + 1.5, y0 as f32 + 3.5, room).on = true;
            if stage > 1 { self.add_thing(ThingKind::Table, x0 as f32 + 4.5, y0 as f32 + 3.5, room); }
        }
        if stage < 2 { return; }
        let room = Spot::Village as usize;
        self.add_thing(ThingKind::Shelf, x0 as f32 + 1.02, y0 as f32 + 1.5, room).face = 0.;
        self.add_thing(ThingKind::Bed, x0 as f32 + 4.55, y0 as f32 + 2., room).face = std::f32::consts::FRAC_PI_2;
        // Before there is a whole wall to put them up on they are not seen, and no ledge is put up for nothing.
        for (k, d) in Deed::ALL.iter().enumerate().filter(|(_, d)| s.deeds.contains(d)) {
            let n = (k / ABREAST) as i32;
            if !self.things.iter().any(|t| t.kind == ThingKind::Ledge && t.n == n) {
                let (x, y, face) = ledge(n as usize);
                let t = self.add_thing(ThingKind::Ledge, x, y, room);
                (t.n, t.face) = (n, face);
            }
            let (x, y, face) = stands(k);
            let t = self.add_thing(ThingKind::Keepsake, x, y, room);
            (t.n, t.face) = (*d as i32, face);
        }
    }
    /// How far off the floor a keepsake is: on its ledge, or under where that was.
    pub fn keepsake_lies(&self, t: &Thing) -> f32 {
        let n = t.n / ABREAST as i32;
        if self.things.iter().any(|l| l.kind == ThingKind::Ledge && l.n == n && !l.gone) { gem_matter::props::LEDGE } else { 0.02 }
    }
}
