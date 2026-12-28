//! The building itself is made of something. A wall keeps every mark that is put on it; some are cracked through already and
//! come down if they are hit hard enough. Everything that changes what is wall and what is not goes through `Floor::open_up`,
//! and whoever keeps a picture of the floor looks at `Floor::opened` to know that it is out of date.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::nav;
use crate::rng::Rng;
use crate::shove::Shove;
use crate::state::*;
use crate::tuning::{building::*, frame::LOOSENS};
use crate::support::{Load, On, Rest, rests};
use gem_matter::{Stuff, V};

/// The four faces of a wall, by the way they look out: east, south, west, north.
pub const SIDES: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// Something is out of a wall: which of the `SIDES`, how far along it (east or south, 0..1), how high in the world, how wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chip { pub side: u8, pub along: f32, pub h: f32, pub r: f32 }
crate::pack::pack!(Chip { side, along, h, r });
impl Chip {
    pub(crate) fn at(&self, x: i32, y: i32) -> (f32, f32, f32) {
        let (x, y) = (x as f32, y as f32);
        let s = SIDES[self.side as usize];
        if s.0 != 0 { (x + 0.5 + s.0 as f32 * 0.5, y + self.along, self.h) }
        else { (x + self.along, y + 0.5 + s.1 as f32 * 0.5, self.h) }
    }
}
/// How much of a cube as wide as its half a hole is.
const HALF_BALL: f32 = std::f32::consts::PI * 2. / 3.;
/// One tile of wall with marks on it.
#[derive(Clone, Debug, Default)]
pub struct Marked { pub x: i32, pub y: i32, pub chips: Vec<Chip> }
crate::pack::pack!(Marked { x, y, chips });
impl Marked {
    /// Whether something is out of the wall at a point in it, from any side.
    pub(crate) fn bitten(&self, (x, y, h): (f32, f32, f32)) -> bool {
        self.chips.iter().any(|c| {
            let at = c.at(self.x, self.y);
            (at.0 - x).hypotenuse(at.1 - y).hypotenuse(at.2 - h) < c.r
        })
    }
}

/// A tile of wall that will not last. `left` of `WALL_STANDS` is what it can still take; `room` whose ground it will be, or
/// -1, and `ground` how high that lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weak { pub x: i32, pub y: i32, pub room: i16, pub ground: f32, pub left: f32 }
crate::pack::pack!(Weak { x, y, room, ground, left });

/// What has lost its hold, on its way: which thing that has to do with, and the world time when it lands.
#[derive(Clone, Copy, Debug)]
pub struct Fall { pub thing: usize, pub x: f32, pub y: f32, pub at: f32, pub load: Load, /// It has let go, and is in the air.
    pub loose: bool }
crate::pack::pack!(Fall { thing, x, y, at, load, loose });

#[derive(Default, Clone)]
pub struct Building {
    pub marked: Vec<Marked>, pub weak: Vec<Weak>, pub falls: Vec<Fall>, /// Doors that have been hit or have been alight.
    pub leaves: Vec<crate::doors::Leaf>, /// Goes up with every mark, for whoever draws them.
    pub rev: u32, next: usize,
    /// The highest `rev` of any door's body that is gone: the next one goes on from there, so that whoever drew the old one sees it.
    pub leaf_rev: u32, /// What rests on what: see `support`.
    pub rests: Vec<Rest>, /// The roofs somebody has touched, and the tiles that have none any more: see `frame`.
    pub frames: Vec<crate::frame::Frame>, /// The same for the decks somebody can stand on.
    pub spans: Vec<crate::frame::Frame>, /// The joists, beams and ribs under the roofs somebody has touched: see `beams`.
    pub beams: Vec<crate::beams::Beams>, pub fallen: Vec<usize>, /// Tiles whose roof has cracked and held after all, and when one last did.
    pub held: Vec<usize>, pub eased: f32, pub crashed: f32,
}
// Both are for whoever draws them, and begin again, as the `rev` of every body does.
crate::pack::pack_on!(Building on floor { marked, weak, falls, next, rests, frames, beams, spans, fallen, held, eased, crashed } with { leaves } anew { rev: 0, leaf_rev: 0 });
impl Building {
    /// How far the joints between the slabs stand open over each tile whose roof is on its way down, in grains: the further, the sooner it goes.
    /// Where it held after all the mortar is out of them.
    pub fn parted(&self, now: f32) -> std::collections::BTreeMap<usize, u8> {
        let mut all: std::collections::BTreeMap<usize, u8> = self.held.iter().map(|i| (*i, 1)).collect();
        for f in &self.falls { if let Load::Bay(i) = f.load { all.insert(i, 1 + ((1. - (f.at - now) / crate::tuning::building::ROOF_WARNS).clamp(0., 0.99) * crate::tuning::paving::PARTS as f32) as u8); } }
        for i in &self.fallen { all.remove(i); }
        all
    }
    pub(crate) fn of(f: &Floor, rev: u32) -> Building { Building { marked: vec![], weak: if f.is_land() { f.cracked() } else { weak_spots(f) }, falls: vec![], leaves: vec![], rev: rev + 1, next: 0, leaf_rev: 0, rests: rests(f), frames: vec![], beams: vec![], spans: vec![], fallen: vec![], held: vec![], eased: -9., crashed: 0. } }
    pub(crate) fn sane(&self) -> bool { self.next < MARKED_MAX }
    pub fn weak_at(&self, x: i32, y: i32) -> Option<&Weak> { self.weak.iter().find(|w| (w.x, w.y) == (x, y)) }

