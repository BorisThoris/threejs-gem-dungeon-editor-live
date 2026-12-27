//! What a piece keeps off whoever is behind it: a ball, a blast, a look. Only the pieces near the line are asked, and only when
//! somebody shoots, bursts or looks.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::Floor;
use crate::state::World;
use crate::tuning::{EYE_H, rubble::*};
use gem_matter::{Figure, GRAIN, V};
use super::{ShardHit, part};

impl World {
    fn over(f: &Floor, x: f32, y: f32, h: f32) -> V { V(x, y, f.ground_at(x, y) + h) }
    /// How far along from `a` to `b`, 0 to 1, the first piece at least so heavy is, and which. Heights are the world's.
    pub(crate) fn piece_between(&self, a: V, b: V, heavy: f32) -> Option<ShardHit> {
        let way = b - a;
        let len2 = way.dot(way).larger(1e-6);
        self.lost.iter().enumerate().filter_map(|(k, l)| {
            let s = l.shard.as_ref().filter(|s| s.mass >= heavy)?;
            let ground = self.floor.ground_at(l.at.0, l.at.1);
            let mid = V(l.at.0, l.at.1, l.at.2 + ground);
            let off = mid - a - way * ((mid - a).dot(way) / len2).clamp(0., 1.);
            let roof = l.figure == Figure::RoofTile;
            let reach = s.reach + if roof { GRAIN } else { 0. };
            if off.dot(off) > reach * reach { return None; }
            if roof {
                return l.roof_ray(a - V(0., 0., ground), way, 1.)
                    .map(|(along, grain)| ShardHit { piece: k, along, grain: Some(grain) });
            }
            let (from, dir) = (s.turn.back(a - mid), s.turn.back(way));
            s.cuts.of.iter().filter(|c| c.0.0 <= c.1.0).filter_map(|c| {
                let (mut near, mut far) = (0f32, 1f32);
                for i in 0..3 {
                    let (o, d, lo, hi) = (part(from, i), part(dir, i), part(c.0, i), part(c.1, i));
                    if d.abs() < 1e-6 { if o < lo || o > hi { return None; } continue; }
                    let (p, q) = ((lo - o) / d, (hi - o) / d);
                    (near, far) = (near.larger(p.smaller(q)), far.smaller(p.larger(q)));
                }
                (near < far).then_some(near)
            }).min_by(Same::against).map(|along| ShardHit { piece: k, along, grain: None })
        }).min_by(|a, b| a.along.against(&b.along).then(self.lost[a.piece].id.cmp(&self.lost[b.piece].id)))
    }
    /// How much of somebody so tall can be seen from a point past what lies about, 0 to 1: up and down, and across the shoulders.
    pub(crate) fn shows(&self, from: V, x: f32, y: f32, tall: f32, heavy: f32) -> f32 {
        if self.lost.iter().all(|l| l.shard.is_none()) { return 1.; }
        const UP: usize = 5;
        const ACROSS: usize = 3;
        let (dx, dy) = (x - from.0, y - from.1);
        let d = dx.hypotenuse(dy).larger(0.01);
        let seen = (0..UP * ACROSS).filter(|k| {
            let side = ((k % ACROSS) as f32 - 1.) * SHOULDER / d;
            self.piece_between(from, Self::over(&self.floor, x - dy * side, y + dx * side, tall * ((k / ACROSS) as f32 + 0.5) / UP as f32), heavy).is_none()
        });
        seen.count() as f32 / (UP * ACROSS) as f32
    }
    /// Whether what shows of the player from those eyes over the rubble is enough to be noticed by, that far off.
    pub(crate) fn seen_over(&self, eyes: V) -> bool {
        let p = &self.player;
        let k = self.shows(eyes, p.x, p.y, EYE_H + 0.1, 0.);
        k >= 1. || k > 0. && (eyes.0 - p.x).hypotenuse(eyes.1 - p.y) < SEEN_WHOLE * k
    }
    /// Whether what lies about takes a blast for somebody.
    pub fn sheltered(&self, x: f32, y: f32, to: (f32, f32), tall: f32) -> bool { self.shows(Self::over(&self.floor, x, y, 0.3), to.0, to.1, tall, STANDS_BLAST) < SHELTERS }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::ThingKind;
    use crate::data::Weapon;
    use crate::state::{Ev, Input, Mode};
    use gem_matter::{Figure, Stuff};

