//! Orra works the grains still in a fitted coat. A patch brings its own work. Her mark belongs to the coat itself.

use crate::arsenal::outfit::{KILN, MIRROR, QUIET_WATCH, REED, SUITS, WATCH};
use crate::ether::Body;
use crate::pack::{In, Out};
use crate::state::{Ev, Player, World};
use crate::tuning::gear::*;
use gem_matter::{Figure, Slot, Stuff, plan};
use gem_matter::temper::{Temper, quenched};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Work {
    #[default]
    Watch,
    Quilt,
    Reed,
    Kiln,
    Mirror,
}

impl Work {
    fn for_cut(cut: u8) -> Option<Self> {
        if cut == QUIET_WATCH { return Some(Self::Watch); }
        match SUITS.get(cut.checked_sub(1)? as usize)?.1 {
            Stuff::Cloth => Some(Self::Quilt),
            Stuff::Leaf => Some(Self::Reed),
            Stuff::Stone => Some(Self::Kiln),
            Stuff::Lightstone => Some(Self::Mirror),
            _ => None,
        }
    }

    fn material(self) -> Stuff {
        match self {
            Self::Watch => Stuff::Iron,
            Self::Quilt => Stuff::Cloth,
            Self::Reed => Stuff::Leaf,
            Self::Kiln => Stuff::Stone,
            Self::Mirror => Stuff::Lightstone,
        }
    }

    fn temper(self) -> Option<Temper> {
        let bath = match self { Self::Watch => WATCH_BATH, Self::Mirror => Stuff::Water, _ => return None };
        quenched(self.material(), WATCH_BATH_HEAT, bath)
    }

    fn price(self, signed: bool) -> Price {
        let less = if signed { SIGNED_REWORK } else { 0 };
        match self {
            Self::Watch => Price::Oil(WATCH_BATH_OIL - f32::from(less)),
            Self::Quilt => Price::Stock(Stuff::Wood, QUILT_TOGGLES - less),
            Self::Reed => Price::Stock(Stuff::Bone, REED_SPLINTS - less),
            Self::Kiln => Price::Stock(Stuff::Stone, KILN_TILES - less),
            Self::Mirror => Price::Stock(Stuff::Lightstone, MIRROR_SPARES - less),
        }
    }

    fn description(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Watch => ("Oil-tempered Quiet Watch", "Signed Quiet Watch", "Oil-temper the Quiet Watch coat", "Its iron sheds fewer chips when it turns blows."),
            Self::Quilt => ("Buttoned Quilted jack", "Signed Quilted jack", "Close the lining of the Quilted jack", "Cold takes longer to stiffen you."),
            Self::Reed => ("Lashed Reed mantle", "Signed Reed mantle", "Bind the Reed mantle", "Its fastenings carry less noise."),
            Self::Kiln => ("Seated Kiln apron", "Signed Kiln apron", "Bed the tiles of the Kiln apron", "Burns build more slowly."),
            Self::Mirror => ("Water-tempered Mirror harness", "Signed Mirror harness", "Harden the face of the Mirror harness", "It turns harder blows and chips faster."),
        }
    }
}

#[derive(Clone, Copy)]
enum Price { Oil(f32), Stock(Stuff, u16), Gems(i32) }

impl Price {
    fn amounts(self, p: &Player) -> (f32, f32, &'static str) {
        match self {
            Self::Oil(n) => (if p.gear.fuel == WATCH_BATH { p.oil } else { 0. }, n, "lamp oil"),
            Self::Stock(s, n) => (p.craft.store.of(s) as f32, n as f32, s.row().name),
            Self::Gems(n) => (p.gems as f32, n as f32, "gems"),
        }
    }

    fn pay(self, w: &mut World) -> bool {
        let (have, n, _) = self.amounts(&w.player);
        if have < n { return false; }
        match self {
            Self::Oil(n) => w.player.oil -= n,
            Self::Stock(s, n) => { if !w.stock_used(s, n) { return false; } }
            Self::Gems(n) => { w.spend(n); return true; }
        }
        w.emit(Ev::Buy, w.player.x, w.player.y, 0.);
        true
    }
}

