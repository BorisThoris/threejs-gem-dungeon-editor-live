//! The way light goes, and what is left of it: from tile to tile, till something solid is in the way. In each tile it loses a
//! share to what hangs in the air there, by that stuff's own row. There is one such walk for everybody who asks about light
//! in the rules; `passes` in `common.wgsl` is the same one for the eye. Furniture and bodies are not in the way here: who
//! cares about those asks `nav::clear` as well.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::land::{SEA, SKY};
use crate::map::*;
use crate::smoke::airs;
use crate::state::World;
use crate::tuning::gas::{VEIL, VEIL_NEAR};
use gem_matter::V;

/// What stopped it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Meets { /// It got as far as was asked, or left the map.
    Nothing, Ground, Wall, Roof }
#[derive(Clone, Copy, Debug)]
pub struct Lightway { pub end: V, pub meets: Meets, /// The share of its red, green and blue that gets there.
    pub left: [f32; 3] }

/// What a tile full of something takes on one tile's length, as a power of e, if its row says that it hides all there is.
pub const TAKES: f32 = 0.9375;
/// What the thickest mist takes, low over the ground by the sea; how fast that goes with the height over the ground, and with how high
/// the ground is; and up to where it is as thick as it gets. `mist_at` in `common.wgsl` is the same.
pub const MIST: f32 = 0.085;
pub const MIST_THINS: (f32, f32) = (0.7, 0.14);
pub const MIST_DEEP: f32 = 0.2;

fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }

impl World {
    /// What the air of a tile takes from light on one tile's length, `z` high in the world: a power of e for each colour.
    pub fn air_takes(&self, i: usize, z: f32) -> [f32; 3] {
        [self.smoke_takes(i, z) + self.gas_takes(i, z) + self.mist_takes(i, z); 3]
    }
    fn smoke_takes(&self, i: usize, z: f32) -> f32 {
        let thick = if self.smoke.any { self.smoke.of_kind(0, i) } else { 0. };
        if thick <= 0. { return 0.; }
        // It hangs under the ceiling and comes lower the more of it there is.
        let much = thick.sqrt();
        TAKES * airs(0).hides * thick * (1. - smooth(0.25 + 0.9 * much, 0.7 + 1.9 * much, self.floor.ceil[i] - z))
    }
    fn misty(&self) -> bool { self.sky.on && self.sky.mist > 0. }
    fn mist_takes(&self, i: usize, z: f32) -> f32 {
        if !self.misty() { return 0.; }
        let on = self.floor.ground[i];
        MIST * self.sky.mist * (-MIST_THINS.0 * (z - on - MIST_DEEP).larger(0.) - MIST_THINS.1 * (on - SEA).larger(0.)).exponential()
    }
    /// Whether the air hides the player's face from somebody's eyes. It is what the player has before them on the same way, parted
    /// about them as in the picture (`parted` in `common.wgsl`), but that the picture always leaves a trace of who stands there
    /// (`most_hid`). To be asked last: it goes all the way there.
    pub fn air_hides(&self, face: (f32, f32, f32), eyes: (f32, f32, f32)) -> bool {
        if !self.smoke.any && !self.misty() && self.smoke.billows.is_empty() { return false; }
        let (a, b) = (V(face.0, face.1, face.2), V(eyes.0, eyes.1, eyes.2));
        let far = (b.0 - a.0).hypotenuse(b.1 - a.1);
        if far <= VEIL_NEAR { return false; }
        let n = (far * 2.).ceil();
        let (each, most) = (far / n, -(1. - VEIL).logarithm());
        let mut took = self.billows_hide(a, b);
        if took >= most { return true; }
        for k in 0..n as i32 {
            let u = (k as f32 + 0.5) / n;
            let p = a.lerp(b, u);
            took += self.air_takes(self.floor.idx(p.0, p.1), p.2)[1] * smooth(0.8, 5., far * u) * each;
            if took >= most { return true; }
        }
        false
    }

