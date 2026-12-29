//! What is there and is not said. A hollow behind a wall, something inside something else, ore in the rock, and rooms where
//! something has happened. Nothing here is a marker: each of them is in the world as it says it is, and can be found by
//! striking, pushing, pouring, by watching a flame, or by looking at the map and wondering what is in between.
//!
//! All of it is drawn from the finished floor and a seed of its own, so a floor is the same with it or without, and nothing
//! the way down asks for is ever in it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::building::{SIDES, Weak};
use crate::data::roll_item;
use crate::ether::Grain;
use crate::map::*;
use crate::nav::clear;
use crate::place::Purpose;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::heat::THAWS;
use crate::tuning::secrets::*;
use gem_matter::{Figure, Meet, Stuff, bank, meet, plan};

mod mouth;
mod tales;
pub use mouth::{Likes, Mouth};
pub use tales::{Scene, Tale};

/// The number of a slip that has come down through a hole: neither a hollow here nor what the floor is known for.
pub(crate) const FROM_ABOVE: i32 = -2;
/// What somebody put away.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Gem, /// One more than the floor needs.
    Key, Item(i32), Charges(i32), /// Says where a hollow is: which of `Secrets::hollows`.
    Slip(usize), /// Only whoever was walled up there.
    Bones,
    /// Says where there is something to see: see `wonders`.
    Word }
crate::pack::pack_enum!(What { Gem, Key, Item(n), Charges(n), Slip(n), Bones, Word });

/// A room for nobody behind one thickness of wall. It is on no map, and nothing leads on from it.
#[derive(Clone, Debug)]
pub struct Hollow {
    pub seam: (i32, i32), /// From the seam into the room it can be struck from.
    pub out: (i32, i32), pub room: usize, pub cells: Vec<(i32, i32)>, pub holds: What,
    /// What has run into it.
    pub took: Vec<(Stuff, f32)>, pub open: bool, rung: f32, seeps: f32,
}
crate::pack::pack!(Hollow { seam, out, room, cells, holds, took, open, rung, seeps });
impl Hollow {
    /// Where the crack is, at the foot of the wall.
    pub fn crack(&self) -> (f32, f32) { (self.seam.0 as f32 + 0.5 + self.out.0 as f32 * 0.56, self.seam.1 as f32 + 0.5 + self.out.1 as f32 * 0.56) }
    /// Whether a wall is so near that it sounds hollow. Such a wall gives nothing but at the seam.
    pub fn beside(&self, x: i32, y: i32) -> bool { (self.seam.0 - x).abs().larger((self.seam.1 - y).abs()) <= 1 || self.cells.iter().any(|c| (c.0 - x).abs() + (c.1 - y).abs() <= 1) }
    /// How much more goes in, and whether anything does.
    fn room_for(&self) -> f32 { TAKES - self.took.iter().map(|t| t.1).sum::<f32>() }
    pub(crate) fn drinks(&self) -> bool { !self.open && self.room_for() > 0. }
    fn has(&self, s: Stuff) -> f32 { self.took.iter().filter(|t| t.0 == s).map(|t| t.1).sum() }
}
/// Something inside a thing. It is in no list of things until it is out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stowed { pub thing: usize, pub what: What }
crate::pack::pack!(Stowed { thing, what });
/// Ore in a wall, and the ether still in it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seam { pub thing: usize, pub left: f32 }
crate::pack::pack!(Seam { thing, left });
/// What a seam is of, by a thing's `n`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ore { Iron, Crystal, Gold, /// Rock that wants up. Nobody finds it in the ground: see `aloft`.
    Light, /// Crystal over a vein, cut and set by those who built the place. It shines for as long as there is ether behind it.
    Glim }
impl Ore {
    pub const ALL: [Ore; 5] = [Ore::Iron, Ore::Crystal, Ore::Gold, Ore::Light, Ore::Glim];
    /// What lies in the rock without anybody having laid a hand on it.
    const RAW: [Ore; 3] = [Ore::Iron, Ore::Crystal, Ore::Gold];
    pub fn of(t: &Thing) -> Ore { Ore::ALL[t.n.clamp(0, 4) as usize] }
    pub fn figure(self) -> Figure { [Figure::OreIron, Figure::OreCrystal, Figure::OreGold, Figure::OreLight, Figure::Glim][self as usize] }
}

/// Something in old ice, half out of it, on a tile of standing water. It is no thing of the floor's until the ice is gone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frozen { pub at: (f32, f32), pub room: usize, pub what: What }
crate::pack::pack!(Frozen { at, room, what });

#[derive(Clone, Default, Debug)]
pub struct Secrets {
    pub hollows: Vec<Hollow>, pub stowed: Vec<Stowed>, pub seams: Vec<Seam>, pub scenes: Vec<Scene>,
    pub frozen: Vec<Frozen>, pub mouth: Option<Mouth>,
}
crate::pack::pack!(Secrets { hollows, stowed, seams, scenes, frozen, mouth });
impl Secrets {
    pub fn inside(&self, thing: usize) -> Option<What> { self.stowed.iter().find(|s| s.thing == thing).map(|s| s.what) }
    /// Whether a fire has had everything in a room: nothing of wood is put up there afterwards.
    pub(crate) fn burnt(&self, room: i32) -> bool { self.scenes.iter().any(|s| s.tale == Tale::Charred && s.room as i32 == room) }
    /// Nothing in a room that tells something changes until somebody has seen it.
    pub(crate) fn keeps(&self, room: i32) -> bool { self.scenes.iter().any(|s| !s.seen && s.room as i32 == room) }
}

