//! A single transient patch beside the cloud rows. Only contact wakes it, and only the
//! surface normals change. The world's reservoirs and the running water keep their own state.

use crate::gpu::{CLOUDS, GAS, Gpu};
use gem_core::{Ev, Event, World, map::{Floor, Tile}, swell::Swell, tuning::{DT, swell::SEEN, wet::CELLS}};

const TILES: i32 = Swell::STILL;
const SIDE: usize = (TILES * CELLS) as usize;
const LEFT: usize = crate::clouds::WIDE;
const _: () = assert!(LEFT + SIDE <= crate::pools::WIDE && CLOUDS + SIDE < GAS);
const HITS: usize = 8;
const LASTS: u32 = 180;

/// Use the point that was struck, before the camera moves its owner's effects forward.
pub fn contact(e: &Event, f: &Floor) -> bool {
    (matches!(e.kind, Ev::Splash | Ev::ToadPlop) || matches!(e.kind, Ev::Drip | Ev::Pour) && e.n as usize == gem_matter::Stuff::Water as usize)
        && f.tile(e.x, e.y) == Tile::Water
}

#[derive(Default)]
pub struct Wakes {
    water: Swell, card: Vec<[u8; 4]>, tick: Option<u32>, left: u32, rev: [u32; 4],
}

impl Wakes {
    /// Clear just the header when the last wave has gone.
    pub fn frame(&mut self, gpu: &Gpu, world: Option<&World>, events: &[Event], new: bool, calm: bool) {
        let was = self.left != 0;
        if self.update(world, events, new, calm) {
            gpu.send_ground(LEFT, CLOUDS, bytemuck::cast_slice(&self.card), SIDE, (SIDE, SIDE + 1));
        }
        if was && self.left == 0 { gpu.send_ground(LEFT, CLOUDS, &[0; 4], 1, (1, 1)); }
    }

    fn update(&mut self, world: Option<&World>, events: &[Event], new: bool, calm: bool) -> bool {
        if new { self.left = 0; self.tick = None; }
        let Some(w) = world.filter(|_| !calm) else { self.left = 0; return false };
        self.follow(w, events, w.swell_tick())
    }

    fn follow(&mut self, w: &World, events: &[Event], tick: u32) -> bool {
        let steps = self.tick.replace(tick).map_or(1, |last| tick.wrapping_sub(last));
        if steps == 0 { return false; }
        let eye = (w.player.x, w.player.y);
        if self.left > 0 && self.water.off(eye.0, eye.1) > SEEN { self.left = 0; }
        self.left = self.left.saturating_sub(steps);
        let mut hits = [(0., 0., 0.); HITS];
        let mut n = 0;
        let mut hit = |x: f32, y: f32, speed: f32| {
            if n < HITS && speed > 0. && (x - eye.0).hypot(y - eye.1) <= SEEN && w.floor.tile(x, y) == Tile::Water && w.streams.at(&w.floor, x, y).is_none() && w.wades(x, y) {
                hits[n] = (x, y, speed);
                n += 1;
            }
        };
        for e in events.iter().filter(|e| contact(e, &w.floor)).take(HITS) {
            hit(e.x, e.y, match e.kind { Ev::Drip => 0.35, Ev::ToadPlop => 1.5, _ => 0.75 + 0.4 * e.n.clamp(0., 1.) });
        }
        for m in w.mobs.iter().take(64).filter(|m| m.moving && !m.gone && m.h < 0.2) {
            let speed = (m.x - m.px).hypot(m.y - m.py) / DT;
            if speed > 0.3 { hit(m.x, m.y, speed * 0.08); }
        }
        if n == 0 && self.left == 0 { return false; }
        let rev = [w.lake.rev, w.streams.rev, w.pools.rev, w.floor.walls.rev];
        let (x, y, _) = hits[0];
        if n > 0 && (self.left == 0 || self.water.cell_at((x * CELLS as f32) as i32, (y * CELLS as f32) as i32).is_none()) {
            let start = |a: f32| (a as i32 - TILES / 2).max(0);
            self.water = Swell::standing(w, start(x), start(y));
        } else if rev != self.rev {
            self.water.refresh(w);
        }
        self.rev = rev;
        if n > 0 { self.left = LASTS; }
        for &(x, y, speed) in &hits[..n] { self.water.disturb(x, y, speed); }
        for _ in 0..steps.min(6) { self.water.step(); }
        self.encode();
        true
    }