    /// From a point, as high as the land is high, along a way one long, no further than `far`.
    pub fn light_goes(&self, from: V, way: V, far: f32) -> Lightway {
        let f = &self.floor;
        let land = f.is_land();
        let (mut x, mut y) = (from.0.floor() as i32, from.1.floor() as i32);
        let step = |d: f32| if d > 0. { 1 } else { -1 };
        let each = |d: f32| if d.abs() > 1e-6 { 1. / d.abs() } else { f32::INFINITY };
        let first = |p: f32, d: f32| if d.abs() <= 1e-6 { f32::INFINITY } else { (if d > 0. { p.floor() + 1. - p } else { p - p.floor() }) / d.abs() };
        let (mut nx, mut ny, ix, iy) = (first(from.0, way.0), first(from.1, way.1), each(way.0), each(way.1));
        let mut took = [0f32; 3];
        let end = |t: f32, meets, took: [f32; 3]| Lightway { end: from + way * t, meets, left: took.map(|v| (-v).exponential()) };
        let mut t = 0.;
        loop {
            if x < 0 || y < 0 || x >= f.w || y >= f.h { return end(t, Meets::Nothing, took); }
            let i = (y * f.w + x) as usize;
            let out = nx.smaller(ny).smaller(far);
            let z = from.2 + way.2 * t;
            if f.flags[i] & OPAQUE != 0 {
                // A wall of the land has a top; one below goes up to the roof.
                if !land || z < f.ceil[i] { return end(t, Meets::Wall, took); }
                let down = if way.2 < 0. { t + (f.ceil[i] - z) / way.2 } else { f32::INFINITY };
                if down < out { return end(down, Meets::Wall, took); }
            } else {
                // The side of a step in the ground is a wall to whoever comes at it from below.
                if t > 0. && z < f.ground[i] - 1e-3 { return end(t, Meets::Wall, took); }
                let down = if way.2 < 0. { t + (f.ground[i] - z).smaller(0.) / way.2 } else { f32::INFINITY };
                let roofed = f.ceil[i] < SKY;
                if roofed && t > 0. && z > f.ceil[i] + 1e-3 { return end(t, Meets::Roof, took); }
                let up = if roofed && way.2 > 0. { t + (f.ceil[i] - z).larger(0.) / way.2 } else { f32::INFINITY };
                let stop = out.smaller(down).smaller(up);
                let takes = self.air_takes(i, z + way.2 * (stop - t) * 0.5);
                for (a, b) in took.iter_mut().zip(takes) { *a += b * (stop - t); }
                if down < out && down <= up { return end(down, Meets::Ground, took); }
                if up < out { return end(up, Meets::Roof, took); }
            }
            if out >= far { return end(far, Meets::Nothing, took); }
            t = out;
            if nx < ny { nx += ix; x += step(way.0); } else { ny += iy; y += step(way.1); }
        }
    }

