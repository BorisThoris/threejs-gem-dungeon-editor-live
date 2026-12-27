//! A trap carried off. The bow and its weight come off the wall into the hand as the bodies they are (`takes`), with every notch in them,
//! and hang again wherever a wall will bear them. What pulls at a bow that was hung by hand is a wire that is laid in its row: a chain
//! goes from that to the latch, and whatever goes through the wire sets the bow off, whoever it is.

use gem_matter::same::Same;
use crate::machines::SLACK;
use crate::map::*;
use crate::state::*;
use crate::takes::Piece;
use crate::tuning::{USE_REACH, machines::*, noise, traps::ROW};
use gem_matter::{Figure, Stuff};
use std::f32::consts::FRAC_PI_2;

/// Where something in the hand would hang: the tile before the wall, which of the `SIDES`, and the bow that it is hung beside.
pub(crate) struct Spot { at: (f32, f32), side: usize, bow: Option<usize> }

/// What hangs on a wall as this figure, if that can be carried.
fn hung_as(f: Figure) -> Option<ThingKind> { match f { Figure::Wallbow => Some(ThingKind::Wallbow), Figure::Sinker => Some(ThingKind::Sinker), _ => None } }
/// What goes into one dart.
fn of_a_dart(s: Stuff) -> u16 { gem_matter::plan(Figure::DartBolt).slots.iter().filter(|k| k.stuff == s).count() as u16 }
const PARTS: [Stuff; 2] = [Stuff::Wood, Stuff::Iron];

impl World {
    /// Whether there is enough of everything in the pouch for a dart, and there it goes.
    pub(crate) fn has_a_dart(&self) -> bool { PARTS.iter().all(|s| self.player.craft.store.of(*s) >= of_a_dart(*s)) }
    pub(crate) fn spends_a_dart(&mut self) { for s in PARTS { self.player.craft.store.spend(s, of_a_dart(s)); } }

    /// Nothing pulls at this any more, wherever it goes from here.
    fn unchains(&mut self, i: usize) { for t in &mut self.floor.things { if t.n == i as i32 + 2 && matches!(t.kind, ThingKind::Dart | ThingKind::Line | ThingKind::Lever | ThingKind::Spikes | ThingKind::Sinker | ThingKind::Snare) { t.n = 0; } } }
    /// Whether a chain or a wire comes to this.
    fn chained(&self, i: usize) -> bool { self.floor.things.iter().any(|t| !t.gone && t.n == i as i32 + 2 && matches!(t.kind, ThingKind::Line | ThingKind::Lever | ThingKind::Snare)) }
    /// Off its wall and into the hand.
    pub(crate) fn takes_down(&mut self, i: usize) {
        let hand = match self.pickup_hand(crate::Weapon::Found) {
            Ok(hand) => hand,
            Err(why) => return self.say(why),
        };
        if self.floor.things[i].kind == ThingKind::Wallbow { self.bow_spills(i); }
        let Some((figure, _)) = crate::props::stance(&self.floor.things[i]) else { return };
        let body = self.unprop(i).body;
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        self.floor.things[i].gone = true;
        self.unchains(i);
        self.sim.dirty = true;
        self.noise(x, y, noise::HIT, true);
        match Piece::of(figure, body) { Some(piece) => self.into_hand(hand, piece, Default::default(), None), None => self.too_little() }
    }
    /// The wall that is looked at from near by, if it will bear what is in the hand. A weight goes beside a bow that has none.
    pub(crate) fn hang_spot(&self) -> Option<Spot> {
        let p = &self.player;
        let kind = hung_as(p.found()?.figure)?;
        let side = (0..4).find(|s| crate::sim::angle_gap(p.face + std::f32::consts::PI, *s as f32 * FRAC_PI_2) < std::f32::consts::FRAC_PI_4)?;
        let (o, at) = (crate::building::SIDES[side], (p.x.floor() + 0.5, p.y.floor() + 0.5));
        let far = |at: (f32, f32)| ((at.0 - p.x) * o.0 as f32 + (at.1 - p.y) * o.1 as f32).abs() + 0.5;
        let at = [at, (at.0 - o.0 as f32, at.1 - o.1 as f32)].into_iter().find(|at| { let i = self.floor.idx(at.0 - o.0 as f32, at.1 - o.1 as f32); self.floor.tiles[i] == Tile::Wall && far(*at) < USE_REACH })?;
        if self.floor.tiles[self.floor.idx(at.0, at.1)] != Tile::Floor || !self.level_with(at.0, at.1) { return None; }
        if kind == ThingKind::Wallbow { return self.wall_bears(at, side).then_some(Spot { at, side, bow: None }); }
        let bow = self.floor.things.iter().find(|t| t.kind == ThingKind::Wallbow && !t.gone && self.floor.idx(t.x, t.y) == self.floor.idx(at.0, at.1) && t.face == side as f32 * FRAC_PI_2 && self.sinker_of(t.id).is_none())?.id;
        Some(Spot { at, side, bow: Some(bow) })
    }
    pub(crate) fn hang_line(&self) -> Option<Prompt> {
        let s = self.hang_spot()?;
        let o = crate::building::SIDES[s.side];
        Some(Prompt { text: if s.bow.is_some() { "Hang the weight beside it" } else { "Hang the bow here" }.into(), x: s.at.0 - o.0 as f32 * HUNG, y: s.at.1 - o.1 as f32 * HUNG, ok: true })
    }
    /// Out of the hand and onto the wall. A bow hangs there slack and empty, and a weight as high as it goes.
    pub(crate) fn hangs_it(&mut self) {
        let Some(Spot { at, side, bow }) = self.hang_spot() else { return };
        let Some((piece, _)) = self.unhands() else { return };
        let Some(kind) = hung_as(piece.figure) else { return };
        let (o, room) = (crate::building::SIDES[side], self.floor.room_of(at.0, at.1).max(0) as usize);
        let (ox, oy) = (o.0 as f32, o.1 as f32);
        let (mut x, mut y) = (at.0 - ox * HUNG, at.1 - oy * HUNG);
        if bow.is_some() { (x, y) = (x + oy * BESIDE, y - ox * BESIDE); }
        // One that hangs no more leaves its place in the list, or that would grow each time.
        let i = self.floor.things.iter().find(|t| t.gone && t.kind == kind).map(|t| t.id).unwrap_or_else(|| self.floor.add_thing(kind, x, y, room).id);
        self.unchains(i);
        let t = &mut self.floor.things[i];
        (t.x, t.y, t.room, t.face, t.gone, t.on) = (x, y, room, side as f32 * FRAC_PI_2, false, false);
        (t.state, t.t, t.v, t.n) = (if bow.is_none() { SLACK } else { 0 }, 0., 0, bow.map_or(0, |b| b as i32 + 2));
        let mut p = self.unprop(i);
        p.body = piece.body;
        self.props.push(p);
        self.sim.dirty = true;
        self.emit(Ev::BowDraws, x, y, 1.);
        self.noise(x, y, noise::HIT, true);
    }

