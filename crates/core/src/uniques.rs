//! What there is only one of in a run, and what the stuff of it does. Each rule asks the bank what a thing is made of. None asks
//! what it is called, so the next thing made of the same does the same.
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, Stuff};
use gem_matter::bank::calls;
use crate::arsenal::outfit::{ROOT, ROOT_NAME, ROOT_STUFF};
use crate::craft::Coat;
use crate::damp::lives;
use crate::make::Make;
use crate::map::ThingKind;
use crate::nav::clear;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{DT, uniques::*};
use crate::{Relic, Weapon};

/// What the first chest of a run may hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Unique { Leech, Rod, Coat, Boot }
const ALL: [Unique; 4] = [Unique::Leech, Unique::Rod, Unique::Coat, Unique::Boot];

/// What a blade is made of, if that runs. It keeps its shape only as long as there is enough of it.
fn runs(m: Make) -> Option<Stuff> { Some(m.material()).filter(|s| s.row().flow.is_some()) }

impl Player {
    /// How full a blade of something that runs is, 0 to 1. None: it is of something that stays as it is.
    pub fn fullness(&self, w: Weapon) -> Option<f32> {
        let of = runs(self.loot.get(w)?)?;
        Some(self.gear.bound.coats[w as usize].filter(|c| c.stuff == of).map_or(0., |c| c.left as f32 / LEECH_HOLDS as f32).smaller(1.))
    }
    /// The make of a weapon as it is in the hand now, which for a blade that fills and dries is not always as the smith left it.
    pub fn shown(&self, w: Weapon) -> Option<Make> { let m = self.loot.get(w)?; Some(self.fullness(w).map_or(m, |k| m.filled(k))) }
    /// Whether the coat has hold of the ground.
    pub fn rooted(&self, still: f32) -> bool {
        still >= ROOTS_AFTER && self.vz == 0. && !self.motion.swim && !self.climbing()
            && self.gear.plates.as_ref().is_some_and(|(f, b)| living(*f, b))
    }
}
/// One drop less.
fn dries(coat: &mut Option<Coat>, of: Stuff) { if let Some(c) = coat.filter(|c| c.stuff == of) { *coat = (c.left > 1).then_some(Coat { left: c.left - 1, ..c }); } }
/// Whether a coat is of something that still grows.
fn living(f: Figure, b: &crate::ether::Body) -> bool { crate::gear::coat_material(crate::gear::lining(f, b), 0).is_some_and(lives) }
/// A coat that is alive does not fall to dust where it lies.
pub(crate) fn lasts(l: &crate::lost::Lost) -> bool { l.suit.is_some() && l.limp.is_none() && living(l.figure, &l.body) }

impl World {
    // ------------------------------------------------------------ a blade of what runs in others
    /// The blade in hand has gone into somebody. If what runs out of them is what it is made of, it takes it up. Says whether it did.
    pub(crate) fn blade_drinks(&mut self, m: &Mob) -> bool {
        let w = self.player.weapon;
        let Some(of) = self.player.loot.get(w).and_then(runs) else { return false };
        // What stopped at a shield drew nothing.
        if m.sap() != Some(of) || m.hurt_until <= self.time { return false; }
        let had = self.player.gear.bound.coats[w as usize].filter(|c| c.stuff == of).map_or(0, |c| c.left);
        self.player.gear.bound.coats[w as usize] = Some(Coat { stuff: of, left: (had + LEECH_DRINKS).smaller(LEECH_HOLDS) });
        true
    }
    /// It dries as fast as a pool of it does, in the hand and in the pack.
    fn blades_dry(&mut self) {
        for &w in Weapon::ALL {
            let Some(of) = self.player.loot.get(w).and_then(runs) else { continue };
            let lasts = of.row().flow.map_or(0., |f| f.lasts);
            if lasts <= 0. || !self.beats(lasts / LEECH_HOLDS as f32) { continue; }
            dries(&mut self.player.gear.bound.coats[w as usize], of);
        }
    }
    /// And so does one that lies on the floor.
    pub(crate) fn lying_blades_dry(&mut self) {
        for k in 0..self.lost.len() {
            let Some(of) = self.lost[k].wear.as_ref().and_then(|w| w.made).and_then(runs) else { continue };
            let lasts = of.row().flow.map_or(0., |f| f.lasts);
            if lasts <= 0. || !self.beats(lasts / LEECH_HOLDS as f32) { continue; }
            if let Some(w) = &mut self.lost[k].wear { dries(&mut w.coat, of); }
        }
    }
    /// Whether another of so many seconds is over with this step.
    fn beats(&self, secs: f32) -> bool { (self.time / secs).floor() > ((self.time - DT) / secs).floor() }

