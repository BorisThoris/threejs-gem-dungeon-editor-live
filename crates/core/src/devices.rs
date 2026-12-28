//! Hand tools use the same chains, loads, lantern and pools as the rest of the floor.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::ThingKind;
use crate::state::{Ev, World};
use crate::tuning::{USE_REACH, arms::{BULB, LIFT, MEMORY}, noise};
use gem_matter::{Stuff, V};

impl World {
    pub(crate) fn device_use(&mut self) {
        match self.player.arms.device {
            0 => self.bar(),
            1 => self.clamp_chain(),
            2 => self.winch(),
            3 if self.player.arms.stone => { if !self.drop_stone(false) { self.say("There is no room to lay the stone."); } }
            3 => {
                let at = self.floor_ahead(USE_REACH);
                if !self.lays_found(at) { self.say("Make a stone or take up a loose piece first."); }
            }
            4 => self.shutter(),
            5 => self.fill_bulb(),
            6 => self.listening_cup(),
            7 => self.prop_up(),
            _ => {}
        }
    }

    fn within_hand(&self, x: f32, y: f32) -> Option<f32> {
        let p = &self.player;
        let d = (x - p.x).hypotenuse(y - p.y);
        (d <= USE_REACH && crate::nav::clear(&self.floor, p.x, p.y, x, y, false)).then_some(d)
    }
    fn near_chain(&self) -> Option<usize> {
        self.floor.things.iter().filter(|t| t.kind == ThingKind::Line && !t.gone && t.state != crate::traps::DEAD)
            .filter_map(|t| Some((t.id, self.within_hand(t.x, t.y)?))).min_by(|a, b| a.1.against(&b.1)).map(|a| a.0)
    }
    fn clamp_chain(&mut self) {
        if let Some(i) = self.player.arms.clamp.take() {
            if let Some(t) = self.floor.things.get(i).filter(|t| !t.gone && t.state != crate::traps::DEAD) {
                if self.within_hand(t.x, t.y).is_none() {
                    self.player.arms.clamp = Some(i);
                    return self.say("Go back to the clamped link to free it.");
                }
                self.emit(Ev::Unbar, t.x, t.y, 0.);
            }
            return self.say("The clamp comes free.");
        }
        let Some(i) = self.near_chain() else { return self.say("Stand beside a chain.") };
        let t = &self.floor.things[i];
        self.player.arms.clamp = Some(i);
        self.emit(Ev::Bar, t.x, t.y, 0.);
        self.say("The clamp holds the chain. Free it here.");
    }
    fn winch(&mut self) {
        if let Some(i) = self.near_chain() {
            if !self.tug_chain(i) { self.say("The chain pulls no ready bow."); }
            return;
        }
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let Some(hit) = self.shard_ahead(face, USE_REACH * 2.) else { return self.say("Look at a loose piece or stand by a chain.") };
        let k = hit.piece;
        let weight = self.player_heft();
        let l = &mut self.lost[k];
        let Some(s) = &mut l.shard else { return };
        if s.rooted || !s.hinge_free() || s.moored != 0 { return self.say("It is fastened down."); }
        let a = (y - l.at.1).arctangent2(x - l.at.0);
        let scale = (weight / s.mass.larger(1.)).sqrt().smaller(1.);
        l.v = V(a.cosine(), a.sine(), 0.) * (LIFT * scale);
        (l.rests, l.t) = (false, 0.);
        s.woken();
        self.shard_theirs(k);
        self.emit(Ev::BowDraws, x, y, 1.);
        self.noise(x, y, noise::HIT, true);
    }
    fn shutter(&mut self) {
        let p = &mut self.player;
        let (x, y) = (p.x, p.y);
        if p.lamp_up {
            (p.lamp_up, p.arms.shutter, p.raise) = (false, true, 0.);
            self.emit(Ev::LampDown, x, y, 0.);
            self.say("The shutter hides the light.");
        } else if p.arms.shutter && p.oil > 0. && self.time >= p.gloom_until {
            (p.lamp_up, p.arms.shutter, p.raise) = (true, false, 0.);
            self.emit(Ev::LampUp, x, y, 0.);
            self.say("The shutter opens.");
        } else { self.say("Light the lantern first."); }
    }
    // A filled bulb is emptied over dry ground. To draw more, point at matching liquid.
    fn fill_bulb(&mut self) {
        let p = &self.player;
        let (x, y) = self.floor_ahead(USE_REACH).unwrap_or((p.x, p.y));
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        let fluids = [Stuff::Water, Stuff::Bile, Stuff::Balm];
        let selected = match p.arms.head { 3 => Some(0), 7 => Some(1), 8 => Some(2), _ => None };
        let pick = fluids.into_iter().position(|s| self.pools.on(tx, ty, |o| o == s) >= BULB);
        let (i, action) = if let Some(i) = pick {
            if p.arms.bulbs[i] == u8::MAX { return self.say("No empty bulbs."); }
            self.pools.drain(tx, ty, BULB, |o| o == fluids[i]);
            self.player.arms.bulbs[i] += 1;
            self.player.arms.head = [3, 7, 8][i];
            (i, "Filled a bulb with")
        } else if let Some(i) = selected.filter(|i| p.arms.bulbs[*i] > 0) {
            self.player.arms.bulbs[i] -= 1;
            self.pour(fluids[i], x, y, BULB);
            (i, "Poured out")
        } else { return self.say("Aim at a deep pool of water, bile or balm. Choose a filled head to pour."); };
        self.emit(Ev::Pour, x, y, fluids[i] as usize as f32);
        self.say(format!("{action} {}.", fluids[i].row().name));
    }
    fn listening_cup(&mut self) {
        let p = &self.player;
        let Some((_, from)) = p.arms.heard.filter(|(at, _)| self.time - at <= MEMORY) else { return self.say("The cup is quiet."); };
        let eighth = std::f32::consts::FRAC_PI_4;
        let side = (((from - p.face) / eighth).round() as i32).rem_euclid(8) as usize;
        let where_from = ["ahead", "ahead to the right", "on the right", "behind to the right", "behind", "behind to the left", "on the left", "ahead to the left"][side];
        self.say(format!("The last sound came from {where_from}."));
    }
    fn prop_up(&mut self) {
        if let Some(tile) = self.player.arms.braced {
            let w = self.floor.w as usize;
            let (x, y) = ((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5);
            if self.within_hand(x, y).is_none() { return self.say("Return to the prop to fold it."); }
            self.player.arms.braced = None;
            self.player.kits += 1;
            self.emit(Ev::Unbar, x, y, 0.);
            return self.say("The prop is down. Mind the load.");
        }
        if self.player.kits == 0 { return self.say("The prop needs one plank."); }
        let near = self.building.falls.iter().filter(|f| !f.loose)
            .filter_map(|f| Some((self.within_hand(f.x, f.y)?, f.x, f.y))).min_by(|a, b| a.0.against(&b.0));
        let Some((_, x, y)) = near else { return self.say("No failing load within reach."); };
        self.player.kits -= 1;
        self.player.arms.braced = Some(self.floor.idx(x, y));
        self.emit(Ev::Bar, x, y, 0.);
        self.noise(x, y, noise::BAR, true);
        self.say("The plank holds. Fold the prop here to take it back.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{building::Fall, machines::{READY, SLIPS}, support::Load};

    #[test]
    fn a_clamp_stops_the_pull_and_releasing_it_restores_the_same_chain() {
        let mut w = World::lab(7);
        let b = w.floor.add_thing(ThingKind::Wallbow, 9.5, 6.5, 0).id;
        w.floor.things[b].state = READY;
        let l = w.floor.add_thing(ThingKind::Line, 9.5, 8.5, 0);
        l.n = b as i32 + 2;
        let i = l.id;
        assert_eq!(w.pull_ends(i), Some(b));
        w.player.arms.device = 1;
        w.device_use();
        assert_eq!(w.pull_ends(i), None);
        w.player.arms.device = 2;
        w.device_use();
        assert_eq!(w.floor.things[b].state, READY);
        w.player.arms.device = 1;
        w.device_use();
        assert_eq!(w.pull_ends(i), Some(b));
        w.player.arms.device = 2;
        w.device_use();
        assert_eq!(w.floor.things[b].state, SLIPS);
    }
    #[test]
    fn prop_takes_a_plank_once_and_only_before_the_fall() {
        let mut w = World::lab(3);
        let i = w.lab_rest(ThingKind::Boards, 9.5, 8.5);
        let tile = w.floor.idx(9.5, 8.5);
        w.player.kits = 1;
        w.player.arms.device = 7;
        w.building.falls.push(Fall { thing: i, x: 9.5, y: 8.5, at: w.time, load: Load::Boards(tile), loose: true });
        w.device_use();
        assert_eq!(w.player.kits, 1);
        w.building.falls[0].loose = false;
        w.device_use();
        assert_eq!((w.player.kits, w.player.arms.braced), (0, Some(tile)));
        let h = w.floor.ground[tile];
        w.building_step(Default::default());
        assert!(w.building.falls.is_empty());
        assert_eq!(w.floor.ground[tile], h);
        w.device_use();
        w.device_use();
        assert_eq!((w.player.kits, w.player.arms.braced), (1, None));
    }
    #[test]
    fn a_bulb_takes_its_fill_from_the_floor_and_pours_once() {
        let mut w = World::lab(3);
        for at in w.pools.tile(9, 9).take(4) { assert!(w.pools.put(at, Stuff::Water, BULB / 4.)); }
        w.player.arms.device = 5;
        w.device_use();
        assert_eq!(w.player.arms.bulbs, [1, 0, 0]);
        assert_eq!(w.pools.on(9, 9, |s| s == Stuff::Water), 0.);
        w.device_use();
        assert_eq!(w.player.arms.bulbs, [0; 3]);
        let total: f32 = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Water).map(|c| c.deep).sum();
        assert!((total - BULB).abs() < 0.001);
    }
    #[test]
    fn the_shutter_needs_a_lit_lamp_and_the_cup_forgets() {
        let mut w = World::lab(3);
        w.player.arms.device = 4;
        w.player.lamp_up = false;
        w.device_use();
        assert!(!w.player.lamp_up);
        w.player.lamp_up = true;
        let oil = w.player.oil;
        w.device_use();
        assert!(!w.player.lamp_up && w.player.arms.shutter);
        w.device_use();
        assert!(w.player.lamp_up && !w.player.arms.shutter);
        assert_eq!(w.player.oil, oil);
        w.player.arms.device = 6;
        w.lab_noise(9.5, 5.5, 8.);
        w.hear();
        w.device_use();
        assert!(w.notice.contains("ahead"), "{}", w.notice);
        w.time += MEMORY + 1.;
        w.device_use();
        assert!(w.notice.contains("quiet"));
    }
    #[test]
    fn one_load_leaves_one_real_stone() {
        let mut w = World::lab(3);
        w.player.arms.device = 3;
        w.player.arms.stone = true;
        for _ in 0..2 { w.device_use(); }
        assert!(!w.player.arms.stone);
        assert_eq!(w.lost.iter().filter(|l| l.figure == gem_matter::Figure::Roundstone).count(), 1);
    }
}
