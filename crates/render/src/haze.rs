//! Smoke as the card sees it: how thick it hangs, in the red of every open tile of the level's own picture, where the shaders
//! that draw air and light find it (`smoke_at` in `common.wgsl`). A solid tile has over half its red there; smoke stays under.
//! Whatever else hangs in the air has a picture of its own under that one, the heights and the clouds, a colour of it to each kind (`gas_at` in `air.wgsl`).

use crate::level::{Level, MAP};
use gem_core::{World, smoke::airs};

/// The most an open tile's red says.
const MOST: f32 = 115.;
/// The two of `HANGS` that share a place in the picture.
const FOUL: usize = 4;
const DUST: usize = 5;

#[derive(Default)]
pub struct Haze { rev: u32, /// There is some, and it is worth looking for.
    pub any: bool, /// Steam, spores, fumes, and foul air or dust, tile by tile; whether there is any; and how many rows of it the card has not seen.
    card: Vec<[u8; 4]>, pub others: bool, stale: usize }
impl Haze {
    /// The other kinds, if they have to be sent, and how many rows of them.
    pub fn gas(&mut self) -> Option<(&[[u8; 4]], usize)> { let rows = std::mem::take(&mut self.stale); (rows > 0).then_some((&self.card, rows)) }
    fn follow_gas(&mut self, w: &World) {
        let had = self.others;
        self.others = w.smoke.others;
        if !had && !self.others { return; }
        self.card.clear();
        self.card.resize(MAP * MAP, [0; 4]);
        for &i in w.smoke.tiles() {
            let i = i as usize;
            let says = |k: usize| (w.smoke.of_kind(k, i).clamp(0., 1.).sqrt() * 255.) as u8;
            let mut t: [u8; 4] = std::array::from_fn(|k| says(k + 1));
            // Both lie low, and there is one place for the two: whichever hides more over a tile is drawn there. Dust is odd, foul air even.
            let hides = |k: usize| w.smoke.of_kind(k, i) * airs(k).hides;
            t[3] = if hides(DUST) > hides(FOUL) { says(DUST) | 1 } else { t[3] & !1 };
            self.card[i / w.floor.w as usize * MAP + i % w.floor.w as usize] = t;
        }
        self.stale = w.floor.h as usize;
    }
    /// Writes it into the tiles, which have been drawn afresh if `fresh`. Returns whether they have to be sent.
    pub fn follow(&mut self, w: Option<&World>, level: &mut Level, fresh: bool) -> bool {
        let Some(w) = w else { (self.any, self.others) = (false, false); return false };
        if w.smoke.rev == self.rev && !fresh { return false; }
        let had = self.any;
        (self.rev, self.any) = (w.smoke.rev, w.smoke.any);
        if !had && !self.any { return false; }
        self.follow_gas(w);
        let mut moved = false;
        for y in 0..w.floor.h as usize { for x in 0..w.floor.w as usize {
            let t = &mut level.texels[y * MAP + x];
            if t[0] >= 128 { continue; }
            let now = (w.smoke.thick[y * w.floor.w as usize + x].clamp(0., 1.).sqrt() * MOST) as u8;
            moved |= now != t[0];
            t[0] = now;
        } }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::smoke::{HANGS, KINDS, only_air};

    #[test]
    fn smoke_goes_up_and_comes_down_and_never_looks_like_a_wall() {
        let mut w = World::lab(5);
        let (mut l, mut h) = (Level::default(), Haze::default());
        l.build(&w.floor);
        l.update(&w.floor);
        let clean = l.texels.clone();
        assert!(!h.follow(Some(&w), &mut l, false));
        w.smoke.thick.fill(1.);
        (w.smoke.any, w.smoke.rev) = (true, w.smoke.rev + 1);
        assert!(h.follow(Some(&w), &mut l, false) && !h.follow(Some(&w), &mut l, false));
        assert!(l.texels.iter().zip(&clean).all(|(a, b)| (a[0] < 128) == (b[0] < 128) && a[1..] == b[1..]) && l.texels.iter().any(|t| t[0] == MOST as u8));
        w.smoke.thick.fill(0.);
        (w.smoke.any, w.smoke.rev) = (false, w.smoke.rev + 1);
        assert!(h.follow(Some(&w), &mut l, false) && l.texels == clean);
    }

    #[test]
    fn the_picture_hangs_it_where_the_rules_do() {
        use gem_core::{smoke::airs, tuning::gas::{DEEP, EDGE, ROOM}};
        let text = include_str!("shaders/air.wgsl");
        assert_eq!(airs(DUST).rises, airs(FOUL).rises, "they are drawn at one height");
        let r: Vec<String> = (1..5).map(|k| format!("{:?}", airs(k).rises)).collect();
        for says in [format!("GAS_RISES: vec4f = vec4f({});", r.join(", ")), format!("GAS_DEEP: vec2f = vec2f({:?}, {:?});", DEEP.0, DEEP.1), format!("GAS_EDGE: f32 = {EDGE:?};"), format!("GAS_ROOM: f32 = {ROOM:?};"), format!("GAS: i32 = {};", crate::gpu::GAS)] { assert!(text.contains(&says), "{says}"); }
    }
    /// What is hidden from the player is hidden from the guards: `World::air_takes`.
    #[test]
    fn the_picture_hides_as_much_as_the_rules_do() {
        use gem_core::{lightway::{MIST, MIST_DEEP, MIST_THINS, TAKES}, smoke::airs};
        let (air, common) = (include_str!("shaders/air.wgsl"), include_str!("shaders/common.wgsl"));
        let said = |text: &str, from: &str| -> Vec<f32> { text.split_once(from).expect(from).1.split_once(';').unwrap().0.trim_end_matches(')').split(',').map(|v| v.trim().parse().unwrap()).collect() };
        for (k, v) in said(air, "GAS_TAKES: vec4f = vec4f(").iter().enumerate() { assert!((v - TAKES * airs(k + 1).hides).abs() < 1e-4, "{}: {v}", airs(k + 1).name); }
        for (k, v) in said(air, "GAS_SPREADS: vec4f = vec4f(").iter().enumerate() { assert_eq!(*v, airs(k + 1).spreads, "{}", airs(k + 1).name); }
        for (says, k) in [("SMOKE_SPREADS: f32 = ", 0), ("DUST_SPREADS: f32 = ", DUST)] { assert_eq!(said(air, says)[0], airs(k).spreads, "{says}"); }
        assert!((said(air, "GAS_DUST: f32 = ")[0] - TAKES * airs(DUST).hides).abs() < 1e-4);
        assert!((said(common, "const TAKES: f32 = ")[0] - TAKES * airs(0).hides).abs() < 1e-4);
        let says = format!("return {MIST:?} * g.fall.z * exp(-{:?} * max(z - on - {MIST_DEEP:?}, 0.0) - {:?} * max(on - g.zenith.w, 0.0));", MIST_THINS.0, MIST_THINS.1);
        assert!(common.contains(&says), "{says}");
    }

    /// Whether what hangs there is a solid in small pieces. What runs is a vapour, and so is what is nothing but air.
    fn grainy(k: usize) -> bool { let s = HANGS[k]; s.row().flow.is_none() && !only_air(s) }
    /// Nobody needs a colour to tell dust from bad air: the one is specks, the other none.
    #[test]
    fn what_hangs_there_in_grains_is_seen_as_specks_and_vapour_is_not() {
        let air = include_str!("shaders/air.wgsl");
        let said = |from: &str| -> Vec<f32> { air.split_once(from).expect(from).1.split_once(';').unwrap().0.trim_end_matches(')').split(',').map(|v| v.trim().parse().unwrap()).collect() };
        let all = [said("const SMOKE_GRAINS: f32 = "), said("const GAS_GRAINS: vec4f = vec4f("), said("const DUST_GRAINS: f32 = ")].concat();
        assert_eq!(all.len(), KINDS);
        for (k, v) in all.iter().enumerate() { assert_eq!(*v > 0., grainy(k), "{}", airs(k).name); }
        assert!((0..KINDS).any(grainy) && !(0..KINDS).all(grainy));
    }

    #[test]
    fn what_else_hangs_there_is_sent_when_it_moves_and_wiped_when_it_is_gone() {
        const { assert!(gem_core::smoke::KINDS == 6) };
        let (mut w, mut l, mut h) = (World::lab(5), Level::default(), Haze::default());
        l.build(&w.floor);
        l.update(&w.floor);
        h.follow(Some(&w), &mut l, false);
        assert!(h.gas().is_none() && !h.others);
        w.lab_gas(gem_matter::Stuff::Damp, 9.5, 6.5, 0.5, 1.);
        h.follow(Some(&w), &mut l, false);
        let at = 6 * MAP + 9;
        assert!(h.others && h.gas().is_some_and(|(c, rows)| c[at][3] > 170 && c[at][..3] == [0; 3] && rows == w.floor.h as usize) && h.gas().is_none());
        assert_eq!(h.card[at][3] & 1, 0);
        // More dust there than foul air is dust.
        w.lab_gas(gem_matter::Stuff::Stone, 9.5, 6.5, 0.8, 1.);
        h.follow(Some(&w), &mut l, false);
        assert!(h.card[at][3] > 200 && h.card[at][3] & 1 == 1 && h.gas().is_some());
        w = World::lab(5);
        w.smoke.rev = 900;
        h.follow(Some(&w), &mut l, false);
        assert!(!h.others && h.gas().is_some_and(|(c, _)| c.iter().all(|t| *t == [0; 4])));
    }
}
