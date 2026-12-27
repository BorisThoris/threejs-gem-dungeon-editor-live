//! Orra tempers the iron still in a fitted coat. What is lost takes its temper away. A new patch comes as it was made.

use crate::ether::Body;
use crate::pack::{In, Out};
use crate::tuning::gear::{WATCH_BATH, WATCH_BATH_HEAT};
use gem_matter::{Figure, Slot, Stuff, plan};
use gem_matter::temper::{Temper, quenched};

pub(crate) const NAME: &str = "Oil-tempered Quiet Watch";

/// A bit for each plate grain that went through the bath.
#[derive(Clone, Debug, Default)]
pub(crate) struct Finish(Vec<u8>);

impl Finish {
    pub(crate) fn any(&self) -> bool { !self.0.is_empty() }

    pub(crate) fn has(&self, i: usize) -> bool {
        self.0.get(i / 8).is_some_and(|n| n & (1 << (i % 8)) != 0)
    }

    pub(crate) fn set(&mut self, i: usize) {
        let k = i / 8;
        if k >= self.0.len() { self.0.resize(k + 1, 0); }
        self.0[k] |= 1 << (i % 8);
    }

    pub(crate) fn take(&mut self, i: usize) -> bool {
        if !self.has(i) { return false; }
        self.0[i / 8] &= !(1 << (i % 8));
        while self.0.last() == Some(&0) { self.0.pop(); }
        true
    }

    pub(crate) fn write(&self, o: &mut Out) {
        o.count(self.0.len() as u64);
        o.0.extend_from_slice(&self.0);
    }

    pub(crate) fn read(i: &mut In, slots: usize) -> Option<Self> {
        let n = i.many::<u8>()?;
        if n == 0 || n > slots.div_ceil(8) { return None; }
        let (bytes, left) = i.left.split_at_checked(n)?;
        if bytes.last().copied()? == 0 { return None; }
        i.left = left;
        Some(Self(bytes.to_vec()))
    }

    pub(crate) fn fits(&self, f: Figure, b: &Body) -> bool {
        if !self.any() { return true; }
        f == Figure::Ironhand && self.0.iter().enumerate().all(|(byte, &bits)| {
            (0..8).all(|bit| bits & (1 << bit) == 0 || eligible(f, b, byte * 8 + bit))
        })
    }
}

/// A replacement of cloth or a hole in the coat takes none of the bath.
fn eligible(f: Figure, b: &Body, i: usize) -> bool {
    plan(f).slots.get(i).is_some_and(Slot::plate)
        && b.skin.get(i).is_some_and(|s| s.held && s.stuff == Stuff::Iron)
}

pub(crate) fn unfinished(f: Figure, b: &Body) -> bool {
    f == Figure::Ironhand && (0..b.skin.len()).any(|i| eligible(f, b, i) && !b.finish.has(i))
}

pub(crate) fn treat(f: Figure, b: &mut Body) -> usize {
    if f != Figure::Ironhand { return 0; }
    let mut worked = 0;
    for i in 0..b.skin.len() {
        if eligible(f, b, i) && !b.finish.has(i) {
            b.finish.set(i);
            worked += 1;
        }
    }
    worked
}

pub(crate) fn temper() -> Temper {
    quenched(Stuff::Iron, WATCH_BATH_HEAT, WATCH_BATH).expect("Orra’s oil bath toughens iron")
}

/// Only the treated iron still on the coat wears at the slower rate.
pub(crate) fn wear(b: &Body) -> f32 {
    if !b.finish.any() { return 1.; }
    let treated = b.finish.0.iter().map(|n| n.count_ones()).sum::<u32>();
    1. + (temper().chips() - 1.) * (treated as f32 / b.plated.max(1) as f32)
}

