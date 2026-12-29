//! What kind of blow it is, before anybody asks what it does: out of the shape and the stuff of what lands. And how each kind
//! meets iron that is worn: an edge pays for every grain of it (`World::carve`), a point looks for the way round it, and weight
//! goes through it into whatever is underneath. Only a blow that says what it is (`sim.force`) is asked.

mod melee;
pub(crate) use melee::{Swings, through_delver};

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Weapon;
use crate::ether::{Cut, Skin, whim};
use crate::state::*;
use crate::tuning::blows::*;
use crate::wounds::Strike;
use gem_matter::arms::{Force, force};
use gem_matter::bank::{brittle, soaks};
use gem_matter::{Can, Figure, Slot, Stuff, V, Zone, anatomy, plan};

impl Weapon {
    /// The arm that holds it, and the same tool out of the hand. A found piece comes with its own figure.
    fn models(self) -> (Figure, Figure) {
        use Figure::*;
        match self {
            Self::Sword => (ArmSword, WSword),
            Self::Spear => (ArmSpear, WSpear),
            Self::Axe => (ArmAxe, WAxe),
            Self::Pistol => (ArmPistol, WPistol),
            Self::Blunderbuss => (ArmBlunderbuss, WBlunderbuss),
            Self::Maul => (ArmMaul, WMaul),
            Self::Greatsword => (ArmGreatsword, WGreatsword),
            Self::Bill => (ArmBill, WBill),
            Self::Knife => (ArmKnife, WKnife),
            Self::Pick => (ArmPick, WPick),
            Self::Staff => (ArmStaff, WStaff),
            Self::Flail => (ArmFlail, WFlail),
            Self::Bow => (ArmBow, WBow),
            Self::Bailiff => (ArmBailiff, WBailiff),
            Self::Surveyor => (ArmSurveyor, WSurveyor),
            Self::Ram => (ArmRam, WRam),
            Self::Caster => (ArmCaster, WCaster),
            Self::Crossbow => (ArmCrossbow, WCrossbow),
            Self::Found => (ArmSword, WSword),
        }
    }
    pub fn arm(self) -> Figure { self.models().0 }
    pub fn figure(self) -> Figure { self.models().1 }
}
pub fn arm(w: Weapon) -> Figure { w.arm() }
/// So narrow a blow goes end first, half of it in degrees.
const THRUST: f32 = 40.;

impl World {
    /// What the weapon in the player's hand does now, worn as it is.
    pub fn wields(&self) -> Force {
        let (w, g) = (self.player.weapon, &self.player.gear);
        if w.info().balls > 0 { return if self.player.arms.heavy() { Force::BLUNT } else { Force::POINT }; }
        let point = if self.player.arms.charged() { self.player.points_first() } else {
            let arc = if self.player.arms.special() { crate::tuning::arms::stroke(w).3 } else { w.info().arc };
            arc < THRUST
        };
        let p = plan(arm(w));
        let f = self.player.found().map(|k| k.force()).or_else(|| force(p, |i| (p.slots[i].zone == Zone::Held && g.there(w, i)).then(|| p.slots[i].stuff), point)).unwrap_or(Force::BLUNT);
        // What is bound over the edge is what lands, and stone is a hammer.
        let hone = g.bound.hone(w);
        Force { weight: f.weight * self.heft() * g.leverage(w), ..f.dulled(if hone.is_some_and(|h| h.blunt) { 0. } else { self.bites() }) }
    }
}
impl Mob {
    /// What it hits with, as much of it as is left: what is in its hand, or else the hand, or all of it.
    pub fn strikes(&self) -> Strike {
        let f = self.figure();
        let p = plan(f);
        let armed = !self.disarmed() && self.wits.by == crate::minds::Move::Blow && anatomy(f).organs.iter().any(|o| o.can == Can::Strike && o.of.contains(&Zone::Held));
        let of = |i: usize| { let z = p.slots[i].zone; if armed { z == Zone::Held } else { matches!(z, Zone::ArmL | Zone::ArmR) } };
        let held = |i: usize| match self.body.skin.get(i) { Some(s) => s.held.then_some(s.stuff), None => Some(p.slots[i].stuff) }.filter(|_| of(i));
        let mut n = [0u32; Stuff::ALL.len()];
        for i in 0..p.slots.len() { if let Some(s) = held(i) { n[s as usize] += 1; } }
        let stuff = Stuff::ALL.into_iter().max_by_key(|s| (n[*s as usize] as f32 * s.weighs()) as u32).unwrap_or(Stuff::Bone);
        let low = self.wits.by == crate::minds::Move::Lunge || p.size.1 < 0.8;
        // Bare, it is a claw if it rakes and all of it if it does not.
        let k = if armed { force(p, held, false).unwrap_or(Force::BLUNT) } else if self.wits.by == crate::minds::Move::Ram { Force::BLUNT } else { Force { weight: 0.5, ..Force::EDGE } };
        Strike::of(k, stuff, if low { 0.3 } else { 1.1 })
    }
}