/// A bit for each worked grain. The maker’s mark stays with the same coat as it wears.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Finish { work: Work, signed: bool, held: Vec<u8> }

impl Finish {
    pub(crate) fn any(&self) -> bool { self.signed || !self.held.is_empty() }
    pub(crate) fn legacy(&self) -> bool { self.work == Work::Watch && !self.signed }
    pub(crate) fn name(&self) -> Option<&'static str> {
        let (worked, signed, ..) = self.work.description();
        self.any().then_some(if self.signed { signed } else { worked })
    }
    pub(crate) fn matches(&self, stuff: Stuff) -> bool { self.any() && self.work.material() == stuff }

    pub(crate) fn has(&self, i: usize) -> bool {
        self.held.get(i / 8).is_some_and(|n| n & (1 << (i % 8)) != 0)
    }

    pub(crate) fn at(&self, i: usize) -> Option<Work> { self.has(i).then_some(self.work) }

    pub(crate) fn set(&mut self, i: usize, work: Work) {
        if self.any() && self.work != work { return; }
        self.work = work;
        let k = i / 8;
        if k >= self.held.len() { self.held.resize(k + 1, 0); }
        self.held[k] |= 1 << (i % 8);
    }

    pub(crate) fn clear(&mut self, i: usize) {
        if !self.has(i) { return; }
        self.held[i / 8] &= !(1 << (i % 8));
        while self.held.last() == Some(&0) { self.held.pop(); }
    }

    pub(crate) fn write(&self, o: &mut Out) {
        if !self.legacy() {
            o.byte(self.work as u8);
            o.byte(self.signed as u8);
        }
        o.count(self.held.len() as u64);
        o.0.extend_from_slice(&self.held);
    }

    pub(crate) fn read(i: &mut In, slots: usize, legacy: bool) -> Option<Self> {
        let (work, signed) = if legacy { (Work::Watch, false) } else {
            let work = [Work::Watch, Work::Quilt, Work::Reed, Work::Kiln, Work::Mirror].get(i.byte()? as usize).copied()?;
            let signed = match i.byte()? { 0 => false, 1 => true, _ => return None };
            if work == Work::Watch && !signed { return None; }
            (work, signed)
        };
        let n = i.many::<u8>()?;
        if n > slots.div_ceil(8) || n == 0 && !signed { return None; }
        let (bytes, left) = i.left.split_at_checked(n)?;
        if bytes.last() == Some(&0) { return None; }
        i.left = left;
        Some(Self { work, signed, held: bytes.to_vec() })
    }

    pub(crate) fn fits(&self, f: Figure, b: &Body) -> bool {
        if !self.any() { return true; }
        f == Figure::Ironhand && Work::for_cut(crate::gear::lining(f, b)) == Some(self.work)
            && self.held.iter().enumerate().all(|(byte, &bits)| {
                (0..8).all(|bit| bits & (1 << bit) == 0 || eligible(f, b, self.work, byte * 8 + bit))
        })
    }

    fn grains(&self) -> u32 { self.held.iter().map(|n| n.count_ones()).sum() }
}

fn eligible(f: Figure, b: &Body, work: Work, i: usize) -> bool {
    plan(f).slots.get(i).is_some_and(Slot::plate)
        && b.skin.get(i).is_some_and(|s| s.held && s.stuff == work.material())
}

fn unfinished(f: Figure, b: &Body, work: Work) -> bool {
    (0..b.skin.len()).any(|i| eligible(f, b, work, i) && !b.finish.has(i))
}

fn treat(f: Figure, b: &mut Body, work: Work) -> usize {
    let mut worked = 0;
    for i in 0..b.skin.len() {
        if eligible(f, b, work, i) && !b.finish.has(i) {
            b.finish.set(i, work);
            worked += 1;
        }
    }
    worked
}

