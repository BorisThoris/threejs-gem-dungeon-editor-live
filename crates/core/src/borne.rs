//! How much of what it can bear is asked of the matter at a place: 0 of nothing, 1 of all, and over that it is going. This is the one
//! place where anybody asks, whatever it is that is there. It only looks: nothing in the world is otherwise for having been asked, not
//! even what the rules put off until somebody touches it. What they do not work out has no answer, and that is not the same as 0.

use gem_matter::same::{Alike, Same};
use crate::beams::{Beams, Spar};
use crate::frame::Frame;
use crate::map::Tile;
use crate::paving::TILE;
use crate::places::Which;
use crate::state::*;
use crate::ether::Body;
use gem_matter::{GRAIN, V, plan};

/// Nobody works it out there.
const NOBODY: f32 = f32::NAN;
fn told(k: f32) -> Option<f32> { (!k.is_nan()).then_some(k) }

/// A joist, a beam or a rib, and what is asked of it.
struct Rod { along: usize, from: [i32; 2], to: [i32; 2], thick: i32, share: f32 }
impl Rod {
    fn of(s: &Spar, share: f32) -> Rod {
        let (mut from, mut to, across) = ([s.from; 2], [s.to; 2], s.across());
        (from[1 - s.along], to[1 - s.along]) = (across.start, across.end);
        Rod { along: s.along, from, to, thick: s.thick, share }
    }
    /// `p`: in grains, and how high over the underside of the roof.
    fn has(&self, p: [i32; 3]) -> bool { (0..2).all(|k| (self.from[k]..self.to[k]).contains(&p[k])) && (-self.thick..0).contains(&p[2]) }
}

