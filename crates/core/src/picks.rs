//! What digs. A point that is swung goes into what breaks in blocks, as far as it is sharp and heavy; what splinters holds it
//! fast, and what rings throws it back. So any weapon digs as well as its shape does (`gem_matter::arms`), and none is asked
//! for by name. What comes out, and what comes down after it, is `masonry`; a roof that is struck is `frame`.

use crate::map::*;
use crate::state::*;
use crate::tuning::{EYE_H, picks::*};
use crate::lost::Lost;
use crate::takes::{Piece, apart, firm, holdable};
use gem_matter::{Figure, Stuff, arms::Force, breaks::Breaks};

/// As far as it is a point, and by its weight.
fn goes_in(f: Force) -> f32 { if f.point < POINTED { 0. } else { f.point * f.weight.max(0.).sqrt() } }

impl Piece {
    /// Whether it is a pick, to look at and to work with.
    pub fn digs(&self) -> bool { !self.thrusts() && goes_in(self.force()) > 0. }
}
impl World {
    /// How well what is in hand digs: 0 for a blade, about 1 for a pick with a good point.
    pub fn digs(&self) -> f32 {
        if self.sim.fist || self.player.holds().balls > 0 || self.player.thrusts() { return 0. }
        goes_in(self.wields())
    }
    /// Whether that would dig, if somebody took it up.
    pub(crate) fn is_pick(&self, l: &Lost) -> bool {
        l.suit.is_none() && l.shard.is_none() && holdable(l.figure) && firm(&l.body) && apart(l.figure, &l.body) && Piece::of(l.figure, l.body.clone()).is_some_and(|p| p.digs())
    }
    /// How many times as deep a blow goes into a wall of that as its harm alone would. An edge mostly slides on what has no
    /// grain to cut.
    pub(crate) fn digs_into(&self, of: Stuff) -> f32 {
        let k = self.digs();
        let breaks = of.bears().breaks;
        if k == 0. { return if breaks == Breaks::Blocks { SLIDES } else { 1. }; }
        match breaks { Breaks::Blocks | Breaks::Shatters | Breaks::Gives => 1. + k * GOES_IN, Breaks::Splinters => STICKS, Breaks::Rings => RINGS }
    }
    /// A blow with a point that digs has met wall of that stuff: says why, if nothing comes of it.
    pub(crate) fn dug_at(&mut self, x: i32, y: i32, of: Stuff) {
        if self.digs() == 0. { return; }
        // It goes in instead of along, and that is easier on it.
        if let Some(e) = &mut self.sim.edge { e.1 = KEEPS; }
        if self.building.weak_at(x, y).is_some() { return; }
        if !self.wall_gives(x, y) { return self.say("The point skids off. Too much rests on this for one block of it to come out."); }
        match of.bears().breaks {
            Breaks::Splinters => self.say("The point sticks in the wood. This wants an edge."),
            Breaks::Rings => self.say("The iron throws the point back."),
            _ => {}
        }
    }
    /// Whoever looks up strikes the roof, if that comes before the wall. Says whether anything was met.
    pub(crate) fn roof_hewn(&mut self, damage: i32, reach: f32) -> bool {
        let (x, y, face, up) = (self.player.x, self.player.y, self.player.face, self.sim.pitch.tan());
        if up < 0.05 || self.digs() == 0. { return false; }
        let eye = self.player.z.max(self.floor.ground_at(x, y)) + EYE_H - 0.1;
        // Along the line until it is over the ceiling there, or in a wall.
        let Some((far, tx, ty)) = (0..).map(|k| k as f32 * 0.05).take_while(|d| *d < reach).map(|d| (d, x + face.cos() * d, y + face.sin() * d)).take_while(|p| self.floor.tile(p.1, p.2).open()).find(|p| eye + up * p.0 >= self.floor.ceil_at(p.1, p.2)) else { return false };
        let i = self.floor.idx(tx, ty);
        let (top, open) = (self.floor.ceil[i], self.floor.ceil[i] >= crate::land::SKY || self.building.fallen.contains(&i));
        if open { return false; }
        if top - eye > OVERHEAD || (top - eye).hypot(far) > reach + OVERHEAD / 2. { if up > 1.5 { self.say("The roof is out of reach."); } return false; }
        // What hangs under the slabs is met first.
        let beam = self.beam_over(tx, ty).map(|b| b.0);
        let of = beam.unwrap_or(self.floor.faced(i));
        let h = top - self.floor.ground[i];
        if beam.is_some() { self.beam_worn(tx, ty, damage as f32 * self.digs_into(of) * ROOF); }
        else if !self.bay_worn(i, damage as f32 * self.digs_into(of) * ROOF) { self.say("Rock, as far up as it goes. A crumb of it comes down."); }
        if let Some(e) = &mut self.sim.edge { e.1 = KEEPS; }
        self.struck_stuff(of, tx, ty, h - 0.05, damage);
        self.rain(tx, ty, 0.2, h - 0.05, CRUMBS);
        true
    }
    /// The floor under a point that digs: it is laid on rock, and nothing comes out of it.
    pub(crate) fn floor_rung(&mut self, x: f32, y: f32, damage: i32) {
        if self.digs() == 0. || self.pools.at(x, y).is_some_and(|p| p.1 > 0.05) { return; }
        let g = self.underfoot(x, y);
        if g.wet.is_some() { return; }
        self.struck_stuff(g.stuff, x, y, 0.03, damage);
        self.say(if self.floor.is_land() { "The ground shuts again behind the point." } else { "There is rock under this, and it does not give from above." });
    }
    /// Sparks off what is hard, crumbs of what it is, and the sound of that.
    pub(crate) fn struck_stuff(&mut self, of: Stuff, x: f32, y: f32, h: f32, damage: i32) {
        let wood = of.bears().breaks == Breaks::Splinters;
        if !wood && of.row().edge >= Stuff::Iron.row().edge { self.events.push(Event { kind: Ev::Clang, x, y, n: 0.25, h, ..Default::default() }); }
        self.events.push(Event { kind: Ev::Chip, x, y, n: if wood { Figure::Crate } else { Figure::Pillar } as usize as f32, h, cells: damage.max(0) as u64 * 40, mob: None });
    }

