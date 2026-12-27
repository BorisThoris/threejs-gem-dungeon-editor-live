//! Falling stars. On every clear night there are some, and wherever they come from they go out at one place, where there is no
//! star to be seen. On some nights one comes down, by the seed and the number of the night: hot stone and iron, that burns the
//! ground black and does with water what anything hot does. Nothing here says what it is worth, or that it is brittle.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::map::Tile;
use crate::nights::Night;
use crate::sky::Sky;
use crate::state::*;
use crate::tuning::{DT, stars::*};
use gem_matter::bank::ALIGHT;
use gem_matter::{Figure, V, yaw};
use std::f32::consts::TAU;

/// A light on its way: directions in the world's axes, z up. `t` runs from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falling { pub from: (f32, f32, f32), pub to: (f32, f32, f32), pub t: f32, pub bright: f32, /// It is coming down.
    pub real: bool }
crate::pack::pack!(Falling { from, to, t, bright, real });

#[derive(Clone, Default, Debug)]
pub struct Stars {
    /// Those to be seen now, and how long each is seen for.
    lights: Vec<Falling>, lasts: Vec<f32>,
    /// How far the night was a step ago: see `gone`.
    was: f32,
    /// The one that is coming down: where to, and for how long it has.
    comes: Option<(f32, f32, f32)>,
    /// And what it is, hot all through, for as long as it comes.
    body: Option<Box<Body>>,
    /// The last night whose star has been seen to: whoever breaks it or carries it off does not find it there again.
    pub had: u32,
    /// The piece it is, and of which night.
    pub lies: Option<(u32, u32)>,
}
// Until it is down it is as it was made: `again`.
crate::pack::pack!(Stars { lights, lasts, was, comes, had, lies } anew { body: None });
impl Stars {
    pub(crate) fn sane(&self, on: impl Fn(f32, f32) -> bool) -> bool { self.lights.len() == self.lasts.len() && self.lights.len() <= AT_ONCE && self.lasts.iter().all(|s| *s > 0.) && self.comes.is_none_or(|c| on(c.0, c.1) && (0. ..=COMES).contains(&c.2)) }
    pub(crate) fn again(&mut self) { self.body = self.comes.map(|_| Box::new(fresh())); }
}

fn dice(seed: u32, night: u32, k: u32) -> f32 { gem_matter::hash(seed ^ night.wrapping_mul(0x9e37_79b1) ^ k.wrapping_mul(0x85eb_ca6b)) }
/// All of it that takes warmth is as hot as it can be without burning.
fn glows(b: &mut Body) { for i in 0..b.skin.len() { if b.skin[i].held && b.skin[i].stuff.row().warmth.takes > 0. { let frail = b.skin[i].frail; b.warms(i, ALIGHT, frail); } } }
/// One that comes down, on its way.
fn fresh() -> Body { let mut b = Body::whole(Figure::Fallen); glows(&mut b); b }
/// How much of the time from noon to noon is over.
fn gone(hour: f32) -> f32 { (hour - 12.).rem_euclid(24.) / 24. }
/// When in a night something falls: between nine in the evening and four.
fn when(seed: u32, night: u32, k: u32) -> f32 { 0.375 + 0.29 * dice(seed, night, k * 7 + 1) }
/// Whether one comes down that night.
pub fn comes_down(seed: u32, night: u32) -> bool { night > 1 && dice(seed, night, 9001) * ONE_IN < 1. }
fn lights(sky: &Sky, night: u32) -> u32 { if sky.night_is() == Night::Falling { SHOWER } else { FEW + (dice(sky.seed, night, 9002) * MORE as f32) as u32 } }
fn norm(v: V) -> (f32, f32, f32) { let v = v.norm(); (v.0, v.1, v.2) }

impl World {
    /// The lights that fall just now, never more than `AT_ONCE`.
    pub fn falling(&self) -> &[Falling] { &self.stars.lights }
    /// A place in the sky with no star in it: which way, and how wide it is as an angle.
    pub fn empty_sky(&self) -> [f32; 4] { let e = norm(V(EMPTY.0, EMPTY.1, EMPTY.2)); [e.0, e.1, e.2, EMPTY.3] }