/// All that is asked of what is round a place, as it was at the last `look`: then `at` costs next to nothing, however often.
#[derive(Default)]
pub struct Borne {
    /// Of which floor it is, and how much of it was open and down, which is all that the roofs nobody has touched go by.
    of: Option<(Which, [usize; 3])>, whole: Vec<(i16, Frame, Beams)>,
    /// By tile: the roof, what is over a roof that is down, a deck, and ground that is thin.
    roofs: Vec<f32>, beds: Vec<f32>, decks: Vec<f32>, thin: Vec<f32>,
    /// By tile, which of `rods` go over it, and how far the lowest hangs down.
    rods: Vec<Rod>, over: Vec<(usize, u32)>, hang: Vec<f32>,
    /// Of every wall that is kept, block by block.
    walls: Vec<Vec<f32>>,
}
impl Borne {
    /// Finds out what is asked of all that is nearer than `reach` to a place.
    pub fn look(&mut self, w: &World, (x, y): (f32, f32), reach: f32) {
        let (f, b) = (&w.floor, &w.building);
        let of = (f.which(), [f.opened.len(), b.fallen.len(), b.rests.len()]);
        if self.of != Some(of) { self.whole.clear(); self.of = Some(of); }
        let n = f.tiles.len();
        for all in [&mut self.roofs, &mut self.beds, &mut self.decks, &mut self.thin] { all.clear(); all.resize(n, NOBODY); }
        self.hang.clear();
        self.hang.resize(n, 0.);
        (self.rods, self.over) = (vec![], vec![]);
        let span = |at: f32, all: i32| ((at - reach).floor() as i32).clamp(0, all)..((at + reach).floor() as i32 + 1).clamp(0, all);
        let near: Vec<usize> = span(y, f.h).flat_map(|v| span(x, f.w).map(move |u| (v * f.w + u) as usize)).collect();
        let mut rooms: Vec<i16> = near.iter().map(|i| f.room_at[*i]).filter(|r| *r >= 0).collect();
        rooms.sort_unstable();
        rooms.dedup();
        for room in rooms { self.roof(w, room); }
        self.over.sort_unstable();
        for (tile, k) in w.deck_shares() { self.decks[tile] = k; }
        for t in f.things.iter().filter(|t| near.binary_search(&f.idx(t.x, t.y)).is_ok()) { if let Some(k) = w.thin_share(t) { self.thin[f.idx(t.x, t.y)] = k; } }
        for p in &f.beds.pieces { let (x, y) = f.beds.at(p.col); if x >= 0 && y >= 0 && x < f.w && y < f.h { self.beds[f.idx(x as f32 + 0.5, y as f32 + 0.5)] = p.share() as f32 / 100.; } }
        let (sx, sy) = (span(x, f.w), span(y, f.h));
        // A stone lies in more than one tile, and is of one of them.
        let by = |s: &std::ops::Range<i32>, v: i32| (s.start - 2..s.end + 2).contains(&v);
        self.walls = f.walls.of.iter().enumerate().map(|(n, wall)| if by(&sx, wall.x) && by(&sy, wall.y) { w.wall_shares(n) } else { vec![] }).collect();
    }
    /// One room's. A roof that nobody has touched is worked out as it will be found when somebody does, and kept.
    fn roof(&mut self, w: &World, room: i16) {
        let (f, b) = (&w.floor, &w.building);
        let (frame, beams) = (b.frames.iter().find(|k| k.room == room), b.beams.iter().find(|k| k.room == room as usize));
        if (frame.is_none() || beams.is_none()) && !self.whole.iter().any(|k| k.0 == room) {
            self.whole.push((room, Frame::of(f, &b.rests, &b.fallen, room), Beams::of(f, room as usize)));
        }
        let kept = self.whole.iter().find(|k| k.0 == room);
        let (Some(frame), Some(beams)) = (frame.or(kept.map(|k| &k.1)), beams.or(kept.map(|k| &k.2))) else { return };
        for b in frame.bays.iter().filter(|b| !b.gone) { self.roofs[b.tile] = b.share(); }
        // On what crosses lies what lies on the slabs.
        let laden = |tile: usize| frame.bays.iter().find(|b| b.tile == tile).map_or(1., |b| b.laden());
        for (k, s) in beams.spars.iter().enumerate().filter(|(_, s)| !s.gone) {
            let rod = Rod::of(s, beams.share_under(k, &laden));
            let (from, to) = (rod.from.map(|v| v.div_euclid(TILE)), rod.to.map(|v| (v - 1).div_euclid(TILE)));
            for v in from[1].larger(0)..=to[1].smaller(f.h - 1) { for u in from[0].larger(0)..=to[0].smaller(f.w - 1) {
                let i = (v * f.w + u) as usize;
                self.over.push((i, self.rods.len() as u32));
                self.hang[i] = self.hang[i].larger(rod.thick as f32 * GRAIN);
            } }
            self.rods.push(rod);
        }
    }
    /// Whether `at` has nothing to say anywhere over a tile between two heights: so whoever asks for many places need not ask for each.
    pub fn silent(&self, w: &World, (x, y): (i32, i32), low: f32, high: f32) -> bool {
        let f = &w.floor;
        if x < 0 || y < 0 || x >= f.w || y >= f.h { return true; }
        let i = (y * f.w + x) as usize;
        if f.walls.kept(i).is_some() { return false; }
        if !f.tiles[i].open() { return true; }
        !((low < f.ground[i] && !self.thin[i].is_nan())
            || f.deck_over(i).is_some_and(|k| { let (under, top) = f.deck_faces(k); low < top && high > under })
            || (high > f.roof_was(i).smaller(f.ceil[i]) - self.hang[i] && (self.hang[i] > 0. || !self.roofs[i].is_nan() || !self.beds[i].is_nan())))
    }
    /// How much of what it can bear is asked of the matter there. None in the air, and where nobody works it out.
    pub fn at(&self, w: &World, p: V) -> Option<f32> {
        let f = &w.floor;
        let (x, y) = (p.0.floor() as i32, p.1.floor() as i32);
        if x < 0 || y < 0 || x >= f.w || y >= f.h { return None; }
        let i = (y * f.w + x) as usize;
        if f.walls.kept(i).is_some() && let Some((n, k)) = f.walls.block_at(p) { return self.walls.get(n)?.get(k).copied(); }
        if f.tiles[i] == Tile::Wall || !f.tiles[i].open() { return None; }
        if p.2 < f.ground[i] { return told(self.thin[i]); }
        if let Some(k) = f.deck_over(i) { let (under, top) = f.deck_faces(k); if p.2 >= under && p.2 < top { return told(self.decks[i]); } }
        let roof = f.roof_was(i);
        if p.2 < roof - self.hang[i] && p.2 < f.ceil[i] { return None; }
        if self.hang[i] > 0. && p.2 < roof {
            let g = [(p.0 * TILE as f32).floor() as i32, (p.1 * TILE as f32).floor() as i32, ((p.2 - roof) * TILE as f32).floor() as i32];
            let from = self.over.partition_point(|o| o.0 < i);
            // What is deeper goes underneath, and is all there is to see where they cross.
            let rod = self.over[from..].iter().take_while(|o| o.0 == i).map(|o| &self.rods[o.1 as usize]).filter(|r| r.has(g)).max_by_key(|r| (r.thick, r.along));
            if let Some(r) = rod { return Some(r.share); }
        }
        if p.2 < f.ceil[i] { return None; }
        told(self.roofs[i]).or(told(self.beds[i]))
    }
}

