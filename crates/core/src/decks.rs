//! Decks: what one walks on with room to walk under it. Bridges, balconies, planks, a shelf of rock.
//!
//! They lie beside the plain grid, at most one over a tile, and a floor without any has two empty lists. A place is a tile, or a
//! deck: places are numbered with the tiles first and the decks after them.

use crate::heights::*;
use crate::map::*;
use gem_matter::same::Alike;
use gem_matter::Stuff;

/// How thick a deck is that says nothing else, and what has to be free under one that is walked under.
pub const THICK: f32 = 0.25;
pub const HEADROOM: f32 = 2.2;

/// How far under the top of its planks a tile of boards begins.
pub const PLANKS: f32 = 0.067;

/// One tile of something laid over the ground. Heights are the world's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Deck { pub tile: u32, pub top: f32, pub under: f32, pub stuff: Stuff, /// Which bridge or balcony it is part of: those hold each other up.
    pub span: u16, /// Which of `Floor::rafts` carries it, counted from 1; 0 is none.
    pub raft: u16 }
crate::pack::pack!(Deck { tile, top, under, stuff, span, raft });
/// Something that goes straight up and down with all the decks on it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Raft { pub lift: f32, pub v: f32 }
crate::pack::pack!(Raft { lift, v });

impl Floor {
    /// The deck over a tile, if there is one.
    #[inline]
    pub fn deck_over(&self, tile: usize) -> Option<usize> { self.deck_at.get(tile).and_then(|k| (*k as usize).checked_sub(1)) }
    /// How high its two faces are now.
    pub fn deck_faces(&self, k: usize) -> (f32, f32) {
        let d = &self.decks[k];
        let lift = if d.raft == 0 { 0. } else { self.rafts[d.raft as usize - 1].lift };
        (d.under + lift, d.top + lift)
    }
    /// Whether a deck occupies the space from this height to a surface in its tile.
    pub(crate) fn deck_shields(&self, tile: usize, from: f32, to: f32) -> bool {
        self.deck_over(tile).is_some_and(|k| {
            let (under, top) = self.deck_faces(k);
            from.smaller(to) < top && from.larger(to) > under
        })
    }
    /// Lays one tile of a deck, with its upper face so high. What was over that tile before is no more.
    pub fn lay_deck(&mut self, tile: usize, top: f32, stuff: Stuff, span: u16) -> usize {
        if self.deck_at.is_empty() { self.deck_at = vec![0; self.tiles.len()]; }
        self.tall = true;
        let d = Deck { tile: tile as u32, top, under: top - THICK, stuff, span, raft: 0 };
        if let Some(k) = self.deck_over(tile) { self.decks[k] = d; return k; }
        self.decks.push(d);
        self.deck_at[tile] = self.decks.len() as u16;
        self.decks.len() - 1
    }
    /// Takes a deck away. The last one gets its number.
    pub fn lift_deck(&mut self, tile: usize) -> Option<Deck> {
        let k = self.deck_over(tile)?;
        self.deck_at[tile] = 0;
        let d = self.decks.swap_remove(k);
        if let Some(moved) = self.decks.get(k) { self.deck_at[moved.tile as usize] = k as u16 + 1; }
        self.opened.push(tile);
        Some(d)
    }
    /// The place a body is at whose feet are so high.
    pub fn place(&self, x: f32, y: f32, z: f32) -> usize {
        let i = self.idx(x, y);
        match self.deck_over(i) { Some(k) if self.deck_faces(k).1 <= z + CLIMB => self.tiles.len() + k, _ => i }
    }
    /// Whether there is a deck between a body and the roof.
    pub fn sheltered(&self, x: f32, y: f32, z: f32) -> bool { let i = self.idx(x, y); self.deck_over(i).is_some() && self.place(x, y, z) == i }
    pub fn tile_of(&self, place: usize) -> usize { if place < self.tiles.len() { place } else { self.decks[place - self.tiles.len()].tile as usize } }
    /// Planks over a tile: a deck, and the boards that it is made of, which can be cut and burnt like any others.
    pub fn lay_boards(&mut self, x: i32, y: i32, top: f32, span: u16) -> usize {
        let i = (y * self.w + x) as usize;
        self.lay_deck(i, top, Stuff::Wood, span);
        let at = (x as f32 + 0.5, y as f32 + 0.5);
        let room = self.room_at[i].max(0) as usize;
        if let Some(t) = self.things.iter_mut().find(|t| t.kind == ThingKind::Boards && t.gone && (t.x, t.y) == at) {
            (t.room, t.gone) = (room, false);
            return t.id;
        }
        self.add_thing(ThingKind::Boards, at.0, at.1, room).id
    }
    /// How high the foot of a thing is: on the ground, but for the boards of a deck.
    pub fn foot_of(&self, t: &Thing) -> f32 {
        if t.kind == ThingKind::Boards && let Some(k) = self.deck_over(self.idx(t.x, t.y)) { return self.deck_faces(k).1 - PLANKS; }
        // What was heaped on rubble since lies over it.
        if t.kind == ThingKind::Rubble { return self.bare_at(t.x, t.y); }
        self.ground_at(t.x, t.y)
    }
    /// What bears one tile of a deck: whether it is let into a wall or lies on the edge of the ground, west, east, north and south
    /// of it; and whether it lies on the ground under it or on a post.
    pub fn deck_rests(&self, k: usize) -> ([bool; 4], bool) {
        let (d, (under, top)) = (&self.decks[k], self.deck_faces(k));
        let i = d.tile as usize;
        if crate::plot_work::shelter::roof_span(d.span) { return ([false; 4], self.shelter_bears(i, d.span, top)); }
        if d.span == crate::plot_work::footbridge::SPAN {
            let sides = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(a, b)| {
                let j = (i as i32 + a + b * self.w) as usize;
                self.tiles[j] == Tile::Floor && (self.ground[j] - top).abs() <= CLIMB
            });
            return (sides, self.bed(i) >= under - 0.05);
        }
        let sides = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(a, b)| { let j = (i as i32 + a + b * self.w) as usize; !self.tiles[j].open() || (self.ground[j] - top).abs() <= CLIMB });
        (sides, self.ground[i] >= under - 0.05 || self.things.iter().any(|t| !t.gone && holds_roof(t.kind) && self.idx(t.x, t.y) == i))
    }
    /// The tiles of decks that nothing bears any more: each part of a span has to lead, deck by deck, to where it lies on ground
    /// as high as itself, or on something that stands under it.
    pub fn unborne(&self) -> Vec<usize> {
        let n = self.decks.len();
        let mut held: Vec<bool> = (0..n).map(|k| { let (sides, lies) = self.deck_rests(k); self.decks[k].raft != 0 || lies || sides.contains(&true) }).collect();
        let mut open: Vec<usize> = (0..n).filter(|&k| held[k]).collect();
        while let Some(k) = open.pop() {
            for (a, b) in WAYS {
                let j = (self.decks[k].tile as i32 + a + b * self.w) as usize;
                if let Some(q) = self.deck_over(j).filter(|&q| !held[q] && self.decks[q].span == self.decks[k].span && (self.deck_faces(q).1 - self.deck_faces(k).1).abs() <= CLIMB) { held[q] = true; open.push(q); }
            }
        }
        (0..n).filter(|&k| !held[k]).map(|k| self.decks[k].tile as usize).collect()
    }
}
