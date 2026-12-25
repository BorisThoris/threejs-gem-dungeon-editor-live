//! Earth outdoors that nobody moved on purpose. What the rain brings down a slope stops at the first wall in its way, so against
//! every old wall lies a bank, highest where the ground above it climbs. What is walked on goes down: a road is hollow, and most
//! in the middle, where all go. The yard has `earth.rs`. This is ground like any other, laid before `settle`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::earth::CLEAR;
use crate::land::{SKY, Soil, Spot};
use crate::map::*;
use crate::tuning::banks::*;

impl Floor {
    fn about(&self, i: usize, r: i32) -> impl Iterator<Item = (usize, f32)> + '_ {
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        (-r..=r).flat_map(move |b| (-r..=r).map(move |a| (a, b))).filter(move |(a, b)| x + a >= 0 && y + b >= 0 && x + a < self.w && y + b < self.h)
            .map(move |(a, b)| (((y + b) * self.w + x + a) as usize, (a as f32).hypotenuse(b as f32)))
    }
    pub(crate) fn wash_and_wear(&mut self) {
        let was = self.ground.clone();
        let built = |i: usize| self.tiles[i] == Tile::Wall && self.soil[i] == Soil::Built && self.ceil[i] < SKY && !crate::earth::walled(i as i32 % self.w, i as i32 / self.w);
        // Where people go in and out, and where water is, all stays as it lies.
        let kept = |i: usize| self.tiles[i] == Tile::Water || self.tiles[i].open() && self.soil[i] == Soil::Built;
        let mut by = vec![0f32; was.len()];
        for (i, by) in by.iter_mut().enumerate() {
            if !self.slopes(i) || self.soil[i] == Soil::Bed { continue; }
            // The foothills are rock, which nobody treads hollow and nothing washes off, and the yard's ways out are level.
            if self.room_at[i] == Spot::Foothills as i16 { continue; }
            let at = ((i as i32 % self.w) as f32 + 0.5, (i as i32 / self.w) as f32 + 0.5);
            if CLEAR.iter().any(|b| crate::earth::off(at, *b) < OUT) { continue; }
            if self.soil[i] == Soil::Path {
                if was[i] < DRY || self.about(i, 2).any(|(k, _)| kept(k)) { continue; }
                let all = self.about(i, 1).filter(|(k, _)| self.soil[*k] == Soil::Path).count();
                *by = -WORN * (all as f32 / 6.).smaller(1.);
                continue;
            }
            let Some((wall, far)) = self.about(i, 3).filter(|(k, _)| built(*k)).min_by(|a, b| a.1.against(&b.1)) else { continue };
            // How the ground climbs away from the wall, over a few tiles.
            let (dx, dy) = ((i as i32 % self.w - wall as i32 % self.w).signum(), (i as i32 / self.w - wall as i32 / self.w).signum());
            let up = i as i32 + 3 * (dx + dy * self.w);
            let climbs = if up >= 0 && (up as usize) < was.len() && self.slopes(up as usize) { (was[up as usize] - was[i]).clamp(0., 1.) } else { 0. };
            let free = self.about(i, 3).filter(|(k, _)| kept(*k) || self.soil[*k] == Soil::Path).map(|k| k.1).fold(f32::MAX, Alike::smaller);
            // Never over the top of rock beside it, or its side would show.
            let rim = self.about(i, 1).filter(|(k, _)| self.tiles[*k] == Tile::Wall && self.soil[*k] != Soil::Built).map(|(k, _)| self.ceil[k] - was[i] - 0.15).fold(f32::MAX, Alike::smaller);
            *by = ((BANK + HILL * climbs) * (1. - (far - 1.) / 3.2)).smaller(FREE * (free - 0.4)).smaller(rim).larger(0.);
        }
        for (g, by) in self.ground.iter_mut().zip(by) { *g += by; }
    }
}