/// Close the cloth already fitted in a newly sewn jacket.
pub(crate) fn close_quilt(f: Figure, b: &mut Body) { treat(f, b, Work::Quilt); }

#[derive(Clone, Copy)]
pub(crate) struct Job { work: Work, price: Price, sign: bool }

impl Job {
    pub(crate) fn offer(p: &Player) -> Option<Self> {
        let work = Work::for_cut(p.arms.lining)?;
        let (f, b) = p.gear.plates.as_ref()?;
        if *f != Figure::Ironhand || crate::gear::lining(*f, b) != p.arms.lining { return None; }
        if unfinished(*f, b, work) { return Some(Self { work, price: work.price(b.finish.signed), sign: false }); }
        if b.finish.any() && !b.finish.signed {
            return Some(Self { work, price: Price::Gems(COAT_SIGNING), sign: true });
        }
        None
    }

    pub(crate) fn words(self, p: &Player) -> (String, bool) {
        let (have, price, unit) = self.price.amounts(p);
        let (_, mark, action, result) = self.work.description();
        let text = if self.sign {
            format!("Have Orra sign the coat\n{have:.0}/{price} {unit}. {mark} costs less to rework.")
        } else {
            format!("{action}\n{:.0}/{price} {unit}. {result}", have.floor())
        };
        (text, have >= price)
    }

    pub(crate) fn do_work(self, w: &mut World) {
        if !self.price.pay(w) { return; }
        let (f, b) = w.player.gear.plates.as_mut().expect("Orra can see the fitted coat");
        let (name, mark, _, result) = self.work.description();
        let notice = if self.sign {
            b.finish.signed = true;
            format!("Orra signs the coat. {mark}. She will rework its replacements for less.")
        } else {
            treat(*f, b, self.work);
            if self.work == Work::Watch {
                format!("Orra oil-tempers the iron already on the coat. {result}")
            } else {
                format!("Orra finishes the coat. {name}. {result}")
            }
        };
        w.write_checkpoint();
        w.say(notice);
    }
}

/// The hardened or toughened grains change how much the coat sheds when it turns a blow.
pub(crate) fn wear(b: &Body) -> f32 {
    if b.finish.held.is_empty() { return 1.; }
    let Some(temper) = b.finish.work.temper() else { return 1. };
    1. + (temper.chips() - 1.) * (b.finish.grains() as f32 / b.plated.max(1) as f32)
}

pub(crate) fn coverage(b: &Body, work: Work) -> f32 {
    if b.finish.work != work { return 0.; }
    b.finish.grains() as f32 / b.plates.max(1) as f32
}

pub(crate) fn face(b: &Body) -> f32 {
    let share = coverage(b, Work::Mirror);
    if share == 0. { return 0.; }
    let temper = Work::Mirror.temper().expect("lightstone hardens in water");
    MIRROR_FACE * share * (temper.bites() - 1.)
}

/// A coat that grows as it is patched keeps its paid places, like a worked plate keeps its treatment.
fn exact_coat(f: Figure, b: &Body) -> bool {
    b.finish.any() || f == Figure::Ironhand && match crate::gear::lining(f, b) {
        REED => true,
        KILN | MIRROR | WATCH | QUIET_WATCH => b.worn < b.clad,
        _ => false,
    }
}

/// The short floor record used to count armour grains. Some coats also name their exact places.
pub(crate) fn checkpoint(f: Figure, b: &Body) -> String {
    let count = format!("{f:?}:{}", b.plated);
    if !exact_coat(f, b) { return count; }
    let mut out = Out::default();
    b.save_put(f, &mut out);
    let compressed = miniz_oxide::deflate::compress_to_vec(&out.0, 3);
    format!("{count}~{}", crate::writing::letters(&compressed))
}