/// The side of a wall that somebody can stand in front of.
#[derive(Clone, Copy, Debug)]
struct Face { wall: (i32, i32), out: (i32, i32), front: (i32, i32), room: usize }
fn faces(f: &Floor, weak: &[Weak], of: impl Fn(RoomKind) -> bool) -> Vec<Face> {
    let id = |x: i32, y: i32| (y * f.w + x) as usize;
    let reach = f.reachable(false);
    let mut held = vec![false; f.tiles.len()];
    for t in f.things.iter().filter(|t| !t.gone) {
        held[f.idx(t.x, t.y)] = true;
        if is_hung(t.kind) { let o = t.out(); held[f.idx(t.x - o.0 * 0.55, t.y - o.1 * 0.55)] = true; }
    }
    let mut out = vec![];
    for y in 3..f.h - 3 { for x in 3..f.w - 3 {
        if f.tiles[id(x, y)] != Tile::Wall || held[id(x, y)] || weak.iter().any(|w| (w.x - x).abs().larger((w.y - y).abs()) < 3) { continue; }
        if (0..9).any(|k| f.door_at[id(x + k % 3 - 1, y + k / 3 - 1)] >= 0) { continue; }
        for s in SIDES {
            let i = id(x + s.0, y + s.1);
            if f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0 || !reach[i] || held[i] || f.room_at[i] < 0 { continue; }
            let room = f.room_at[i] as usize;
            if of(f.rooms[room].kind) { out.push(Face { wall: (x, y), out: s, front: (x + s.0, y + s.1), room }); }
        }
    } }
    out
}