// ------------------------------------------------------------ how it meets what is worn
/// How a point came at somebody who wears something. `Plain`: it is no point, or nobody asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Thrust { Plain, /// Between the plates.
    Gap, /// Onto one of them.
    Square }
/// Armour, and still there.
fn plate(s: &Slot, k: &Skin) -> bool { k.held && s.plate() }

/// A point goes in where the least iron is, near where it was aimed; the hand finds that much by itself. Past `heart` nothing is
/// looked at: that is his back. A plate that hangs on `straps` gives when it is caught, and turns no point aside.
pub(crate) fn aims(f: Option<Force>, cut: Cut, heart: V, straps: bool, slots: &[Slot], skin: &[Skin], spots: &[V]) -> (Cut, Thrust) {
    let (Some(f), Cut::Ball { eye, dir }) = (f, cut) else { return (cut, Thrust::Plain) };
    if f.point <= 0. { return (cut, Thrust::Plain); }
    let u = if dir.2.abs() < 0.9 { V(dir.1, -dir.0, 0.).norm() } else { V(1., 0., 0.) };
    let v = dir.cross(u);
    let reach = SEEKS * f.point;
    let deep = (heart - eye).dot(dir);
    // Straight on, and then round about it, near before far.
    let ways: [(f32, f32); 17] = std::array::from_fn(|i| if i == 0 { (0., 0.) } else { let (r, a) = (if i < 9 { 0.5 } else { 1. } * reach, i as f32 * std::f32::consts::FRAC_PI_4); (a.cosine() * r, a.sine() * r) });
    let mut met = [(0u32, 0u32); 17];
    for (i, s) in slots.iter().enumerate().filter(|(i, _)| skin[*i].held) {
        let d = spots[i] - eye;
        let (a, b) = (d.dot(u), d.dot(v));
        if a.abs().larger(b.abs()) > reach + HEAD { continue; }
        let iron = plate(s, &skin[i]);
        if iron && d.dot(dir) > deep || !iron && (s.worn || matches!(s.zone, Zone::Held | Zone::Loose)) { continue; }
        for (w, m) in ways.iter().zip(&mut met) { if (a - w.0).raised(2) + (b - w.1).raised(2) < HEAD * HEAD { if iron { m.0 += 1; } else { m.1 += 1; } } }
    }
    let best = (0..17).filter(|i| met[*i].1 > 0).min_by_key(|i| (met[*i].0.larger(GAP), *i));
    match best {
        Some(i) if met[i].0 <= GAP => (Cut::Ball { eye: eye + u * ways[i].0 + v * ways[i].1, dir }, Thrust::Gap),
        _ if met[0].0 > 0 && !straps => (cut, Thrust::Square),
        _ => (cut, Thrust::Plain),
    }
}
/// Order the exposed body before the plates when the point found a gap.
pub(crate) fn shies(t: Thrust, s: &Slot, k: &Skin) -> f32 { if t == Thrust::Gap && plate(s, k) { 9. } else { 0. } }
/// What a sound plate costs. An edge needs its sharpness to shear it. A point also pays for missing a gap.
pub(crate) fn costs(f: Option<Force>, (t, cut): (Thrust, Cut), s: &Slot, k: &Skin, keen: f32, hard: f32, left: f32) -> f32 {
    let Some(f) = f.filter(|_| plate(s, k) && k.frail == 0) else { return hard };
    let hard = if t == Thrust::Square { hard * (1. + (SQUARE - 1.) * f.point / (f.edge + f.point)) } else { hard };
    let edge = matches!(cut, Cut::Blade { .. });
    let cutting = (f.edge + f.point) / if edge { 1. } else { keen };
    let sharp = (cutting / CUTS_FROM).smaller(1.);
    if sharp >= 1. { return hard; }
    let hard = hard / sharp.larger(0.01);
    if edge { hard } else { hard.smaller(left.larger(1.)) }
}
/// Iron stopped `share` of it, and the weight of that goes on. What is soft under there takes some up, and what is brittle
/// breaks: those places go in `broke`, out of `rest`, which the blow has not struck. Says how much arrived, and where.
pub(crate) fn under(f: Option<Force>, share: f32, (cut, push, place): (Cut, (f32, f32), Option<V>), rest: &[u64], (slots, skin, spots): (&[Slot], &[Skin], &[V]), salt: u32, broke: &mut Vec<u32>) -> (f32, V) {
    broke.clear();
    let Some(f) = f else { return (0., V::default()) };
    let place = place.or_else(|| {
        let (eye, line, flat) = match cut { Cut::Ball { eye, dir } => (eye, dir, None), Cut::Blade { eye, normal } => (eye, V(push.0, push.1, 0.), Some(normal)), Cut::None => return None };
        let far = |i: usize| { let d = spots[i] - eye; let k = d.dot(line); let off = match flat { Some(n) => d.dot(n).abs(), None => (d.dot(d) - k * k).larger(0.).sqrt() }; (off - 0.05).larger(0.) * 100. + d.dot(d) };
        (0..slots.len()).filter(|i| plate(&slots[*i], &skin[*i])).min_by(|a, b| far(*a).against(&far(*b))).map(|i| spots[i])
    });
    let Some(place) = place else { return (0., V::default()) };
    let heft = share * (f.blunt * f.weight.smaller(HEAVIEST)).smaller(1.);
    if heft <= 0. { return (0., place); }
    let mut pads = 0.;
    for r in rest {
        let i = *r as u32 as usize;
        let (s, k, d) = (&slots[i], &skin[i], spots[i] - place);
        let d = d.dot(d);
        if d > FELT_ROUND * FELT_ROUND { continue; }
        if s.worn && d < PADS_ROUND * PADS_ROUND { pads += soaks(k.stuff); }
        if (brittle(k.stuff) && !s.worn || k.frail > 0) && s.zone != Zone::Held { broke.push(i as u32); }
    }
    let felt = heft * (1. - PAD_TAKES * (pads / PAD_FULL).smaller(1.));
    // Not the same ones each time, or the second blow would find nothing.
    broke.retain(|i| whim(*i as usize ^ (salt as usize) << 9) < BREAKS * felt);
    (felt, place)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    /// Up on his feet, and out of the world.
    fn guard(clad: bool) -> (World, Mob) {
        let mut w = World::lab(5);
        (w.mobs[0].clad, w.mobs[0].face) = (clad, FRAC_PI_2);
        for _ in 0..40 { w.mobs[0].set(Mode::Stagger); w.step(&Input::default()); }
        let m = w.mobs.remove(0);
        (w, m)
    }
    /// One blow of `force` on a guard in plate, level, at `h` above the floor; `set` has him first.
    fn struck(force: Force, h: f32, set: impl Fn(&mut Mob)) -> (World, Mob) {
        let (mut w, mut m) = guard(true);
        m.strip(&[]);
        set(&mut m);
        w.sim.force = Some(force);
        w.events.clear();
        let (x, y) = (m.x, m.y);
        w.wound(&mut m, 2, -FRAC_PI_2, 0., Cut::Blade { eye: V(x, y + 1.2, h), normal: V(0., 0., 1.) });
        (w, m)
    }
    fn count(m: &Mob, of: impl Fn(&Slot, &Skin) -> bool) -> usize { m.body.skin.iter().zip(&plan(Figure::Ironhand).slots).filter(|(k, s)| of(s, k)).count() }
    fn iron(m: &Mob) -> usize { count(m, plate) }
    fn broken(w: &World) -> u64 { w.events.iter().filter(|e| e.kind == Ev::Crunch).map(|e| e.cells).sum() }

    #[test]
    fn weight_goes_through_whole_iron_and_breaks_what_is_brittle() {
        let whole = struck(Force::BLUNT, 9., |m| m.mode = Mode::Dead).1;
        for h in [0.25, 1.1] {
            let (w, m) = struck(Force::BLUNT, h, |_| ());
            let (sharp, cut) = struck(Force::EDGE, h, |_| ());
            println!("at {h}: {} broken, {} of {} iron, an edge leaves {}, life {} and {}, reels {} and {}, legs {:.2} {:.2} arms {:.2} {:.2}", broken(&w), iron(&m), iron(&whole), iron(&cut), m.hp, cut.hp, m.timer, cut.timer, m.body.share(Zone::LegL), m.body.share(Zone::LegR), m.body.share(Zone::ArmL), m.body.share(Zone::ArmR));
            assert!(iron(&m) as f32 > iron(&whole) as f32 * 0.99 && iron(&cut) < iron(&m), "the plates stay on");
            assert!(broken(&w) > 10 && broken(&sharp) == 0);
            assert!(m.timer > cut.timer + 0.1, "and he feels it for longer");
        }
    }
    #[test]
    fn sound_plate_rings_even_when_the_edge_takes_nothing_off() {
        let (mut w, mut m) = guard(true);
        m.strip(&[]);
        m.stand_on(&w.floor, 1., &mut w.sim.pose, &mut w.sim.spare);
        let s = plan(m.figure()).slots.iter().zip(&m.body.skin).find(|(s, k)| plate(s, k)).unwrap().0;
        let at = w.sim.pose[s.part as usize].put(s.at);
        let eye = V(m.x, m.y + 1.2, at.2);
        let cut = Cut::Blade { eye, normal: V(0., 0., 1.) };
        w.sim.force = Some(Force { edge: 0.01, ..Force::EDGE });
        w.sim.touch = Some(crate::contact::Touch { at, way: V(1., 0., 0.), far: 2., stopped: 0., when: crate::contact::LANDS });
        w.events.clear();
        let held = m.body.left;
        assert!(!w.cleave(&mut m, 0.005, 1, cut, (0., -1.), false));
        assert_eq!(m.body.left, held);
        let rings: Vec<_> = w.events.iter().filter(|e| e.kind == Ev::Clang).collect();
        assert_eq!(rings.len(), 1);
        let ring = rings[0];
        assert!((V(ring.x, ring.y, ring.h) - at).len() < 1e-5 && ring.cells == 0, "{ring:?} at {at:?}");
        assert!(w.sim.touch.unwrap().stopped > 0.9);
    }

    #[test]
    fn padding_takes_some_of_it_up() {
        let soft = |s: &Slot, k: &Skin| s.worn && soaks(k.stuff) > 0.;
        let of = |pads: bool| { let (w, m) = struck(Force::BLUNT, 0.8, |m| if !pads { let p = plan(Figure::Ironhand); for (i, s) in p.slots.iter().enumerate() { if soft(s, &m.body.skin[i]) { m.body.drop(s, i); } } }); (broken(&w), w.sim.felt, m.timer) };
        let (with, without) = (of(true), of(false));
        println!("{with:?} {without:?}");
        assert!(with.0 < without.0 && with.1 < without.1 * 0.8 && with.2 < without.2);
    }
    #[test]
    fn what_was_quenched_breaks_under_a_hammer() {
        let of = |frail: u8| { let (_, m) = struck(Force::BLUNT, 0.8, |m| for k in &mut m.body.skin { if k.stuff == Stuff::Iron { k.frail = frail; m.body.warm = 1; } }); iron(&m) };
        let (sound, brittle) = (of(0), of(200));
        assert!(brittle + 40 < sound, "{sound} {brittle}");
    }
    #[test]
    fn a_side_that_is_bared_already_is_a_gap() {
        let thrust = |bared: bool| {
            let (mut w, mut m) = guard(true);
            m.strip(&[]);
            let (mut pose, mut spare) = (vec![], Default::default());
            m.stand_on(&w.floor, 1., &mut pose, &mut spare);
            let p = plan(Figure::Ironhand);
            let at: Vec<V> = p.slots.iter().map(|s| pose[s.part as usize].put(s.at)).collect();
            let (sum, n) = p.slots.iter().zip(&at).filter(|(s, _)| s.zone == Zone::Heart).fold((V::default(), 0.), |a, (_, v)| (a.0 + *v, a.1 + 1.));
            let chest = sum * (1. / n);
            if bared { for (i, s) in p.slots.iter().enumerate() { let d = at[i] - chest; if s.worn && d.1 > 0. && d.0.hypotenuse(d.2) < 0.2 { m.body.drop(s, i); } } }
            w.events.clear();
            w.sim.force = Some(Force::POINT);
            w.wound(&mut m, 2, -FRAC_PI_2, 0., Cut::Ball { eye: V(chest.0, chest.1 + 1.2, chest.2), dir: V(0., -1., 0.) });
            (m.hp, w.events.iter().any(|e| e.kind == Ev::Skids))
        };
        let (whole, bare) = (thrust(false), thrust(true));
        println!("{whole:?} {bare:?}");
        assert!(whole.1 && !bare.1 && bare.0 < whole.0);
    }
    /// Fire under the iron. Which grain catches is luck, so there are a dozen of him.
    #[test]
    fn what_is_under_his_plates_burns() {
        if !gem_asked::all("sums over 12 fights") { return; }
        let p = plan(Figure::Ironhand);
        let of = |padded: bool| (0..12).map(|seed| {
            let mut w = World::lab(seed);
            w.mobs.clear();
            w.lab_guard(9.5, 7.5, true);
            let m = &mut w.mobs[0];
            (m.hp, m.max_hp) = (90, 90);
            m.strip(&[]);
            for (i, s) in p.slots.iter().enumerate() { if !padded && s.worn && s.stuff == Stuff::Cloth { m.body.drop(s, i); } }
            w.lab_light(9.5, 7.5);
            for _ in 0..180 { let m = &mut w.mobs[0]; m.set(Mode::Stagger); (m.timer, m.x, m.y) = (9., 9.5, 7.5); w.player.lives = 9; w.step(&Input::default()); w.audit().unwrap(); }
            (count(&w.mobs[0], |s, k| !s.worn && k.held), count(&w.mobs[0], |s, k| s.worn && k.held && k.stuff == Stuff::Cloth))
        }).fold((0, 0), |a, n| (a.0 + n.0 / 12, a.1 + n.1 / 12));
        let (with, without) = (of(true), of(false));
        println!("{with:?} {without:?}");
        assert!(with.1 < 400 && with.0 < without.0, "worse for him with it");
    }
    /// Blow after blow on one place, in the time it takes him to have none left. Weight takes no iron off him: what goes had lost the
    /// bone it sat on.
    #[test]
    fn a_hammering_leaves_the_plates_on_and_lames_him() {
        let (mut w, mut m) = guard(true);
        let (at, mut n) = (V(m.x, m.y + 1.2, 0.25), 0);
        w.sim.force = Some(Force::BLUNT);
        while m.can(Can::Walk) >= 0.6 && n < 3 { w.wound(&mut m, 2, -FRAC_PI_2, 0., Cut::Blade { eye: at, normal: V(0., 0., 1.) }); n += 1; }
        let p = plan(m.figure());
        let (mut pose, mut spare) = (vec![], Default::default());
        m.stand_on(&w.floor, 1., &mut pose, &mut spare);
        let at: Vec<V> = p.slots.iter().map(|s| pose[s.part as usize].put(s.at)).collect();
        let far = |a: usize, b: usize| { let d = at[a] - at[b]; d.dot(d) };
        let bone: Vec<usize> = (0..at.len()).filter(|i| !p.slots[*i].worn && !matches!(p.slots[*i].zone, Zone::Held | Zone::Loose)).collect();
        let gone: Vec<usize> = (0..at.len()).filter(|i| p.slots[*i].plate() && !m.body.skin[*i].held).collect();
        let torn = gone.iter().filter(|i| bone.iter().min_by(|a, b| far(**i, **a).against(&far(**i, **b))).is_some_and(|b| m.body.skin[*b].held)).count();
        println!("{n} blows on the shin: walks {:.2}, armour {:.2}, {torn} of {} torn off, life {}", m.can(Can::Walk), m.armour(), gone.len(), m.hp);
        assert!(m.can(Can::Walk) < 0.6 && (torn as f32) < m.body.plates as f32 * 0.01 && m.hp > 0);
    }
    #[test]
    fn the_warden_is_not_made_to_reel_by_it() {
        let of = |force: Option<Force>| {
            let mut w = World::lab(5);
            let id = w.lab_beast(crate::map::MobKind::Warden, 9.5, 6.);
            let k = w.mobs.iter().position(|m| m.id == id).unwrap();
            let mut m = w.mobs.remove(k);
            (m.mode, m.face) = (Mode::Chase, FRAC_PI_2);
            w.sim.force = force;
            w.wound(&mut m, 2, -FRAC_PI_2, 0., Cut::Blade { eye: V(9.5, 7.4, 1.2), normal: V(0., 0., 1.) });
            (m.mode, m.hp, iron(&m))
        };
        let (was, now) = (of(None), of(Some(Force::BLUNT)));
        println!("{was:?} {now:?}");
        assert!(now.0 == was.0 && now.1 <= was.1);
    }
    #[test]
    fn weight_is_felt_through_the_players_plates_too() {
        let mut w = World::lab(5);
        w.set_bites(crate::wounds::Bites::Full);
        w.lab_gear(0., true, false);
        for _ in 0..180 { w.mobs.clear(); w.step(&Input::default()); }
        let had = w.player.lives;
        assert!(w.player.gear.plates.as_ref().unwrap().1.skin.iter().any(|s| s.held && s.stuff == Stuff::Cloth), "the padding comes with the suit");
        w.audit().unwrap();
        let (x, y) = (w.player.x, w.player.y - 1.);
        w.struck("a hammer", x, y, Strike::of(Force::BLUNT, Stuff::Iron, 1.1));
        println!("{} of {had} lives, {:?}, safe until {}", w.player.lives, w.player.wounds, w.player.safe_until);
        assert!(w.player.lives == had && w.player.wounds.of(crate::wounds::Ail::Arm) > 0. && w.player.wounds.of(crate::wounds::Ail::Bleed) == 0.);
        w.audit().unwrap();
    }
    /// Nothing sharp about it, and nothing worn in the way: the same grains as ever.
    #[test]
    fn bare_bone_does_not_ask_what_kind_of_blow_it_is() {
        let of = |force: Option<Force>| {
            let (mut w, mut m) = guard(false);
            w.sim.force = force;
            let (x, y) = (m.x, m.y);
            for h in [0.3, 1.2] { w.wound(&mut m, 1, -FRAC_PI_2, 0., Cut::Blade { eye: V(x, y + 1.2, h), normal: V(0., 0., 1.) }); }
            for h in [0.5, 0.9] { w.wound(&mut m, 1, -FRAC_PI_2, 0., Cut::Ball { eye: V(x, y + 1.2, h), dir: V(0., -1., 0.) }); }
            (m.hp, m.timer, m.body.skin.iter().map(|k| k.held).collect::<Vec<_>>())
        };
        let was = of(None);
        for f in [Force::EDGE, Force::POINT, Force::BLUNT] { assert!(of(Some(f)) == was, "{f:?}"); }
    }
    /// Padding with no iron left over it is clothes.
    #[test]
    fn cloth_alone_is_no_armour_to_anybody() {
        let p = plan(Figure::Ironhand);
        let bared = |b: &mut crate::ether::Body| for (i, s) in p.slots.iter().enumerate() { if s.plate() { b.drop(s, i); } };
        // What a charge through the water he stands in does to him: his iron makes it worse.
        let shock = |iron: bool| {
            let mut w = World::lab(5);
            w.mobs.clear();
            w.lab_guard(9.5, 7.5, true);
            let m = &mut w.mobs[0];
            (m.hp, m.max_hp, m.wits.wore) = (40, 40, 1.);
            // Asleep he would take it three times as badly.
            m.set(Mode::Stagger);
            // Nor has he anything in his hand to bring it to him.
            m.strip(&[Zone::Held]);
            if !iron { bared(&mut m.body); assert!(m.body.worn > 400 && m.armour() == 0. && m.shorn()); } else { assert!(m.armour() == 1. && !m.shorn()); }
            w.lab_pour(Stuff::Water, 9.5, 7.5);
            w.arc(9.5, 7.5);
            w.audit().unwrap();
            40 - w.mobs[0].hp
        };
        assert_eq!((shock(true), shock(false)), (crate::tuning::wet::ARC_IRON, crate::tuning::wet::ARC_HURTS));

        let mut w = World::lab(5);
        w.lab_gear(0., true, false);
        for _ in 0..180 { w.mobs.clear(); w.step(&Input::default()); }
        bared(&mut w.player.gear.plates.as_mut().unwrap().1);
        w.audit().unwrap();
        assert!(w.player.gear.armour() == 0. && w.player.gear.loud() == 1.);
        let (had, x, y) = (w.player.lives, w.player.x, w.player.y - 1.);
        w.struck("a hammer", x, y, Strike::default());
        w.audit().unwrap();
        assert!(w.player.lives < had && w.player.gear.plates.is_none(), "it stops nothing, and falls off");
    }
    /// The number in a save is of iron. Before there was padding a whole suit had 1995 grains of it, a few of which are now hidden.
    #[test]
    fn an_old_suit_loads_as_whole_as_it_was_saved() {
        let load = |n: u32| { let g = crate::gear::Gear::from_text(None, Some(&format!("Ironhand:{n}")), None); g.audit().unwrap(); g };
        let of = |g: &crate::gear::Gear| { let b = &g.plates.as_ref().unwrap().1; (b.plated, b.plates, b.worn, b.clad) };
        let whole = of(&load(1995));
        println!("{whole:?}, and of 1000: {:?}", of(&load(1000)));
        assert!(whole.0 == whole.1 && whole.2 == whole.3 && whole.1 <= 1995);
        let half = load(1000);
        assert_eq!(of(&half).0, 1000);
        assert!(half.to_text().contains("plates=Ironhand:1000 "));
        assert!((of(&half).2 as f32 / whole.3 as f32 - 0.5).abs() < 0.05, "and as much of the padding as of the iron");
        // Hands are drawn in as much of their own iron: they wear nothing else.
        for &f in Figure::ALL { if format!("{f:?}").starts_with("Arm") { assert!(plan(f).slots.iter().all(|s| s.worn == s.plate()), "{f:?}"); } }
    }
}