    // ------------------------------------------------------------ where they lie
    /// Whoever dug here left one behind: in each mine, and in some of the ways that were hacked through by hand.
    pub(crate) fn picks_lay(&mut self) {
        let f = &self.floor;
        if self.depth == 0 || f.is_land() { return; }
        let mut rng = crate::rng::Rng::named(f.seed, &format!("picks{}", f.depth));
        let mut at = vec![];
        for r in &f.rooms {
            let mine = f.site(r.id).purpose == crate::place::Purpose::Mine;
            let spots: Vec<(i32, i32)> = (0..f.tiles.len()).filter(|i| f.room_at[*i] == r.id as i16).map(|i| (i as i32 % f.w, i as i32 / f.w)).filter(|p| self.pick_fits(p.0, p.1)).collect();
            let rock = spots.iter().any(|p| f.soil.get((p.1 * f.w + p.0) as usize) == Some(&crate::land::Soil::Rock));
            // The dice fall for every room alike, so that one more mine moves no other pick.
            let (dice, which) = (rng.unit(), rng.unit());
            if spots.is_empty() || !(mine || rock && dice < IN_ROCK) { continue; }
            let p = spots[((which * spots.len() as f32) as usize).min(spots.len() - 1)];
            at.push((p.0 as f32 + 0.5, p.1 as f32 + 0.5));
        }
        for (x, y) in at { self.lies_found(Figure::WPick, (0., 1.), x, y); }
    }
    /// Open, dry and empty, with a wall beside it to have been leant on.
    fn pick_fits(&self, x: i32, y: i32) -> bool {
        let f = &self.floor;
        let i = (y * f.w + x) as usize;
        let shut = matches!(f.rooms[f.room_at[i] as usize].kind, RoomKind::Vault | RoomKind::Secret | RoomKind::Arena | RoomKind::Trap | RoomKind::Boss | RoomKind::Shop);
        !shut && f.tiles[i] == Tile::Floor && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0
            && [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().any(|d| f.tiles[((y + d.1) * f.w + x + d.0) as usize] == Tile::Wall)
            && !f.things.iter().any(|t| !t.gone && (t.x - x as f32 - 0.5).hypot(t.y - y as f32 - 0.5) < 0.8)
    }
    /// For the lab: a pick in hand, as whole as it was made.
    pub fn lab_pick(&mut self) {
        let id = self.lab_found(Figure::WPick, (0., 1.), self.player.x, self.player.y);
        self.take_up(id);
        self.player.ready_at = 0.;
    }
}
