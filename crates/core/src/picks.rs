//! What digs. Points penetrate, blunt heads crush brittle stuff, and edges cut what splinters.
//! A swing works by the head it carries and how it meets the material. Walls give in `masonry` and roofs in `frame`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Weapon;
use crate::map::*;
use crate::state::*;
use crate::tuning::{EYE_H, FLOORS, picks::*};
use crate::lost::Lost;
use crate::takes::{Piece, apart, firm, holdable};
use gem_matter::{Figure, Stuff, Zone, arms::{Force, force}, bank::{sparks, turns}, breaks::Breaks};

const WARDED: &str = "The ward holds the paving.";
const LINING: &str = "The point rings on iron. Somebody below has built against this.";

/// As far as it is a point, and by its weight.
fn goes_in(f: Force) -> f32 { if f.point < POINTED { 0. } else { f.point * f.weight.larger(0.).sqrt() } }

fn point_bite(k: f32, breaks: Breaks) -> f32 {
    match breaks { Breaks::Blocks | Breaks::Shatters | Breaks::Gives => 1. + k * GOES_IN, Breaks::Splinters => STICKS, Breaks::Rings => RINGS }
}
/// How much of the weight of a blow goes to work on what breaks like that: weight crushes, an edge cleaves, and iron throws it back.
fn blow_bites(force: Force, breaks: Breaks) -> f32 {
    match breaks {
        Breaks::Blocks | Breaks::Shatters => force.heft() + force.point * force.weight,
        Breaks::Splinters => force.edge * force.weight,
        Breaks::Gives => force.weight,
        Breaks::Rings => 0.,
    }
}
/// The same for what stands free and can be stove in: whatever is of the wrong kind for it still shakes it.
fn blow_breaks(force: Force, breaks: Breaks) -> f32 { let bites = blow_bites(force, breaks); bites + (force.weight - bites) * STICKS }

impl Piece {
    /// Whether it is a pick, to look at and to work with.
    pub fn digs(&self) -> bool { !self.thrusts() && goes_in(self.force()) > 0. }
}
/// Rooms whose route is reserved in the original floor plan.
pub(crate) fn shuts(f: &Floor, i: usize) -> bool { f.room_at[i] >= 0 && matches!(f.rooms[f.room_at[i] as usize].kind, RoomKind::Vault | RoomKind::Secret | RoomKind::Arena | RoomKind::Trap | RoomKind::Boss) }