    /// Another mark on a tile of wall. One in an old one makes that deeper; the longest untouched wall makes room for a new one.
    /// Says how much is out of the wall by it that was in it before, in cubic tiles.
    pub(crate) fn mark(&mut self, x: i32, y: i32, c: Chip) -> f32 {
        self.rev += 1;
        let k = self.marked.iter().position(|m| (m.x, m.y) == (x, y)).unwrap_or_else(|| {
            if self.marked.len() < MARKED_MAX { self.marked.push(Marked::default()); self.marked.len() - 1 } else { self.next = (self.next + 1) % MARKED_MAX; self.next }
        });
        let m = &mut self.marked[k];
        if (m.x, m.y) != (x, y) { *m = Marked { x, y, chips: vec![] }; }
        let far = |o: &Chip| if o.side == c.side { (o.along - c.along).hypotenuse(o.h - c.h) } else { f32::MAX };
        let full = m.chips.len() >= CHIPS_MAX;
        let grows = |o: &mut Chip| { let was = o.r.raised(3); o.r = (was + c.r.raised(3)).cube_root().smaller(CHIP_MOST); o.r.raised(3) - was };
        let near = m.chips.iter_mut().min_by(|a, b| far(a).against(&far(b)));
        HALF_BALL * match near {
            Some(o) if far(o) < o.r.larger(c.r) * 0.6 => grows(o),
            _ if !full => { m.chips.push(c); c.r.raised(3) }
            // No room for more holes: the nearest on that side grows, or the smallest of all goes.
            Some(o) if o.side == c.side => grows(o),
            _ => m.chips.iter_mut().min_by(|a, b| a.r.against(&b.r)).map_or(0., |o| { let was = o.r.raised(3); *o = c; (c.r.raised(3) - was).larger(0.) }),
        }
    }
}

/// Where a straight line meets a wall.
#[derive(Clone, Copy, Debug)]
pub struct Meets { pub x: i32, pub y: i32, pub side: u8, pub along: f32, pub far: f32 }
/// The face of wall that something going from (x, y) along `angle` meets within `reach`; a shut door is not one.
pub fn meets(f: &Floor, x: f32, y: f32, angle: f32, reach: f32) -> Option<Meets> {
    let far = nav::ray(f, x, y, angle, reach);
    if far >= reach { return None; }
    meets_at(f, x, y, angle, far)
}
pub(crate) fn meets_at(f: &Floor, x: f32, y: f32, angle: f32, far: f32) -> Option<Meets> {
    let (dx, dy) = (angle.cosine(), angle.sine());
    let (px, py) = (x + dx * far, y + dy * far);
    // It is on the line between two tiles, one way or the other: whichever it is nearer to.
    let (ex, ey) = ((px - px.round()).abs(), (py - py.round()).abs());
    let (tx, ty, side, along) = if ex < ey { (px.round() as i32 - (dx < 0.) as i32, py.floor() as i32, if dx > 0. { 2 } else { 0 }, py.rem_euclid(1.)) } else { (px.floor() as i32, py.round() as i32 - (dy < 0.) as i32, if dy > 0. { 3 } else { 1 }, px.rem_euclid(1.)) };
    is_wall(f, tx, ty).then_some(Meets { x: tx, y: ty, side, along, far })
}
/// A wall, or what passes for one until it is broken.
fn is_wall(f: &Floor, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= f.w || y >= f.h { return false; }
    let i = (y * f.w + x) as usize;
    f.tiles[i] == Tile::Wall || f.door_at[i] >= 0 && { let d = &f.doors[f.door_at[i] as usize]; d.kind == DoorKind::Crack && d.open == 0. }
}

