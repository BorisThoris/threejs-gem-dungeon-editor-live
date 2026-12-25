//! A house in the old village that is whoever's goes down. Nobody builds at it by hand and nothing is paid for it: it is a
//! ruin, and stands up again as more is known of what the world is made of. On its walls stands one thing for each deed. All of it
//! follows from the machine's records and is never written down a second time, and none of it does anything below.

use gem_matter::same::Same;
use gem_matter::same::Alike;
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
    let (out, along) = ((face.cosine(), face.sine()), ((k % ABREAST) as f32 - 1.) * 0.3);
    (x + out.0 * 0.11 - out.1 * along, y + out.1 * 0.11 + out.0 * along, face)
}

/// The lamplighter's: its walls, its door, which is on the path through the village (south of it the terrace stands), the gap in its west wall, and the fire indoors.
pub const LODGE: (i32, i32, i32, i32) = (79, 70, 6, 6);
pub const LODGE_DOOR: (i32, i32) = (84, 73);
pub const WINDOW: (i32, i32) = (79, 72);
pub const HEARTH: (f32, f32) = (81.5, 72.5);

impl Floor {
    /// Four walls and a roof on them, as high as a room below. Its door is open to the weather.
    fn roofed(&mut self, (x0, y0, w, h): (i32, i32, i32, i32), door: (i32, i32)) -> f32 {
        let floor = self.ground[(door.1 * self.w + door.0) as usize];
        for y in y0..y0 + h { for x in x0..x0 + w {
            let g = self.ground[(y * self.w + x) as usize];
            let side = x == x0 || x == x0 + w - 1 || y == y0 || y == y0 + h - 1;
            if side && (x, y) != door { self.wall(x, y, g.smaller(floor) - 0.25, floor + 2.8); } else { self.plot(x, y, Spot::Village, g, floor + 2.5); }
        } }
        floor
    }
    /// Where one of the people lives. The light in the window is the fire's, so it is dark when that is out.
    pub(crate) fn raise_lodge(&mut self) {
        let floor = self.roofed(LODGE, LODGE_DOOR);
        // The ground dips where the door is: its sill is as high as the room, or nobody gets out.
        let room = self.ground[(LODGE_DOOR.1 * self.w + LODGE_DOOR.0 - 1) as usize];
        self.plot(LODGE_DOOR.0, LODGE_DOOR.1, Spot::Village, room, floor + 2.5);
        self.plot(WINDOW.0, WINDOW.1, Spot::Village, floor + 0.9, floor + 2.);
        // Light goes through it, and nobody.
        self.flags[(WINDOW.1 * self.w + WINDOW.0) as usize] = SOLID;
        // He keeps what grows from standing in the light.
        let before = (WINDOW.0 as f32, WINDOW.1 as f32 + 0.5);
        for t in &mut self.things { if t.kind == ThingKind::Bush && t.x < before.0 && (t.x - before.0).hypotenuse(t.y - before.1) < 4. { t.gone = true; } }
        let room = Spot::Village as usize;
        self.add_thing(ThingKind::Brazier, HEARTH.0, HEARTH.1, room);
        self.add_thing(ThingKind::Bed, 83.55, 72.1, room).face = std::f32::consts::FRAC_PI_2;
        self.add_thing(ThingKind::Table, 80.5, 74.5, room);
        self.add_thing(ThingKind::Shelf, 82.5, 71.02, room).face = std::f32::consts::FRAC_PI_2;
    }
    pub(crate) fn raise_house(&mut self, s: &Shown) {
        let (x0, y0, w, h) = HOUSE;
        let stage = s.stage();
        if stage > 0 {
            if stage > 2 { self.roofed(HOUSE, DOOR); } else {
                let at = |x: i32, y: i32| (y * crate::land::W + x) as usize;
                let floor = self.ground[at(DOOR.0, DOOR.1)];
                for y in y0..y0 + h { for x in x0..x0 + w {
                    let side = x == x0 || x == x0 + w - 1 || y == y0 || y == y0 + h - 1;
                    if side && (x, y) != DOOR { self.wall(x, y, self.ground[at(x, y)].smaller(floor) - 0.25, floor + [0., 1.4, 2.8][stage]); }
                } }
            }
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