    /// A wire that was laid in the row of a bow is chained to its latch, if there is a way for the chain. One that has a chain already
    /// takes no other: beside the dungeon's own traps a snare stays a snare, and holds who walks into it.
    pub(crate) fn wire_pulls(&mut self, i: usize) -> bool {
        let (x, y, room) = { let t = &self.floor.things[i]; (t.x, t.y, t.room) };
        let bow = self.floor.things.iter().filter(|t| t.kind == ThingKind::Wallbow && !t.gone && t.room == room && !self.chained(t.id)).filter_map(|t| {
            let (o, d) = (t.out(), (x - t.x, y - t.y));
            let along = d.0 * o.0 + d.1 * o.1;
            (along > 0.5 && along < ROW && (d.0 * o.1 - d.1 * o.0).abs() < 0.5 && crate::nav::clear(&self.floor, t.x.floor() + 0.5, t.y.floor() + 0.5, x, y, true)).then_some((along, t.id))
        }).min_by(|a, b| a.0.against(&b.0));
        bow.is_some_and(|(_, b)| self.chain_to(i, b))
    }
    /// A wire that is chained to a bow. Somebody in it pulls at that, and is not held: all the spring there is goes into the latch.
    pub(crate) fn wire_step(&mut self, i: usize) {
        let (x, y, was) = { let t = &self.floor.things[i]; (t.x, t.y, t.state) };
        let near = |a: f32, b: f32| (a - x).hypotenuse(b - y) < 0.5;
        let me = near(self.player.x, self.player.y) && self.level_with(x, y);
        let theirs = self.mobs.iter().any(|m| m.grounded() && !crate::appetite::small(m.kind) && near(m.x, m.y) && self.mob_treads(m, x, y));
        self.floor.things[i].state = (me || theirs) as u8;
        if was == 0 && (me || theirs) {
            self.sim.sprung.retain(|k| *k != i);
            if !me { self.sim.sprung.push(i); }
            self.emit(Ev::SpikesArm, x, y, 1.);
        }
    }
}