impl World {
    /// How well what is in hand digs: 0 for a blade, about 1 for a pick with a good point.
    pub fn digs(&self) -> f32 {
        if self.sim.fist || self.player.holds().balls > 0 || self.player.thrusts() { return 0. }
        goes_in(self.wields())
    }
    /// How far off the floor a blow that can work on it is aimed. The blow comes down there.
    pub(crate) fn digs_down(&self, reach: f32) -> Option<f32> {
        self.floor_ahead(reach).filter(|&(x, y)| self.frozen_over(x, y)
            || self.pools.at(x, y).is_some_and(|(s, _)| s.row().warmth.melts.is_some())
            || !self.snow_stops(x, y) && self.surface_bite(self.floor_impact_stuff(x, y, self.underfoot(x, y).stuff)) > 0.)
            .map(|(x, y)| (x - self.player.x).hypotenuse(y - self.player.y))
    }
    /// Whether a blow is spent in the snow over the ground. Only a point goes through it.
    fn snow_stops(&self, x: f32, y: f32) -> bool { self.digs() == 0. && self.snow_meets(x, y) }
    /// Whether what stands so far from the player is out of the way of a blow that comes down `far` before them.
    pub(crate) fn beside_the_pit(&self, far: f32, dx: f32, dy: f32) -> bool {
        let (s, c) = self.player.face.sine_cosine();
        (dx * s - dy * c).abs() > ASIDE || dx * c + dy * s > far + ASIDE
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
        point_bite(k, breaks)
    }
    /// What a melee blow transfers into a floor or roof. Weight and incidence matter for crushing and cleaving.
    fn surface_bite(&self, of: Stuff) -> f32 {
        if self.sim.fist || self.player.holds().balls > 0 { return 0.; }
        let force = self.sim.force.unwrap_or_else(|| self.wields());
        let breaks = of.breaks();
        let into = self.sim.pitch.sine().abs();
        let point = if self.player.thrusts() { 0. } else { goes_in(force) };
        if point > 0. { return point_bite(point, breaks) * into; }
        blow_bites(force, breaks).larger(0.).sqrt() * into
    }
    /// How much more a blow of what is in hand takes out of furniture or a door of that stuff than the same harm by a plain sword. A
    /// kick, a fist and a ball have no part in it.
    pub(crate) fn suited(&self, of: Stuff) -> f32 {
        if self.sim.fist || self.sim.edge.is_none() || self.player.holds().balls > 0 { return 1.; }
        let mine = self.sim.force.unwrap_or_else(|| self.wields());
        // The sword comes down the same way, and is as blunt: `carve` asks after the wear already.
        let (p, a) = (gem_matter::plan(Weapon::Sword.arm()), &self.player.arms);
        let point = (a.charged() || a.special()) && self.player.points_first();
        let Some(plain) = force(p, |i| (p.slots[i].zone == Zone::Held).then(|| p.slots[i].stuff), point) else { return 1. };
        let plain = blow_breaks(plain.dulled(if self.hammers() { 0. } else { self.bites() }), of.breaks());
        if plain <= 0. { return 1.; }
        (blow_breaks(mine, of.breaks()) / plain).larger(0.).sqrt().clamp(SUITS.0, SUITS.1)
    }
    /// A blow with a point that digs has met wall of that stuff: says why, if nothing comes of it.
    pub(crate) fn dug_at(&mut self, x: i32, y: i32, of: Stuff) {
        if self.digs() == 0. { return; }
        // It goes in instead of along, and that is easier on it.
        self.point_wears(of);
        if self.building.weak_at(x, y).is_some() { return; }
        if !self.wall_gives(x, y) && !self.grain_wall(x, y) { return self.say("The point skids off this face."); }
        match of.bears().breaks {
            Breaks::Splinters => self.say("The point sticks in the wood. This wants an edge."),
            Breaks::Rings => self.say("The iron throws the point back."),
            _ if turns(of) => self.say("The point turns on it. This is slow work, and hard on iron."),
            _ => {}
        }
    }
    /// What a blow that goes in costs the point: little, but on what turns it as much as an edge loses that is drawn along stone.
    fn point_wears(&mut self, of: Stuff) { if let Some(e) = &mut self.sim.edge { e.1 = if turns(of) { 1. } else { KEEPS }; } }
    /// Whoever looks up strikes the roof, if that comes before the wall. Says whether anything was met.
    pub(crate) fn roof_hewn(&mut self, damage: i32, reach: f32) -> bool {
        let (x, y, face, up) = (self.player.x, self.player.y, self.player.face, self.sim.pitch.tangent());
        if up < 0.05 || self.sim.fist || self.player.holds().balls > 0 { return false; }
        let eye = self.player.z.larger(self.floor.ground_at(x, y)) + EYE_H - 0.1;
        let (dy, dx) = face.sine_cosine();
        let limit = reach.smaller(OVERHEAD / up).smaller((reach + OVERHEAD / 2.) / 1f32.hypotenuse(up));
        let clear = crate::nav::flight(&self.floor, (x, y, eye), face, up, limit);
        if let Some((far, at, of)) = self.floor.support_ahead([x, y, eye], [dx, dy, up], clear) {
            let by = damage as f32 * self.surface_bite(of) * ROOF;
            if by > 0. && self.beam_worn_at(at, by) {
                if self.digs() > 0. { self.point_wears(of); }
                let h = eye + far * up - self.floor.ground_at(at[0], at[1]);
                self.struck_stuff(of, at[0], at[1], h - 0.05, damage);
                return true;
            }
        }
        if !self.floor.decks.is_empty()
            && let Some((deck, far)) = crate::nav::deck_ahead(&self.floor, (x, y, eye), face, up, reach)
        {
            let rise = up * far;
            if rise > OVERHEAD || rise.hypotenuse(far) > reach + OVERHEAD / 2. {
                if up > 1.5 { self.say("The deck is out of reach."); }
                return true;
            }
            let tile = self.floor.decks[deck].tile as usize;
            let of = self.floor.decks[deck].stuff;
            if self.surface_bite(of) <= 0. { return true; }
            if self.digs() > 0. { self.point_wears(of); }
            if let Some(i) = self.floor.things.iter().position(|t| !t.gone && t.kind == ThingKind::Boards && self.floor.idx(t.x, t.y) == tile) {
                let ground = self.floor.foot_of(&self.floor.things[i]);
                let cut = self.aimed_at(face, self.player.thrusts(), ground);
                self.chip_by_hand(i, damage, face, cut);
                self.checks_prop(i);
            } else {
                let (tx, ty) = (x + face.cosine() * far, y + face.sine() * far);
                self.struck_stuff(of, tx, ty, eye + rise - self.floor.ground[tile], damage);
            }
            return true;
        }
        // Along the line until it is over the ceiling there, or in a wall.
        let Some((far, tx, ty)) = (0..).map(|k| k as f32 * 0.05).take_while(|d| *d < reach).map(|d| (d, x + face.cosine() * d, y + face.sine() * d)).take_while(|p| self.floor.tile(p.1, p.2).open()).find(|p| eye + up * p.0 >= self.floor.ceil_at(p.1, p.2)) else { return false };
        let i = self.floor.idx(tx, ty);
        let (top, open) = (self.floor.ceil_at(tx, ty), self.floor.ceil[i] >= crate::land::SKY || self.floor.roof_hole(i)
            || self.floor.roof_bare(i) && !self.floor.bed_roof(i));
        if open { return false; }
        if top - eye > OVERHEAD || (top - eye).hypotenuse(far) > reach + OVERHEAD / 2. { if up > 1.5 { self.say("The roof is out of reach."); } return false; }
        if self.floor.courtyard_ward(tx, ty) { self.say("The ward holds the roof."); return true; }
        let laid = self.floor.paving_stuff(tx, ty, true);
        let cave = if laid.is_none() { self.cave_roof_stuff(i, Default::default()) } else { None };
        if cave.is_none() && self.floor.roof_bare(i) && laid.is_none() { return false; }
        let of = laid.or(cave).unwrap_or_else(|| self.floor.rock_at(tx, ty, top + gem_matter::GRAIN / 2.));
        let by = damage as f32 * self.surface_bite(of) * ROOF;
        if by <= 0. { return false; }
        let h = top - self.floor.ground[i];
        if cave.is_some() { self.cave_roof_bitten(i, (by / crate::masonry::stands(of)).smaller(AT_MOST)); }
        else {
            let cut = laid.is_some() && self.paving_hewn(tx, ty, true, of, by, face);
            if !cut && laid.is_none() && !self.bay_worn(i, by) { self.say("Rock, as far up as it goes. A crumb of it comes down."); }
        }
        if self.digs() > 0. { self.point_wears(of); }
        self.struck_stuff(of, tx, ty, h - 0.05, damage);
        self.rain(tx, ty, 0.2, h - 0.05, CRUMBS);
        true
    }
    /// Loose matter, the lining, or a flag takes the blow before whatever lies below it.
    pub(crate) fn floor_impact_stuff(&self, x: f32, y: f32, underfoot: Stuff) -> Stuff {
        if self.pools.at(x, y).is_some_and(|(s, _)| gem_matter::bank::rests(s).is_some()) { return underfoot; }
        let at = self.floor.idx(x, y);
        if self.floor.excavated(at) || self.floor.yard_backing(at) {
            let z = self.floor.bare_at(x, y);
            let sample = ((z * crate::tuning::lie::CELLS as f32).ceil() - 0.5) / crate::tuning::lie::CELLS as f32;
            return if self.floor.yard_backing(at) { self.floor.yard_material(x, y, sample) } else { self.floor.rock_at(x, y, sample) };
        }
        self.floor.lining_at(at).or_else(|| self.soil_bed(at)).or_else(|| self.floor.flag_under(x, y))
            .or_else(|| self.floor.yard_cut_material(x, y, at)).unwrap_or(underfoot)
    }
    /// The floor thins where a blow has met material that it can break.
    pub(crate) fn floor_hewn(&mut self, x: f32, y: f32, damage: i32) -> bool {
        // The sweep goes on and digs the snow: see `swept`.
        if self.snow_stops(x, y) { return false; }
        if self.floor.courtyard_ward(x, y) { self.say(WARDED); return true; }
        let g = self.underfoot(x, y);
        let at = self.floor.idx(x, y);
        let of = self.floor_impact_stuff(x, y, g.stuff);
        let work = self.surface_bite(of);
        if work <= 0. { return false; }
        if g.wet.is_some() || self.pool_touch(x, y).is_some_and(|(s, deep)| deep > 0.05 && gem_matter::bank::rests(s).is_none()) {
            // What does not dig goes into what stands there, and `swept` says what comes of the two.
            if self.digs() == 0. { return false; }
            self.say("The water takes the blow.");
            return true;
        }
        if self.digs() > 0. { self.point_wears(of); }
        self.struck_stuff(of, x, y, 0.03, damage);
        let force = damage as f32 * work / (crate::masonry::stands(of) * DEEP);
        let by = force.smaller(AT_MOST);
        let yard = self.floor.yard_paving(at);
        let backing = self.floor.yard_backing(at);
        let loose = self.floor.heaps.on(at) && (!(yard || backing) || self.floor.ground_at(x, y) - self.floor.bare_at(x, y) > 0.001);
        let laid = !loose && self.floor.flag_under(x, y) == Some(of);
        if !loose && yard {
            let exposed = self.floor.yard_cut_through(x, y, at);
            // At the limit of a pocket, the blow can still take flagstone from within its footprint.
            if !exposed || !self.yard_backing_hewn(x, y, by) {
                let stone = Stuff::Stone;
                let rim_force = damage as f32 * self.surface_bite(stone) / (crate::masonry::stands(stone) * DEEP);
                if !self.paving_hewn(x, y, false, stone, rim_force, self.player.face) && exposed {
                    self.say("The cut needs a wider opening.");
                }
            }
        } else {
            let radius = BORE_RADIUS * (force / AT_MOST).smaller(2.).sqrt();
            let why = if backing && !loose && !self.sim.nobody {
                self.yard_pick(at, x, y, by, radius)
            } else if !loose && self.floor.excavated(at) && !self.sim.nobody {
                self.bore_impact(at, x, y, by, radius)
            } else { self.floor_bitten(at, by, Default::default()) };
            // The exposed flag and the material below it both take the blow.
            let chipped = laid && self.paving_hewn(x, y, false, of, force, self.player.face);
            if let Some(why) = why.filter(|_| !chipped) {
                if why == LINING { self.emit(Ev::Clang, x, y, 0.6); }
                self.say(why);
                return true;
            }
        }
        if of.breaks() == Breaks::Rings && self.floor.lining_at(at) == Some(of) && !self.floor.heaps.on(at) { self.say("The point rings on the iron lining."); }
        self.rain(x, y, 0.3, 0.3, CRUMBS / 2);
        true
    }
    /// Moves a heap off the floor or takes a share of the floor's thickness. A lining limits how far the rock thins.
    pub(crate) fn floor_bitten(&mut self, at: usize, by: f32, nearby: crate::links::NearbyFloors<'_>) -> Option<&'static str> {
        if by <= 0. || self.floor.floor_hole(at) { return None; }
        if self.floor.courtyard_ward_tile(at) { return Some(WARDED); }
        if self.floor.is_land() { return self.soil_bitten(at, by, nearby); }
        let crown = self.crown_roof(at);
        if self.depth == FLOORS && !crown && self.floor.soil.get(at) == Some(&crate::land::Soil::Rock) && !self.built_to_stay(at) {
            return self.soil_bitten(at, by, nearby);
        }
        match self.heap_bitten(at, by) {
            Ok(true) => return None,
            Err(why) => return Some(why),
            Ok(false) => {}
        }
        if self.floor.walls.paving_gone(at) { return self.bore_bitten(at, by); }
        let slab = self.floor.things.iter().position(|t| t.kind == ThingKind::Slab && !t.gone && self.floor.idx(t.x, t.y) == at);
        let slab = match slab {
            Some(i) => i,
            None => { if let Some(why) = self.stays_shut(at, crown) { return Some(why); } self.floor_begun(at) }
        };
        let was = self.floor.things[slab].t;
        let half = was + by >= HALF_WAY;
        let lined = half && !crown && (self.depth == FLOORS || self.shut_below(at));
        if lined && was >= HALF_WAY { return Some(LINING); }
        self.ground_dug(slab, if lined { HALF_WAY - was } else { by });
        let now = self.floor.things[slab].t;
        if !(self.breaks() && self.sim.nobody) && NOTCHES.iter().any(|&(from, _)| was < from && now >= from) && !self.has_deep_shaft_target(at) {
            for (from, lower) in NOTCHES { if was < from && now >= from { self.pit_sinks(at, lower); } }
        }
        if was < HALF_WAY && half && !lined { self.say("It sounds hollow under the point."); }
        None
    }
    /// Why nobody digs down there, if that is so.
    fn stays_shut(&self, at: usize, crown: bool) -> Option<&'static str> {
        if self.depth == 0 || self.depth > FLOORS || (self.depth == FLOORS && !crown) { return Some("There is nothing but rock under this."); }
        self.built_to_stay(at).then_some("This was laid to stay. The point skids off.")
    }
    pub(crate) fn built_to_stay(&self, at: usize) -> bool {
        let f = &self.floor;
        (!self.breaks() && shuts(f, at)) || f.door_at[at] >= 0 || f.tiles[at] != Tile::Floor || f.deck_over(at).is_some()
    }
    fn floor_begun(&mut self, at: usize) -> usize {
        // It takes a while to draw what is below, so that is begun with the first blow.
        self.draws_below(false);
        let (w, room) = (self.floor.w as usize, self.floor.room_at[at].max(0) as usize);
        let t = self.floor.add_thing(ThingKind::Slab, (at % w) as f32 + 0.5, (at / w) as f32 + 0.5, room);
        t.n = crate::ground::DUG + at as i32;
        let id = t.id;
        self.sim.dirty = true;
        self.floor.things.iter().position(|t| t.id == id).expect("it was put there")
    }
    /// Whether a cut in this column reaches a lining on the way to the room below.
    fn shut_below(&mut self, at: usize) -> bool {
        let (_, (x, y)) = self.ground_column(at);
        let linked = self.breaks();
        self.below().is_some_and(|f| {
            if !f.inside(x, y) { return false; }
            let i = (y * f.w + x) as usize;
            if linked { f.shaft_lined(i) } else { shuts(f, i) }
        })
    }
    /// The hole goes down a hand's breadth, where that leaves no step nobody can take.
    fn pit_sinks(&mut self, at: usize, by: f32) {
        let (f, w) = (&self.floor, self.floor.w);
        let level = [1, -1, w, -w].iter().map(|d| (at as i32 + d) as usize).all(|j| !f.tiles[j].open() || (-0.01..=crate::map::STEP - by).contains(&(f.ground[j] - f.ground[at])));
        if level { self.floor.sink(at, by); }
    }
    /// Sparks off what is hard, crumbs of what it is, and the sound of that.
    pub(crate) fn struck_stuff(&mut self, of: Stuff, x: f32, y: f32, h: f32, damage: i32) {
        let wood = of.bears().breaks == Breaks::Splinters;
        if !wood && of.row().edge >= Stuff::Iron.row().edge { self.events.push(Event { kind: Ev::Clang, x, y, n: 0.25, h, ..Default::default() }); }
        // The sparks fall at the foot of it, on whatever lies there. What is bound over the edge is what strikes.
        let held = || gem_matter::plan(crate::blows::arm(self.player.weapon)).slots.iter().any(|s| s.zone == gem_matter::Zone::Held && s.stuff.goes().metal);
        let iron = !self.sim.fist && self.player.gear.bound.edges[self.player.weapon as usize].map_or_else(held, |e| e.stuff.goes().metal);
        if iron && sparks(of) { self.ignite_by(x, y, 0., crate::blame::Spark::You); }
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
            let p = spots[((which * spots.len() as f32) as usize).smaller(spots.len() - 1)];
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
            && !f.things.iter().any(|t| !t.gone && (t.x - x as f32 - 0.5).hypotenuse(t.y - y as f32 - 0.5) < 0.8)
    }
    /// For the lab: a pick in hand, as whole as it was made.
    pub fn lab_pick(&mut self) {
        let id = self.lab_found(Figure::WPick, (0., 1.), self.player.x, self.player.y);
        self.take_up(id);
        self.player.ready_at = 0.;
    }
}

