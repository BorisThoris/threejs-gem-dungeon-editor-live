//! What the years before anybody came have made of what was built. A joint is not said to be old: it is taken through its years
//! by the laws it goes on under when somebody is there (`gem_matter::joint`), with the water there is at that place. So it is
//! worked out for whoever asks, the same every time, and nothing of it is kept until somebody changes it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::bond::Yard;
use crate::building::SIDES;
use crate::drips::roof_damp;
use crate::map::{Biome, Floor, Tile};
use crate::nature::Bent;
use crate::pieces::{Kind, Piece, Stands, UP, axis};
use crate::rng::Rng;
use crate::tuning::age::*;
use gem_matter::Stuff;
use gem_matter::damp::Damp;
use gem_matter::joint::{GREEN_YEAR, Joint, WET_YEAR};
use gem_matter::same::Found;

/// What gets at the wall in a tile: from where it is counted, how wet the ground is there and what comes through the roof, 0 to 1.
#[derive(Clone, Copy)]
struct Place { foot: f32, top: f32, ground: f32, roof: f32, years: f32, frost: bool, seed: Option<Stuff> }

/// How damp a piece gets that stands so high over ground that is so wet, 0 to 1.
pub(crate) fn from_ground(much: f32, of: Stuff, high: f32) -> Damp {
    let r = Stuff::Earth.soaks().rest;
    Damp { wet: r + (1. - r) * much, ..Damp::rest(Stuff::Earth) }.climbed(Stuff::Earth, of, high)
}