impl World {
    /// The same for whoever asks once. `Borne` is for whoever asks for many places.
    pub fn share_at(&self, at: V) -> Option<f32> {
        let mut b = Borne::default();
        b.look(self, (at.0, at.1), 0.);
        b.at(self, at).or_else(|| self.thing_share(at))
    }
    /// The same of what stands about and has a body: grain by grain, by its own weight and what the roof puts on it.
    fn thing_share(&self, p: V) -> Option<f32> {
        const NEAR: f32 = GRAIN * 0.9;
        let f = &self.floor;
        f.things.iter().filter(|t| !t.gone && (t.x - p.0).hypotenuse(t.y - p.1) < 1.5).find_map(|t| {
            let mut parts = vec![];
            let figure = crate::props::stand(t, self.prop(t.id).map_or(0., |p| p.sunk), &mut parts).filter(|f| !crate::shards::hangs(*f))?;
            let whole = Body::whole(figure);
            let (body, foot) = (self.prop(t.id).map_or(&whole, |p| &p.body), f.ground_at(t.x, t.y));
            let near = plan(figure).slots.iter().enumerate().filter(|(i, _)| body.skin.get(*i).is_none_or(|s| s.held))
                .map(|(i, s)| (i, (parts[s.part as usize].put(s.at) + V(0., 0., foot) - p).len())).min_by(|a, b| a.1.against(&b.1))?;
            (near.1 < NEAR).then(|| crate::shards::strains(figure, body, self.roof_on(t.id))[near.0])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Delver;
    use crate::map::{Biome, Floor, Options, ThingKind};

    /// The land with its bridges, and some of what is under it.
    fn floors() -> impl Iterator<Item = World> {
        (0..7u32).map(|s| {
            let mut w = if s == 6 { World::above(7, Delver::ALL[0]) } else { World::new(s, Delver::ALL[0]) };
            if s < 6 {
                w.depth = s % 5 + 1;
                w.open(Floor::generate(s.wrapping_mul(0x9e37_79b1), w.depth, Options::default()));
            }
            // A deck finds out what lies on it only as time goes by.
            for _ in 0..30 { w.player.lives = 9; w.step(&Input::default()); w.events.clear(); }
            w
        })
    }

    #[test]
    fn what_carries_says_how_much_and_where_nothing_is_said_there_is_nothing() {
        let (mut roofs, mut rods, mut decks, mut thin) = (0, 0, 0, 0);
        for w in floors() {
            let f = &w.floor;
            let mut b = Borne::default();
            b.look(&w, (f.w as f32 * 0.5, f.h as f32 * 0.5), 200.);
            for i in 0..f.tiles.len() {
                let (tx, ty) = ((i as i32 % f.w), (i as i32 / f.w));
                let (x, y) = (tx as f32 + 0.5, ty as f32 + 0.5);
                for k in 0..80 {
                    let z = f.ground[i] - 0.4 + k as f32 * 0.1;
                    let said: Vec<f32> = [(0.1, 0.02), (0.5, 0.05), (0.85, 0.09)].iter().filter_map(|(u, v)| b.at(&w, V(tx as f32 + u, ty as f32 + u, z + v))).collect();
                    assert!(said.iter().all(|k| k.is_finite() && *k >= 0.), "{said:?} at {tx} {ty} {z}");
                    if b.silent(&w, (tx, ty), z, z + 0.1) { assert!(said.is_empty(), "seed {}: silent at {tx} {ty} {z}, and yet {said:?}", f.seed); }
                }
                // The paving that is not thin is a picture, and so is a wall nobody has touched.
                let under = b.at(&w, V(x, y, f.ground[i] - 0.05));
                if f.tiles[i].open() { assert_eq!(under.is_some(), f.things.iter().any(|t| t.kind == ThingKind::Slab && !t.gone && t.state != crate::ground::HOLE && f.idx(t.x, t.y) == i)); thin += under.is_some() as u32; }
                else if f.walls.kept(i).is_none() { assert_eq!(under, None); }
                if f.tiles[i].open() && b.at(&w, V(x, y, f.ceil[i] + 0.05)).is_some() { roofs += 1; }
            }
            for (tile, k) in w.deck_shares() {
                let (low, high) = f.deck_faces(f.deck_over(tile).unwrap());
                let at = V((tile as i32 % f.w) as f32 + 0.5, (tile as i32 / f.w) as f32 + 0.5, (low + high) * 0.5);
                assert_eq!(b.at(&w, at), Some(k));
                decks += 1;
            }
            rods += b.rods.len();
        }
        println!("roofs {roofs} rods {rods} decks {decks} thin {thin}");
        assert!(roofs > 100 && rods > 10 && decks > 5 && thin > 5, "{roofs} {rods} {decks} {thin}");
    }

    #[test]
    fn a_roof_nobody_has_touched_says_the_same_as_once_somebody_has() {
        for mut w in floors() {
            let tiles: Vec<usize> = (0..w.floor.tiles.len()).filter(|i| w.floor.tiles[*i].open() && w.floor.room_at[*i] >= 0).step_by(37).collect();
            let over = |w: &World, i: usize| w.share_at(V((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5, w.floor.ceil[i] + 0.05));
            let was: Vec<_> = tiles.iter().map(|i| over(&w, *i)).collect();
            for i in &tiles { w.frame_at(*i); }
            assert_eq!(was, tiles.iter().map(|i| over(&w, *i)).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_wall_says_nothing_until_it_is_bitten_and_then_the_stones_over_the_hole_say_more() {
        let mut w = World::lab_walls(5, Biome::Stone, 2);
        w.mobs.clear();
        let all = |w: &World| (0..60).flat_map(|z| (0..20).map(move |y| V(7.1, 7.5 + y as f32 * 0.1, z as f32 * 0.05 + 0.02))).filter_map(|p| w.share_at(p)).collect::<Vec<_>>();
        assert!(all(&w).is_empty());
        w.lab_bomb(6.4, 8.5);
        for _ in 0..60 { w.player.lives = 9; w.step(&Input::default()); w.events.clear(); }
        let said = all(&w);
        assert!(said.len() > 50 && said.iter().any(|k| *k > 0.), "{}", said.len());
    }

    #[test]
    fn a_pillar_says_what_the_roof_puts_on_it() {
        let w = floors().find(|w| (0..w.floor.things.len()).any(|i| w.floor.things[i].kind == ThingKind::Pillar && w.roof_on(i) > 0.)).unwrap();
        let i = (0..w.floor.things.len()).find(|i| w.floor.things[*i].kind == ThingKind::Pillar && w.roof_on(*i) > 0.).unwrap();
        let t = &w.floor.things[i];
        let g = w.floor.ground_at(t.x, t.y);
        let most = (0..60).flat_map(|z| (-8..=8).map(move |x| (x, z))).filter_map(|(x, z)| w.share_at(V(t.x + x as f32 * GRAIN, t.y, g + z as f32 * 0.05))).fold(0f32, Alike::larger);
        assert!(most > 0.01 && most < 1., "{most}");
    }
}