/// The same local coordinates on two generated floors can point into air on one and rock on the other.
#[cfg(test)]
#[test]
fn the_pick_and_a_breach_meet_the_same_room_below() {
    use crate::places::PlaceId;
    let mut seen = [false; 2];
    for seed in 0..8 {
        let mut w = World::lab_breaks(seed);
        let to = PlaceId::of(w.depth + 1, w.cycle);
        let (a, b) = (w.lie_here().unwrap(), w.links().lie(to));
        let f = w.below().unwrap().clone();
        for i in 0..w.floor.tiles.len() {
            if w.floor.tiles[i] != Tile::Floor || shuts(&w.floor, i) { continue; }
            let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
            let world = a.over(x, y);
            let q = b.under(world.0, world.1);
            let take = |x, y| f.inside(x, y).then(|| (y * f.w + x) as usize);
            let lands = |x, y| take(x, y).is_some_and(|j| f.tiles[j].open() && f.flags[j] & SOLID == 0 && f.lining_at(j).is_none());
            let expected = lands(q.0, q.1);
            if lands(x, y) == expected || seen[expected as usize] { continue; }
            let lined = take(q.0, q.1).is_some_and(|j| f.lining_at(j).is_some());
            assert_eq!(w.shut_below(i), lined, "seed {seed}: ({x},{y}) over {q:?}");
            let opened = w.floor_opens(&[i], true);
            assert_eq!(opened, usize::from(expected), "seed {seed}: ({x},{y}) over {q:?}");
            assert_eq!(w.shut_below(i), lined, "the awake room must agree with the survey");
            seen[expected as usize] = true;
            if seen == [true; 2] { return; }
        }
    }
    panic!("expected both kinds of offset between generated rooms, saw {seen:?}");
}