    /// Somebody has come up: a star that fell while they were below lies there, and is cold.
    pub(crate) fn stars_lay(&mut self) {
        (self.stars.lights, self.stars.lasts, self.stars.comes, self.stars.body, self.stars.lies) = (vec![], vec![], None, None, None);
        self.stars.was = gone(self.sky.hour);
        if !self.sky.on { return; }
        let n = self.sky.night_no();
        let down = |n: u32| comes_down(self.sky.seed, n);
        let last = if down(n) && gone(self.sky.hour) > when(self.sky.seed, n, 0) { Some(n) } else { (n.saturating_sub(3)..n).rev().find(|n| down(*n)) };
        if let Some(n) = last.filter(|n| *n > self.stars.had) && let Some((x, y)) = self.star_spot(n) { self.star_lands(x, y, n, false); }
    }

    pub(crate) fn stars_step(&mut self) {
        if !self.sky.on { return; }
        for (l, s) in self.stars.lights.iter_mut().zip(&self.stars.lasts) { l.t += DT / s; }
        if self.stars.lights.iter().any(|l| l.t >= 1.) {
            let mut keep = self.stars.lights.iter().map(|l| l.t < 1.).collect::<Vec<_>>().into_iter();
            self.stars.lasts.retain(|_| keep.next().unwrap_or(false));
            self.stars.lights.retain(|l| l.t < 1.);
        }
        let (was, now) = (self.stars.was, gone(self.sky.hour));
        self.stars.was = now;
        // Noon, or somebody has set the hour.
        if now > was && now - was < 0.01 {
            let (seed, n) = (self.sky.seed, self.sky.night_no());
            let due = |k: u32| { let t = when(seed, n, k); t > was && t <= now };
            for k in 1..=lights(&self.sky, n) { if due(k) { self.star_shoots(n, k); } }
            if self.stars.comes.is_none() && due(0) && comes_down(seed, n) && self.stars.had < n
                && let Some((x, y)) = self.star_spot(n) { self.star_comes(x, y); }
        }
        self.star_falls();
        // Whoever has had a piece off it has had it.
        if let Some((id, n)) = self.stars.lies && self.lost.iter().find(|l| l.id == id).is_none_or(|l| l.body.left < l.body.skin.len() as u32 * 9 / 10) { (self.stars.had, self.stars.lies) = (n, None); }
    }
    /// One that is only a light: one of those up there, on its way to where they all go. Where it was there is none any more.
    fn star_shoots(&mut self, night: u32, k: u32) {
        if self.stars.lights.len() >= AT_ONCE { return; }
        let own = self.sky.seed;
        let d = |i: u32| dice(own, night, k * 7 + 1 + i);
        let e = self.empty_sky();
        let to = V(e[0], e[1], e[2]);
        let left = self.star_leaves(|i| dice(own ^ 0x57a3, night, k * 64 + i));
        // So far off it, to any side, and never from under the edge of the world.
        let aside = to.cross(V(0., 0., 1.)).norm();
        let up = aside.cross(to);
        let (a, far) = (d(1) * TAU, 0.35 + d(2) * 0.6);
        let from = to * far.cosine() + (aside * a.cosine() + up * a.sine()) * far.sine();
        let from = left.unwrap_or(V(from.0, from.1, from.2.larger(0.12)));
        self.stars.lights.push(Falling { from: norm(from), to: norm(to), t: 0., bright: 0.35 + 0.65 * d(3) * d(3), real: false });
        self.stars.lasts.push(SEEN.0 + SEEN.1 * d(4));
    }
    pub(crate) fn watch_nights(&self) -> impl Iterator<Item = u32> + '_ {
        let night = self.sky.night_no();
        (night..=night.saturating_add(WATCH_NIGHTS)).filter(move |&n| {
            n > self.stars.had && comes_down(self.sky.seed, n)
                && (n != night || gone(self.sky.hour) < when(self.sky.seed, n, 0))
        })
    }

    /// The chart waits for the same fall the sky would have brought on that night.
    pub(crate) fn watch_star(&mut self, night: u32, at: (f32, f32)) -> bool {
        if self.stars.comes.is_some() || !self.watch_nights().any(|n| n == night) { return false; }
        let hour = (12. + 24. * when(self.sky.seed, night, 0)) % 24.;
        let before = self.sky.ahead;
        self.sky.wait_till(hour);
        let on = self.sky.night_no();
        if on > night {
            self.sky.ahead = before;
            return false;
        }
        self.sky.ahead += f64::from(night - on) * crate::tuning::sky::DAY;
        self.sky.read();
        self.stars.was = gone(self.sky.hour);
        self.star_comes(at.0, at.1);
        true
    }

    /// Where the star of a night comes down: in the open, on ground nobody has built on, by itself.
    pub(crate) fn star_spot(&self, night: u32) -> Option<(f32, f32)> {
        let f = &self.floor;
        (0..60).map(|k| { let d = |i: u32| dice(self.sky.seed, night, 5000 + k * 2 + i); (3.5 + d(0) * (f.w as f32 - 7.), 3.5 + d(1) * (f.h as f32 - 7.)) }).find(|&(x, y)| {
            let (i, g) = (f.idx(x, y), f.ground_at(x, y));
            self.sky.over(i) && f.tiles[i] == Tile::Floor && !matches!(f.soil_at(x, y), crate::land::Soil::Built | crate::land::Soil::Path)
                && (-1..=1).all(|a| (-1..=1).all(|b| { let (x, y) = (x + a as f32, y + b as f32); f.tile(x, y).open() && (f.ground_at(x, y) - g).abs() < 0.4 }))
                && f.things.iter().all(|t| t.gone || (t.x - x).hypotenuse(t.y - y) > ROOM)
                && (self.player.x - x).hypotenuse(self.player.y - y) > OFF
        })
    }
    /// It is on its way: a light like the others at first, only that it does not go out.
    pub(crate) fn star_comes(&mut self, x: f32, y: f32) {
        (self.stars.comes, self.stars.body) = (Some((x, y, 0.)), Some(Box::new(fresh())));
        let (to, e) = (V(x - self.player.x, y - self.player.y, 0.), self.empty_sky());
        if self.stars.lights.len() >= AT_ONCE { self.stars.lights.remove(0); self.stars.lasts.remove(0); }
        self.stars.lights.push(Falling { from: (e[0], e[1], e[2]), to: norm(to), t: 0., bright: 1., real: true });
        self.stars.lasts.push(COMES);
    }
    pub fn star_body(&self) -> Option<&Body> { self.stars.body.as_deref() }
    /// Where it is now, over the ground it will come down on; and how far that is over.
    pub fn star_at(&self) -> Option<(f32, f32, f32, f32)> {
        let (x, y, t) = self.stars.comes?;
        let k = 1. - t / COMES;
        // Out of the empty place, as the lights go into it.
        let e = self.empty_sky();
        let l = e[0].hypotenuse(e[1]).larger(0.1);
        Some((x + e[0] / l * FROM.0 * k, y + e[1] / l * FROM.0 * k, FROM.1 * k + 0.17, t / COMES))
    }
    fn star_falls(&mut self) {
        let Some(c) = &mut self.stars.comes else { return };
        c.2 += DT;
        let (x, y, t) = *c;
        if t < COMES { return; }
        (self.stars.comes, self.stars.body) = (None, None);
        let n = self.sky.night_no();
        self.star_lands(x, y, n, true);
        self.noise(x, y, HEARD, false);
        self.events.push(Event { kind: Ev::Boom, x, y, n: 1., ..Default::default() });
    }
    /// A descent takes longer than the fall. Keep its known landing instead of finding a new spot on return.
    pub(crate) fn star_cools_when_left(&mut self) {
        let Some((x, y, _)) = self.stars.comes.take() else { return; };
        self.stars.body = None;
        self.star_lands(x, y, self.sky.night_no(), false);
    }

    /// It lies there, and the ground round it is burnt.
    fn star_lands(&mut self, x: f32, y: f32, night: u32, hot: bool) {
        let id = self.lay_piece(Figure::Fallen, V(x, y, -0.05), yaw(dice(self.sky.seed, night, 9003) * TAU));
        self.stars.lies = Some((id, night));
        self.chars(x, y, BURNS, 255.);
        let Some(l) = self.lost.iter_mut().find(|l| l.id == id) else { return };
        l.rests = true;
        if let Some(s) = &mut l.shard { s.rooted = true; }
        if hot { glows(&mut l.body); }
    }
}