impl Floor {
    /// What whoever built there laid their stones in. None: nothing, or nobody did.
    pub fn bed_at(&self, i: usize, of: Stuff) -> Option<Stuff> {
        if of == Stuff::Wood || self.bare(i) { return None; }
        Some(if matches!(self.near_at(i), Biome::Moss | Biome::Bone) { Stuff::Clay } else { Stuff::Lime })
    }
    /// How wet the ground is that a wall stands in, 0 to 1: by the water there was before anybody built, and moss holds some of its
    /// own. It is what has loosened its joints, and it can be seen at the foot of it.
    pub fn wet_ground(&self, x: i32, y: i32) -> f32 {
        let at = |x: i32, y: i32| (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize);
        let Some(i) = at(x, y) else { return 0. };
        if SIDES.iter().filter_map(|s| at(x + s.0, y + s.1)).any(|j| self.tiles[j] == Tile::Water) { return 1. }
        let moss = self.near_at(i) == Biome::Moss;
        ((self.nature.at(x as f32 + 0.5, y as f32 + 0.5, Bent::Wet) - DAMP_FROM) / (1. - DAMP_FROM)).larger(if moss { MOSS_DAMP } else { 0. })
    }
    /// What takes root in the joints of a wall there, if it is damp enough.
    pub(crate) fn greens(&self, i: usize) -> Option<Stuff> { (self.near_at(i) == Biome::Moss).then_some(Stuff::Creeper) }
    fn gets_at(&self, x: i32, y: i32) -> Place {
        let i = (y * self.w + x) as usize;
        let at = |x: i32, y: i32| (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize);
        let (mut foot, mut top) = (f32::MAX, f32::MIN);
        for j in SIDES.iter().filter_map(|s| at(x + s.0, y + s.1)).filter(|j| self.tiles[*j].open()) {
            (foot, top) = (foot.smaller(self.ground[j]), top.larger(self.ceil[j]));
        }
        let (mx, my) = (x as f32 + 0.5, y as f32 + 0.5);
        Place {
            foot, top, ground: self.wet_ground(x, y), roof: roof_damp(self, i), years: YEARS / self.depth.max(1) as f32,
            // Cold comes down the way one came in, and no further.
            frost: self.depth == 1 && (mx - self.start.0).hypotenuse(my - self.start.1) < FROST_REACH,
            seed: self.greens(i),
        }
    }
    /// How damp a stone is where it has been left alone: from the ground up, or from the roof down.
    fn damp_of(&self, at: &Place, p: &Piece) -> Damp {
        let z = (p.from[2] + p.to[2]) / 2.;
        let up = from_ground(at.ground, p.of, z - at.foot);
        let down = from_ground(at.roof, p.of, (at.top - z) * RUNS_DOWN);
        if up.wet >= down.wet { up } else { down }
    }
    /// What has become of every joint of `s`, in their order, by the time somebody comes. None: it is no joint, but a face, or
    /// goes into rock. Both pieces of one are told the same.
    pub fn aged(&self, s: &Stands) -> Vec<Option<Joint>> { self.aged_in(&mut Yard::new(self), s) }
    /// The same for whoever has laid out some of its stones already.
    pub(crate) fn aged_in(&self, yard: &mut Yard, s: &Stands) -> Vec<Option<Joint>> {
        let mut places: Found<(i32, i32), Place> = Found::new();
        let ids: Found<_, _> = s.pieces.iter().map(|p| (p.id, p)).collect();
        s.joints.iter().map(|j| {
            let a = **ids.get(&j.of)?;
            let b = match ids.get(&j.to?) {
                Some(b) => **b,
                None => {
                    let k = axis(j.side as usize);
                    let mut m = [0, 1, 2].map(|i| (j.from[i] + j.upto[i]) / 2.);
                    m[k] += if j.side as usize == UP || (j.side as usize) < UP && SIDES[j.side as usize].0 + SIDES[j.side as usize].1 > 0 { 0.01 } else { -0.01 };
                    self.piece_at(yard, m, &[])?.0
                }
            };
            if a.kind != Kind::Laid || b.kind != Kind::Laid { return None; }
            let (a, b) = if a.id < b.id { (a, b) } else { (b, a) };
            let mut of = |p: &Piece| { let t = (p.mid()[0].floor() as i32, p.mid()[1].floor() as i32); *places.entry(t).or_insert_with(|| self.gets_at(t.0, t.1)) };
            let (at, by) = (of(&a), of(&b));
            let mid = |p: &Piece| p.mid()[1].floor() as usize * self.w as usize + p.mid()[0].floor() as usize;
            let mut k = Joint::laid(self.bed_at(mid(&a), a.of).or(self.bed_at(mid(&b), b.of)));
            // Not all of it was laid with the same care: most is sound, and here and there it is not.
            let n = [0, 1, 2].map(|i| ((j.from[i] + j.upto[i]) * 32.).round() as i32 as u32);
            let mut d = Rng::new(self.seed ^ self.depth.wrapping_mul(0x9e37_79b1) ^ n[0].wrapping_mul(0x85eb_ca6b) ^ n[1].wrapping_mul(0xc2b2_ae35) ^ n[2].wrapping_mul(0x27d4_eb2f));
            d.next();
            let care = d.unit();
            let years = at.years.larger(by.years) * (WELL + (BADLY - WELL) * care * care * care * care) / STEPS as f32;
            let (p, q) = ((a.of, self.damp_of(&at, &a)), (b.of, self.damp_of(&by, &b)));
            let cold = |s: (Stuff, Damp)| (s.0, Damp { cold: 1., ..s.1 });
            for _ in 0..STEPS {
                // What is loose enough to fall fell long ago, and somebody has mended it.
                if k.open < MOST { k.washes(p, q, WET_YEAR * years); if at.frost && by.frost { k.freezes(cold(p), cold(q)); } }
                k.open = k.open.smaller(MOST);
                k.grows(at.seed.or(by.seed), p, q, GREEN_YEAR * years);
                k.draws(p, q, GREEN_YEAR * years);
            }
            // And what has been done to it since, if anybody has.
            if j.dead { k.grown = None; }
            if j.kept { k.open = j.open; if let Some(g) = &mut k.grown { g.1 = g.1.smaller(k.open); } }
            Some(k)
        }).collect()
    }
}