pub(crate) fn from_checkpoint(f: Figure, n: u32, text: &str) -> Option<Body> {
    use crate::tuning::gear::WATCH_RECORD_MOST;
    if text.len() > WATCH_RECORD_MOST { return None; }
    let packed = crate::writing::bytes(text)?;
    let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, WATCH_RECORD_MOST).ok()?;
    let mut input = In::new(&bytes);
    let body = Body::save_get(f, &mut input)?;
    (input.left.is_empty() && !input.other && exact_coat(f, &body) && body.plated == n && body.worn == body.left).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::Gear;

    fn fitted_as(cut: u8) -> World {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.player.gear = Gear::worn_to(0., true, false);
        w.player.arms.lining = cut;
        w.player.clothe();
        w
    }

    fn fitted() -> World { fitted_as(QUIET_WATCH) }
    fn coat(w: &World) -> &(Figure, Body) { w.player.gear.plates.as_ref().unwrap() }

    #[test]
    fn temper_keeps_the_same_damaged_coat_but_chips_less_iron() {
        let mut w = fitted();
        let (f, body) = w.player.gear.plates.as_mut().unwrap();
        let missing = (0..body.skin.len()).find(|&i| eligible(*f, body, Work::Watch, i)).unwrap();
        body.drop(&plan(*f).slots[missing], missing);
        let mut plain = w.clone();
        let before = (w.player.gear.plate_mass(), w.player.gear.loud(), w.player.gear.armour());
        let (f, body) = w.player.gear.plates.as_mut().unwrap();
        let held = body.skin.clone();
        let work = treat(*f, body, Work::Watch);
        assert!(work > 0 && !body.finish.has(missing));
        assert_eq!(body.skin, held, "the bath changes the temper of the existing grains");
        assert!((0..body.skin.len()).all(|i| eligible(*f, body, Work::Watch, i) == body.finish.has(i)));
        assert_eq!(treat(*f, body, Work::Watch), 0);
        let temper = Work::Watch.temper().unwrap();
        assert!(temper.tough() && temper.chips() < 1.);
        assert_eq!((w.player.gear.plate_mass(), w.player.gear.loud(), w.player.gear.armour()), before);
        let plain_left = plain.turned_aside(1, 0., 0.);
        let treated_left = w.turned_aside(1, 0., 0.);
        assert_eq!((plain_left, treated_left), (0, 0));
        let body = &coat(&w).1;
        assert!(body.plated > coat(&plain).1.plated, "{} armour grains in the treated coat, {} plain", body.plated, coat(&plain).1.plated);
        assert!(body.finish.fits(coat(&w).0, body));
        println!("after a stopped blow, the treated coat has {} armour grains and the plain coat has {}; initial mass {:.2} kg, noise {:.3}",
            body.plated, coat(&plain).1.plated, before.0, before.1);
        w.audit().unwrap();
    }

    #[test]
    fn temper_stays_on_held_iron_after_drop_and_paid_mend() {
        let mut w = fitted();
        let (f, b) = w.player.gear.plates.as_mut().unwrap();
        let worked = treat(*f, b, Work::Watch);
        let missing = (0..b.skin.len()).find(|&i| b.finish.has(i)).unwrap();
        let other = (missing + 1..b.skin.len()).find(|&i| b.finish.has(i)).unwrap();
        b.drop(&plan(*f).slots[missing], missing);
        assert!(!b.finish.has(missing));
        w.lay_down();
        let on_floor = w.lost.last().unwrap();
        assert!(on_floor.body.finish.has(other) && !on_floor.body.finish.has(missing));
        w.put_on(on_floor.id);
        w.lab_store(Stuff::Iron, crate::tuning::craft::MEND_TAKES);
        w.player.ether = 50.;
        w.player.craft.power = crate::powers::Power::Mend;
        w.sim.pitch = 1.2;
        assert!(w.lab_work(), "{}", w.notice);
        let (f, b) = w.player.gear.plates.as_mut().unwrap();
        assert!(b.skin[missing].held && !b.finish.has(missing) && b.finish.has(other));
        assert!(unfinished(*f, b, Work::Watch));
        assert_eq!(b.finish.grains() as usize, worked - 1);
        assert_eq!(w.player.craft.store.of(Stuff::Iron), 0);
        w.audit().unwrap();
    }

    #[test]
    fn temper_follows_the_iron_that_a_donor_coat_gives() {
        let mut w = fitted();
        let (f, mut donor) = coat(&w).clone();
        assert!(treat(f, &mut donor, Work::Watch) > 0);
        donor.finish.signed = true;
        assert_eq!(w.turned_aside(1, w.player.x, w.player.y), 0);
        let accepted: Vec<_> = coat(&w).1.skin.iter().enumerate()
            .map(|(i, s)| !s.held && donor.finish.has(i)).collect();
        assert!(accepted.contains(&true));
        assert!(coat(&w).1.skin.iter().enumerate().any(|(i, s)| s.held && donor.finish.has(i)));
        let (x, y, face) = (w.player.x, w.player.y, w.player.face);
        w.lay_suit(f, donor, (x, y - 0.6), face, 9.);
        let seen = w.lost.last().unwrap();
        assert_eq!(w.offers_suit(seen), Some("Patch your plates with these"));
        w.put_on(seen.id);
        let body = &coat(&w).1;
        assert!(accepted.iter().enumerate().all(|(i, keep)| body.finish.has(i) == *keep));
        assert!(!body.finish.signed, "the donor's mark belongs to its own coat");
        assert!(body.finish.fits(f, body));
        w.audit().unwrap();
    }

    #[test]
    fn temper_round_trips_with_old_body_and_checkpoint_formats() {
        let mut w = fitted();
        let (f, b) = w.player.gear.plates.as_mut().unwrap();
        let mut def = Out::default();
        b.save_put(*f, &mut def);
        assert_eq!(def.0[0], 0);
        let mut data = In::new(&def.0);
        let old_body = Body::save_get(*f, &mut data).unwrap();
        assert!(!old_body.finish.any() && data.left.is_empty() && old_body.skin == b.skin);
        let old_text = format!("{f:?}:{}", b.plated);
        assert_eq!(checkpoint(*f, b), old_text);
        assert!(!Gear::from_text(None, Some(&old_text), None).plates.unwrap().1.finish.any());

        treat(*f, b, Work::Watch);
        let missing = (0..b.skin.len()).find(|&i| b.finish.has(i)).unwrap();
        b.drop(&plan(*f).slots[missing], missing);
        let full = checkpoint(*f, b);
        let preserved = Gear::from_text(None, Some(&full), None).plates.unwrap();
        assert_eq!(preserved.0, *f);
        assert_eq!((preserved.1.skin, preserved.1.finish), (b.skin.clone(), b.finish.clone()));
        let mut packed = Out::default();
        b.save_put(*f, &mut packed);
        assert_eq!(packed.0[0], 2);
        let mut data = In::new(&packed.0);
        let copy = Body::save_get(*f, &mut data).unwrap();
        assert!(data.left.is_empty() && copy.skin == b.skin && copy.finish == b.finish);
    }

    fn treated(work: Work) -> (World, World) {
        let cut = SUITS.iter().position(|&(_, s)| s == work.material()).unwrap() as u8 + 1;
        let plain = fitted_as(cut);
        let mut worked = plain.clone();
        let (f, b) = worked.player.gear.plates.as_mut().unwrap();
        assert!(treat(*f, b, work) > 0);
        assert_eq!(coat(&plain).1.skin, b.skin);
        assert!(b.finish.fits(*f, b));
        assert_eq!(worked.player.gear.plate_mass(), plain.player.gear.plate_mass());
        assert_eq!(worked.player.gear.armour(), plain.player.gear.armour());
        (plain, worked)
    }

    #[test]
    fn a_closed_quilt_slows_chill_and_seated_tiles_slow_burns() {
        use crate::wounds::{Ail, Bites};
        for (work, ail, unprotected) in [(Work::Quilt, Ail::Chill, Ail::Burn), (Work::Kiln, Ail::Burn, Ail::Chill)] {
            let (mut plain, mut worked) = treated(work);
            plain.set_bites(Bites::Full);
            worked.set_bites(Bites::Full);
            for w in [&mut plain, &mut worked] {
                w.ails(ail, 0.3);
                w.ails(unprotected, 0.3);
            }
            let (before, after) = (plain.player.wounds.of(ail), worked.player.wounds.of(ail));
            assert!(after > 0. && after < before, "{work:?} left {after} {ail:?} of {before}");
            assert_eq!(worked.player.wounds.of(unprotected), plain.player.wounds.of(unprotected));
            println!("{work:?}: {ail:?} went from {before:.3} to {after:.3}");
        }
    }

    #[test]
    fn binding_the_reeds_hushes_steps_without_lightening_the_mantle() {
        let (plain, mut worked) = treated(Work::Reed);
        let n = &plain.player.gear;
        let cut = plain.player.arms.lining;
        assert!(worked.player.gear.loud() < n.loud());
        assert!(worked.player.gear.clink(cut) < n.clink(cut));
        println!("reed steps: {} before binding, {} after", n.loud(), worked.player.gear.loud());
        assert_eq!(worked.turned_aside(1, 0., 0.), 0);
        assert!(worked.player.gear.worked(Work::Reed) < 1.);
    }

    #[test]
    fn the_hardened_mirror_face_chips_more_when_stopping_a_blow() {
        let (mut plain, mut worked) = treated(Work::Mirror);
        let temper = Work::Mirror.temper().unwrap();
        assert!(temper.hard() && temper.chips() > 1.);
        assert!(face(&coat(&worked).1) > face(&coat(&plain).1));
        let hard_hit = (plain.clone().turned_aside(3, 0., 0.), worked.clone().turned_aside(3, 0., 0.));
        assert!(hard_hit.1 < hard_hit.0, "lives past the face: plain {}, worked {}", hard_hit.0, hard_hit.1);
        assert_eq!(plain.turned_aside(1, 0., 0.), 0);
        assert_eq!(worked.turned_aside(1, 0., 0.), 0);
        let n = coat(&plain).1.plated;
        let worn = coat(&worked).1.plated;
        assert!(worn < n, "hardened {worn} vs plain {n}");
        println!("after a stopped blow the hard face has {worn} grains of the plain coat's {n}");
    }

    #[test]
    fn only_a_signed_coat_can_rework_its_new_grains_for_less() {
        let (_, mut w) = treated(Work::Quilt);
        w.player.gems = COAT_SIGNING;
        let sign = Job::offer(&w.player).unwrap();
        assert!(sign.sign && sign.words(&w.player).1);
        sign.do_work(&mut w);
        assert_eq!(w.player.gems, 0);
        assert!(Job::offer(&w.player).is_none());
        let (f, b) = w.player.gear.plates.as_mut().unwrap();
        let i = (0..b.skin.len()).find(|&i| b.finish.has(i)).unwrap();
        b.drop(&plan(*f).slots[i], i);
        w.lab_store(Stuff::Cloth, 1);
        crate::coat_repair::Patch::offer(&w.player).unwrap().do_work(&mut w);
        let (f, b) = coat(&w);
        assert!(b.skin[i].held && b.finish.signed);
        assert!(!b.finish.has(i));
        let copy = Gear::from_text(None, Some(&checkpoint(*f, b)), None).plates.unwrap().1;
        assert_eq!(copy.finish, b.finish);
        w.lab_store(Stuff::Wood, QUILT_TOGGLES - SIGNED_REWORK);
        let renew = Job::offer(&w.player).unwrap();
        assert!(!renew.sign && renew.words(&w.player).1);
        renew.do_work(&mut w);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);
        assert!(coat(&w).1.finish.has(i) && coat(&w).1.finish.signed);
        assert!(Job::offer(&w.player).is_none());
    }
}