#[test]
fn an_upward_blow_cuts_the_deck_before_the_roof() {
    let (px, py) = (9.6, 8.5);
    let wood = |roof| {
        let mut f = Floor::lab(7);
        f.things.clear();
        f.ceil.fill(roof);
        f.ground.fill(0.);
        f.lay_boards(10, 8, 2.25, 1);
        let mut w = World::lab_on(f);
        w.mobs.clear();
        w.lab_pick();
        w
    };
    let roof_hit = |w: &World, z: f32| w.events.iter().any(|e| e.kind == Ev::Chip && (e.h - (z - 0.05)).abs() < 0.001);

    let mut below = wood(3.);
    below.lab_stand(px, py);
    below.player.face = 0.;
    below.sim.pitch = 1.1;
    let tile = below.floor.idx(10.5, py);
    let mut clear = below.clone();
    clear.floor.lift_deck(tile);
    clear.floor.things.retain(|t| t.kind != ThingKind::Boards);
    assert!(clear.roof_hewn(5, 2.1) && roof_hit(&clear, 3.), "the same aim reaches the uncovered roof");
    assert!(below.roof_hewn(5, 2.1));
    let boards = below.floor.things.iter().position(|t| t.kind == ThingKind::Boards).unwrap();
    assert!(below.floor.things[boards].gone || below.prop(boards).is_some_and(|p| p.body.left < p.body.skin.len() as u32),
        "the deck takes the blow in its real plank body");
    assert!(!roof_hit(&below, 3.), "the deck stops the blow before the roof");
    assert!(below.floor.paving_cuts().all(|(_, roof, _)| !roof));

    let mut above = wood(4.3);
    above.lab_stand(10.25, py);
    let (_, top) = above.floor.deck_faces(above.floor.deck_over(tile).unwrap());
    (above.player.z, above.player.pz, above.player.face) = (top, top, 0.);
    above.sim.pitch = 0.75;
    assert!(above.roof_hewn(5, 2.1) && roof_hit(&above, 4.3), "from above the deck the roof can be struck normally");
    assert!(!above.floor.things[boards].gone && above.prop(boards).is_none_or(|p| p.body.left == p.body.skin.len() as u32), "the deck below the swing did not take a blow");
}