/// Where a floor is hollow, what is inside what, and what runs through its walls: the things of the seams are not on the floor
/// yet. `busy`: rooms that have something else to say.
pub fn hide(f: &Floor, weak: &[Weak], busy: &[usize]) -> (Vec<Hollow>, Vec<Stowed>, Vec<Thing>) {
    let mut rng = Rng::named(f.seed, &format!("secret{}", f.depth));
    let d = f.depth.clamp(1, 3) as usize - 1;
    let id = |x: i32, y: i32| (y * f.w + x) as usize;
    let mut all = faces(f, weak, |k| matches!(k, RoomKind::Normal | RoomKind::Treasure));
    rng.shuffle(&mut all);

    // Solid all round, so that nothing leads on from it and no room is let into another; and with a place that is on the map
    // not far behind, so that the map has a thickness in it that wants explaining.
    let solid = |x: i32, y: i32| x > 2 && y > 2 && x < f.w - 3 && y < f.h - 3 && (0..9).all(|k| { let i = id(x + k % 3 - 1, y + k / 3 - 1); !f.tiles[i].open() && f.door_at[i] < 0 });
    let lies = crate::flow::lies(f);
    let mut found: Vec<((bool, bool), Hollow)> = vec![];
    for a in all.iter().filter(|a| f.made_of(a.room).is_none() && !busy.contains(&a.room)) {
        let into = (-a.out.0, -a.out.1);
        let first = (a.wall.0 + into.0, a.wall.1 + into.1);
        if !solid_but(f, first, a) { continue; }
        let mut cells = vec![first];
        let side = (into.1, into.0);
        if let Some(c) = [into, side, (-side.0, -side.1)].into_iter().map(|s| (first.0 + s.0, first.1 + s.1)).find(|c| solid(c.0, c.1)) { cells.push(c); }
        let flanked = (2..=FLANKED).any(|k| { let (x, y) = (first.0 + into.0 * k, first.1 + into.1 * k); x > 0 && y > 0 && x < f.w && y < f.h && f.tiles[id(x, y)].open() });
        if !flanked { continue; }
        let flame = f.things.iter().any(|t| !t.gone && (t.kind == ThingKind::Torch || t.kind == ThingKind::Brazier && t.on) && (t.x - a.front.0 as f32 - 0.5).hypotenuse(t.y - a.front.1 as f32 - 0.5) < DRAWS * 0.8);
        // Where the floor falls away, some of what is spilt runs off before the crack has drawn it in, and tells less.
        let runs = (0..9).any(|k| { let i = id(a.front.0 + k % 3 - 1, a.front.1 + k / 3 - 1); f.tiles[i].open() && !lies[i] });
        found.push(((runs, !flame), Hollow { seam: a.wall, out: a.out, room: a.room, cells, holds: What::Bones, took: vec![], open: false, rung: -9., seeps: -9. }));
    }
    found.sort_by_key(|h| h.0);
    let mut hollows: Vec<Hollow> = vec![];
    for (_, h) in found { if hollows.len() < HOLLOWS[d] && hollows.iter().all(|o| (o.seam.0 - h.seam.0).abs().larger((o.seam.1 - h.seam.1).abs()) >= APART) { hollows.push(h); } }

    let mut gems = 0;
    let mut stuff = |rng: &mut Rng, slips: usize| {
        let r = rng.unit();
        let gem = r < 0.3 && gems < GEMS;
        gems += gem as usize;
        if gem { What::Gem } else if r < 0.5 { What::Item(roll_item(rng, f.depth) as i32) } else if r < 0.78 { What::Charges(rng.int(1, 3)) } else if r < 0.9 && slips > 0 { What::Slip(rng.int(0, slips as i32 - 1) as usize) } else { What::Key }
    };
    for h in &mut hollows { h.holds = if rng.chance(0.15) { What::Bones } else { stuff(&mut rng, 0) }; }

    // Inside what stands about: stone before wood, for wood is broken for its own sake.
    let reach = f.reachable(false);
    let by = |t: &Thing| SIDES.iter().any(|s| reach[f.idx(t.x + s.0 as f32, t.y + s.1 as f32)]);
    let mut holders: Vec<&Thing> = f.things.iter().filter(|t| !t.gone && matches!(t.kind, ThingKind::Statue | ThingKind::Pillar | ThingKind::Crate | ThingKind::Barrel) && f.rooms[t.room].kind == RoomKind::Normal && !busy.contains(&t.room) && by(t)).collect();
    rng.shuffle(&mut holders);
    holders.sort_by_key(|t| match t.kind { ThingKind::Statue => 0, ThingKind::Pillar if t.id % 3 == 0 => 0, ThingKind::Pillar => 2, _ => 1 });
    let mut stowed: Vec<Stowed> = vec![];
    for t in holders {
        if stowed.len() >= STOWS[d] { break; }
        // One of a kind to a room, and not two in two pillars side by side.
        if stowed.iter().any(|s| { let o = &f.things[s.thing]; o.room == t.room || o.kind == t.kind && stowed.iter().filter(|s| f.things[s.thing].kind == t.kind).count() > 1 }) { continue; }
        stowed.push(Stowed { thing: t.id, what: stuff(&mut rng, hollows.len()) });
    }

    // Ore has reasons to be where it is.
    let deepest = f.rooms.iter().map(|r| r.dist).max().unwrap_or(1).max(1) as f32;
    let mut lodes: Vec<Thing> = vec![];
    // In a flooded hill only the remaining veins can reach a dry face.
    let hill = crate::hill::Hill::of(f.seed);
    let exposed = if hill == crate::hill::Hill::Wet { hill.lodes(crate::tuning::nature::LODES[d]) } else { SEAMS[d] };
    let turn = rng.int(0, 2) as usize;
    let spot = |a: &Face| (a.wall.0 as f32 + 0.5, a.wall.1 as f32 + 0.5);
    let bare = |lodes: &[Thing], a: &Face| {
        let (x, y) = spot(a);
        !busy.contains(&a.room) && hollows.iter().all(|h| (h.seam.0 - a.wall.0).abs().larger((h.seam.1 - a.wall.1).abs()) > 2)
            && lodes.iter().all(|t| (t.x - x).abs().larger((t.y - y).abs()) >= SEAMS_APART as f32)
    };
    // Those who dug had found what there is, so up to half of it is where they were.
    let mine = |lodes: &[Thing]| -> Vec<&Face> { let of = |r: usize| f.site(r).purpose == Purpose::Mine; if lodes.iter().filter(|t| of(t.room)).count() >= SEAMS[d] / 2 { vec![] } else { all.iter().filter(|a| of(a.room) && bare(lodes, a)).collect() } };
    let mut lay = |lodes: &mut Vec<Thing>, ore: Ore, fit: Vec<&Face>| {
        // Of those places, where the ground has most of what is in it.
        let Some(a) = f.nature.pick(&mut rng, fit.iter().map(|a| (a.front.0 as f32 + 0.5, a.front.1 as f32 + 0.5)), crate::nature::figure_wants(ore.figure()), crate::tuning::nature::SEAMED).map(|i| fit[i]) else { return };
        let ((x, y), (dx, dy)) = (spot(a), (a.out.0 as f32, a.out.1 as f32));
        lodes.push(Thing { id: 0, kind: ThingKind::Ore, x: x + dx * 0.52, y: y + dy * 0.52, room: a.room, solid: false, on: false, state: 0, t: 0., n: ore as i32, v: 0, goods: Goods::None, puzzle: Puzzle::None, gone: false, face: dy.arctangent2(dx) });
    };
    for k in 0..SEAMS[d] * 3 {
        if lodes.len() >= exposed { break; }
        // The three that every floor has. The fourth is laid nowhere yet.
        let ore = Ore::RAW[(k + turn) % 3];
        let there: Vec<&Face> = all.iter().filter(|a| { let (x, y) = spot(a); bare(&lodes, a) && in_ground(f, ore, x, y, a.room, deepest) }).collect();
        if there.is_empty() { continue; }
        let dug = mine(&lodes);
        lay(&mut lodes, ore, if dug.is_empty() { there } else { dug });
    }
    // Where the ground has none for them, they had come upon some all the same. Not gold: that is nowhere near the way in.
    if lodes.len() < exposed && !lodes.iter().any(|t| f.site(t.room).purpose == Purpose::Mine) { let dug = mine(&lodes); lay(&mut lodes, Ore::ALL[turn % 2], dug); }
    (hollows, stowed, lodes)
}
/// The stone behind a face, with nothing open about it but what is in front of the face.
fn solid_but(f: &Floor, c: (i32, i32), a: &Face) -> bool {
    c.0 > 2 && c.1 > 2 && c.0 < f.w - 3 && c.1 < f.h - 3 && (0..9).all(|k| { let i = ((c.1 + k / 3 - 1) * f.w + c.0 + k % 3 - 1) as usize; !f.tiles[i].open() && f.door_at[i] < 0 }) && f.tiles[(a.wall.1 * f.w + a.wall.0) as usize] == Tile::Wall
}
/// Whether this is a place for such an ore: iron where it is or was hot, crystal by standing water, gold only far in, on the
/// lower floors. In a mine is whatever they dug for.
pub fn belongs(f: &Floor, ore: Ore, x: f32, y: f32, room: usize, deepest: f32) -> bool { f.site(room).purpose == Purpose::Mine || in_ground(f, ore, x, y, room, deepest) }
fn in_ground(f: &Floor, ore: Ore, x: f32, y: f32, room: usize, deepest: f32) -> bool {
    match ore {
        // Only the heart of a vein reaches the upper rock. A forge still marks a find.
        Ore::Iron => f.rooms[room].biome == Biome::Ember && (f.depth > 1 || f.nature.at(x, y, crate::nature::Bent::Ore) >= crate::tuning::hill::IRON)
            || f.things.iter().any(|t| t.kind == ThingKind::Forge && (t.x - x).hypotenuse(t.y - y) < BY_HEAT),
        Ore::Crystal => { let r = BY_WATER as i32; (-r..=r).any(|b| (-r..=r).any(|a| (a as f32).hypotenuse(b as f32) < BY_WATER && x + (a as f32) > 0. && y + (b as f32) > 0. && f.tile(x + a as f32, y + b as f32) == Tile::Water)) }
        Ore::Gold => f.depth > 1 && f.rooms[room].dist as f32 >= deepest * FAR_IN,
        Ore::Glim => true,
        // Not in the ground here: see `tuning::aloft::LAID`.
        Ore::Light => false,
    }
}
/// Where those who built the place set their lights: where one comes in, where one goes down, and in every other room between.
/// With dice of their own, and away from whatever else is in a wall.
fn glims(f: &Floor, weak: &[Weak], hollows: &[Hollow], lodes: &[Thing], busy: &[usize]) -> Vec<Thing> {
    let mut rng = Rng::named(f.seed, &format!("glim{}", f.depth));
    let mut all = faces(f, weak, |k| !matches!(k, RoomKind::Secret | RoomKind::Vault | RoomKind::Shop));
    all.retain(|a| hollows.iter().all(|h| (h.seam.0 - a.wall.0).abs().larger((h.seam.1 - a.wall.1).abs()) > 2)
        && lodes.iter().chain(f.things.iter().filter(|t| !t.gone && is_hung(t.kind))).all(|t| (t.x - a.wall.0 as f32 - 0.5).abs().larger((t.y - a.wall.1 as f32 - 0.5).abs()) > 1.6));
    rng.shuffle(&mut all);
    let way = way_down(f);
    let mut out: Vec<Thing> = vec![];
    let mut dark = GLIMS_APART;
    // The tiles one sees a light there from.
    let shown = |a: &Face| {
        let (cx, cy) = a.front;
        let (across, down) = ((cx - GLIM_SEEN).max(0)..(cx + GLIM_SEEN + 1).smaller(f.w), (cy - GLIM_SEEN).max(0)..(cy + GLIM_SEEN + 1).smaller(f.h));
        down.flat_map(|y| across.clone().map(move |x| (x, y))).filter(|&(x, y)| f.tiles[(y * f.w + x) as usize].open() && clear(f, x as f32 + 0.5, y as f32 + 0.5, cx as f32 + 0.5, cy as f32 + 0.5, false)).map(|(x, y)| (y * f.w + x) as usize).collect::<Vec<_>>()
    };
    let mut seen = vec![false; f.tiles.len()];
    for (k, r) in way.iter().enumerate() {
        let ends = k == 0 || k + 1 == way.len();
        // The first of them hangs there whatever has happened in the room: the next may be a shop, which has none.
        if !ends && (dark < GLIMS_APART || busy.contains(r) && !out.is_empty()) { dark += 1; continue; }
        // Near the middle of a wall, where it shows from most of the room.
        let q = &f.rooms[*r];
        let off = |a: &&Face| ((a.front.0 - q.x - q.w / 2).abs().smaller((a.front.1 - q.y - q.h / 2).abs()), a.wall.0 + a.wall.1 * f.w);
        // And from nowhere is another in view with it, nor is it from where a run begins: two at once are more light than a way
        // needs, and each costs a weak device dear.
        let alone = |a: &&Face| { let from = shown(a); from.iter().all(|i| !seen[*i]) && !(f.depth == 1 && clear(f, f.start.0, f.start.1, a.front.0 as f32 + 0.5, a.front.1 as f32 + 0.5, false)) };
        let Some(a) = all.iter().filter(|a| a.room == *r).filter(alone).min_by_key(off) else { dark += 1; continue };
        for i in shown(a) { seen[i] = true; }
        dark = 0;
        let (dx, dy) = (a.out.0 as f32, a.out.1 as f32);
        out.push(Thing { id: 0, kind: ThingKind::Glim, x: a.wall.0 as f32 + 0.5 + dx * 0.52, y: a.wall.1 as f32 + 0.5 + dy * 0.52, room: *r, solid: false, on: false, state: 0, t: 0., n: Ore::Glim as i32, v: 0, goods: Goods::None, puzzle: Puzzle::None, gone: false, face: dy.arctangent2(dx) });
    }
    out
}
/// The rooms from the way in to the stairs, by the fewest doors.
pub fn way_down(f: &Floor) -> Vec<usize> {
    let (Ok(from), Ok(to)) = (usize::try_from(f.room_of(f.start.0, f.start.1)), usize::try_from(f.room_of(f.exit.0, f.exit.1))) else { return vec![] };
    let mut by = vec![usize::MAX; f.rooms.len()];
    let mut next = std::collections::VecDeque::from([to]);
    by[to] = to;
    while let Some(r) = next.pop_front() { for &o in &f.rooms[r].links { if by[o] == usize::MAX && f.rooms[o].kind != RoomKind::Secret { by[o] = r; next.push_back(o); } } }
    if by[from] == usize::MAX { return vec![from, to]; }
    let mut way = vec![from];
    while *way.last().unwrap() != to { way.push(by[*way.last().unwrap()]); }
    way
}
/// What there is to be had out of a seam.
fn rich(s: Stuff) -> bool { matches!(s, Stuff::Gold | Stuff::Gem) }
/// Runs, and is not standing hard or on fire.
fn runs(s: Stuff) -> bool { let r = s.row(); r.flow.is_some() && r.warmth.melts.is_none() && !bank::sears(s) && bank::rests(s).is_none() }