    fn encode(&mut self) {
        let s = &self.water;
        self.card.resize(SIDE * (SIDE + 1), [0; 4]);
        self.card.fill([0; 4]);
        self.card[0] = [(s.x / CELLS) as u8, (s.y / CELLS) as u8, SIDE as u8, 255];
        let signed = |v: f32| (128. + 127. * v.clamp(-1., 1.)).round() as u8;
        for &(i, by) in s.wet() {
            let i = i as usize;
            let h = s.up[i];
            let slope = |k: usize, d: usize| {
                let a = if by[k] { s.up[i - d] } else { h };
                let b = if by[k + 1] { s.up[i + d] } else { h };
                signed((a - b) * (0.5 * CELLS as f32))
            };
            self.card[SIDE + i] = [slope(0, 1), slope(2, SIDE), signed(h * 3.), 255];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basin(w: &mut World) {
        for y in 5..10 { for x in 7..14 {
            let i = w.floor.idx(x as f32, y as f32);
            w.floor.tiles[i] = if x == 11 { Tile::Floor } else { Tile::Water };
        } }
    }

    #[test]
    fn whatever_wades_leaves_rings() {
        let (mut w, mut wakes) = (World::lab(5), Wakes::default());
        let mut tick = 0;
        w.mobs.clear();
        w.lab_guard(9.5, 7., false);
        w.mobs[0].moving = true;
        w.mobs[0].py = 6.99;
        assert!(!wakes.follow(&w, &[], tick), "on dry stone");
        basin(&mut w);
        tick += 1;
        assert!(wakes.follow(&w, &[], tick));
        let s = &wakes.water;
        assert!(s.at(9.5, 7.).0 < 0. && s.at(9.5, 6.75).0 > 0., "the dent and its crest");
        assert!(s.at(9.5, 6.5).0 == 0., "nothing moves ahead of the front");
        w.mobs[0].moving = false;
        w.mobs[0].y = 8.5;
        tick += 1;
        wakes.follow(&w, &[], tick);
        assert!(wakes.water.at(9.5, 6.5).0 > 0., "the wake stays where it began and spreads");
        assert_eq!(wakes.water.at(9.5, 8.5).0, 0., "it stands still");
        for _ in 0..60 {
            tick += 1;
            wakes.follow(&w, &[], tick);
            assert_eq!(wakes.water.at(11., 7.).0, 0., "dry shore");
            assert_eq!(wakes.water.at(12., 7.).0, 0., "no jump across a bank");
            assert!(wakes.water.up.iter().sum::<f32>().abs() < 1e-5, "no net water");
        }
        tick += LASTS;
        assert!(!wakes.follow(&w, &[], tick) && wakes.left == 0);
    }

    #[test]
    fn ice_calm_and_streams_suppress_standing_wakes() {
        let mut w = World::lab_glade(3, gem_core::sky::Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: 9. });
        let mut wakes = Wakes::default();
        w.mobs.clear();
        let e = Event { kind: Ev::ToadPlop, x: 31.5, y: 15.5, ..Default::default() };
        (w.player.x, w.player.y) = (e.x, e.y);
        w.lab_ice(0.);
        assert!(wakes.update(Some(&w), &[e], true, false));
        w.lab_ice(0.9);
        wakes.follow(&w, &[e], w.swell_tick() + 1);
        assert_eq!(wakes.water.at(e.x, e.y), (0., 0.));
        assert!(!wakes.update(Some(&w), &[e], false, true) && wakes.left == 0);
        let mut river = World::lab_falls(5);
        let i = river.streams.reaches.iter().find(|r| !r.top).unwrap().at as usize;
        river.floor.tiles[i] = Tile::Water;
        let (x, y) = ((i as i32 % river.floor.w) as f32 + 0.5, (i as i32 / river.floor.w) as f32 + 0.5);
        (river.player.x, river.player.y) = (x, y);
        assert!(river.streams.at(&river.floor, x, y).is_some());
        let was = river.streams.swell.clone();
        assert!(!wakes.update(Some(&river), &[Event { x, y, ..e }], true, false));
        assert_eq!(was, river.streams.swell);
    }

    #[test]
    fn a_wake_costs_nothing_at_rest_and_never_changes_a_save() {
        let (mut w, mut wakes) = (World::lab(5), Wakes::default());
        let mut tick = 0;
        w.mobs.clear();
        basin(&mut w);
        let e = Event { kind: Ev::Splash, x: 10.875, y: 7.5, ..Default::default() };
        assert!(!wakes.follow(&w, &[], tick) && wakes.card.is_empty());
        tick += 1;
        let before = w.save_pack();
        assert!(wakes.follow(&w, &[e; 128], tick));
        let first = wakes.water.clone();
        assert!(!wakes.follow(&w, &[e], tick));
        assert_eq!(first, wakes.water, "no second impulse between simulation ticks");
        assert_eq!(wakes.card.len(), SIDE * (SIDE + 1));
        assert!(first.up.iter().sum::<f32>().abs() < 1e-6);
        assert!(first.up.iter().all(|h| h.abs() <= gem_core::tuning::swell::MOST_V * DT + 1e-6));
        assert!(wakes.card[SIDE..].iter().any(|c| c[3] != 0 && c[..2] != [128, 128]));
        assert_eq!(before, w.save_pack());
        w.player.x += SEEN + 20.;
        tick += 1;
        assert!(!wakes.follow(&w, &[e], tick) && wakes.left == 0);
        let shader = include_str!("shaders/level.wgsl");
        assert!(shader.contains(&format!("const WAKE: vec2i = vec2i({LEFT}, {CLOUDS});")));
    }
}