#[test]
fn a_pick_chips_the_generated_courtyard_flags() {
    use gem_matter::GRAIN;

    let mut w = World::above(7, crate::Delver::ALL[0]);
    w.sky.fix(Some(crate::sky::Weather { hour: 12., warm: 12., ..Default::default() }));
    w.mobs.clear();
    // Start with clean flags so old gravel becoming active cannot enter this strike's tally.
    w.floor.crumbs.lie.clear();
    let f = &w.floor;
    let (left, top, wide, high) = crate::land::YARD;
    let (x, y, tile, of, spoil) = (top + 1..top + high - 1).flat_map(|y| (left + 2..left + wide - 1).map(move |x| (x, y))).find_map(|(x, y)| {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let tile = f.idx(x, y);
        if !f.yard_paving(tile) || !f.yard_paving(f.idx(x - 0.8, y)) || w.pools.at(x, y).is_some() { return None; }
        let of = f.flag_under(x, y)?;
        let spoil = crate::crumbs::settles_as(of)?;
        let piece = f.stands_at([x, y, f.bed(tile) - GRAIN * 0.5])?.0;
        (piece.kind == crate::pieces::Kind::Laid && piece.of == of).then_some((x, y, tile, of, spoil))
    }).expect("an exposed flag in the generated courtyard");
    let before = w.floor.bed(tile);
    let point = [x, y, before - GRAIN * 0.5];
    let loose = w.pools.all_of(spoil);
    let chips = |w: &World| w.grains.iter().filter(|g| g.stuff == of && g.stays()).count() as i32;
    let flying = chips(&w);
    let holes = w.links().holes.len();
    let from = (x - 0.8, y);
    w.lab_stand(from.0, from.1);
    w.lab_pick();
    w.phase = Phase::Play;
    let pitch = ((before - w.player.z - EYE_H + 0.1) / (x - from.0)).arctangent();
    let input = Input { aim: Some(0.), pitch, ..Default::default() };
    w.step(&Input { attack: true, ..input });
    for _ in 0..60 {
        if !w.floor.walls.paving_cut(tile, false).is_empty() { break; }
        w.step(&input);
    }

    let cuts = w.floor.walls.paving_cut(tile, false);
    assert!(!cuts.is_empty(), "the swing should cut the flag: {}", w.notice);
    assert_eq!(w.floor.bed(tile), before);
    assert_eq!(w.floor.soil[tile], crate::land::Soil::Built);
    assert_eq!(w.links().holes.len(), holes);
    assert!(w.floor.stands_at(point).is_none(), "the missing flag grain leaves air");
    assert!(w.floor.stands_at([x, y, before - (crate::paving::CHIP_DEPTH as f32 + 0.5) * GRAIN]).is_some(),
        "the first blow does not cut through the flag");
    let removed: i32 = w.floor.paving_cuts().filter(|&(_, roof, _)| !roof).flat_map(|(_, _, g)| g.iter()).map(|g| g[2]).sum();
    let thrown = chips(&w) - flying;
    assert!((1..=removed).contains(&thrown), "the blow throws real flag grains");
    let expected = crate::sands::whole((removed - thrown) as f32 * crate::crumbs::BIT);
    let deposited = w.pools.all_of(spoil) - loose;
    assert!((deposited - expected).abs() < 0.0001, "{removed} grains cut, {thrown} flying, {deposited} spoil instead of {expected}");
    let saved = World::resume(&w.save_exact()).expect("the chipped yard saves");
    assert_eq!(saved.floor.walls.paving_cut(tile, false), cuts);
    assert!(saved.floor.stands_at(point).is_none());
}