    /// A pillar on its own foot that nothing holds, or the lowest of one, between two places in an empty room.
    fn with(high: f32) -> World {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.block_falls(Figure::Pillar, V(7.5, 7.5, 0.), 0., Stuff::Stone, |p| p.2 < high, V::default(), V::default()).expect("a piece");
        w
    }

    #[test]
    fn what_stands_between_hides_and_what_is_low_hides_the_legs() {
        let eyes = |w: &World, x: f32| World::over(&w.floor, x, 7.5, 1.2);
        let (whole, low) = (with(9.), with(0.6));
        let of = |w: &World, x: f32| w.shows(eyes(w, 5.5), x, 7.5, 1.4, 0.);
        assert_eq!(of(&whole, 8.2), 0., "right behind a pillar");
        assert_eq!(of(&whole, 6.6), 1., "in front of it");
        assert!((0.2..0.9).contains(&of(&low, 8.2)), "behind a stump: {}", of(&low, 8.2));
        assert_eq!(whole.shows(eyes(&whole, 5.5), 7.5, 9.5, 1.4, 0.), 1., "beside it");
        assert!(whole.sheltered(5.5, 7.5, (8.2, 7.5), 1.4) && !whole.sheltered(5.5, 7.5, (6.6, 7.5), 1.4));
        assert_eq!(whole.shows(eyes(&whole, 5.5), 8.2, 7.5, 1.4, f32::MAX), 1., "too light to count");
    }

    fn put(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
    /// The same, lying still, or the bare room.
    fn still(piece: bool) -> World { let mut w = with(9.); if piece { w.lost[0].rests = true; } else { w.lost.clear(); } w }

    #[test]
    fn a_ball_meets_the_piece_before_whoever_is_behind_it() {
        for piece in [true, false] {
            let mut w = still(piece);
            w.lab_guard(8.6, 7.5, false);
            (w.player.weapon, w.player.charges) = (Weapon::Pistol, 5);
            let (hp, had) = (w.mobs[0].hp, w.lost.first().map_or(0, |l| l.body.left));
            for k in 0..30 {
                put(&mut w, 5.5, 7.5);
                let m = &mut w.mobs[0];
                (m.x, m.y, m.mode, m.timer) = (8.6, 7.5, Mode::Stagger, 9.);
                w.step(&Input { aim: Some(0.), attack: k == 0, ..Default::default() });
            }
            assert_eq!(w.mobs[0].hp < hp, !piece, "{} of {hp} left, a piece between: {piece}", w.mobs[0].hp);
            if piece { assert!(w.lost.iter().filter(|l| l.shard.is_some()).map(|l| l.body.left).max().unwrap() < had, "the piece is marked"); }
        }
    }

    #[test]
    fn nobody_notices_who_stands_behind_a_piece() {
        for piece in [true, false] {
            let mut w = still(piece);
            w.lab_guard(10.5, 7.5, false);
            put(&mut w, 6.8, 7.5);
            assert_eq!(w.sees_player(&w.mobs[0], true), !piece);
            assert!(w.sees_player(&w.mobs[0], false), "a blow gets round it");
        }
    }

    #[test]
    fn a_dart_sticks_in_the_piece_that_lies_in_its_row() {
        for piece in [true, false] {
            let mut w = still(false);
            for x in if piece { &[6.5, 8.5][..] } else { &[] } { w.block_falls(Figure::Pillar, V(*x, 7.5, 0.), 0., Stuff::Stone, |_| true, V::default(), V::default()).expect("a piece"); }
            for l in &mut w.lost { l.rests = true; }
            let i = w.floor.add_thing(ThingKind::Dart, 7.5, 7.5, 0).id;
            assert!(w.machine_for(i));
            let (lives, mut flew) = (w.player.lives, false);
            // Nobody can be hurt who has only just come in.
            w.player.safe_until = 0.;
            for _ in 0..120 { put(&mut w, 7.5, 7.5); w.step(&Input::default()); flew |= w.events.iter().any(|e| e.kind == Ev::Dart); }
            assert!(flew, "the plate {i} did nothing");
            assert_eq!(w.player.lives < lives, !piece, "a piece on either side: {piece}");
        }
    }
}