    // ------------------------------------------------------------ a point that calls a charge
    /// The nearest point in the room that a charge would go to before anything else, and whose hand it is in.
    fn calling(&self, x: f32, y: f32) -> Option<(f32, f32, Option<usize>)> {
        let room = self.floor.room_of(x, y);
        let held = self.everybody().filter(|(_, p)| p.stands() && p.loot.get(p.weapon).is_some_and(|m| calls(m.material())) && p.weapon_in(p.weapon_hand()) == Some(p.weapon)).map(|(k, p)| {
            let far = (crate::nav::ray(&self.floor, p.x, p.y, p.face, ROD_AHEAD) - 0.1).larger(0.);
            (p.x + p.face.cosine() * far, p.y + p.face.sine() * far, Some(k))
        });
        let lying = self.lost.iter().filter(|l| l.wear.as_ref().is_some_and(|w| w.made.is_some_and(|m| calls(m.material())))).map(|l| (l.at.0, l.at.1, None));
        let far = |p: &(f32, f32, Option<usize>)| (p.0 - x).hypotenuse(p.1 - y);
        held.chain(lying).filter(|p| self.floor.room_of(p.0, p.1) == room && far(p) < ROD_CALLS).min_by(|a, b| far(a).against(&far(b)))
    }
    /// A charge comes down in the room. If something calls it, it goes there, through whoever is at the point and whoever holds it.
    /// Says where it runs on from, and that is where it came down if nothing did.
    pub(crate) fn called_away(&mut self, x: f32, y: f32) -> (f32, f32) {
        let Some((px, py, whose)) = self.calling(x, y) else { return (x, y) };
        self.emit(Ev::Arc, px, py, 1.);
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.fightable() && (m.x - px).hypotenuse(m.y - py) < ROD_STRIKES + m.girth()) {
            if !clear(&self.floor, px, py, m.x, m.y, false) || self.prism_feeds(m, 0.) { continue; }
            self.wound(m, crate::tuning::wet::ARC_IRON, (m.y - py).arctangent2(m.x - px), 0.1, crate::ether::Cut::None);
            self.being_shorts(m);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        if let Some(k) = whose { self.each_of(1 << k, |w| w.sear("a charge, down the rod in your hand", px, py)); }
        (px, py)
    }

    // ------------------------------------------------------------ a coat that is alive
    /// Somebody would be off again. A coat that has taken root lets go only after a pull. Says whether it holds them yet.
    pub(crate) fn roots_hold(&mut self, input: &Input) -> bool {
        if !self.player.rooted(self.sim.still) { return false; }
        if input.mx.hypotenuse(input.my) > 0.1 || input.jump {
            // Every step adds one of stillness.
            self.sim.still = self.sim.still.smaller(ROOTS_AFTER + ROOT_PULLS) - 2. * DT;
            if self.sim.still < ROOTS_AFTER { self.sim.still = 0.; return false; }
        }
        true
    }
    /// It drinks where its wearer stands in the wet, and closes its own gaps.
    fn coat_mends(&mut self) {
        let Some((f, b)) = &self.player.gear.plates else { return };
        if !living(*f, b) { return; }
        let whole = b.worn >= b.clad;
        if self.sim.still >= ROOTS_AFTER && self.sim.still - DT < ROOTS_AFTER { self.say("The coat has taken root. Pull to be off."); }
        if whole || !self.beats(ROOT_BEAT) { return; }
        let (x, y) = (self.player.x, self.player.y);
        let wet = self.wades(x, y) || self.streams.spate.showers(self.floor.idx(x, y)) || self.sky.on && self.rains_on(x, y) > 0.
            || self.pools.drain(x as i32, y as i32, ROOT_DRINKS, |s| s == Stuff::Water) > 0.;
        if !wet { return; }
        let cut = self.player.arms.lining;
        let (f, b) = self.player.gear.plates.as_mut().expect("just asked");
        let p = gem_matter::plan(*f);
        let gaps: Vec<usize> = (0..p.slots.len()).filter(|&i| p.slots[i].worn && !b.skin[i].held).take(ROOT_GROWS).collect();
        for i in gaps { if let Some(s) = crate::gear::coat_material(cut, i) { b.put(p, i, crate::gear::coat_grain(&p.slots[i], b.skin[i], s)); } }
    }