#[test]
fn reserved_room_surfaces_take_material_damage() {
    use gem_matter::GRAIN;

    let before = World::lab_on(Floor::generate(0, 1, Options::default()));
    for roof in [false, true] {
        let f = &before.floor;
        let (at, x, y, z, of) = (0..f.tiles.len()).find_map(|i| {
            if !shuts(f, i) || f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0 || f.lining_at(i).is_some()
                || f.steps_in(i).is_some() || f.deck_over(i).is_some() || f.heaps.on(i) { return None; }
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let lay = f.laid(x, y, roof)?;
            let beds = lay.beds(x, y);
            let z = if roof { f.ceil[i] } else { f.ground[i] };
            let inward = if roof { 1. } else { -1. };
            for v in 8..16 { for u in 8..16 {
                let [a, b] = [x * crate::paving::TILE + u, y * crate::paving::TILE + v];
                let [px, py] = [a, b].map(|n| (n as f32 + 0.5) * GRAIN);
                let Some(of) = f.paving_stuff(px, py, roof) else { continue };
                if crate::crumbs::settles_as(of).is_some() && beds.iter().any(|bed| bed.of == of && !bed.beam
                    && bed.cut == crate::paving::Cut::Flat && bed.thick > 1 && bed.holds(a, b))
                    && f.stands_at([px, py, z + inward * GRAIN / 2.]).is_some_and(|(grain, _)| grain.of == of) {
                    return Some((i, px, py, z, of));
                }
            } }
            None
        }).expect("generated masonry in a room with a reserved route");
        let mut w = before.clone();
        let point = [x, y, z + if roof { GRAIN / 2. } else { -GRAIN / 2. }];
        if roof {
            let shove = w.shove(x, y, crate::tuning::BOMB_RADIUS);
            w.blast_terrain(&shove, z - 0.3, Default::default());
        } else {
            w.lab_stand(x, y);
            w.lab_pick();
            w.sim.pitch = -std::f32::consts::FRAC_PI_2;
            assert!(w.floor_hewn(x, y, 1));
        }
        let cuts = w.floor.walls.paving_cut(at, roof);
        assert!(!cuts.is_empty(), "the {of:?} in a reserved room must cut like any other {of:?}");
        assert!(w.floor.stands_at(point).is_none());
        let loaded = World::resume(&w.save_exact()).expect("material recess survives an exact save");
        assert_eq!(loaded.floor.walls.paving_cut(at, roof), cuts);
        assert!(loaded.floor.stands_at(point).is_none());
    }
}