/// The short floor record used to count armour grains. With worked plates it has to name their exact places as well.
pub(crate) fn checkpoint(f: Figure, b: &Body) -> String {
    let count = format!("{f:?}:{}", b.plated);
    if !b.finish.any() { return count; }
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
    (input.left.is_empty() && !input.other && body.finish.any() && body.plated == n && body.worn == body.left).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{World, arsenal::outfit::QUIET_WATCH, gear::Gear};

    fn fitted() -> World {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.player.gear = Gear::worn_to(0., true, false);
        w.player.arms.lining = QUIET_WATCH;
        w.player.clothe();
        w
    }

    fn coat(w: &World) -> &(Figure, Body) { w.player.gear.plates.as_ref().unwrap() }

    #[test]
    fn temper_keeps_the_same_damaged_coat_but_chips_less_iron() {
        let mut w = fitted();
        let (f, body) = w.player.gear.plates.as_mut().unwrap();
        let missing = (0..body.skin.len()).find(|&i| eligible(*f, body, i)).unwrap();
        body.drop(&plan(*f).slots[missing], missing);
        let mut plain = w.clone();
        let before = (w.player.gear.plate_mass(), w.player.gear.loud(), w.player.gear.armour());
        let (f, body) = w.player.gear.plates.as_mut().unwrap();
        let held = body.skin.clone();
        let work = treat(*f, body);
        assert!(work > 0 && !body.finish.has(missing));
        assert_eq!(body.skin, held, "the bath changes the temper of the existing grains");
        assert!((0..body.skin.len()).all(|i| eligible(*f, body, i) == body.finish.has(i)));
        assert_eq!(treat(*f, body), 0);
        assert!(temper().tough() && temper().chips() < 1.);
        assert_eq!((w.player.gear.plate_mass(), w.player.gear.loud(), w.player.gear.armour()), before);
        let plain_left = plain.turned_aside(1, 0., 0.);
        let treated_left = w.turned_aside(1, 0., 0.);
        assert_eq!((plain_left, treated_left), (0, 0));
        let body = &coat(&w).1;
        assert!(body.plated > coat(&plain).1.plated, "{} treated grains remain, {} plain", body.plated, coat(&plain).1.plated);
        assert!(body.finish.fits(coat(&w).0, body));
        println!("after a stopped blow, {} treated grains remain vs {} plain; mass {:.2} kg, noise {:.3}", body.plated, coat(&plain).1.plated, before.0, before.1);
        w.audit().unwrap();
    }

    #[test]
    fn temper_stays_on_held_iron_after_drop_and_paid_mend() {
        let mut w = fitted();
        let (f, b) = w.player.gear.plates.as_mut().unwrap();
        let worked = treat(*f, b);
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
        assert!(unfinished(*f, b));
        assert_eq!(b.finish.0.iter().map(|n| n.count_ones() as usize).sum::<usize>(), worked - 1);
        assert_eq!(w.player.craft.store.of(Stuff::Iron), 0);
        w.audit().unwrap();
    }

    #[test]
    fn temper_follows_the_iron_that_a_donor_coat_gives() {
        let mut w = fitted();
        let (f, mut donor) = coat(&w).clone();
        assert!(treat(f, &mut donor) > 0);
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

        treat(*f, b);
        let missing = (0..b.skin.len()).find(|&i| b.finish.has(i)).unwrap();
        b.drop(&plan(*f).slots[missing], missing);
        let full = checkpoint(*f, b);
        let preserved = Gear::from_text(None, Some(&full), None).plates.unwrap();
        assert_eq!(preserved.0, *f);
        assert_eq!((preserved.1.skin, preserved.1.finish.0), (b.skin.clone(), b.finish.0.clone()));
        let mut packed = Out::default();
        b.save_put(*f, &mut packed);
        assert_eq!(packed.0[0], 2);
        let mut data = In::new(&packed.0);
        let copy = Body::save_get(*f, &mut data).unwrap();
        assert!(data.left.is_empty() && copy.skin == b.skin && copy.finish.0 == b.finish.0);
    }
}
