//! The inspector's colours: what every grain is, as a flat colour that can be told from the others in the dark. Worked out
//! here when a skin is written, so it costs nothing while no lens is up.

use gem_core::ether::{Grain, Mind, Skin};
use gem_core::inspect::{Lens, RAMP};
use gem_matter::{NONE, Plan, Stuff, Zone, bank::{carries, sears}};

/// One for each `Stuff`, in its order.
const STUFFS: [[u8; 3]; Stuff::ALL.len()] = [
    [240, 232, 200], [104, 144, 200], [240, 120, 130], [170, 90, 210], [176, 104, 40], [130, 134, 130], [255, 208, 40], [40, 240, 255], [255, 96, 0],
    [90, 255, 180], [70, 66, 76], [30, 96, 255], [200, 10, 30], [110, 96, 0], [255, 196, 140], [255, 40, 110], [140, 230, 20], [200, 255, 255],
    [30, 130, 30], [200, 150, 255],
    [120, 20, 90],
    [60, 210, 90],
    [110, 0, 200], [120, 250, 100], [200, 200, 90], [90, 40, 20], [20, 40, 110], [0, 0, 20],
    [240, 0, 250],
    [250, 170, 220],
    [150, 70, 110], [230, 170, 0],
    [240, 255, 100], [45, 150, 170], [70, 0, 115],
    [20, 251, 20],
    [20, 20, 218],
    [119, 218, 251],
    [251, 86, 251],
    [185, 20, 185],
    [0, 230, 150], [0, 175, 230], [160, 195, 175], [70, 185, 0], [120, 60, 255], [0, 80, 175],
    [227, 77, 70], [155, 245, 215],
];
/// One for each `Zone`; left and right are the light and the dark of one colour.
const ZONES: [[u8; 3]; Zone::COUNT] = [[255, 224, 60], [255, 40, 60], [255, 140, 50], [90, 220, 120], [20, 130, 70], [80, 180, 255], [30, 80, 210], [240, 240, 245], [180, 90, 220]];
/// Colder than the air, in the heat lens.
const COLD: [u8; 3] = [190, 130, 255];
const WORN: [u8; 3] = [90, 150, 255];
const BARE: [u8; 3] = [255, 130, 80];
/// What the lens is not about.
pub const PLAIN: [u8; 3] = [74, 74, 84];
/// No answer from here: `loads.wgsl` looks up what is known of the place it is at.
pub const UNTOLD: [u8; 3] = [0; 3];
const CHARGED: [u8; 3] = [255, 236, 60];
/// Whose: its own, taken in since it was made, the player's, on its way to somebody, the Warden's, the lantern's.
const OWN: [u8; 3] = [90, 200, 110];
const TAKEN: [u8; 3] = [255, 80, 220];
const MINE: [u8; 3] = [80, 255, 240];
const COMING: [u8; 3] = [255, 170, 40];
const IRONS: [u8; 3] = [255, 60, 40];
const PINNED: [u8; 3] = [255, 255, 180];

/// 0 blue and cold, through green and yellow, 1 red.
pub fn ramp(k: f32) -> [u8; 3] {
    let u = k.clamp(0., 1.) * 4.;
    let i = (u as usize).min(3);
    std::array::from_fn(|c| { let (a, b) = (RAMP[i][c] as f32, RAMP[i + 1][c] as f32); (a + (b - a) * (u - i as f32)) as u8 })
}