#[test]
fn picks_and_blasts_take_the_material_of_the_generated_flag() {
    use crate::tuning::shove::FLOOR_BITE;
    let mut w = World::lab_on(Floor::generate(0, 1, Options::default()));
    let (x, y, of) = (41.5, 13.125, Stuff::Wood);
    let at = w.floor.idx(x, y);
    let cut = |w: &World| w.floor.things.iter().find(|t| crate::ground::dug(t) && w.floor.idx(t.x, t.y) == at).unwrap().t;
    assert_eq!(w.floor.stands_at([x, y, w.floor.ground[at] - gem_matter::GRAIN / 2.]).unwrap().0.of, of);

    w.lab_stand(x, y);
    w.lab_pick();
    w.sim.pitch = -std::f32::consts::FRAC_PI_2;
    let mut bombed = w.clone();
    let into = w.sim.pitch.sine().abs();
    let by = (w.digs_into(of) * into / (crate::masonry::stands(of) * DEEP)).smaller(AT_MOST);
    assert_ne!(by, (w.digs_into(w.underfoot(x, y).stuff) * into / (crate::masonry::stands(w.underfoot(x, y).stuff) * DEEP)).smaller(AT_MOST));
    assert!(w.floor_hewn(x, y, 1));
    assert_eq!(cut(&w), by, "the pick takes what its point met");
    assert!(!w.floor.walls.paving_cut(at, false).is_empty());
    let removed: i32 = w.floor.paving_cuts().flat_map(|(_, _, g)| g.iter()).map(|g| g[2]).sum();
    assert_eq!(w.grains.iter().filter(|g| g.stuff == of && g.stays()).count(), removed as usize);
    let restored = World::resume(&w.save_exact()).unwrap();
    assert_eq!(cut(&restored), by, "the cut is retained");
    assert_eq!(restored.grains.iter().filter(|g| g.stuff == of && g.stays()).count(), removed as usize);

    let reach = 2.;
    let height = bombed.floor.ground_at(x, y) + 1.;
    let push = bombed.shove(x, y, reach);
    let left = push.on(x, y).unwrap().hard - (bombed.floor.ground_at(x, y) - height).abs() / reach;
    let by = (FLOOR_BITE * left * left * crate::masonry::stands(Stuff::Stone) / crate::masonry::blast_stands(of)).smaller(FLOOR_BITE);
    bombed.blast_terrain(&push, height, Default::default());
    assert_eq!(cut(&bombed), by, "the blast pushes against the same material");
    assert!(!bombed.floor.walls.paving_cut(at, false).is_empty());
}
