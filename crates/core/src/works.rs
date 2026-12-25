//! Furnish the rooms that already have a gate, pan, furnace or hanging lamp. No dice from the floor.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::{made::Made, map::ThingKind::*, state::*, tuning::arms::*};
use gem_matter::{Figure, Stuff};

// Both the ball of the clapper and the flared lip must still be on this piece.
pub(crate) fn rings(body: &crate::ether::Body) -> bool {
    let mut parts = vec![];
    gem_matter::pose(Figure::Bell, gem_matter::Act::Idle, 0., &mut parts);
    let (mut ball, mut lip) = (false, false);
    for (g, slot) in body.skin.iter().zip(&gem_matter::plan(Figure::Bell).slots) {
        if !g.held { continue; }
        let p = parts[slot.part as usize].put(slot.at);
        if p.2 > 0.4 { continue; }
        let r = p.0.hypotenuse(p.1);
        ball |= r < 0.16;
        lip |= r > 0.72;
        if ball && lip { return true; }
    }
    false
}

impl World {
    /// At the start of a contract or on opening a new floor, before any of the fittings can have been taken.
    pub(crate) fn furnish_works(&mut self) {
        if !self.anybody(|p| p.arms.kit != 0) || !(1..=crate::tuning::FLOORS).contains(&self.depth) { return; }
        let stations: Vec<_> = self.floor.things.iter().filter(|t| !t.gone && matches!(t.kind, Scale | Forge | Lamp | Sluice))
            .map(|t| (t.id, t.kind, t.room, t.x, t.y, t.n)).collect();
        let mut choir = false;
        for (id, k, r, x, y, n) in stations {
            let places = || self.bare_floor(r).into_iter().filter(|&(u, v)| {
                let i = self.floor.idx(u, v);
                self.floor.deck_over(i).is_none() && self.floor.door_at[i] < 0 && !self.floor.bare(i)
                    && self.mobs.iter().all(|m| (u - m.x).hypotenuse(v - m.y) > 1.)
                    && self.lost.iter().all(|l| (u - l.at.0).hypotenuse(v - l.at.1) > 1.)
                    && crate::nav::clear(&self.floor, x, y, u, v, false)
            });
            match k {
                Scale => {
                    if self.floor.bare(self.floor.idx(x, y)) { continue; }
                    let Some(bars) = self.pull_ends(id).filter(|b| self.floor.things[*b].kind == Bars) else { continue };
                    let near: Vec<_> = places().filter(|&(u, v)| (u-x).hypotenuse(v-y) < 3.).collect();
                    // A pan does something only at the end of a chain, and not from everywhere is there a way for one.
                    let mut more = vec![];
                    for (u, v) in near {
                        if more.len() == 2 { break; }
                        // The chain of the one before may lie there by now.
                        if self.floor.things.iter().any(|t| !t.gone && self.floor.idx(t.x, t.y) == self.floor.idx(u, v)) { continue; }
                        let pan = self.floor.add_thing(Scale, u, v, r).id;
                        if self.chain_to(pan, bars) { more.push((u, v)); } else { self.floor.things.pop(); }
                    }
                    if more.is_empty() { continue; }
                    for ((u, v), f) in std::iter::once((x, y)).chain(more).zip([Figure::Roundstone, Figure::Crate, Figure::Urn]) { self.hoist(f, u, v); }
                }
                Forge if self.floor.made_of(r) == Some(Made::Smithy) => {
                    let low: Vec<_> = places().filter(|&(u, v)| (u-x).hypotenuse(v-y) < 3.).collect();
                    if let Some(&(u, v)) = low.last() { self.hoist(Figure::Roundstone, u, v); }
                    for &(u, v) in low.iter().rev().skip(1) {
                        let i = self.floor.idx(u, v);
                        self.floor.ceil[i] = self.floor.ceil[i].smaller(self.floor.ground[i] + LOW);
                    }
                }
                Lamp if !choir => {
                    let Some((u, v)) = places().find(|&(u, v)| (u-x).hypotenuse(v-y) < 3.) else { continue };
                    self.hoist(Figure::Bell, u, v);
                    choir = true;
                }
                Sluice if n == Stuff::Water as i32 => {
                    // A movable obstruction downstream, never over the opening itself.
                    if let Some((u, v)) = self.bare_floor(r).into_iter().filter(|&(u,v)| (u-x).hypotenuse(v-y) > 2.)
                        .min_by(|a,b| self.floor.ground_at(a.0, a.1).against(&self.floor.ground_at(b.0, b.1))) {
                        self.lay_piece(Figure::Crate, gem_matter::V(u, v, 0.), gem_matter::yaw(0.));
                    }
                }
                _ => {}
            }
        }
        let kilns: Vec<_> = self.floor.made.iter().filter(|m| m.what == Made::Limepit).filter_map(|m| m.lies.first().copied()).collect();
        for l in kilns {
            let r = self.floor.room_of(l.x, l.y);
            if let Some((u, v)) = self.bare_floor(r as usize).into_iter().find(|&(u,v)| (u-l.x).hypotenuse(v-l.y) > 2. && (u-l.x).hypotenuse(v-l.y) < 4.) {
                self.pour(Stuff::Quicklime, u, v, DRY_LIME);
                self.hoist(Figure::Urn, u, v);
            }
        }
    }
    pub(crate) fn hoist(&mut self, f: Figure, x: f32, y: f32) {
        let i = self.floor.idx(x, y);
        self.floor.ceil[i] = self.floor.ceil[i].larger(self.floor.ground[i] + HOIST);
        self.suspend(f, x, y);
    }
    pub(crate) fn works_line(&self, r: usize) -> Option<&'static str> {
        if !self.anybody(|p| p.arms.kit != 0) { return None; }
        let here = |f| self.lost.iter().any(|l| l.figure == f && self.floor.room_of(l.at.0, l.at.1) == r as i32);
        if here(Figure::Bell) { return Some("The Crooked Choir. One chain holds the bell. The other rope leads to the lamp."); }
        if self.floor.things.iter().filter(|t| t.room == r && t.kind == Scale).count() >= 3 { return Some("The Counting House. Three pans, one lock. Which load will lift the bars?"); }
        match self.floor.made_of(r)? {
            Made::Limepit => Some("The White Kiln. A little water boils in that dust. Mind where you stand."),
            Made::Smithy if here(Figure::Roundstone) => Some("The Low Foundry. No room to raise a head under the eaves. Look up by the stone."),
            Made::Sluice => Some("The Lake Below. One wheel, one flood. Shift that crate before opening it."),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_bell_falls_silent_when_its_clapper_is_shot_away() {
        let mut b = crate::ether::Body::of(Figure::Bell, true, 0);
        assert!(rings(&b));
        let mut parts = vec![];
        gem_matter::pose(Figure::Bell, gem_matter::Act::Idle, 0., &mut parts);
        for (g, slot) in b.skin.iter_mut().zip(&gem_matter::plan(Figure::Bell).slots) {
            let p = parts[slot.part as usize].put(slot.at);
            if p.0.hypotenuse(p.1) < 0.20 && p.2 < 0.5 { g.held = false; }
        }
        assert!(!rings(&b));
    }
    #[test]
    fn a_freed_practice_stone_opens_the_bars() {
        let mut w = World::lab(7);
        w.lab_counterweight();
        let bars = w.floor.things.iter().find(|t| t.kind == Bars).unwrap().id;
        for _ in 0..60 { w.step(&Input::default()); }
        assert!(!w.floor.things[bars].on);
        w.lab_unchain(0);
        for _ in 0..180 {
            w.step(&Input::default());
            if w.floor.things[bars].on { return; }
        }
        panic!("pan weighs {}, needs {}", w.weight_on(7, 5), crate::tuning::cages::LIFTS);
    }
    #[test]
    fn a_still_load_on_a_chain_is_not_ammunition() {
        let mut w = World::lab(7);
        w.hoist(Figure::Roundstone, w.player.x, w.player.y);
        w.lost.iter_mut().find(|l| l.figure == Figure::Roundstone).unwrap().rests = true;
        w.step(&Input { bench: 18, ..Default::default() });
        assert!(!w.player.arms.stone);
    }
    #[test]
    fn the_chains_above_the_pans_do_not_weigh_on_them() {
        let (mut w, _, _) = World::lab_cage(7, Stuff::Iron);
        w.player.arms.kit = 28;
        w.furnish_works();
        assert_eq!(w.floor.things.iter().filter(|t| t.kind == Scale).count(), 3);
        for _ in 0..90 { w.step(&Input::default()); }
        w.audit().unwrap();
        assert_eq!(w.lost.iter().filter(|l| l.figure == Figure::Mooring).count(), 3);
        for l in &w.lost {
            if l.figure == Figure::Roundstone {
                assert!(l.at.2 > 0.6 && w.weight_on(l.at.0 as i32, l.at.1 as i32) < crate::tuning::cages::LIFTS, "{:?}", l.at);
            }
        }
        let copy = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
        assert_eq!(w.save_differs(&copy), None);
    }
}