    /// The same between two points: what share of each colour gets there, and nothing if something solid is between them.
    pub fn light_between(&self, a: V, b: V) -> [f32; 3] {
        let far = (b - a).len();
        if far < 1e-4 { return [1.; 3]; }
        let l = self.light_goes(a, (b - a) * (1. / far), far);
        if l.meets == Meets::Nothing && (l.end - b).len() < 1e-2 { l.left } else { [0.; 3] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two open tiles of the lab with nothing but air between them, and their height.
    fn row(w: &World) -> (V, V) {
        let f = &w.floor;
        for y in 1..f.h - 1 { for x in 1..f.w - 6 {
            let all = (0..6).map(|k| (y * f.w + x + k) as usize);
            if all.clone().all(|i| f.flags[i] & (OPAQUE | ROUND) == 0 && f.tiles[i].open() && f.ground[i] == f.ground[(y * f.w + x) as usize] && f.ceil[i] > f.ground[i] + 1.8 && f.ceil[i] == f.ceil[(y * f.w + x) as usize]) {
                let z = f.ground[(y * f.w + x) as usize] + 1.5;
                return (V(x as f32 + 0.5, y as f32 + 0.5, z), V(x as f32 + 5.5, y as f32 + 0.5, z));
            }
        } }
        panic!("the lab has no such row")
    }

    #[test]
    fn clean_air_takes_nothing_and_smoke_takes_its_share() {
        let mut w = World::lab(5);
        let (a, b) = row(&w);
        assert_eq!(w.light_between(a, b), [1.; 3]);
        // It hangs under the roof: a little of it is over the head of a light that goes low, and in the way of one that goes high.
        let up = V(0., 0., w.floor.ceil[w.floor.idx(a.0, a.1)] - 0.2 - a.2);
        w.smoke.thick.fill(0.02);
        w.smoke.any = true;
        assert_eq!(w.light_between(a - V(0., 0., 1.), b - V(0., 0., 1.)), [1.; 3]);
        let (a, b) = (a + up, b + up);
        let mut last = 1.;
        for thick in [0.1, 0.4, 1.] {
            w.smoke.thick.fill(thick);
            w.smoke.any = true;
            let left = w.light_between(a, b)[0];
            assert!(left < last && left > 0., "{thick}: {left} after {last}");
            last = left;
        }
        assert!(last < 0.1, "five tiles of the thickest smoke let {last} through");
        // The same both ways, and nothing more on half the way.
        assert!((w.light_between(a, b)[0] - w.light_between(b, a)[0]).abs() < 1e-3);
        assert!(w.light_between(a, a.lerp(b, 0.5))[0] > last);
    }
    /// The picture parts thick air about the player and never hides who stands within three tiles (`most_hid` in common.wgsl). So
    /// nobody that near may lose sight of them for it.
    #[test]
    fn no_smoke_hides_the_player_from_a_guard_who_stands_by_them() {
        let mut w = World::lab(5);
        let (a, _) = row(&w);
        (w.player.x, w.player.y) = (a.0, a.1);
        w.mobs.clear();
        for thick in [0., 1.] {
            w.smoke.thick.fill(thick);
            w.smoke.any = thick > 0.;
            for d in [1., 2., 3.] {
                let m = w.spawn(MobKind::Bonehand, a.0 + d, a.1).clone();
                assert!(w.sees_player(&m, false), "{d} tiles off in smoke of {thick}");
                w.mobs.clear();
            }
        }
    }
    /// How far off a guard still sees the player, up to five tiles, with `hung` in the air everywhere. The same with their places changed.
    fn seen_from(w: &mut World, hung: impl Fn(&mut World)) -> Vec<bool> {
        let (a, b) = row(w);
        (1..=5).map(|d| {
            let from = |w: &mut World, me: V, x: f32| {
                w.mobs.clear();
                (w.player.x, w.player.y, w.player.z) = (me.0, me.1, w.floor.ground_at(me.0, me.1));
                let m = w.spawn(MobKind::Bonehand, x, me.1).clone();
                hung(w);
                w.sees_player(&m, false)
            };
            let (one, other) = (from(w, a, a.0 + d as f32), from(w, b, b.0 - d as f32));
            assert_eq!(one, other, "{d} tiles off, from one side and from the other");
            one
        }).collect()
    }
    #[test]
    fn whatever_hangs_thick_between_them_hides_the_player_from_a_guard_and_never_within_three_tiles() {
        let mut w = World::lab(5);
        assert_eq!(seen_from(&mut w, |_| ()), [true; 5]);
        let n = w.floor.tiles.len();
        for (k, name) in crate::smoke::HANGS.iter().enumerate() {
            let seen = |w: &mut World, much: f32| seen_from(w, |w| {
                w.smoke.thick.fill(0.);
                w.smoke.thick[k * n..(k + 1) * n].fill(much);
                (w.smoke.any, w.smoke.others) = (true, k > 0);
            });
            let (thick, thin) = (seen(&mut w, 1.), seen(&mut w, 0.1));
            assert!(thick[..3].iter().all(|s| *s) && thin.iter().all(|s| *s), "{name:?}: {thick:?}, a little of it {thin:?}");
            // How far off that is, over more floor than the lab has free of things.
            let on = w.floor.ground_at(9.5, 6.5);
            let mut hides = |much: f32| {
                w.smoke.thick.fill(0.);
                w.smoke.thick[k * n..(k + 1) * n].fill(much);
                (6..30).map(|d| d as f32 * 0.5).find(|d| w.air_hides((2.5, 6.5, on + 1.15), (2.5 + d, 6.5, on + 1.2)))
            };
            let (full, half) = (hides(1.), hides(0.5));
            println!("{name:?} hides from {full:?} tiles on, and half as thick from {half:?}");
            assert!(full.is_some_and(|d| d > 3. && d <= 7.) && half.is_none_or(|d| Some(d) >= full), "{name:?}: {full:?} {half:?}");
        }
    }
    /// Mist lies low and is thin: at the height of a face the most the weather has takes a thirtieth on a tile, so nobody is lost in it
    /// as near as creatures look. It counts all the same, and would hide if there were ever so much more of it.
    #[test]
    fn mist_counts_and_is_too_thin_to_hide_in() {
        let of = |mist: f32| World::lab_glade(3, crate::sky::Weather { hour: 12., warm: 14., mist, ..Default::default() });
        let (clear, mut w) = (of(0.), of(1.));
        let (x, y) = (w.player.x, w.player.y);
        let (i, on) = (w.floor.idx(x, y), w.floor.ground_at(x, y));
        assert!(clear.air_takes(i, on + 1.) == [0.; 3] && w.air_takes(i, on + 0.1)[0] > w.air_takes(i, on + 1.25)[0] && w.air_takes(i, on + 1.25)[0] > 0.);
        let hides = |w: &World, d: f32| w.air_hides((x, y, on + 1.25), (x, y - d, on + 1.25));
        assert!(!hides(&w, 12.));
        w.sky.mist = 12.;
        assert!(hides(&w, 12.) && !hides(&w, 3.));
    }
    #[test]
    fn it_ends_at_what_is_solid() {
        let w = World::lab(5);
        let (a, _) = row(&w);
        let g = w.floor.ground[w.floor.idx(a.0, a.1)];
        let down = w.light_goes(a, V(0., 0., -1.), 9.);
        assert!(down.meets == Meets::Ground && (down.end.2 - g).abs() < 1e-3, "{down:?}");
        assert_eq!(w.light_goes(a, V(0., 0., 1.), 9.).meets, Meets::Roof);
        let side = w.light_goes(a, V(-1., 0., 0.), 200.);
        assert_eq!(side.meets, Meets::Wall, "{side:?}");
        assert_eq!(w.light_between(a, V(side.end.0 - 0.5, side.end.1, side.end.2)), [0.; 3]);
        assert!((w.light_goes(a, V(1., 0., 0.), 2.).end - V(a.0 + 2., a.1, a.2)).len() < 1e-3);
    }
}