/// The walls of a floor that are cracked through: where a passage or a room runs a stone or two from the next, and only
/// between places anyone can already walk to. No lock, no bars and no hidden wall has one beside it, so coming through is a
/// shorter way and never the only one. Drawn from the seed, after the floor and without touching how it is drawn.
pub fn weak_spots(f: &Floor) -> Vec<Weak> {
    let (w, h) = (f.w, f.h);
    let id = |x: i32, y: i32| (y * w + x) as usize;
    let inside = |x: i32, y: i32| x > 1 && y > 1 && x < w - 2 && y < h - 2;
    let reach = f.reachable(false);
    // What hangs on a wall holds it up, and nothing comes down near the stair.
    let mut keep = vec![false; f.tiles.len()];
    for t in f.things.iter().filter(|t| is_hung(t.kind)) {
        let (o, r) = (t.out(), if t.kind == ThingKind::Stairs { 3 } else { 0 });
        let (x, y) = ((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32);
        for y in y - r..=y + r { for x in x - r..=x + r { if inside(x, y) { keep[id(x, y)] = true; } } }
    }
    let stone = |x: i32, y: i32| inside(x, y) && f.tiles[id(x, y)] == Tile::Wall && !keep[id(x, y)]
        && (-1..=1).all(|b| (-1..=1).all(|a| { let i = id(x + a, y + b); f.tiles[i] != Tile::Void && f.door_at[i] < 0 }));
    let shut = |r: i16| r >= 0 && matches!(f.rooms[r as usize].kind, RoomKind::Vault | RoomKind::Secret | RoomKind::Arena | RoomKind::Trap | RoomKind::Boss | RoomKind::Landing);
    let ground = |x: i32, y: i32| inside(x, y) && { let i = id(x, y); f.tiles[i].open() && f.flags[i] & SOLID == 0 && reach[i] && !shut(f.room_at[i]) };
    // From an open tile at `p`, `thick` stones and an open tile again, along `d`; nothing open to either side of them.
    let through = |p: (i32, i32), d: (i32, i32)| -> Option<i32> {
        if !ground(p.0, p.1) { return None; }
        let thick = (1..=WALL_THICK).find(|k| ground(p.0 + d.0 * (k + 1), p.1 + d.1 * (k + 1)) && (1..=*k).all(|k| stone(p.0 + d.0 * k, p.1 + d.1 * k)))?;
        let (a, b) = (f.ground[id(p.0, p.1)], f.ground[id(p.0 + d.0 * (thick + 1), p.1 + d.1 * (thick + 1))]);
        ((a - b).abs() <= STEP).then_some(thick)
    };
    let mut all = vec![];
    for y in 2..h - 2 { for x in 2..w - 2 { for d in [(1, 0), (0, 1)] { if let Some(t) = through((x, y), d) { all.push(((x, y), d, t)); } } } }
    let mut rng = Rng::named(f.seed, &format!("weak{}", f.depth));
    rng.shuffle(&mut all);
    let (mut out, mut places): (Vec<Weak>, Vec<(i32, i32)>) = (vec![], vec![]);
    for (p, d, thick) in all {
        if places.len() >= WEAK_PLACES { break; }
        if places.iter().any(|q| (q.0 - p.0).abs().larger((q.1 - p.1).abs()) < WEAK_APART) { continue; }
        // As wide as a doorway where there is room for it, and only where it saves somebody a walk.
        let s = (d.1, d.0);
        let q = (p.0 + s.0, p.1 + s.1);
        let wide = if through(q, d) == Some(thick) { 2 } else { 1 };
        let far = id(p.0 + d.0 * (thick + 1), p.1 + d.1 * (thick + 1));
        if (f.steps((p.0 as f32 + 0.5, p.1 as f32 + 0.5))[far] as i32) < WEAK_SAVES { continue; }
        // The stones beside the gap have to stay stones.
        let ends = |k: i32| [-1, wide].iter().all(|e| { let (x, y) = (p.0 + d.0 * k + s.0 * e, p.1 + d.1 * k + s.1 * e); f.tiles[id(x, y)] == Tile::Wall });
        if !(1..=thick).all(ends) { continue; }
        places.push(p);
        for c in [p, q].into_iter().take(wide as usize) { for k in 1..=thick {
            let near = if k * 2 <= thick + 1 { 0 } else { thick + 1 };
            let from = id(c.0 + d.0 * near, c.1 + d.1 * near);
            out.push(Weak { x: c.0 + d.0 * k, y: c.1 + d.1 * k, room: f.room_at[from], ground: f.ground[from], left: WALL_STANDS });
        } }
    }
    out
}

impl Floor {
    /// The one way a wall stops being one. Feet, eyes, light, sound and the map all go by the tiles and the flags; whoever
    /// has worked something out from them compares the length of `opened`.
    pub(crate) fn open_up(&mut self, x: i32, y: i32, room: i16, ground: f32) {
        let i = (y * self.w + x) as usize;
        if !self.tiles[i].open() { (self.tiles[i], self.room_at[i], self.ground[i], self.ceil[i]) = (Tile::Floor, room, ground, if self.is_land() { crate::land::SKY } else { ground + DOOR_H }); }
        self.flags[i] = 0;
        self.opened.push(i);
    }
    /// And the one way a gap where a wall came down is a wall again. It counts as another change to whoever compares.
    pub(crate) fn close_up(&mut self, i: usize) {
        (self.tiles[i], self.room_at[i], self.flags[i]) = (Tile::Wall, -1, SOLID | OPAQUE);
        self.opened.push(i);
    }
}

impl World {
    /// Something hard meets a wall `h` above the ground in front of it.
    pub(crate) fn mar(&mut self, m: Meets, h: f32, force: f32) {
        self.wall_impact(m, h, force, 1., false, DUST_CRUSHED, 0.);
    }

    /// `wider`: how many times as much comes out at the place itself as a blow of that force takes.
    /// `fine`: the share of what comes loose that goes up as dust.
    /// `joints`: the share of it that goes on into the joints of what was laid, however shallow the scar. A ball spends itself where it lands.
    #[allow(clippy::too_many_arguments)]
    fn wall_impact(&mut self, m: Meets, h: f32, force: f32, wider: f32, cuts_grains: bool, fine: f32, joints: f32) {
        let s = SIDES[m.side as usize];
        let g = self.floor.ground_at((m.x + s.0) as f32 + 0.5, (m.y + s.1) as f32 + 0.5);
        let r = (CHIP * (force * wider).cube_root()).smaller(CHIP_MOST);
        let at = if s.0 != 0 { (m.x as f32 + 0.5 + s.0 as f32 * 0.53, m.y as f32 + m.along) } else { (m.x as f32 + m.along, m.y as f32 + 0.5 + s.1 as f32 * 0.53) };
        let cut = self.floor.cut_backing_stuff(m.x, m.y, m.side as usize, m.along, g + h);
        let (of, rgb) = cut.and_then(|of| Some((of, of.rgb()?))).unwrap_or_else(|| self.wall_of(at.0, at.1, h, s));
        let way = (s.1 as f32).arctangent2(s.0 as f32);
        let place = (at.0, at.1, h);
        let speed = 1. + 0.3 * force;
        let weak = self.building.weak_at(m.x, m.y).is_some();
        let yard = self.yard_grain_wall(m.x, m.y);
        let stone = self.grain_wall(m.x, m.y);
        let cave = self.floor.cave_rock_face(m.x, m.y, s);
        let abrasion = (stone || cave) && !cuts_grains && gem_matter::bank::brittle(of);
        let scar = if abrasion {
            let stands = crate::masonry::stands;
            WALL_SCAR * (stands(Stuff::Stone) / stands(of)).sqrt().smaller(1.)
        } else { 1. };
        let r = r * scar;
        let chip = Chip { side: m.side, along: m.along, h: g + h, r };
        if (cuts_grains || abrasion && r >= gem_matter::GRAIN) && stone && crate::crumbs::settles_as(of).is_some() {
            self.loosen_wall_grains(m.x, m.y, chip, (of, rgb), place, way, speed, fine);
        } else if !(cave || stone) {
            let out = self.building.mark(m.x, m.y, chip);
            let real = self.wall_yields((of, rgb), out, place, way, speed);
            self.flies_off(of, rgb, ((2.1 * (r / gem_matter::GRAIN).raised(3)) as u32).saturating_sub(real), place, Some(way), speed, 0.9);
        }
        self.strikes_fire(of, (at.0, at.1, h), Some(way), (0.05 * force).larger(crate::tuning::flakes::DULL_RING));
        self.strain(m.x, m.y, (-s.0, -s.1), V(at.0, at.1, chip.h), force);
        // Cave rock takes only the share that its shallow scar shows, and so does all that a ball hits. What was laid takes more of
        // a blow from the hand at its joints: all of a weight, and less of an edge.
        let work = force * if cave { scar.raised(3) } else { scar.raised(3).larger(joints) };
        if !weak && !yard && !(stone && of == Stuff::Gem && cuts_grains) && self.wall_gives(m.x, m.y) { self.wall_struck(m.x, m.y, m.side as usize, m.along, g + h, work); }
    }

    fn yard_grain_wall(&self, x: i32, y: i32) -> bool {
        self.floor.walls.plots.get((y * self.floor.w + x) as usize).is_some_and(|p| p.way == crate::tuning::bond::MEGALITHIC)
            && self.wall_gives(x, y)
    }

    pub(crate) fn grain_wall(&self, x: i32, y: i32) -> bool {
        self.floor.inside(x, y) && (self.building.weak_at(x, y).is_some() && !self.floor.is_land()
            || self.floor.built_in(x, y).is_some() && (self.breaks() || self.wall_gives(x, y))
            || self.floor.foothill_face(x, y).is_some_and(|(out, ..)| {
                let (a, b) = (x as f32 + 0.5 + out.0 as f32, y as f32 + 0.5 + out.1 as f32);
                !self.watery(a, b) && self.pools.at(a, b).is_none_or(|(of, _)| gem_matter::bank::rests(of).is_some())
            }))
    }

    #[allow(clippy::too_many_arguments)]
    fn loosen_wall_grains(&mut self, x: i32, y: i32, chip: Chip, (face, rgb): (gem_matter::Stuff, [u8; 3]), at: (f32, f32, f32), way: f32, speed: f32, fine: f32) {
        if chip.r <= 0. { return; }
        let mut counts = self.wall_grains(x, y, chip);
        let gems = std::mem::take(&mut counts[Stuff::Gem as usize]);
        if gems > 0 {
            let colour = if face == Stuff::Gem { rgb } else { crate::flakes::colour(Stuff::Gem) };
            let (x, y) = self.within(at.0, at.1);
            // The cut admitted these grains before any other spoil could take their places.
            self.wall_chips((Stuff::Gem, colour), gems, (x, y, at.2), way, speed, true);
        }
        for (of, n) in gem_matter::Stuff::ALL.into_iter().zip(counts).filter(|(_, n)| *n > 0) {
            let colour = if of == face { rgb } else { of.rgb().unwrap_or(rgb) };
            let n = n - self.wall_dusts(of, n, at, way, fine);
            self.wall_yields((of, colour), n as f32 * gem_matter::GRAIN.raised(3), at, way, speed);
        }
    }

    /// Of so many grains that came loose at a place, `at.2` over the ground, a share hangs in the air before it lies, if they are of a stuff
    /// that does. Says how many: they come down out of there.
    pub(crate) fn wall_dusts(&mut self, of: Stuff, n: u32, at: (f32, f32, f32), way: f32, share: f32) -> u32 {
        if crate::smoke::kind_of(of).and_then(crate::smoke::settles).is_none() { return 0; }
        let up = (n as f32 * share).smaller(DUST_MOST) as u32;
        if up > 0 {
            let (x, y) = self.within(at.0, at.1);
            self.billow(of, V(x, y, at.2), up as f32 / crate::tuning::gas::DUST_GRAINS, DUST_EACH, V(way.cosine() * DUST_FLUNG, way.sine() * DUST_FLUNG, 0.));
        }
        up
    }

    /// So much has come out of a wall, in cubic tiles, and no more or less than that is there now: a few chips fly, and whoever is quick
    /// has them as what they are; the rest lies at its foot. What does not crumble splinters, and is dust. Says how many fly.
    pub(crate) fn wall_yields(&mut self, (of, rgb): (Stuff, [u8; 3]), much: f32, at: (f32, f32, f32), way: f32, speed: f32) -> u32 {
        use gem_matter::GRAIN;
        let all = (much / GRAIN.raised(3)).round() as u32;
        let Some(into) = crate::crumbs::settles_as(of) else { return 0 };
        // In a hole that is not through yet there is no floor: it comes out on this side.
        let at = { let to = self.within(at.0, at.1); (to.0, to.1, at.2) };
        let n = if self.grains.len() < crate::tuning::ether::GRAINS_MAX / 2 { all.smaller(CHIPS_FLY) } else { 0 };
        self.pour(into, at.0, at.1, (all - n) as f32 * crate::crumbs::BIT);
        self.wall_chips((of, rgb), n, at, way, speed, false);
        n
    }

    pub(crate) fn wall_chips(&mut self, (of, rgb): (Stuff, [u8; 3]), n: u32, at: (f32, f32, f32), way: f32, speed: f32, keeps: bool) {
        // Dice of its own, by when and where: nothing else falls out differently for it, nor after a save.
        let mut d = Rng::named(self.seed ^ self.time.to_bits().wrapping_mul(0x9e37_79b1) ^ at.0.to_bits().rotate_left(8) ^ at.1.to_bits().rotate_left(16) ^ at.2.to_bits(), "chips");
        for _ in 0..n {
            let (a, v) = (way + d.between(-0.9, 0.9), speed * d.between(0.4, 1.));
            let g = crate::ether::Grain::chip(at, crate::ether::Mind::Fly, (a.cosine() * v, a.sine() * v, d.between(0.3, 1.4)), of, rgb);
            self.free(if keeps { g.splinter() } else { g });
        }
    }

    /// A blade that found nobody finds the building: a pillar in front of it, or the wall.
    pub(crate) fn hew(&mut self, damage: i32, reach: f32, thrust: bool) -> bool {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let far = nav::ray(&self.floor, x, y, face, reach + PILLAR_R);
        let along = |t: &Thing| { let (dx, dy) = (t.x - x, t.y - y); let k = dx * face.cosine() + dy * face.sine(); (k > 0. && k < far + if crate::map::is_set(t.kind) { 0.1 } else { 0. } && (dx * face.sine() - dy * face.cosine()).abs() < PILLAR_R).then_some(k) };
        if let Some((i, _)) = self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && (in_stone(t.kind) || holds_roof(t.kind))).filter_map(|(i, t)| Some((i, along(t)?))).min_by(|a, b| a.1.against(&b.1)) {
            let cut = self.aimed(face, thrust);
            self.chip_by_hand(i, damage, face, cut);
            self.checks_prop(i);
            return true;
        }
        // Who looks down strikes the floor, if that comes before the wall or the door.
        let hole = crate::masonry::ahead(&self.floor, x, y, face, reach);
        if let Some((tx, ty)) = self.floor_ahead(reach) && hole.is_none_or(|m| (tx - x).hypotenuse(ty - y) < m.far) { return self.floor_hewn(tx, ty, damage); }
        if self.roof_hewn(damage, reach) { return true; }
        if let Some(i) = self.meets_door(x, y, face, reach) {
            if self.player.blade_lit_until > self.time { let far = nav::ray(&self.floor, x, y, face, reach) + 0.1; self.ignite_by(x + face.cosine() * far, y + face.sine() * far, 0., crate::blame::Spark::You); }
            if self.bursts_door(i, face, far) { return true; }
            let cut = self.aimed(face, thrust);
            self.batter_by_hand(i, damage, face, cut);
            return true;
        }
        let Some(m) = hole.or_else(|| meets(&self.floor, x, y, face, reach)) else { return false };
        let h = (self.player.eyes() + self.sim.pitch.tangent() * m.far).clamp(0.1, 2.4);
        let (hx, hy) = (x + face.cosine() * (m.far - 0.05), y + face.sine() * (m.far - 0.05));
        // How deep it goes is for what the wall is made of; what the blow itself meets is the grain there, and that may be mortar.
        let (sx, sy) = SIDES[m.side as usize];
        let cut = self.floor.cut_backing_stuff(m.x, m.y, m.side as usize, m.along,
            self.floor.ground_at((m.x + sx) as f32 + 0.5, (m.y + sy) as f32 + 0.5) + h);
        let met = cut.unwrap_or_else(|| self.floor.shows_at(hx, hy, self.floor.ground_at(hx, hy) + h, (sx, sy)));
        let i = (m.y * self.floor.w + m.x) as usize;
        let of = if cut.is_some() || self.floor.rock_wall(i) || self.floor.foothill_face(m.x, m.y).is_some() { met }
            else { self.floor.walls.at(m.x, m.y).map_or_else(|| self.floor.faced(i), |w| w.of) };
        let mut goes = self.digs_into(of);
        let cracked = self.building.weak_at(m.x, m.y).is_some() || self.yard_grain_wall(m.x, m.y);
        if cracked { goes = goes.larger(1.); }
        let (mut cuts_grains, mut wider, mut fine) = (false, 1., DUST_CUT);
        if !self.sim.fist && self.grain_wall(m.x, m.y) {
            use gem_matter::breaks::Breaks;
            let force = self.sim.force.unwrap_or_else(|| self.wields());
            let how = if cracked { of } else { met }.breaks();
            let brittle = matches!(how, Breaks::Blocks | Breaks::Shatters);
            let crushes = brittle && force.blunt >= force.edge + force.point;
            cuts_grains = crushes || brittle && self.digs() > 0. || how == Breaks::Splinters && force.edge > force.blunt || how == Breaks::Gives;
            if crushes {
                fine = DUST_CRUSHED;
                let (dx, dy) = SIDES[m.side as usize];
                let into = (dx as f32 * face.cosine() + dy as f32 * face.sine()).abs();
                if cracked { goes += (CRACK_CRUSH * force.heft().sqrt() * into).smaller(1.); }
                // Sound stone is only crushed where it was struck. Its joints have no more to bear for that.
                else { wider += crate::tuning::arms::SOUND_CRUSH * force.heft() * into; }
            }
        }
        let force = self.sim.force.unwrap_or_else(|| self.wields());
        let joints = if self.sim.fist || force.blunt >= force.edge + force.point { 1. } else { EDGE_JOINTS };
        self.wall_impact(m, h, damage as f32 * goes, wider, cuts_grains, fine, joints);
        self.codex_saw(met, crate::codex::Trait::Blade, hx, hy);
        // Stone all the way: nothing is harder on an edge.
        if let Some(e) = &mut self.sim.edge { e.1 = 1.; }
        self.dug_at(m.x, m.y, of);
        self.struck_stuff(met, hx, hy, h, damage);
        self.meets_surface(met);
        true
    }

    /// A blast takes a bite out of every wall that it can see.
    pub(crate) fn blast(&mut self, push: &Shove, height: f32) {
        let ((x, y), radius) = (push.at, push.reach());
        let at = V(x, y, height);
        let (tx, ty, r) = (x.floor() as i32, y.floor() as i32, radius.ceil() as i32);
        let mut hit = vec![];
        for by in ty - r..=ty + r { for bx in tx - r..=tx + r { if is_wall(&self.floor, bx, by) { for (k, s) in SIDES.iter().enumerate() {
            let (cx, cy) = (bx as f32 + 0.5 + s.0 as f32 * 0.52, by as f32 + 0.5 + s.1 as f32 * 0.52);
            if self.floor.tile(cx, cy).open() && !is_wall(&self.floor, bx + s.0, by + s.1) && let Some(p) = push.on(cx, cy) { hit.push((bx, by, k as u8, p.hard)); }
        } } } }
        let all = hit.clone();
        for (bx, by, side, near) in hit {
            // Low down, where it lay, and ragged.
            for _ in 0..BLAST_CHIPS {
                let (along, up, k) = { let r = self.rng(); (r.between(0.05, 0.95), r.between(0.05, 0.5 + 1.3 * near), r.between(0.5, 1.)) };
                let s = SIDES[side as usize];
                let g = self.floor.ground_at((bx + s.0) as f32 + 0.5, (by + s.1) as f32 + 0.5);
                let chip = Chip { side, along, h: g + up, r: (CHIP * (BLAST * near * k).cube_root()).smaller(CHIP_MOST) };
                let at = if s.0 != 0 { (bx as f32 + 0.5 + s.0 as f32 * 0.53, by as f32 + along) } else { (bx as f32 + along, by as f32 + 0.5 + s.1 as f32 * 0.53) };
                let of = self.wall_of(at.0, at.1, up, s);
                let way = (s.1 as f32).arctangent2(s.0 as f32);
                let at = (at.0, at.1, up);
                if self.grain_wall(bx, by) {
                    if crate::crumbs::settles_as(of.0).is_some() { self.loosen_wall_grains(bx, by, chip, of, at, way, 2., DUST_BLAST); }
                } else if !self.floor.cave_rock_face(bx, by, s) {
                    let out = self.building.mark(bx, by, chip);
                    self.wall_yields(of, out, at, way, 2.);
                }
            }
            let s = SIDES[side as usize];
            self.strain(bx, by, (-s.0, -s.1), at, BLAST * near);
        }
        let mut blown = vec![];
        let mut struck = gem_matter::same::Seen::new();
        for (bx, by, ..) in all { if !blown.contains(&(bx, by)) && self.building.weak_at(bx, by).is_none() && self.wall_gives(bx, by) { blown.push((bx, by)); self.wall_blown(bx, by, x, y, radius, &mut struck); } }
    }

    /// A wall that is cracked through takes harm, and comes down when it has had enough; what is over goes `on` into the
    /// next. Sound stone does not care.
    pub(crate) fn strain(&mut self, x: i32, y: i32, on: (i32, i32), at: V, force: f32) {
        self.raps(x, y);
        self.support_shaken((y * self.floor.w + x) as usize, force);
        let Some(k) = self.building.weak.iter().position(|w| (w.x, w.y) == (x, y)) else { return };
        self.building.weak[k].left -= force;
        if self.building.weak[k].left > 0. { return; }
        let w = self.building.weak.swap_remove(k);
        self.wall_under(x, y);
        self.floor.open_up(x, y, w.room, w.ground);
        self.sim.gaps.push(w);
        self.sim.dirty = true;
        for m in self.building.marked.iter_mut().filter(|m| (m.x, m.y) == (x, y)) { m.chips.clear(); }
        self.building.rev += 1;
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        self.emit(Ev::WallFall, cx, cy, 0.);
        self.noise(cx, cy, FALL_HEARD, true);
        self.rain(cx, cy, 0.45, w.ground + DOOR_H, WALL_CRUMBS / 3);
        if self.floor.is_land() { self.floor.add_thing(ThingKind::Rubble, cx, cy, w.room.max(0) as usize); } else { self.wall_bursts(x, y, on, at, force); }
        self.hollow_opens(x, y);
        if w.left < 0. { self.strain(x + on.0, y + on.1, on, at, -w.left); }
    }

    /// Something that held up roof does not any more. The stone on its head comes down with it, and the rest of the roof has
    /// that much more to bear: see `frame`.
    pub(crate) fn give_way(&mut self, i: usize) {
        let t = &self.floor.things[i];
        if t.gone { return; }
        if crate::plot_work::shelter::figure(t).is_some() { return self.shelter_shore_goes(i); }
        let (x, y) = (t.x, t.y);
        self.snow_drops(i);
        self.frame_at(self.floor.idx(x, y));
        self.pier_falls(i);
        self.leaves_stump(i);
        self.floor.things[i].gone = true;
        self.unblock(x, y);
        self.support_gives(Rest { load: Load::Roof, on: On::Thing(i) });
    }

    /// What is on its way down trickles first, and then is there.
    pub(crate) fn building_step(&mut self, nearby: crate::links::NearbyFloors<'_>) {
        if self.building.falls.is_empty() { return; }
        let mut room = 2;
        for mut f in std::mem::take(&mut self.building.falls) {
            if !f.loose && self.mason_braces(f.x, f.y) { self.building.falls.push(f); continue; }
            if !f.loose && self.propped(f.x, f.y) {
                if let Load::Bay(tile) = f.load { self.bay_holds(&f, tile); }
                continue;
            }
            let Load::Bay(tile) = f.load else { if self.time >= f.at { self.support_lands(f); } else { self.building.falls.push(f); } continue };
            if f.loose && self.time >= f.at { self.bay_lands(&f, tile); continue; }
            if !f.loose && self.time >= f.at - LOOSENS {
                // The rest may have come to bear it after all.
                if !self.bay_goes(tile) { self.bay_holds(&f, tile); continue; }
                // So many a step, however many were to come down in it.
                if room > 0 {
                    room -= 1;
                    if self.bay_looses(tile, nearby) { continue; }
                    (f.loose, f.at) = (true, self.time + LOOSENS);
                }
            } else if !f.loose && (self.sim.beat + tile as u32).is_multiple_of(5) { self.rain(f.x, f.y, 0.5, self.floor.ceil[tile], 1); }
            self.building.falls.push(f);
        }
    }

    /// Stone that was up to `top` high comes down over `r` about a place, as loose grains worth nothing.
    pub(crate) fn rain(&mut self, x: f32, y: f32, r: f32, top: f32, n: usize) {
        use gem_matter::{GRAIN, lay};
        // From as high as the roof, unless a wall has just stood there: that comes down from its core.
        let roof = top >= self.floor.ceil_at(x, y) - 0.01 && !self.sim.gaps.iter().any(|w| (w.x, w.y) == (x.floor() as i32, y.floor() as i32));
        for _ in 0..n {
            let (a, d, h, out, k) = { let g = self.rng(); (g.between(-std::f32::consts::PI, std::f32::consts::PI), g.unit().sqrt() * r, g.unit(), g.between(0.2, 1.6), g.between(0.55, 1.1)) };
            let to = (x + a.cosine() * d, y + a.sine() * d);
            if !self.floor.tile(to.0, to.1).open() { continue; }
            // It comes down of the stuff and in the colours that were seen there, or lay behind them; `k` is how much of the light it takes.
            let look = self.floor.look_at(lay::Side::Ceiling, to.0, to.1);
            let was = if roof { lay::flat(lay::Side::Ceiling, look, to.0, to.1, 0) } else { lay::page(look, lay::Deep::Core).at((to.0 / GRAIN) as i32, (h * top / GRAIN) as i32) };
            let stuff = was.stuff();
            let rgb = was.rgb.map(|c| (c as f32 * k) as u8);
            self.free(crate::ether::Grain::dust(to.0, to.1, (h * top).larger(0.05), (a.cosine() * out, a.sine() * out, 0.), stuff, rgb));
        }
    }
}