impl World {
    /// Before anybody has set foot on the floor, and after everything else is where it belongs.
    pub(crate) fn hide_secrets(&mut self) {
        self.secrets = Secrets::default();
        if self.depth > crate::tuning::FLOORS { return; }
        self.tell_tales();
        // Nor is anything walled up, stowed or dug for in an odd place: that has its own to tell.
        let busy: Vec<usize> = self.secrets.scenes.iter().map(|s| s.room).chain(self.odds.here.iter().flat_map(|h| h.rooms.iter().copied())).collect();
        let (hollows, stowed, lodes) = hide(&self.floor, &self.building.weak, &busy);
        // Rock that has a hole behind it has a face there too.
        for h in &hollows { for c in &h.cells { for k in 0..9 {
            let i = ((c.1 + k / 3 - 1) * self.floor.w + c.0 + k % 3 - 1) as usize;
            if self.floor.tiles[i] == Tile::Void { self.floor.tiles[i] = Tile::Wall; }
        } } }
        (self.secrets.hollows, self.secrets.stowed) = (hollows, stowed);
        self.flow_turns();
        let set = glims(&self.floor, &self.building.weak, &self.secrets.hollows, &lodes, &busy);
        for t in lodes.into_iter().chain(set) {
            let id = self.floor.things.len();
            self.secrets.seams.push(Seam { thing: id, left: WORTH[t.n as usize] });
            self.floor.things.push(Thing { id, ..t });
        }
        self.tell_of_digging();
        self.tell_followed();
        self.archive_knows();
        self.lay_mouth(&busy);
        self.freeze_in();
    }

