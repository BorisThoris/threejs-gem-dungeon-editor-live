//! What is carried is made of something, and that tells once it is out of the hand. A flask is fired clay: near enough to a blast, or
//! come down on hard, it is in pieces, and what it held runs out and is what it is wherever it lies. Leather is soft and keeps none of
//! that out. How each thing fares is asked of `hoard::kind`, as it is of what a coffer holds.

use crate::data::Item;
use crate::ether::Body;
use crate::hoard::{Kind, kind};
use crate::lying::{figure, posed};
use crate::map::{Thing, ThingKind};
use crate::nav::clear;
use crate::secrets::What;
use crate::state::*;
use crate::tuning::{carried::*, noise};
use gem_matter::same::Same;
use gem_matter::{R, V};

/// How something loose fares. A key, a gem and what is written about the floor last: those are the floor's, and not the bag's.
fn fares(t: &Thing) -> Kind {
    match t.kind { ThingKind::Drop => kind(What::Item(t.n)), ThingKind::Charges => Kind::Powder, _ => Kind::Hard }
}

impl World {
    /// If it is glass it goes to pieces where it is, and they go on as it went, with that push. Says whether it did.
    pub(crate) fn flask_breaks(&mut self, i: usize, push: V) -> bool {
        let t = &self.floor.things[i];
        if t.gone || fares(t) != Kind::Glass { return false; }
        let (n, Some(f)) = (t.n, figure(t, &self.lore.tint)) else { return false };
        let (mut body, parts, turn, at, v, spin) = if let Some(k) = self.lost.iter().position(|l| l.goods() == Some(i)) {
            let l = self.lost.swap_remove(k);
            (l.body, l.parts, l.shard.map_or(R::ID, |s| s.turn), l.at, l.v, l.spin)
        } else {
            let Some((_, at, turn)) = self.goods_lie(i) else { return false };
            let mut parts = vec![];
            posed(f, at, turn, &mut parts);
            (Body::of(f, true, 0), parts, turn, at, V::default(), V::default())
        };
        // What it was worth was what was in it.
        for s in &mut body.skin { s.worth = 0.; }
        self.floor.things[i].gone = true;
        self.lying.retain(|l| l.thing != i);
        let all: Vec<usize> = crate::shards::held(&body).collect();
        let first = self.lost.len();
        self.shatters(f, &mut body, &parts, turn, &all, at, v + push, spin, 0);
        // Sherds so small hurt nobody.
        for s in self.lost[first..].iter_mut().filter_map(|l| l.shard.as_mut()) { s.spares(); }
        self.flask_spills(n, at.0, at.1);
        true
    }
    /// What was in it lies about there, for anybody to see. Whoever does knows from then on what it was.
    fn flask_spills(&mut self, n: i32, x: f32, y: f32) {
        self.noise(x, y, noise::HIT, false);
        let Some(item) = Item::from_index(n as usize) else { return };
        if let Some(stuff) = item.holds() { self.pour(stuff, x, y, HOLDS); }
        self.each(|w| {
            if (x - w.player.x).hypotenuse(y - w.player.y) > SEEN || !clear(&w.floor, w.player.x, w.player.y, x, y, false) { return; }
            let new = !w.knows(item);
            w.know(item);
            w.say(if new { format!("The flask breaks. It was a {}.", item.info().name) } else { "The flask breaks, and what was in it is on the floor.".into() });
        });
    }
    /// It has come down on something at that speed, straight on. Says whether it is in pieces.
    pub(crate) fn flask_lands(&mut self, i: usize, speed: f32) -> bool { speed > BREAKS && self.flask_breaks(i, V::default()) }
}