    pub(crate) fn uniques_step(&mut self) { self.blades_dry(); self.coat_mends(); }

    // ------------------------------------------------------------ where they are
    /// The first chest somebody opens on the first floor holds one of them besides. Which it is follows from the run. Says its name.
    pub(crate) fn unique_out_of(&mut self, chest: usize) -> Option<String> {
        if self.depth != 1 || self.cycle != 0 || self.sim.lab { return None; }
        if self.floor.things.iter().enumerate().any(|(i, t)| i != chest && t.kind == ThingKind::Chest && t.on && !crate::locker::is_locker(t)) { return None; }
        let mut dice = Rng::named(self.seed, "unique");
        let mut one = *dice.pick(&ALL);
        if one == Unique::Boot && self.has(Relic::Glove) { one = *dice.pick(&ALL[..3]); }
        Some(self.gives_unique(one, dice.next()))
    }
    pub(crate) fn gives_unique(&mut self, one: Unique, seed: u32) -> String {
        let (x, y) = (self.player.x, self.player.y);
        match one {
            Unique::Leech | Unique::Rod => {
                let m = Make::rare(seed, (one == Unique::Rod) as usize);
                let w = m.weapon();
                let at = if self.receive_arm(w, m).is_ok() || self.player.loot.add((w, m)) { self.emit(Ev::WeaponGet, x, y, w as usize as f32); "" } else { self.drop_make(m, x, y); " on the floor" };
                format!("the {}{at}", m.name(w))
            }
            Unique::Coat => {
                let mut b = crate::gear::suit(Figure::Ironhand);
                crate::gear::clothe(&mut b, ROOT_STUFF);
                if self.player.gear.plates.is_none() {
                    self.player.gear.plates = Some((Figure::Ironhand, b));
                    self.player.arms.lining = ROOT;
                    return format!("the {ROOT_NAME}, which closes round you");
                }
                let a = self.player.face;
                let at = self.within(x + a.cosine() * 0.6, y + a.sine() * 0.6);
                self.lay_suit(Figure::Ironhand, b, at, a, 9.);
                format!("the {ROOT_NAME} on the floor")
            }
            Unique::Boot => {
                self.player.relics.push(Relic::Glove);
                self.emit(Ev::RelicGet, x, y, Relic::Glove as usize as f32);
                format!("the {}", Relic::Glove.info().name)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input, map::MobKind};
    const UP: f32 = -std::f32::consts::FRAC_PI_2;

    fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.lab_stand(9.5, 8.5); w.player.face = UP; w }
    fn step(w: &mut World, i: Input) { (w.player.lives, w.player.max_lives) = (9, 9); w.step(&Input { aim: Some(UP), ..i }); w.audit().unwrap(); }
    fn wait(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as usize { step(w, Input::default()); } }
    fn wields(w: &mut World, which: usize) -> Weapon {
        let m = Make::rare(7, which);
        if !w.player.weapons.contains(&m.weapon()) { w.receive_arm(m.weapon(), m).unwrap(); }
        w.player.loot.put(m.weapon(), m);
        w.player.draw_weapon(m.weapon());
        m.weapon()
    }
    /// One blow at whoever stands there, who neither moves nor dies of it.
    fn cuts(w: &mut World, kind: MobKind) {
        w.mobs.clear();
        let m = w.spawn(kind, 9.5, 7.5);
        (m.hp, m.max_hp) = (90, 90);
        for k in 0..70 {
            for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; }
            step(w, Input { attack: k == 0, ..Default::default() });
        }
    }
    /// Either save, read again.
    fn saves(w: &mut World) -> [World; 2] {
        w.write_checkpoint();
        w.finish_ahead();
        [w.checkpoint_now(), w.save_exact()].map(|s| World::resume(&s).unwrap())
    }

