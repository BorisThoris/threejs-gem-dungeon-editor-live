//! An old stone cart stands clear of the cellar road. One iron fitting is still worth taking.

use gem_matter::{Figure, GRAIN, Stuff, plan};
use gem_matter::same::Alike;

use crate::land::{SKY, Soil, ways};
use crate::map::{Floor, SOLID, Thing, ThingKind, Tile};
use crate::state::{Ev, World};
use crate::tuning::{ether::GRAINS_MAX, noise, worksite::*};

/// A standing salvage cart, as distinct from the wedged carts below.
const RECLAIM: u8 = 1;
/// A refused road payment can leave an empty slot if other things appeared in the same frame.
const WITHDRAWN: i32 = -1;

pub(crate) fn is_cart(t: &Thing) -> bool { t.kind == ThingKind::Cart && t.v == RECLAIM }

pub fn cart_figure(t: &Thing) -> Figure {
    if !is_cart(t) { Figure::Cart } else if t.on { Figure::CartBraced } else { Figure::CartWorn }
}

/// On an open shoulder in sight of the way, with room for a delver to pass on either side.
pub(crate) fn lay(f: &mut Floor) {
    if !f.is_country() || f.things.iter().any(|t| is_cart(t) && t.n != WITHDRAWN) { return; }
    let stair = ways(f.seed)[2];
    let walked = f.steps(stair);
    let center = (stair.0 as i32, stair.1 as i32);
    let mut best = None;
    for y in center.1 - SEARCH..=center.1 + SEARCH {
        for x in center.0 - SEARCH..=center.0 + SEARCH {
            let at = (x as f32 + 0.5, y as f32 + 0.5);
            let d = walked[f.idx(at.0, at.1)];
            if !(NEAR..=FAR).contains(&d) { continue; }
            let around = (-1..=1).flat_map(|b| (-1..=1).map(move |a| tile_center(x + a, y + b)));
            if !around.clone().all(|(a, b)| {
                let i = f.idx(a, b);
                f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.ceil[i] >= SKY
                    && f.ground[i] >= f.ground_at(at.0, at.1) - LEVEL
                    && f.ground[i] <= f.ground_at(at.0, at.1) + LEVEL
            }) { continue; }
            if matches!(f.soil_at(at.0, at.1), Soil::Path | Soil::Bed) { continue; }
            if f.things.iter().any(|t| !t.gone && (t.x - at.0).abs() < CLEAR && (t.y - at.1).abs() < CLEAR) { continue; }
            let roadside = around.filter(|&(a, b)| f.soil_at(a, b) == Soil::Path).count();
            let score = (roadside == 0, d, y, x);
            if best.is_none_or(|(was, _)| score < was) { best = Some((score, at)); }
        }
    }
    let Some((_, (x, y))) = best else { return };
    let room = f.room_of(x, y).max(0) as usize;
    let withdrawn = f.things.iter().position(|t| is_cart(t) && t.n == WITHDRAWN);
    let cart = f.add_thing(ThingKind::Cart, x, y, room);
    (cart.state, cart.v) = (crate::carts::STANDS, RECLAIM);
    if let Some(i) = withdrawn {
        let mut cart = f.things.pop().expect("a new cart");
        cart.id = i;
        f.things[i] = cart;
    }
}

fn tile_center(x: i32, y: i32) -> (f32, f32) { (x as f32 + 0.5, y as f32 + 0.5) }

impl World {
    pub(crate) fn stands_worksite(&mut self) {
        if self.home.road && self.ways.above && self.is_above() && self.worksite_at().is_none() {
            lay(&mut self.floor);
            self.sim.dirty = true;
        }
    }

    /// The shell refused the road payment in the frame it was made.
    pub(crate) fn withdraw_worksite(&mut self) {
        let Some(i) = self.floor.things.iter().position(|t| is_cart(t) && !t.gone && t.n != WITHDRAWN) else { return };
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        self.solidify(x, y, false);
        if i + 1 == self.floor.things.len() { self.floor.things.pop(); }
        else { (self.floor.things[i].gone, self.floor.things[i].n) = (true, WITHDRAWN); }
    }

    /// Where the cart stands, or the spot where it has been dismantled.
    pub fn worksite_at(&self) -> Option<(f32, f32)> {
        if !self.floor.is_country() { return None; }
        self.floor.things.iter().find(|t| is_cart(t) && t.n != WITHDRAWN).map(|t| (t.x, t.y))
    }

    pub(crate) fn worksite_line(&self, t: &Thing) -> (String, bool) {
        let (line, ok) = if t.on {
            ("Take the iron fitting off the braced cart", self.grains.len() + self.cart_iron(t) <= GRAINS_MAX)
        } else if self.prop(t.id).is_some() {
            ("The old cart is already damaged. Break it up to take what remains", false)
        } else if self.player.kits == 0 {
            ("Brace the old cart with one plank to recover its iron", false)
        } else {
            ("Brace the old cart with one plank", true)
        };
        (if t.on && !ok { "Clear the loose debris before taking off the fitting" } else { line }.into(), ok)
    }

    fn cart_iron(&self, t: &Thing) -> usize {
        match self.prop(t.id) {
            Some(p) => p.body.skin.iter().filter(|s| s.held && s.stuff == Stuff::Iron).count(),
            None => plan(cart_figure(t)).slots.iter().filter(|s| s.stuff == Stuff::Iron).count(),
        }
    }

    pub(crate) fn worksite_salvage(&mut self, i: usize) {
        let t = &self.floor.things[i];
        if t.gone || !is_cart(t) || !self.worksite_line(t).1 { return; }
        let (x, y) = (t.x, t.y);
        if !t.on {
            self.player.kits -= 1;
            self.floor.things[i].on = true;
            self.emit(Ev::Bar, x, y, 0.);
            self.noise(x, y, noise::BAR, true);
            return self.say("The plank holds the cart. The iron fitting can come off.");
        }

        // Every grain taken out was held by the cart. The timber, plank and stone come apart where they stood.
        let mut p = self.unprop(i);
        let mut parts = Vec::new();
        let f = crate::props::stand(&self.floor.things[i], p.sunk, &mut parts).expect("a cart has a figure");
        self.solidify(x, y, false);
        for (k, slot) in plan(f).slots.iter().enumerate() {
            let s = &p.body.skin[k];
            if !s.held || s.stuff != Stuff::Iron { continue; }
            let at = parts[slot.part as usize].put(slot.at);
            let s = p.body.drop(slot, k);
            let near = self.within(at.0, at.1);
            let (x, y) = self.home(at.0, at.1, at.2, near);
            self.free(s.loose(x, y, at.2.larger(GRAIN * 0.5), (0., 0., 0.), false).splinter());
        }
        self.props.push(p);
        self.smash(i);
        self.say("The iron is loose. Take what you can carry.");
    }
}