#[test]
fn a_heavy_head_damages_the_real_blocks_of_a_cracked_wall() {
    use crate::data::Weapon;
    use gem_matter::breaks::Breaks;
    let (mut w, weak, side) = (0..12).find_map(|seed| {
        let w = World::lab_weak(seed);
        let f = &w.floor;
        let k = *w.building.weak.first()?;
        let i = (k.y * f.w + k.x) as usize;
        let side = SIDES.into_iter().find(|&(dx, dy)| {
            let j = ((k.y + dy) * f.w + k.x + dx) as usize;
            f.tiles[j].open() && f.flags[j] & SOLID == 0
        })?;
        matches!(f.faced(i).breaks(), Breaks::Blocks | Breaks::Shatters).then_some((w, k, side))
    }).expect("a generated brittle wall with a crack");
    w.lab_stand(weak.x as f32 + 0.5 + side.0 as f32, weak.y as f32 + 0.5 + side.1 as f32);
    w.player.face = (-side.1 as f32).arctangent2(-side.0 as f32);
    let hit = |mut w: World, weapon| {
        if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
        w.equip(weapon);
        assert!(w.hew(1, 1.5, false));
        w
    };
    let blade = hit(w.clone(), Weapon::Sword);
    let hammer = hit(w, Weapon::Maul);
    let left = |w: &World| w.building.weak_at(weak.x, weak.y).unwrap().left;
    assert!(left(&hammer) < left(&blade), "the heavier contact transfers more of the same swing into the crack");
    let sound = |w: &World| w.floor.walls.of.iter().flat_map(|wall| wall.blocks.iter()).map(|b| b.sound()).collect::<Vec<_>>();
    let struck = sound(&hammer);
    assert!(struck.iter().any(|&s| s < 1.), "the force reaches actual masonry");
    let back = World::save_unpack(&hammer.save_pack()).0.expect("the cracked wall saves");
    assert_eq!(sound(&back), struck);
}