    #[test]
    fn a_blade_of_blood_grows_with_what_bleeds_and_dries_again() {
        let mut w = lab();
        let k = wields(&mut w, 0);
        let reach = |w: &World| w.player.working_arm().reach;
        let harm = |w: &World| w.player.working_arm().damage;
        let (dry, weak) = (reach(&w), harm(&w));
        cuts(&mut w, MobKind::Bonehand);
        assert_eq!(w.player.fullness(k), Some(0.), "there is no blood in bones");
        // Nor does blood eat iron, or take the edge off.
        w.player.gear.bound.coats[k as usize] = Some(Coat { stuff: Stuff::Blood, left: LEECH_HOLDS });
        w.player.gear.dull[k as usize] = 0.;
        cuts(&mut w, MobKind::Bonehand);
        assert!(w.player.gear.bound.coats[k as usize].unwrap().left >= LEECH_HOLDS - 1 && w.player.gear.dull[k as usize] < crate::tuning::craft::BILE_DULLS);
        w.player.gear.bound.coats[k as usize] = None;
        for _ in 0..8 { cuts(&mut w, MobKind::Stoat); }
        w.mobs.clear();
        assert!(w.player.fullness(k).unwrap() > 0.7, "{:?}", w.player.fullness(k));
        assert!(reach(&w) > dry * 1.5 && harm(&w) >= weak + 2, "{} and {} after {dry} and {weak}", reach(&w), harm(&w));
        let full = w.player.fullness(k);
        // It is the same blade put away and taken up again.
        let (wear, fitting) = w.pack_arm(k).unwrap();
        assert!(w.unpack_arm(k, wear, fitting));
        assert_eq!(w.player.fullness(k), full);
        w.player.draw_weapon(k);
        let lasts = Stuff::Blood.row().flow.unwrap().lasts;
        wait(&mut w, lasts * 0.3);
        assert!(w.player.fullness(k) < full && reach(&w) > dry);
        wait(&mut w, lasts * 0.8);
        assert_eq!((w.player.fullness(k), reach(&w), harm(&w)), (Some(0.), dry, weak));
        // On the floor it dries as well.
        w.player.gear.bound.coats[k as usize] = Some(Coat { stuff: Stuff::Blood, left: LEECH_HOLDS });
        w.drop_make(Make::rare(9, 0), 6.5, 6.5);
        let l = w.lost.last_mut().unwrap();
        l.wear.as_mut().unwrap().coat = Some(Coat { stuff: Stuff::Blood, left: LEECH_HOLDS });
        let id = l.id;
        wait(&mut w, lasts * 0.5);
        let left = w.lost.iter().find(|l| l.id == id).and_then(|l| l.wear.as_ref()).unwrap().coat.unwrap().left;
        assert!((LEECH_HOLDS / 2 - 1..=LEECH_HOLDS / 2 + 1).contains(&left), "{left}");
    }
    #[test]
    fn water_washes_a_blade_of_blood_away() {
        let mut w = lab();
        let k = wields(&mut w, 0);
        w.player.gear.bound.coats[k as usize] = Some(Coat { stuff: Stuff::Blood, left: LEECH_HOLDS });
        for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 7.6); }
        w.rinse(9.5, 7.6);
        assert_eq!(w.player.fullness(k), Some(0.));
        w.audit().unwrap();
    }

    #[test]
    fn any_charge_in_the_room_goes_to_the_point_of_the_rod() {
        let shot = |held: bool, rod: bool| {
            let mut w = lab();
            // It comes down on dry stone three tiles from anybody.
            w.lab_guard(9.5, 6.9, false);
            for m in &mut w.mobs { (m.hp, m.max_hp) = (40, 40); m.set(Mode::Stagger); m.timer = 9.; }
            if rod && held { wields(&mut w, 1); }
            if rod && !held { w.drop_make(Make::rare(7, 1), 9.5, 6.9); }
            // Whoever has only just come in cannot be hurt yet.
            w.player.safe_until = 0.;
            let lives = w.player.lives;
            w.arc(12.5, 8.5);
            w.audit().unwrap();
            (w.mobs[0].hp < 40, w.player.lives < lives)
        };
        assert_eq!(shot(true, false), (false, false));
        assert_eq!(shot(true, true), (true, true), "in the hand it goes through the hand");
        assert_eq!(shot(false, true), (true, false), "on the floor it is only the floor");
    }
    #[test]
    fn a_charge_leaves_the_pool_it_came_down_in_for_the_rod() {
        for rod in [false, true] {
            let mut w = lab();
            w.lab_pour(Stuff::Water, 12.5, 8.5);
            w.lab_guard(12.5, 8.5, false);
            for m in &mut w.mobs { (m.hp, m.max_hp) = (40, 40); }
            if rod { w.drop_make(Make::rare(7, 1), 9.5, 5.5); }
            w.arc(12.5, 8.5);
            assert_eq!(w.mobs[0].hp < 40, !rod);
        }
    }

    /// The coat on, with a third of it gone.
    fn torn() -> World {
        let mut w = lab();
        w.gives_unique(Unique::Coat, 1);
        let (f, b) = w.player.gear.plates.as_mut().unwrap();
        let p = gem_matter::plan(*f);
        for i in (0..p.slots.len()).filter(|&i| p.slots[i].worn).step_by(3) { b.drop(&p.slots[i], i); }
        w
    }
    fn worn(w: &World) -> u32 { w.player.gear.plates.as_ref().unwrap().1.worn }
    #[test]
    fn a_coat_of_roots_mends_in_water_and_nowhere_else() {
        let mut w = torn();
        let had = worn(&w);
        wait(&mut w, 2.);
        assert_eq!(worn(&w), had);
        let i = w.floor.idx(9.5, 8.5);
        w.floor.tiles[i] = crate::map::Tile::Water;
        wait(&mut w, 2.);
        assert!(worn(&w) >= had + 7 * ROOT_GROWS as u32);
        wait(&mut w, 45.);
        let (f, b) = w.player.gear.plates.as_ref().unwrap();
        assert_eq!((b.worn, crate::gear::lining(*f, b)), (b.clad, ROOT));
        // Any other coat has to be patched by hand.
        let mut w = torn();
        w.player.arms.lining = crate::arsenal::outfit::WATCH;
        w.player.clothe();
        w.floor.tiles[i] = crate::map::Tile::Water;
        let had = worn(&w);
        wait(&mut w, 2.);
        assert_eq!(worn(&w), had);
    }
    #[test]
    fn a_coat_of_roots_holds_whoever_stands_still_until_they_pull() {
        let go = |w: &mut World, steps: usize| { let y = w.player.y; for _ in 0..steps { step(w, Input { my: -1., ..Default::default() }); } y - w.player.y };
        let mut w = lab();
        w.gives_unique(Unique::Coat, 1);
        wait(&mut w, ROOTS_AFTER * 0.8);
        assert!(go(&mut w, 20) > 0.5, "it has not had the time");
        wait(&mut w, ROOTS_AFTER + 1.5);
        let pull = (ROOT_PULLS / DT) as usize;
        assert!(go(&mut w, pull - 3) < 0.01);
        assert!(go(&mut w, 25) > 0.5, "one pull is enough");
        assert!(go(&mut w, 25) > 0.5);
    }

    #[test]
    fn each_of_them_is_the_same_after_either_save() {
        for one in ALL {
            let mut w = World::new(3, Delver::ALL[0]);
            w.gives_unique(one, 11);
            if one == Unique::Leech {
                w.player.loot.put(Weapon::Sword, Make::rare(11, 0));
                w.player.loot.unpack_find(Weapon::Sword, Make::rare(11, 0).seed());
                w.player.gear.bound.coats[Weapon::Sword as usize] = Some(Coat { stuff: Stuff::Blood, left: 20 });
            }
            for back in saves(&mut w) {
                let (a, b) = (&w.player, &back.player);
                assert_eq!((&a.relics, &a.loot, &a.weapons, a.arms.lining), (&b.relics, &b.loot, &b.weapons, b.arms.lining), "{one:?}");
                assert_eq!(a.gear.plates.as_ref().map(|p| &p.1.skin), b.gear.plates.as_ref().map(|p| &p.1.skin), "{one:?}");
                assert_eq!(a.fullness(Weapon::Sword), b.fullness(Weapon::Sword));
            }
            w.finish_ahead();
        }
    }
    #[test]
    fn the_first_chest_of_a_run_holds_one_of_them_and_the_next_does_not() {
        let mut seen = [0; 4];
        for seed in 0..40 {
            let mut w = World::new(seed, Delver::ALL[0]);
            let chests: Vec<usize> = (0..w.floor.things.len()).filter(|&i| w.floor.things[i].kind == ThingKind::Chest).collect();
            assert!(!chests.is_empty(), "seed {seed} has no chest on the first floor");
            let first = w.clone().unique_out_of(chests[0]).expect("the first chest");
            seen[["Leech", "Rod", "Coat", "Boot"].iter().position(|n| first.contains(n)).unwrap()] += 1;
            w.floor.things[chests[0]].on = true;
            if let Some(&next) = chests.get(1) { assert_eq!(w.unique_out_of(next), None); }
            w.depth = 2;
            assert_eq!(w.unique_out_of(chests[0]), None);
        }
        assert!(seen.iter().all(|n| *n > 2), "{seen:?}");
    }
    #[test]
    fn whoever_opens_the_first_chest_has_what_it_says() {
        for seed in 0..12 {
            let mut w = World::new(seed, Delver::ALL[0]);
            w.phase = Phase::Play;
            w.mobs.clear();
            let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Chest && !crate::locker::is_locker(t)).unwrap();
            let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
            let (x, y) = w.free_near(x, y);
            w.lab_stand(x, y);
            w.use_target(crate::sim::Target::Thing(i));
            assert!(w.floor.things[i].on, "seed {seed}");
            let p = &w.player;
            let rare = |m: Option<Make>| m.is_some_and(|m| [Make::rare(0, 0), Make::rare(0, 1)].iter().any(|r| r.name(r.weapon()) == m.name(m.weapon())));
            let has = p.relics.contains(&Relic::Glove) || p.arms.lining == ROOT || Weapon::ALL.iter().any(|&k| rare(p.loot.get(k)))
                || p.loot.finds().any(|f| rare(Some(f.1))) || w.lost.iter().any(|l| lasts(l) || rare(l.wear.as_ref().and_then(|w| w.made)));
            assert!(has, "seed {seed}: {}", w.notice);
            w.audit().unwrap();
        }
    }
    #[test]
    fn the_same_dungeon_does_not_pay_twice() {
        let mut w = World::above(7, Delver::ALL[0]);
        w.phase = Phase::Play;
        w.set_stays(true);
        let mut opened = 0;
        for _ in 0..3 {
            w.lab_under();
            w.phase = Phase::Play;
            assert_eq!(w.depth, 1);
            if let Some(i) = w.floor.things.iter().position(|t| t.kind == ThingKind::Chest && !t.on && !crate::locker::is_locker(t)) {
                if w.unique_out_of(i).is_some() { opened += 1; }
                w.floor.things[i].on = true;
            }
            w.lab_up();
            w.phase = Phase::Play;
        }
        assert_eq!(opened, 1);
        w.finish_ahead();
    }
    #[test]
    fn a_friend_with_the_rod_takes_the_charge_meant_for_nobody() {
        if !crate::party::SEVERAL { return; }
        let mut w = World::shared_yard(7, Delver::ALL[0]);
        assert!(w.joins(Delver::ALL[1]).is_some());
        w.phase = Phase::Play;
        let (x, y) = crate::land::START;
        w.sit(1);
        w.lab_stand(x + 1., y);
        wields(&mut w, 1);
        w.player.safe_until = 0.;
        let friend = w.player.lives;
        w.sit(0);
        w.lab_stand(x, y);
        w.player.safe_until = 0.;
        let mine = w.player.lives;
        w.arc(x, y);
        assert_eq!((w.seated(), w.player.lives), (0, mine));
        w.sit(1);
        assert!(w.player.lives < friend);
        w.sit(0);
        w.audit().unwrap();
        w.finish_ahead();
    }
    #[test]
    fn the_locker_gives_each_of_them_back_as_it_was() {
        let stand = |w: &mut World| { w.phase = Phase::Play; w.lab_stand(crate::land::START.0, crate::land::START.1); assert!(w.locker_near()); };
        for one in [Unique::Leech, Unique::Rod, Unique::Coat] {
            let mut w = World::above(7, Delver::ALL[0]);
            stand(&mut w);
            w.player.gear.plates = None;
            w.player.arms.lining = 0;
            if one == Unique::Coat { w.gives_unique(one, 11); }
            let m = Make::rare(11, (one == Unique::Rod) as usize);
            let k = m.weapon();
            if one != Unique::Coat { wields(&mut w, (one == Unique::Rod) as usize); w.player.loot.put(k, m); }
            if one == Unique::Leech { w.player.gear.bound.coats[k as usize] = Some(Coat { stuff: Stuff::Blood, left: 20 }); }
            let name = if one == Unique::Coat { ROOT_NAME.to_string() } else { m.name(k) };
            let what = w.locker_choices().into_iter().find(|c| c.1.contains(&name)).unwrap_or_else(|| panic!("{name} in {:?}", w.locker_choices())).0;
            assert!(w.use_locker(what));
            assert!(if one == Unique::Coat { w.player.gear.plates.is_none() } else { w.player.loot.get(k) != Some(m) });
            w.finish_ahead();
            let mut w = World::resume(&w.save_exact()).unwrap();
            stand(&mut w);
            if one != Unique::Coat && w.player.weapons.contains(&k) { w.pack_arm(k); }
            let back = w.locker_contents().into_iter().find(|c| c.1.contains(&name)).unwrap().0;
            assert!(w.use_locker(back), "{name}: {}", w.notice);
            match one {
                Unique::Coat => assert_eq!((w.player.arms.lining, w.player.gear.plates.as_ref().map(|(f, b)| crate::gear::lining(*f, b))), (ROOT, Some(ROOT))),
                _ => assert_eq!(w.player.loot.get(k), Some(m)),
            }
            if one == Unique::Leech { assert_eq!(w.player.gear.bound.coats[k as usize].map(|c| c.left), Some(20)); }
            w.finish_ahead();
        }
    }
    #[test]
    fn a_coat_of_roots_lies_where_it_is_laid_and_goes_on_again() {
        let mut w = torn();
        w.player.keys = 0;
        let had = worn(&w);
        w.lay_down();
        assert_eq!((w.player.gear.plates.is_none(), w.player.arms.lining), (true, 0));
        wait(&mut w, crate::tuning::gear::SUIT_LASTS + 5.);
        let l = w.lost.iter().find(|l| lasts(l)).expect("it is alive, and lies there still");
        let (id, at) = (l.id, l.at);
        w.lab_stand(at.0, at.1 + 0.6);
        w.put_on(id);
        assert_eq!((worn(&w), w.player.arms.lining), (had, ROOT));
        w.audit().unwrap();
    }
}
