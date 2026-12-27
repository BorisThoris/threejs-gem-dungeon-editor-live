//! What a deck bears: a bridge, a balcony, planks over a hole. Each tile of it weighs what its stuff weighs and carries whoever is
//! on it; how far that bends it is the same sum as for a roof (`frame`), and what it may be bent goes by its stuff, how thick it is
//! and how much fire and blades have left of it. Asked too much it creaks, and the worst tile gives first. What nothing holds up
//! any more goes by `decks_step`.

use gem_matter::same::Same;
use crate::frame::{Board, Frame};
use crate::map::is_hung;
use crate::state::*;
use crate::tuning::{DT, falls::DECKS_EVERY, frame::*};

impl World {
    /// A bridge as it is now, and all that is on it.
    fn boards_of(&self, span: u16) -> Vec<Board> {
        let f = &self.floor;
        let on = |tile: usize| {
            let k = f.tiles.len() + f.deck_over(tile).unwrap_or(0);
            let me = self.everybody().filter(|(_, p)| f.place(p.x, p.y, p.z) == k && p.vz == 0.).fold(0., |n, (o, p)| n + p.heft(self.who(o)));
            // What has come down on it, by where its middle is, be it a piece of a roof or a sword.
            let lies: f32 = self.lost.iter().filter(|l| l.shard.as_ref().is_none_or(|s| s.hinge_free()) && (l.rests || l.v.len() < 1.)).filter(|l| f.place(l.at.0, l.at.1, l.at.2 + f.ground_at(l.at.0, l.at.1)) == k).map(|l| l.shard.as_ref().map_or_else(|| crate::shards::weight(l.figure, &l.body), |s| s.mass)).sum();
            // What stands on it. Its own planks have their foot under its face, and are the deck.
            let top = f.deck_over(tile).map_or(f32::MAX, |d| f.deck_faces(d).1);
            let stands: f32 = f.things.iter().filter(|t| !t.gone && f.idx(t.x, t.y) == tile && !is_hung(t.kind) && f.foot_of(t) > top - 0.01).map(|t| self.thing_heft(t)).sum();
            me + lies + stands + self.mobs.iter().filter(|m| !m.gone && !m.flies() && m.vz == 0. && self.mob_place(m) == k).map(Mob::heft).sum::<f32>()
        };
        f.decks.iter().enumerate().filter(|(_, d)| d.span == span && d.raft == 0).map(|(k, d)| {
            let tile = d.tile as usize;
            let (rests, lies) = f.deck_rests(k);
            let mut b = Board { tile, stuff: d.stuff, thick: d.top - d.under, left: 1., heat: 0, frail: 0, rests, lies, load: on(tile) };
            // The planks over it, if they have been cut or burnt.
            if let Some(p) = self.props.iter().find(|p| { let t = &f.things[p.thing]; t.kind == crate::map::ThingKind::Boards && !t.gone && f.idx(t.x, t.y) == tile }) {
                let n = p.body.left.max(1);
                let (heat, frail) = p.body.skin.iter().filter(|s| s.held).fold((0, 0), |a, s| (a.0 + s.heat as u32, a.1 + s.frail as u32));
                (b.left, b.heat, b.frail) = (p.body.left as f32 / p.body.skin.len().max(1) as f32, (heat / n) as u8, (frail / n) as u8);
            }
            b
        }).collect()
    }
    /// How much of what each tile of the decks bears is asked of it: over 1 it gives.
    pub fn deck_shares(&self) -> Vec<(usize, f32)> { self.building.spans.iter().flat_map(|f| f.bays.iter().map(|b| (b.tile, b.share()))).collect() }
    /// Something has come down on that place, so heavy and so fast: if it is a deck it feels that.
    pub(crate) fn deck_struck(&mut self, place: usize, weight: f32, speed: f32) {
        if place < self.floor.tiles.len() { return; }
        let tile = self.floor.tile_of(place);
        for b in self.building.spans.iter_mut().flat_map(|f| &mut f.bays).filter(|b| b.tile == tile) { b.struck(weight * speed * LANDING); }
    }
    /// A deck is gone from under what lay on it.
    pub(crate) fn deck_drops(&mut self, d: &crate::decks::Deck) {
        let (x, y) = self.middle(d.tile as usize);
        for l in self.lost.iter_mut().filter(|l| l.rests && l.at.2 + self.floor.ground_at(l.at.0, l.at.1) > d.under) {
            if let Some(s) = &mut l.shard && (l.at.0 - x).hypotenuse(l.at.1 - y) < s.far() + 0.7 { l.rests = false; s.woken(); }
        }
    }
    pub(crate) fn spans_step(&mut self) {
        if self.floor.decks.is_empty() { self.building.spans.clear(); return; }
        if !self.sim.beat.is_multiple_of(DECKS_EVERY) { return; }
        self.clear_broken_shelter_roofs();
        let mut spans: Vec<u16> = self.floor.decks.iter().filter(|d| d.raft == 0).map(|d| d.span).collect();
        spans.sort_unstable();
        spans.dedup();
        let secs = DT * DECKS_EVERY as f32;
        let mut old = std::mem::take(&mut self.building.spans);
        let mut goes = vec![];
        for span in spans {
            let boards = self.boards_of(span);
            let known = old.iter().position(|f| f.room == span as i16).map(|k| old.swap_remove(k));
            let mut f = match known {
                Some(mut f) if f.lies_on(&boards) => { f.laden(&boards); f }
                known => { let mut f = Frame::over(self.floor.w as usize, &boards); f.room = span as i16; if let Some(was) = known { f.goes_on_from(&was); } f }
            };
            if let Some((tile, first)) = f.bends(secs) { if first { let (x, y) = self.middle(tile); self.emit(Ev::Creak, x, y, 0.); } else { goes.push(tile); } }
            self.building.spans.push(f);
        }
        for tile in goes { self.deck_breaks(tile); }
    }
    /// So much is left of something, from its far end on.
    pub fn lab_wear(&mut self, i: usize, left: f32) {
        let mut p = self.unprop(i);
        let keep = (p.body.skin.len() as f32 * left) as usize;
        for s in p.body.skin.iter_mut().skip(keep) { s.held = false; }
        p.body.left = p.body.skin.iter().filter(|s| s.held).count() as u32;
        self.props.push(p);
    }
    /// What stands there is set down as one thing at another place, so high, as if it had been carried there.
    pub fn lab_set_down(&mut self, i: usize, x: f32, y: f32, z: f32) {
        let body = self.unprop(i).body;
        let mut parts = vec![];
        let Some(figure) = crate::props::stand(&self.floor.things[i], 0., &mut parts) else { return };
        let (up, id) = (z - self.floor.ground_at(x, y), self.sim.next_id);
        let t = &mut self.floor.things[i];
        t.gone = true;
        let (at, by) = (gem_matter::V(x, y, up), gem_matter::V(x - t.x, y - t.y, up));
        for p in &mut parts { p.at = p.at + by; }
        self.sim.next_id += 1;
        self.lost.push(crate::lost::Lost { id, figure, body, parts, at, v: Default::default(), spin: Default::default(), rests: true, t: 0., owner: u32::MAX, suit: None, shard: None, wear: None, limp: None });
    }
    fn middle(&self, tile: usize) -> (f32, f32) { let w = self.floor.w as usize; ((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5) }
}