#[test]
fn a_cracked_wall_loses_grains_before_it_loses_a_block() {
    use crate::data::Weapon;
    use gem_matter::{GRAIN, breaks::Breaks};
    let (mut w, at, m) = (0..20).find_map(|seed| {
        let w = World::lab_weak(seed);
        let k = *w.building.weak.first()?;
        let f = &w.floor;
        if !matches!(f.faced((k.y * f.w + k.x) as usize).breaks(), Breaks::Blocks | Breaks::Shatters) { return None; }
        SIDES.into_iter().enumerate().find_map(|(side, (dx, dy))| {
            let (x, y) = (k.x as f32 + 0.5 + dx as f32, k.y as f32 + 0.5 + dy as f32);
            if !f.tile(x, y).open() || f.flags[f.idx(x, y)] & SOLID != 0 { return None; }
            let at = [k.x as f32 + 0.5 + dx as f32 * (0.5 - GRAIN / 2.), k.y as f32 + 0.5 + dy as f32 * (0.5 - GRAIN / 2.), f.ground_at(x, y) + crate::tuning::EYE_H];
            f.stands_at(at)?;
            Some((at, Meets { x: k.x, y: k.y, side: side as u8, along: 0.5, far: 0.5 }))
        }).map(|(at, m)| (w, at, m))
    }).expect("a generated brittle crack");
    let (dx, dy) = SIDES[m.side as usize];
    w.lab_stand(m.x as f32 + 0.5 + dx as f32, m.y as f32 + 0.5 + dy as f32);
    w.player.face = (-dy as f32).arctangent2(-dx as f32);
    w.player.weapons.push(Weapon::Maul);
    w.equip(Weapon::Maul);
    let (piece, _) = w.floor.stands_at(at).unwrap();
    let near = [at[0], at[1], at[2] + GRAIN * 5.];
    let neighbour = w.floor.stands_at(near).expect("stone beside the cut").0;
    assert!(w.hew(1, 1.5, false));
    assert!(w.building.weak_at(m.x, m.y).is_some(), "the wall still stands");
    assert!(w.floor.stands_at(at).is_none(), "the struck grain is now empty");
    assert_eq!(w.floor.stands_at(near).unwrap().0.id, neighbour.id, "nearby grains stay put");
    let cut = w.floor.stands_in(at.map(|p| p - GRAIN / 4.), at.map(|p| p + GRAIN / 4.), false);
    assert!(cut.at(at).is_none(), "the volume survey sees the same empty grain");
    assert!(w.grains.iter().any(|g| g.stuff == piece.of), "the missing material came out of the wall");
    let back = World::save_unpack(&w.save_pack()).0.expect("the edited grains save");
    assert!(back.floor.stands_at(at).is_none());
    assert_eq!(back.floor.stands_at(near).unwrap().0.id, neighbour.id);
}