    // ------------------------------------------------------------ in the ice
    /// Standing water with something in it that froze long ago, away from anything warm. What the room is for is nothing to ice.
    fn freeze_in(&mut self) {
        let mut rng = Rng::named(self.floor.seed, &format!("ice{}", self.floor.depth));
        let f = &self.floor;
        let reach = f.reachable(false);
        let mut wet: Vec<(f32, f32, usize)> = (0..f.tiles.len()).filter(|&i| f.tiles[i] == Tile::Water && reach[i] && f.room_at[i] >= 0).filter_map(|i| {
            let (x, y, room) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5, f.room_at[i] as usize);
            let warm = f.things.iter().any(|t| !t.gone && matches!(t.kind, ThingKind::Torch | ThingKind::Brazier | ThingKind::Cauldron | ThingKind::Forge) && (t.x - x).hypotenuse(t.y - y) < THAWS + 1.);
            let held = f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i) || self.mobs.iter().any(|m| m.walks() && (m.x - x).hypotenuse(m.y - y) < ICE_R + 0.5);
            (!warm && !held && f.made_of(room) != Some(crate::made::Made::Icehouse) && !self.secrets.keeps(room as i32)).then_some((x, y, room))
        }).collect();
        if wet.is_empty() || !rng.chance(ICED) { return; }
        rng.shuffle(&mut wet);
        let (x, y, room) = wet[0];
        let gems = self.secrets.hollows.iter().map(|h| &h.holds).chain(self.secrets.stowed.iter().map(|s| &s.what)).filter(|w| **w == What::Gem).count();
        let what = if gems < GEMS && rng.chance(0.4) { What::Gem } else if rng.chance(0.5) { What::Item(roll_item(&mut rng, self.floor.depth) as i32) } else { What::Key };
        self.secrets.frozen.push(Frozen { at: (x, y), room, what });
        let (k, n) = (1. / crate::tuning::wet::CELLS as f32, 8);
        for j in -n..n { for i in -n..n {
            let (cx, cy) = (x + (i as f32 + 0.5) * k, y + (j as f32 + 0.5) * k);
            let ragged = ICE_R * (0.6 + 0.4 * self.pools.whim(cx, cy));
            if (cx - x).hypotenuse(cy - y) < ragged && self.floor.tile(cx, cy) == Tile::Water { self.pools.skin_over(cx, cy, Stuff::Ice); }
        } }
        self.stays_cold();
    }
    /// Old ice is cold right through, and no air thaws it: a flame has to. What was in it is out once none of it is left there.
    fn stays_cold(&mut self) {
        let ice = |s: Stuff| s.row().warmth.melts.is_some();
        let mut k = 0;
        while k < self.secrets.frozen.len() {
            let f = self.secrets.frozen[k];
            let warm = self.about(f.at.0, f.at.1) > bank::AIR;
            let mut left = false;
            for i in 0..self.pools.cells.len() {
                let p = self.pools.spot(self.pools.cells[i].at);
                let c = &mut self.pools.cells[i];
                if !ice(c.stuff) { continue; }
                let d = (p.0 - f.at.0).hypotenuse(p.1 - f.at.1);
                left |= d < ICE_HOLDS;
                if !warm && d < ICE_R { c.warm = crate::tuning::heat::FROST; }
            }
            if left { k += 1; continue; }
            self.secrets.frozen.swap_remove(k);
            self.leave(f.what, f.at.0, f.at.1, f.room);
        }
    }

    // ------------------------------------------------------------ hollow places
    /// A wall has been struck. Beside a hollow it does not sound like stone, and on it the crack shows from then on.
    pub(crate) fn raps(&mut self, x: i32, y: i32) {
        for k in 0..self.secrets.hollows.len() {
            let h = &self.secrets.hollows[k];
            if h.open { continue; }
            let own = h.seam == (x, y);
            if !h.beside(x, y) { continue; }
            let (crack, seam, quiet) = (h.crack(), h.seam, self.time - h.rung < 0.15);
            let at = if own { crack } else { (x as f32 + 0.5, y as f32 + 0.5) };
            if !quiet {
                self.secrets.hollows[k].rung = self.time;
                self.events.push(Event { kind: Ev::Hollow, x: at.0, y: at.1, h: 1.1, n: if own { 1. } else { BESIDE }, ..Default::default() });
                if own { self.rain(crack.0, crack.1, 0.2, 1.8, TRICKLE); }
            }
            if own && self.building.weak_at(x, y).is_none() {
                let g = self.floor.bare_at(crack.0, crack.1);
                self.building.weak.push(Weak { x: seam.0, y: seam.1, room: self.secrets.hollows[k].room as i16, ground: g, left: self.thin(k) });
                self.building.rev += 1;
            }
        }
    }
    /// What the wall of a hollow still takes: less if somebody has been at it before.
    fn thin(&self, k: usize) -> f32 { if self.secrets.scenes.iter().any(|s| s.tale == Tale::Dug && s.at == self.secrets.hollows[k].crack()) { THIN * 0.5 } else { THIN } }
    /// A wall is down. If there was a hollow behind it, there is a hole there now, and what was in it.
    pub(crate) fn hollow_opens(&mut self, x: i32, y: i32) {
        let Some(k) = self.secrets.hollows.iter().position(|h| !h.open && h.seam == (x, y)) else { return };
        self.secrets.hollows[k].open = true;
        let h = self.secrets.hollows[k].clone();
        let g = self.floor.bare_at(h.crack().0, h.crack().1);
        for c in &h.cells { self.floor.open_up(c.0, c.1, h.room as i16, g); }
        self.sim.dirty = true;
        let c = h.cells[h.cells.len() - 1];
        let (cx, cy) = (c.0 as f32 + 0.5, c.1 as f32 + 0.5);
        let bones = self.floor.add_thing(ThingKind::Bones, cx, cy, h.room);
        bones.v = (x + y) as u8 % 4;
        self.leave(h.holds, cx, cy, h.room);
        for (s, much) in h.took { self.pour(s, h.cells[0].0 as f32 + 0.5, h.cells[0].1 as f32 + 0.5, much); }
    }
    /// For `scene`: a tile that somebody had opened is one of a hollow. It was a hole all along and no stone came out of it; what
    /// was in there is written down with everything else.
    pub(crate) fn hollow_was_open(&mut self, x: i32, y: i32) -> bool {
        let Some(k) = self.secrets.hollows.iter().position(|h| h.seam == (x, y) || h.cells.contains(&(x, y))) else { return false };
        self.secrets.hollows[k].open = true;
        let (room, c) = (self.secrets.hollows[k].room as i16, self.secrets.hollows[k].crack());
        let g = self.floor.bare_at(c.0, c.1);
        self.floor.open_up(x, y, room, g);
        true
    }
    /// Which way the air goes here, and how much of it, 0 to 1: into the nearest crack that has a hole behind it.
    pub fn draught(&self, x: f32, y: f32) -> (f32, f32) {
        if let Some(way) = self.haven_leaks(x, y) { return way; }
        // And so does the joint of a wall that is a door, on the side one stands on.
        let doors = self.floor.doors.iter().filter(|d| d.kind == DoorKind::Crack && d.open == 0.).map(|d| { let c = d.center(); let k = |a: f32, b: f32| if a < b { -0.56 } else { 0.56 }; if d.across { (c.0 + k(x, c.0), c.1) } else { (c.0, c.1 + k(y, c.1)) } });
        self.secrets.hollows.iter().filter(|h| !h.open).map(|h| h.crack()).chain(doors).filter_map(|c| {
            let (dx, dy) = (c.0 - x, c.1 - y);
            let d = dx.hypotenuse(dy).larger(0.05);
            (d < DRAWS && clear(&self.floor, x, y, c.0, c.1, false)).then(|| (d, (dx / d * (1. - d / DRAWS).sqrt(), dy / d * (1. - d / DRAWS).sqrt())))
        }).min_by(|a, b| a.0.against(&b.0)).map_or((0., 0.), |a| a.1)
    }
    /// What is spilt beside a crack runs to it and is gone: it is behind the wall.
    fn seeps(&mut self) {
        for k in 0..self.secrets.hollows.len() {
            let h = &self.secrets.hollows[k];
            if h.open { continue; }
            let c = h.crack();
            let drinks = h.drinks();
            if h.has(Stuff::Oil) >= BURSTS && self.hot(h.seam.0 as f32 + 0.5 + h.out.0 as f32, h.seam.1 as f32 + 0.5 + h.out.1 as f32) {
                // It has found its own way in.
                let (seam, out, first) = (h.seam, h.out, h.cells[0]);
                let by = self.lit_by(seam.0 + out.0, seam.1 + out.1);
                let at = gem_matter::V(c.0, c.1, self.floor.ground_at(c.0, c.1));
                self.strain(seam.0, seam.1, (-out.0, -out.1), at, THIN);
                self.ignite_by(first.0 as f32 + 0.5, first.1 as f32 + 0.5, 0., by);
                continue;
            }
            if !drinks || self.pools.cells.is_empty() { continue; }
            let mut near: Vec<(u32, Stuff, f32, f32)> = self.pools.cells.iter().filter(|p| runs(p.stuff)).filter_map(|p| { let s = self.pools.spot(p.at); let d = (s.0 - c.0).hypotenuse(s.1 - c.1); (d < RUNS_FROM).then_some((p.at, p.stuff, p.deep, d)) }).collect();
            near.retain(|n| { let s = self.pools.spot(n.0); clear(&self.floor, s.0, s.1, c.0, c.1, false) });
            near.sort_by(|a, b| a.3.against(&b.3).then(a.0.cmp(&b.0)));
            let mut sunk = 0.;
            for (at, stuff, deep, d) in near {
                if d < 0.42 {
                    let n = deep.smaller(SINKS);
                    self.pools.lift(at, n);
                    sunk += n;
                    match self.secrets.hollows[k].took.iter_mut().find(|t| t.0 == stuff) { Some(t) => t.1 += n, None => self.secrets.hollows[k].took.push((stuff, n)) }
                } else {
                    let (n, s) = (deep.smaller(RUNS), self.pools.spot(at));
                    self.pools.lift(at, n);
                    self.pour(stuff, c.0 + (s.0 - c.0) * 0.6, c.1 + (s.1 - c.1) * 0.6, n);
                }
            }
            if !self.secrets.hollows[k].drinks() { self.flow_turns(); }
            if sunk > 0. && self.time - self.secrets.hollows[k].seeps > 0.6 { self.secrets.hollows[k].seeps = self.time; self.emit(Ev::Seep, c.0, c.1, sunk); }
        }
    }

    /// Whoever drew the floor knew what is not on the map, and it lies about where they drew.
    fn archive_knows(&mut self) {
        let Some(room) = (0..self.floor.rooms.len()).find(|r| self.floor.site(*r).purpose == Purpose::Archive) else { return };
        let mut rng = Rng::named(self.floor.seed, &format!("archive{}", self.floor.depth));
        let bare = self.bare_floor(room);
        if self.secrets.hollows.is_empty() || bare.is_empty() { return; }
        let (k, at) = (rng.int(0, self.secrets.hollows.len() as i32 - 1) as usize, *rng.pick(&bare));
        self.leave(What::Slip(k), at.0, at.1, room);
    }

    // ------------------------------------------------------------ inside things
    /// A thing is knocked or pushed: what is loose in it says so. That there is nothing in it can be heard as well.
    pub(crate) fn jogs(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y) = (t.x, t.y);
        let Some((f, _)) = crate::props::stance(t) else { return };
        let full = self.secrets.inside(i).is_some_and(|w| !matches!(w, What::Slip(_))) || self.coffer_full(i);
        self.events.push(Event { kind: Ev::Shift, x, y, h: 0.5, n: full as u8 as f32, cells: f as u64, mob: None });
        self.coffer_knocked(i);
    }
    /// A kick that finds nobody tries what stands in front of the player.
    pub(crate) fn heaves(&mut self, reach: f32) {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let far = |t: &Thing| (t.x - x).hypotenuse(t.y - y);
        let near = self.floor.things.iter().filter(|t| !t.gone && matches!(t.kind, ThingKind::Statue | ThingKind::Pillar | ThingKind::Crate | ThingKind::Barrel | ThingKind::Coffer) && far(t) - 0.4 < reach.smaller(1.4) && crate::sim::angle_gap((t.y - y).arctangent2(t.x - x), face) < 0.7).min_by(|a, b| far(a).against(&far(b)));
        if let Some(i) = near.map(|t| t.id) { self.jogs(i); self.noise(x, y, crate::tuning::noise::WALK, true); }
    }
    pub(crate) fn leave(&mut self, what: What, x: f32, y: f32, room: usize) {
        let (kind, n) = match what { What::Gem => (ThingKind::Gem, 0), What::Key => (ThingKind::Key, 0), What::Item(n) => (ThingKind::Drop, n), What::Charges(n) => (ThingKind::Charges, n), What::Slip(n) => (ThingKind::Slip, n as i32),
            What::Word => (ThingKind::Slip, -1), What::Bones => return };
        let t = self.floor.add_thing(kind, x, y, room);
        t.n = n;
        let i = t.id;
        self.goods_fall(i, crate::tuning::lying::FROM_BOX, gem_matter::V::default());
    }
    /// Whoever wrote it down knew where it was.
    pub(crate) fn reads_slip(&mut self, i: usize) {
        self.floor.things[i].gone = true;
        let (x, y, n) = (self.floor.things[i].x, self.floor.things[i].y, self.floor.things[i].n);
        if n < 0 && n != FROM_ABOVE { return self.wonder_told(); }
        self.emit(Ev::Read, x, y, 0.);
        if n == FROM_ABOVE { return self.say("A slip of paper. It is about a room on the floor above."); }
        let Some(h) = self.secrets.hollows.get(self.floor.things[i].n as usize) else { return };
        let side = match h.out { (1, _) => "west", (-1, _) => "east", (_, 1) => "north", _ => "south" };
        let room = h.room;
        let r = &mut self.floor.rooms[room];
        (r.charted, r.marked) = (true, true);
        let name = r.name;
        self.say(format!("A slip of paper. \"{name}, the {side} wall. Knock.\" You mark it on the map."));
    }

    // ------------------------------------------------------------ ore
    /// So much of what was in a seam is out of it, some of it as anybody's ether and the rest lost.
    fn yields(&mut self, i: usize, left: f32, share: f32) {
        let Some(s) = self.secrets.seams.iter_mut().find(|s| s.thing == i) else { return };
        let out = (s.left - left.larger(0.)).larger(0.) * share;
        s.left = s.left.smaller(left.larger(0.));
        if out <= 0. { return; }
        let t = &self.floor.things[i];
        let (o, x, y, id) = (t.out(), t.x, t.y, t.id);
        let n = (out / 0.2).ceil().clamp(1., 40.) as usize;
        for k in 0..n {
            let (u, v) = (gem_matter::sdf::hash2(k as i32, id as i32, 3), gem_matter::sdf::hash2(k as i32, id as i32, 4));
            let (a, b) = ((u - 0.5) * 0.7, 0.8 + 0.7 * v);
            let mut g = Grain::dust(x + o.0 * 0.2 + o.1 * a, y + o.1 * 0.2 + o.0 * a, b, (o.0 * (0.4 + u) + o.1 * a, o.1 * (0.4 + u) + o.0 * a, 0.6 + v), Stuff::Ether, [0x78, 0xf0, 0xdc]);
            g.worth = out / n as f32;
            self.free(g);
        }
    }
    /// A seam has been bitten into, by `props`; `body` is what is left of it.
    pub(crate) fn dug(&mut self, i: usize, body: &crate::ether::Body, ball: bool) {
        let t = &self.floor.things[i];
        let (ore, slots) = (Ore::of(t), &plan(Ore::of(t).figure()).slots);
        let all = slots.iter().filter(|s| rich(s.stuff)).count().max(1);
        let held = body.skin.iter().zip(slots).filter(|(s, p)| s.held && rich(p.stuff)).count();
        let left = WORTH[ore as usize] * held as f32 / all as f32;
        self.yields(i, left, if ball { BALL } else { BLADE });
    }
    /// All of it comes out at once.
    pub(crate) fn torn_out(&mut self, i: usize, share: f32) {
        self.yields(i, 0., share);
        if self.floor.things[i].kind == ThingKind::Glim { self.say("The light in the wall goes out. It has burned since the place was built."); }
        self.smash(i);
    }
    /// How far a light in a wall shines: by the ether still behind it. None for what is no light.
    pub(crate) fn glim_light(&self, t: &Thing) -> Option<f32> {
        if t.kind != ThingKind::Glim { return None; }
        let left = self.secrets.seams.iter().find(|s| s.thing == t.id)?.left / WORTH[Ore::Glim as usize];
        (left > 0.05).then(|| GLIM_SHINES * left.smaller(1.).sqrt())
    }
    /// Bile at the foot of a wall climbs into the iron in it, and quicksilver into the gold, and neither says anything.
    fn eaten(&mut self) {
        for k in 0..self.secrets.seams.len() {
            let i = self.secrets.seams[k].thing;
            let Some(t) = self.floor.things.get(i) else { continue };
            // The two that are metals: each has something that takes it out of the stone.
            let (ore, of) = match Ore::of(t) { Ore::Iron => (Ore::Iron, Stuff::Iron), Ore::Gold => (Ore::Gold, Stuff::Gold), _ => continue };
            if t.gone { continue; }
            let (tx, ty, x, y) = (t.x.floor() as i32, t.y.floor() as i32, t.x, t.y);
            let eats = |s: Stuff| meet(s, of) == Some((Meet::Eat, true));
            if self.pools.on(tx, ty, eats) < EATS_AT { continue; }
            let by = self.pools.cells.iter().find(|c| eats(c.stuff)).map(|c| c.stuff);
            self.pools.drain(tx, ty, 0.02, eats);
            let slots = &plan(ore.figure()).slots;
            let mut p = self.unprop(i);
            // From the bottom up.
            let mut low: Vec<usize> = (0..slots.len()).filter(|j| p.body.skin[*j].held && slots[*j].stuff == of).collect();
            let iron = slots.iter().filter(|s| s.stuff == of).count().max(1);
            let left = low.len().saturating_sub(EATS) as f32 / iron as f32;
            low.sort_by(|a, b| slots[*a].at.2.against(&slots[*b].at.2).then(a.cmp(b)));
            for j in low.into_iter().take(EATS) { p.body.drop(&slots[j], j); p.body.gnawed(plan(ore.figure()), j); }
            self.props.push(p);
            if let Some(s) = by { self.came(s, of, x, y); }
            if left < LETS_GO { self.torn_out(i, BILE); }
        }
    }

    pub(crate) fn secrets_step(&mut self) {
        let beat = self.sim.beat;
        if beat.is_multiple_of(SEEP_EVERY) { self.seeps(); self.tales_step(); self.stays_cold(); self.mouth_step(); }
        if beat.is_multiple_of(EATS_EVERY) { self.eaten(); }
        // What was in a thing that is no more lies where it stood; paper does not come through a fire.
        let mut k = 0;
        while k < self.secrets.stowed.len() {
            let s = self.secrets.stowed[k];
            // Whoever clears a floor by hand clears these with it.
            let Some(t) = self.floor.things.get(s.thing) else { self.secrets.stowed.swap_remove(k); continue };
            if !t.gone || self.bowled.iter().any(|b| b.thing == s.thing) { k += 1; continue; }
            let (x, y, room) = (t.x, t.y, t.room);
            self.secrets.stowed.swap_remove(k);
            if !(matches!(s.what, What::Slip(_)) && self.hot(x, y)) { self.leave(s.what, x, y, room); }
        }
    }
    /// Whether a room is as it was left: see `kept`.
    pub(crate) fn untold(&self, x: f32, y: f32) -> bool { !self.secrets.scenes.is_empty() && self.secrets.keeps(self.floor.room_of(x, y)) }
}

