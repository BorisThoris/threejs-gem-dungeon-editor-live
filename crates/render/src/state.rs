//! What a touched body has become, grain by grain, as it goes to the card. How each state looks is in `gem_matter::looks`; here
//! it is only found out what there is to see of a place: what is on it, and whether what was beside it is gone.

use gem_core::ether::{Body, Skin};
use gem_matter::looks::{State, shown};
use gem_matter::{NONE, Plan, Zone, V};

/// How open a place lies with none, one, two... of its neighbours gone.
const OPEN: [u8; 7] = [0, 130, 190, 235, 255, 255, 255];

/// How much of the inside of a grain can be seen. Only what was always there has one: whatever climbed in since is a heap of loose
/// ones. And a hand that has let go of something is not a broken hand.
fn open(p: &Plan, skin: &[Skin], i: usize) -> u8 {
    let (s, k) = (&p.slots[i], &skin[i]);
    if !k.held || (k.stuff, k.rgb) != (s.stuff, s.rgb) { return 0; }
    // What is within is inside through and through, and is only seen where it was broken open.
    if s.core { return 255; }
    let gone = |j: &&u16| **j != NONE && skin.get(**j as usize).is_some_and(|o| !o.held) && (p.slots[**j as usize].zone == Zone::Held) == (s.zone == Zone::Held);
    OPEN[p.near[i].iter().filter(gone).count()]
}

/// Two words for `grain.wgsl`: 24 bits of colour, 7 of heat, 1 if it is there; then its gloss in 4 bits, its own light in 8, and
/// one if it is of a thing in a hand and can be tempered: what a fire on the blade makes glow, and not the brass or the glove.
pub fn texel(p: &Plan, b: &Body, i: usize) -> [u32; 2] {
    let (k, slot) = (&b.skin[i], &p.slots[i]);
    let head = ((k.heat >> 1) as u32) << 24 | (k.held as u32) << 31;
    if !k.held { return [head, 0]; }
    // The hands are made of finer grains: what is on them is as many of those across.
    let fine = gem_matter::GRAIN / p.grain;
    let (c, gloss) = shown(k.stuff, k.rgb, &State { raw: open(p, &b.skin, i), ..b.state(i) }, V(slot.at.0 * fine, slot.at.1 * fine, slot.at.2 * fine), i);
    // What the blueprint has shine there does so while it is still that; else only what it is counts.
    let glow = if k.stuff == slot.stuff { k.glow } else { 0 }.max(k.stuff.row().glow);
    let warm = slot.zone == Zone::Held && k.stuff.looks().snaps;
    [head | c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16, gloss as u32 | (glow as u32) << 4 | (warm as u32) << 12]
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::World;
    use gem_matter::plan;

    fn guard() -> World { let mut w = World::lab(5); w.mobs.clear(); w.lab_guard(9.5, 5., true); w.mobs[0].strip(&[]); w }

    #[test]
    fn a_body_that_was_only_touched_looks_as_it_did() {
        let w = guard();
        let (p, b) = (plan(w.mobs[0].figure()), &w.mobs[0].body);
        assert!(!b.stained());
        for (i, s) in p.slots.iter().enumerate().filter(|s| !s.1.core) {
            let t = texel(p, b, i);
            assert_eq!(t[0], s.rgb[0] as u32 | (s.rgb[1] as u32) << 8 | (s.rgb[2] as u32) << 16 | 1 << 31);
            assert_eq!((t[1] & 15, t[1] >> 4 & 255), (s.stuff.row().gloss as u32, s.glow as u32));
        }
    }
    #[test]
    fn a_break_shows_the_inside_of_what_is_left_beside_it() {
        let mut w = guard();
        let p = plan(w.mobs[0].figure());
        w.mobs[0].strip(&[Zone::Held]);
        let b = &w.mobs[0].body;
        let rgb = |t: [u32; 2]| t[0] & 0xff_ffff;
        let own = |i: usize| { let c = p.slots[i].rgb; c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16 };
        assert!((0..p.slots.len()).filter(|i| b.skin[*i].held).all(|i| rgb(texel(p, b, i)) == own(i)), "an empty hand is whole");
        w.mobs[0].strip(&[Zone::ArmR]);
        let b = &w.mobs[0].body;
        let raw: Vec<usize> = (0..p.slots.len()).filter(|i| b.skin[*i].held && rgb(texel(p, b, *i)) != own(*i)).collect();
        assert!(!raw.is_empty() && raw.len() < p.slots.len() / 20, "{}", raw.len());
        assert!(raw.iter().all(|i| p.near[*i].iter().any(|j| *j != NONE && !b.skin[*j as usize].held)));
    }
    #[test]
    fn what_fills_the_place_of_an_ember_does_not_shine() {
        let p = plan(gem_matter::Figure::Brazier);
        let i = p.slots.iter().position(|s| s.glow > 100 && s.stuff.row().glow == 0).unwrap();
        let mut b = Body::default();
        b.skin = p.slots.iter().map(|s| Skin { rgb: s.rgb, stuff: s.stuff, held: true, heat: 0, glow: s.glow, frail: 0, worth: 0. }).collect();
        let shines = |b: &Body| texel(p, b, i)[1] >> 4 & 255;
        assert_eq!(shines(&b), p.slots[i].glow as u32);
        b.skin[i].stuff = if p.slots[i].stuff == gem_matter::Stuff::Stone { gem_matter::Stuff::Wood } else { gem_matter::Stuff::Stone };
        assert_eq!(shines(&b), 0);
        b.skin[i].stuff = gem_matter::Stuff::Ether;
        assert_eq!(shines(&b), gem_matter::Stuff::Ether.row().glow as u32);
    }
    /// What breaks off a crate or a statue is as fresh where it broke as what it broke off, and so is what was within.
    #[test]
    fn both_sides_of_a_break_are_fresh() {
        for f in [gem_matter::Figure::Crate, gem_matter::Figure::Statue] {
            let p = plan(f);
            let half = |of: bool| { let mut b = Body::default(); b.skin = p.slots.iter().map(|s| Skin { rgb: s.rgb, stuff: s.stuff, held: (s.at.0 > 0.) == of, heat: 0, glow: s.glow, frail: 0, worth: 0. }).collect(); b };
            for b in [half(true), half(false)] {
                let fresh = |core: bool| (0..p.slots.len()).filter(|i| b.skin[*i].held && p.slots[*i].core == core && { let (c, t) = (p.slots[*i].rgb, texel(p, &b, *i)[0]); t & 0xff_ffff != c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16 }).count();
                assert!(fresh(false) > 20, "{f:?}: {}", fresh(false));
                assert!(!p.slots.iter().any(|s| s.core) || fresh(true) > 20, "{f:?}: {} within", fresh(true));
            }
        }
    }
}