#[test]
fn a_pick_chips_a_generated_foothill_cave_and_keeps_the_cliff_cap() {
    use gem_matter::{GRAIN, breaks::Breaks};
    let (mut w, x, y, out, stair) = [crate::land::LAND, 5, 13, 34, 89].into_iter().find_map(|seed| {
        let w = World::above_with(seed, crate::Delver::ALL[0], 7);
        let f = &w.floor;
        let stair = f.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 1)?;
        let approach = f.steps(f.start);
        let from_stair = f.steps((stair.x, stair.y));
        let stair = f.idx(stair.x, stair.y);
        let found = (1..f.h - 1).find_map(|y| (1..f.w - 1).find_map(|x| {
            let (out, _, _) = f.foothill_face(x, y)?;
            let front = ((y + out.1) * f.w + x + out.0) as usize;
            if approach[front] == u16::MAX || from_stair[front] == u16::MAX || !w.grain_wall(x, y) { return None; }
            let at = (x as f32 + 0.5 + out.0 as f32, y as f32 + 0.5 + out.1 as f32);
            let z = f.ground_at(at.0, at.1) + crate::tuning::EYE_H - 0.1;
            let of = f.rock_at(x as f32 + 0.5 + out.0 as f32 * 0.45, y as f32 + 0.5 + out.1 as f32 * 0.45, z);
            matches!(of.breaks(), Breaks::Blocks | Breaks::Shatters).then_some((x, y, out))
        }))?;
        Some((w, found.0, found.1, found.2, stair))
    }).expect("a dry, reachable gallery cut into brittle rock");
    let (a, b) = (x as f32 + 0.5, y as f32 + 0.5);
    let at = (a + out.0 as f32, b + out.1 as f32);
    let tile = w.floor.idx(a, b);
    let front = w.floor.idx(at.0, at.1);
    let original = w.floor.clone();
    assert!(original.built_in(x, y).is_none());
    w.sets_down(at.0, at.1);
    w.lab_pick();
    let input = crate::Input { aim: Some((-out.1 as f32).arctangent2(-out.0 as f32)), ..Default::default() };
    let cut = |w: &World| w.floor.walls.removed_grains().find(|g| g[0].div_euclid(crate::bond::TILE) == x
        && g[1].div_euclid(crate::bond::TILE) == y).map(|g| g.map(|v| (v as f32 + 0.5) * GRAIN));
    for _ in 0..8 {
        if cut(&w).is_some() { break; }
        w.step(&crate::Input { attack: true, ..input });
        for _ in 0..60 { w.step(&input); }
    }

    let missing = cut(&w).expect("a swing of the pick removed a physical grain");
    assert!(original.stands_at(missing).is_some());
    let backing = [a, b, missing[2]];
    let cover = [a, b, original.ceil[front] + 0.5];
    let check = |w: &World| {
        assert!(w.floor.stands_at(missing).is_none());
        assert!(w.floor.stands_at(backing).is_some());
        assert!(w.floor.stands_at(cover).is_some());
        assert_eq!((w.floor.ceil[tile], w.floor.ceil[front], w.floor.over[front]),
            (original.ceil[tile], original.ceil[front], original.over[front]));
        assert_eq!(w.floor.tiles[tile], Tile::Wall);
        assert!(w.floor.steps(at)[stair] < u16::MAX);
    };
    check(&w);
    let back = World::resume(&w.save_exact()).expect("exact save keeps a foothill cave cut");
    check(&back);
}

#[test]
fn the_courtyard_masonry_chips_locally() {
    use crate::data::Weapon;
    use gem_matter::GRAIN;
    let mut w = World::lab_land(crate::land::LAND);
    let (x, y) = (47, 48);
    assert!(w.yard_grain_wall(x, y));
    w.lab_stand(48.5, 48.5);
    w.player.face = std::f32::consts::PI;
    w.player.weapons.push(Weapon::Maul);
    w.equip(Weapon::Maul);
    let h = w.floor.ground_at(48.5, 48.5) + crate::tuning::EYE_H;
    let hit = [48. - GRAIN * 0.5, 48.5, h];
    let deep = [48. - GRAIN * 6.5, 48.5, h];
    let before = w.floor.stands_at(deep).unwrap().0.id;
    assert!(w.floor.stands_at(hit).is_some());
    assert!(w.hew(1, 1.5, false));
    assert!(w.floor.stands_at(hit).is_none());
    assert_eq!(w.floor.stands_at(deep).unwrap().0.id, before);
}