/// Grain `i` of a figure; `skin` is empty for one that has never been touched.
pub fn grain(lens: Lens, p: &Plan, skin: &[Skin], i: usize) -> [u8; 3] {
    let s = &p.slots[i];
    match lens {
        Lens::Off => s.rgb,
        Lens::Stuff => STUFFS[skin.get(i).map_or(s.stuff, |k| k.stuff) as usize],
        Lens::Zone => ZONES[s.zone as usize],
        Lens::Heat => ramp(skin.get(i).map_or(0., |k| k.heat as f32 / 255.)),
        Lens::Bonds => {
            let near = p.near[i].iter().filter(|j| **j != NONE);
            let (all, left) = near.fold((0, 0), |(a, l), j| (a + 1, l + skin.get(*j as usize).is_none_or(|k| k.held) as u32));
            ramp(1. - left as f32 / all.max(1) as f32)
        }
        Lens::Worn => if s.worn { WORN } else { BARE },
        Lens::Hangs => hangs(p, skin)[i],
        Lens::Carries | Lens::Wet => loose(lens, skin.get(i).map_or(s.stuff, |k| k.stuff), 0.).unwrap_or(PLAIN),
        // Only all of it together can say, and of some nobody can: see `Grains::paint`.
        Lens::Load => PLAIN,
        Lens::Owner => if skin.get(i).is_some_and(|k| (k.stuff, k.rgb) != (s.stuff, s.rgb)) { TAKEN } else { OWN },
    }
}
/// All of a figure at once, for a lens that cannot colour one grain without looking at the rest.
pub fn whole(lens: Lens, p: &Plan, skin: &[Skin]) -> Option<Vec<[u8; 3]>> { (lens == Lens::Hangs).then(|| hangs(p, skin)) }
/// How far each grain is from the heart, by way of those that are held: blue is beside it. What there is no way to is plain.
fn hangs(p: &Plan, skin: &[Skin]) -> Vec<[u8; 3]> {
    let held = |i: usize| skin.get(i).is_none_or(|s| s.held);
    let mut far = vec![u32::MAX; p.slots.len()];
    let mut line: std::collections::VecDeque<usize> = (0..far.len()).filter(|i| p.slots[*i].zone == Zone::Heart && held(*i)).collect();
    for i in &line { far[*i] = 0; }
    let mut most = 1;
    while let Some(i) = line.pop_front() {
        most = most.max(far[i]);
        for j in p.near[i].iter().filter(|j| **j != NONE).map(|j| *j as usize) { if far[j] == u32::MAX && held(j) { far[j] = far[i] + 1; line.push_back(j); } }
    }
    far.iter().map(|d| if *d == u32::MAX { PLAIN } else { ramp(*d as f32 / most as f32) }).collect()
}
/// What belongs to nobody: it has a stuff and a heat, and none of the rest.
pub fn loose(lens: Lens, s: Stuff, heat: f32) -> Option<[u8; 3]> { match lens { Lens::Stuff => Some(STUFFS[s as usize]), Lens::Heat => Some(if s.row().warmth.melts.is_some() { COLD } else { ramp(heat) }), 
    Lens::Carries => Some(if carries(s) { CHARGED } else { PLAIN }),
    Lens::Wet => Some(if s.row().flow.is_none() { PLAIN } else if s.row().warmth.melts.is_some() { COLD } else if sears(s) { ramp(1.) } else { ramp(0.) }),
    _ => None } }
/// A free grain. It may be somebody's all the same.
pub fn free(lens: Lens, g: &Grain) -> Option<[u8; 3]> {
    if lens != Lens::Owner { return loose(lens, g.stuff, g.heat); }
    Some(if g.mind == Mind::Reel { MINE } else if g.iron { IRONS } else if g.pinned { PINNED } else if g.claimed() { COMING } else { PLAIN })
}
/// A pool of it.
pub fn pool(lens: Lens, s: Stuff) -> Option<[u8; 3]> { loose(lens, s, sears(s) as u8 as f32) }

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Figure, plan};
    #[test]
    fn no_two_stuffs_or_zones_look_alike() {
        let apart = |of: &[[u8; 3]]| for (i, a) in of.iter().enumerate() { for (j, b) in of[..i].iter().enumerate() {
            let d: i32 = (0..3).map(|c| (a[c] as i32 - b[c] as i32).abs()).sum();
            assert!(d >= 90, "{i} and {j} are {d} apart");
        } };
        apart(&STUFFS);
        apart(&ZONES);
        assert_eq!(STUFFS.len(), Stuff::ALL.len());
    }
    #[test]
    fn a_body_is_its_own_until_it_takes_something_in() {
        let mut w = gem_core::World::lab(5);
        w.mobs.clear();
        w.lab_guard(9.5, 5., true);
        // It has a skin of its own now, and nothing has gone from it.
        w.mobs[0].strip(&[]);
        let m = &mut w.mobs[0];
        let p = plan(m.figure());
        assert_eq!(m.body.skin.len(), p.slots.len());
        assert!((0..p.slots.len()).all(|i| grain(Lens::Owner, p, &m.body.skin, i) == OWN));
        m.body.skin[7].stuff = Stuff::Bile;
        assert_eq!(grain(Lens::Owner, p, &m.body.skin, 7), TAKEN);
    }
    #[test]
    fn what_was_never_touched_has_colours_too_and_a_hole_reddens_its_edge() {
        let p = plan(Figure::Crate);
        for lens in Lens::ALL { let _ = grain(lens, p, &[], 0); }
        assert_eq!(grain(Lens::Bonds, p, &[], 0), ramp(0.));
        let mut skin: Vec<Skin> = p.slots.iter().map(|s| Skin { rgb: s.rgb, stuff: s.stuff, held: true, heat: 0, glow: 0, frail: 0, worth: 0. }).collect();
        for j in p.near[0].iter().filter(|j| **j != NONE) { skin[*j as usize].held = false; }
        assert_eq!(grain(Lens::Bonds, p, &skin, 0), ramp(1.));
        // It is held, and hangs on nothing.
        if p.slots[0].zone != Zone::Heart { assert_eq!(grain(Lens::Hangs, p, &skin, 0), PLAIN); }
        assert_ne!(grain(Lens::Hangs, p, &[], 0), PLAIN);
    }
}
