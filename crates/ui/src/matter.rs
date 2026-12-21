//! The readout is made of the same stuff as everything else, and can come loose: the vessel of ether and its grains,
//! hearts that break and are built, an edge that frays towards whatever is pulling at it.
//!
//! Nothing here decides anything. It shows what the simulation already did, and with `Settings::calm` it holds still.

use crate::draw::*;
use crate::icons::Icon;
use crate::sheet::Sheet;
use crate::{Quad, Tex};
use gem_core::tuning::ether::ETHER_MAX;
use gem_core::{Ev, Event};
use std::f32::consts::{PI, TAU};

/// The ether's own colour, used for nothing else but gems.
pub const ETHER: Color = [120, 240, 220, 255];
const DEEP: Color = [74, 182, 174, 255];
const BRIGHT: Color = [188, 255, 242, 255];
/// The strip's edge, light and dark.
pub const STEEL: [Color; 2] = [[122, 111, 126, 255], [74, 66, 80, 255]];
/// How long pieces from the world take to reach the vessel.
const FLIGHT: f32 = 0.5;
/// And each pixel of them, to the vessel's mouth or the gem counter.
const CROSSING: f32 = 0.45;
/// Colours remembered, on their way and just landed. More than this in the air at once are taken as read.
const HUES: usize = 256;
/// How long a landed colour lingers once all is poured, and the least time between two blinks of the gem counter.
const FRESH: f32 = 0.8;
const BLINK: f32 = 0.36;
const STEP: f32 = 1. / 60.;
/// How long a hundred ether takes to become a heart.
const BUILD: f32 = 1.15;

/// A whole number from a place, the same every time.
pub fn hash(x: i32, y: i32) -> u32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    n ^ (n >> 15)
}
fn part(x: i32, y: i32) -> f32 { (hash(x, y) & 0xFFFF) as f32 / 65536. }
fn mix(a: Color, b: Color, k: f32) -> Color { std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k.clamp(0., 1.)) as u8) }

fn rgb(cells: u64) -> Color { [(cells >> 16) as u8, (cells >> 8) as u8, cells as u8, 255] }

/// One grain in the jar, or none: `shade` 0 is empty; 1, 2 and 3 are its own teal. It comes in as the colour it was in the
/// world, and `was` runs down from 255 as it lies there and forgets.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Cell { shade: u8, was: u8, hue: [u8; 3] }
impl Cell {
    fn color(self) -> Color {
        let teal = [ETHER, DEEP, BRIGHT][self.shade.max(1) as usize - 1];
        // In steps, so that neighbours still match; never wholly its old self, or black cloth would be a hole in the heap.
        if self.was == 0 { teal } else { let [r, g, b] = self.hue; mix(teal, [r, g, b, 255], (self.was / 32 + 1) as f32 / 8. * 0.88) }
    }
}
/// Grains in a jar. A grain keeps its colours as it moves.
#[derive(Default)]
pub struct Vessel { w: usize, h: usize, grid: Vec<Cell>, /// What has lately landed at the mouth, and how long ago.
    fresh: Vec<(f32, Color)>, next: usize, count: usize, tick: u32, steps: u32, late: f32, tilt: f32, swing: f32 }
impl Vessel {
    fn room(&self) -> f32 { (self.w * self.h) as f32 * 0.9 }
    fn wants(&self, ether: f32) -> usize { if ether <= 0. { 0 } else { ((ether / ETHER_MAX).min(1.) * self.room()).round().max(1.) as usize } }
    fn grain(i: usize) -> Cell { Cell { shade: match hash(i as i32, 77) % 10 { 0 => 3, 1..=3 => 2, _ => 1 }, ..Default::default() } }
    /// A colour has reached the mouth. Many more pixels arrive than there is room to show, so they stand for each other.
    fn land(&mut self, c: Color) { if self.fresh.len() < HUES { self.fresh.push((0., c)); } else { self.fresh[self.next % HUES] = (0., c); self.next += 1; } }
    fn dice(&mut self) -> f32 { self.tick = self.tick.wrapping_add(1); part(self.tick as i32, 5) }
    /// Lies still at once, level from the bottom.
    fn fill(&mut self, w: usize, h: usize, ether: f32) {
        (self.w, self.h) = (w, h);
        self.grid.clear();
        self.grid.resize(w * h, Cell::default());
        self.fresh.clear();
        self.count = self.wants(ether);
        for i in 0..self.count { self.grid[w * h - 1 - i] = Self::grain(i); }
        (self.tilt, self.swing, self.late) = (0., 0., 0.);
    }
    fn update(&mut self, ether: f32, turned: f32, dt: f32) {
        self.late = (self.late + dt).min(STEP * 4.);
        // While there is still some to pour, there are still colours to pour it in.
        if self.count >= self.wants(ether) { self.fresh.retain_mut(|f| { f.0 += dt; f.0 < FRESH }); }
        // What is loose in a jar lags behind the hand that turns it, then swings back.
        self.swing -= (turned * 9.).clamp(-3., 3.);
        while self.late >= STEP {
            self.late -= STEP;
            self.swing += (-self.tilt * 60. - self.swing * 5.) * STEP;
            self.tilt = (self.tilt + self.swing * STEP).clamp(-1., 1.);
            self.pour(ether);
            self.settle();
        }
    }
    /// Grains fall in at the mouth, or are drawn off the top, until there are as many as there should be.
    fn pour(&mut self, ether: f32) {
        let want = self.wants(ether);
        let some = |n: usize| (n / 14 + 1).min(10);
        if want > self.count {
            for _ in 0..some(want - self.count) {
                let spread = (self.w as f32 * 0.3).max(3.);
                let x = (self.w as f32 / 2. + (self.dice() - 0.5) * spread).clamp(0., self.w as f32 - 1.) as usize;
                // A full mouth waits its turn.
                if self.grid[x].shade != 0 { continue; }
                self.tick = self.tick.wrapping_add(1);
                let mut c = Self::grain(self.tick as usize);
                if !self.fresh.is_empty() { let k = (self.dice() * self.fresh.len() as f32) as usize; let [r, g, b, _] = self.fresh[k].1; (c.was, c.hue) = (255, [r, g, b]); }
                self.grid[x] = c;
                self.count += 1;
            }
        } else if want < self.count {
            let mut left = some(self.count - want);
            let from = (self.dice() * self.w as f32) as usize;
            for y in 0..self.h { for i in 0..self.w {
                let at = y * self.w + (i * 7 + from) % self.w;
                if left > 0 && self.grid[at].shade != 0 { self.grid[at] = Cell::default(); self.count -= 1; left -= 1; }
            } }
        }
    }
    fn settle(&mut self) {
        let (w, h) = (self.w as i32, self.h as i32);
        let lean = self.tilt.abs();
        self.steps = self.steps.wrapping_add(1);
        let forget = self.steps & 1 == 0;
        for y in (0..h).rev() {
            self.tick = self.tick.wrapping_add(1);
            let side = if lean > 0.12 { self.tilt.signum() as i32 } else if self.tick & 1 == 0 { 1 } else { -1 };
            for i in 0..w {
                // Those in front go first, so they do not get in each other's way.
                let x = if side > 0 { w - 1 - i } else { i };
                let at = (y * w + x) as usize;
                if self.grid[at].shade == 0 { continue; }
                let free = |g: &[Cell], x: i32, y: i32| x >= 0 && x < w && y >= 0 && y < h && g[(y * w + x) as usize].shade == 0;
                let g = &self.grid;
                let chance = part(self.tick as i32, x);
                let to = if free(g, x, y + 1) { (x, y + 1) }
                    else if free(g, x + side, y + 1) { (x + side, y + 1) }
                    else if lean <= 0.3 && free(g, x - side, y + 1) { (x - side, y + 1) }
                    // Finds its level: rolls along the top towards the nearest hollow.
                    else if free(g, x + side, y) && ((lean > 0.3 && chance < lean) || (lean <= 0.3 && (2..=6).any(|k| free(g, x + side * k, y) && free(g, x + side * k, y + 1)))) { (x + side, y) }
                    // Thrown hard enough, it climbs the wall.
                    else if chance < (lean - 0.35) * 0.8 && free(g, x + side, y - 1) { (x + side, y - 1) }
                    // Lying still, it goes teal: about nine seconds of it.
                    else { if forget { let c = &mut self.grid[at]; c.was = c.was.saturating_sub(1); } continue };
                self.grid.swap(at, (to.1 * w + to.0) as usize);
            }
        }
    }
    /// A blow: the top of the heap jumps.
    fn kick(&mut self) {
        for x in 0..self.w {
            let Some(top) = (0..self.h).find(|y| self.grid[y * self.w + x].shade != 0) else { continue };
            for y in top..(top + 3).min(self.h) {
                let up = (self.dice() * 9.) as usize;
                let to = y.saturating_sub(up);
                if up > 0 && self.grid[to * self.w + x].shade == 0 { self.grid.swap(y * self.w + x, to * self.w + x); }
            }
        }
    }
    pub fn draw(&self, pen: &mut Pen, at: R) {
        for y in 0..self.h {
            let row = &self.grid[y * self.w..(y + 1) * self.w];
            let mut x = 0;
            while x < self.w {
                if row[x].shade == 0 { x += 1; continue; }
                let (from, c) = (x, row[x].color());
                while x < self.w && row[x].shade != 0 && row[x].color() == c { x += 1; }
                pen.rect(r(at.x + from as f32, at.y + y as f32, (x - from) as f32, 1.), c);
            }
        }
    }
}

/// A pixel off on its own: thrown, or on its way to somewhere.
pub struct Bit { x: f32, y: f32, vx: f32, vy: f32, to: Option<(f32, f32)>, /// Below 0 it has not started.
    t: f32, last: f32, from: Color, end: Color }

pub struct Matter {
    pub vessel: Vessel,
    /// Ether on its way here: seconds left, and how much.
    due: Vec<(f32, f32)>,
    /// Pixels crossing from the world: seconds left, the colour, and whether to the gems.
    hues: Vec<(f32, Color, bool)>,
    /// The gem counter's blink: seconds since it began, and in what colour.
    pub blink: (f32, Color),
    pub bits: Vec<Bit>,
    yaw: Option<f32>, clock: f32,
    /// How hard the Warden is pulling, 0..=1, where from, and seconds since it last did.
    pub pull: f32, pub puller: (f32, f32), pulled: f32,
    /// Seconds since a life was made of ether, while its heart is still being built.
    pub built: Option<f32>,
    lives: Option<i32>, kick: bool, mend: bool,
}
impl Default for Matter {
    fn default() -> Matter { Matter { vessel: Vessel::default(), due: vec![], hues: vec![], blink: (9., ETHER), bits: vec![], yaw: None, clock: 0., pull: 0., puller: (0., 0.), pulled: 9., built: None, lives: None, kick: false, mend: false } }
}

/// What the strip needs to say about itself for this frame.
pub struct Now { pub ether: f32, pub lives: i32, pub yaw: f32, pub dt: f32, pub calm: bool, /// Inside of the vessel, and the first heart's corner and how far on the next is.
    pub jar: R, pub heart: (f32, f32), pub step: f32 }

impl Matter {
    pub fn events(&mut self, events: &[Event]) {
        for e in events { match e.kind {
            Ev::Unravel => self.due.push((FLIGHT, e.n)),
            // Half the room is the gems' own, so a rout does not drown them out.
            Ev::Grain if e.n < 1.5 => { let gem = e.n > 0.5; if self.hues.iter().filter(|h| h.2 == gem).count() < HUES { self.hues.push((CROSSING, rgb(e.cells), gem)); } }
            Ev::Pull => (self.pulled, self.puller) = (0., (e.x, e.y)),
            Ev::Hurt => self.kick = true,
            Ev::Mend => self.mend = true,
            _ => {}
        } }
    }
    pub fn update(&mut self, n: &Now) {
        self.clock += n.dt;
        self.pulled += n.dt;
        let pulling = self.pulled < 0.5 && !n.calm;
        self.pull += (pulling as i32 as f32 - self.pull) * (1. - (-n.dt * if pulling { 5. } else { 2.5 }).exp());
        if self.pull < 0.01 { self.pull = 0.; }
        self.due.retain_mut(|d| { d.0 -= n.dt; d.0 > 0. });
        self.blink.0 += n.dt;
        let (vessel, blink) = (&mut self.vessel, &mut self.blink);
        self.hues.retain_mut(|h| {
            h.0 -= n.dt;
            if h.0 > 0. { return true; }
            if !h.2 { vessel.land(h.1); } else if blink.0 >= BLINK { *blink = (0., h.1); }
            false
        });
        if let Some(t) = &mut self.built { *t += n.dt; if *t > BUILD + 0.1 { self.built = None; } }

        let (w, h) = (n.jar.w as usize, n.jar.h as usize);
        let turned = self.yaw.replace(n.yaw).map_or(0., |y| (n.yaw - y + PI).rem_euclid(TAU) - PI);
        let was = self.lives.replace(n.lives);
        let (kick, mend) = (std::mem::take(&mut self.kick), std::mem::take(&mut self.mend));
        // Not yet landed is not yet there to see.
        let shown = (n.ether - self.due.iter().map(|d| d.1).sum::<f32>()).max(0.);
        if n.calm || was.is_none() || (self.vessel.w, self.vessel.h) != (w, h) {
            self.vessel.fill(w, h, shown);
            self.bits.clear();
            self.built = None;
            return;
        }
        if mend && n.lives > 0 { self.build(n); }
        else if let Some(old) = was && n.lives < old { for i in n.lives.max(0)..old { self.shatter(n, i); } }
        if kick { self.vessel.kick(); self.vessel.swing += if turned < 0. { -9. } else { 9. }; }
        self.vessel.update(shown, turned, n.dt);
        self.bits.retain_mut(|b| { b.t += n.dt; b.t < b.last });
    }
    /// How brightly the gem counter is lit by what is landing in it, and whether more is on its way.
    pub fn landing(&self) -> (f32, bool) { ((1. - self.blink.0 / 0.3).clamp(0., 1.), self.hues.iter().any(|h| h.2)) }
    /// Every grain climbs out, and between them they are a heart.
    fn build(&mut self, n: &Now) {
        let (hx, hy) = (n.heart.0 + (n.lives - 1) as f32 * n.step, n.heart.1);
        let mut parts: Vec<(f32, f32, Color)> = pixels(Icon::Heart).collect();
        parts.reverse();
        let v = &self.vessel;
        let grains: Vec<usize> = (0..v.grid.len()).filter(|i| v.grid[*i].shade != 0).collect();
        let (total, many) = (parts.len() * 4, parts.len().max(1));
        for i in 0..total {
            let (dx, dy, c) = parts[i % many];
            // From the top of the heap down; a nearly empty jar gives what it can from the bottom.
            let g = if grains.is_empty() { v.grid.len() - 1 - i % v.w.max(1) } else { grains[i * grains.len() / total] };
            let wait = i as f32 / total as f32 * (BUILD - 0.55);
            self.bits.push(Bit { x: n.jar.x + (g % v.w) as f32, y: n.jar.y + (g / v.w) as f32, vx: 0., vy: 0., to: Some((hx + dx, hy + dy)), t: -wait, last: BUILD + 0.1 - wait, from: if grains.is_empty() { ETHER } else { v.grid[g].color() }, end: c });
        }
        self.vessel.fill(self.vessel.w, self.vessel.h, 0.);
        self.built = Some(0.);
    }
    /// The heart at `i` comes apart and drops, and takes a chip out of the edge above it.
    fn shatter(&mut self, n: &Now, i: i32) {
        let (hx, hy) = (n.heart.0 + i as f32 * n.step, n.heart.1);
        let edge = (0..12).map(|k| (k as f32 - 1., -6., STEEL[k as usize % 2]));
        for (k, (dx, dy, c)) in pixels(Icon::Heart).chain(edge).enumerate() {
            let (a, b) = (part(k as i32, i + 11), part(k as i32, i + 31));
            self.bits.push(Bit { x: hx + dx, y: hy + dy, vx: (dx - 4.) * 7. + (a - 0.5) * 34., vy: -20. - b * 62., to: None, t: -(8. - dy).max(0.) * 0.012, last: 1.3, from: c, end: c });
        }
    }
    /// What is in the air, over everything else on the strip.
    pub fn draw(&self, pen: &mut Pen) {
        for b in &self.bits {
            let t = b.t.max(0.);
            let (x, y, c) = match b.to {
                Some((x, y)) => { let k = smooth(t / 0.5); (b.x + (x - b.x) * k, b.y + (y - b.y) * k - (k * PI).sin() * 16., mix(b.from, b.end, (k - 0.75) * 4.)) }
                None => (b.x + b.vx * t, b.y + b.vy * t + 150. * t * t, b.from),
            };
            pen.rect(r(x.floor(), y.floor(), 1., 1.), c);
        }
    }

    /// The strip's edge coming away towards whatever pulls: `lean` is -1 for the left of the screen, 1 for the right.
    pub fn fray(&self, pen: &mut Pen, w: f32, y: f32, lean: f32) {
        if self.pull <= 0. { return; }
        for i in 0..(w / 2.) as i32 {
            let x = i as f32 * 2.;
            // The near end goes furthest.
            let near = 1. - (x / w - (lean + 1.) / 2.).abs();
            let own = part(i, 3);
            let k = self.pull * (near.max(0.) * near) * (0.25 + 0.75 * own * own);
            let up = (k * (21. + 5. * (self.clock * 2.6 + part(i, 9) * TAU).sin())).round();
            if up < 1. { continue; }
            let c = STEEL[(hash(i, 4) & 1) as usize];
            let bend = |h: f32| (lean * h * h * 0.03).round();
            let root = (up * 0.5).ceil();
            pen.rect(r(x, y - root + 1., 2., root), c);
            // Past the root it is only pixels, further apart the further out.
            let mut h = root + 1.;
            while h <= up { pen.rect(r(x + bend(h), y - h, 1., 1.), c); h += 2.; }
            if part(i, 12) > 0.72 { let t = (self.clock * 0.7 + part(i, 13)).fract(); pen.rect(r(x + bend(up + t * 16.), y - up - (t * 14.).round(), 1., 1.), fade(c, 1. - t)); }
        }
    }
    /// Loosens some pixels of what has been drawn since `from`: a few leave their places, and go back when it is over.
    /// Never more than one in seven, and fewer of anything small, so a figure can always be read. `reach` is how far they may go.
    pub fn loosen(&self, pen: &mut Pen, from: usize, lean: f32, reach: f32) {
        if self.pull < 0.05 { return; }
        let sheet = Sheet::get();
        let end = pen.out.len();
        for i in from..end {
            let q = pen.out[i];
            if q.tex != Tex::Sheet || q.w * q.h > 260. || q.color[3] < 120 { continue; }
            let most = if (20. ..70.).contains(&(q.w * q.h)) { 0.05 } else { 0.14 };
            for py in 0..q.h as i32 { for px in 0..q.w as i32 {
                let (sx, sy) = (q.src[0] + (px as f32 + 0.5) * q.src[2] / q.w, q.src[1] + (py as f32 + 0.5) * q.src[3] / q.h);
                let c = texel(sheet, sx as usize, sy as usize);
                let c: Color = std::array::from_fn(|k| (c[k] as u32 * q.color[k] as u32 / 255) as u8);
                // Ink is what is behind; only the bright part of a figure is matter.
                if c[3] < 120 || (c[0] as u32 + c[1] as u32 + c[2] as u32) < 220 { continue; }
                let (wx, wy) = ((q.x as i32) + px, (q.y as i32) + py);
                let own = part(wx, wy);
                if own > most { continue; }
                let sway = 0.6 + 0.4 * (self.clock * 2.2 + own * 90.).sin();
                let far = self.pull * sway * (3. + own * 60.) * reach;
                let (ox, oy) = ((lean * far).round(), (-far * (1.5 - reach)).round());
                if ox == 0. && oy == 0. { continue; }
                let at = |x: f32, y: f32, color: Color| Quad { x, y, w: 1., h: 1., src: [1., 1., 1., 1.], color, tex: Tex::Sheet };
                pen.out.push(at(wx as f32, wy as f32, INK));
                pen.out.push(at(wx as f32 + ox, wy as f32 + oy, c));
            } }
        }
    }
}

/// Fire close by: the foot of the screen warms, and embers drift up off it.
pub fn embers(pen: &mut Pen, w: f32, h: f32, heat: f32, time: f32, calm: bool) {
    if heat < 0.03 { return; }
    pen.cut_to(pen.sheet.fade_v_back, r(0., h - 14., w, 14.), [255, 132, 40, (150. * heat) as u8]);
    if calm { return; }
    for i in 0..(w / 9. * heat) as i32 {
        let t = (time * (0.35 + 0.3 * part(i, 21)) + part(i, 22)).fract();
        let x = part(i, 23) * w + (time * 1.7 + i as f32).sin() * 3.;
        pen.rect(r(x.floor(), (h - t * 34.).floor(), 1., 1.), fade(if part(i, 24) > 0.6 { [255, 214, 120, 255] } else { [250, 146, 60, 255] }, 1. - t));
    }
}
/// The mark a lost life leaves in the edge of the strip.
pub fn dent(pen: &mut Pen, x: f32, y: f32) {
    pen.rect(r(x, y, 9., 2.), INK);
    pen.rect(r(x + 1., y + 2., 7., 1.), STEEL[0]);
    pen.rect(r(x + 3., y + 2., 3., 1.), INK);
    pen.rect(r(x + 2., y + 3., 5., 1.), STEEL[1]);
    pen.rect(r(x + 4., y + 3., 1., 3.), INK);
}
/// A crack down the strip from its edge, wandering the way it was sent.
pub fn crack(pen: &mut Pen, x: f32, y: f32, deep: f32, lean: f32) {
    let mut cx = x;
    for i in 0..deep as i32 {
        let n = hash(i, x as i32) % 5;
        let step = if n == 0 { -lean } else if n < 4 { lean } else { 0. };
        let wide = if i < 6 { 2. } else { 1. };
        pen.rect(r(cx.min(cx + step), y + i as f32, wide + step.abs(), 1.), INK);
        pen.rect(r(cx.max(cx + step) + wide, y + i as f32, 1., 1.), [84, 74, 90, 255]);
        // Splinters off to the side.
        if n == 4 && i > 5 { for k in 1..5 { pen.rect(r(cx + lean * k as f32, y + i as f32 + (k / 2) as f32, 1., 1.), INK); } }
        cx += step;
    }
}
fn texel(s: &Sheet, x: usize, y: usize) -> Color { let i = (y * s.w as usize + x) * 4; [s.px[i], s.px[i + 1], s.px[i + 2], s.px[i + 3]] }
/// An icon's own pixels, without its outline: place and colour.
fn pixels(i: Icon) -> impl Iterator<Item = (f32, f32, Color)> {
    let s = Sheet::get();
    let c = s.icon(i);
    (1..c.h as usize - 1).flat_map(move |y| (1..c.w as usize - 1).map(move |x| (x, y))).map(move |(x, y)| (x as f32 - 1., y as f32 - 1., texel(s, c.x as usize + x, c.y as usize + y))).filter(|p| p.2[3] > 0 && p.2[..3] != INK[..3])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn now(ether: f32, lives: i32, yaw: f32) -> Now { Now { ether, lives, yaw, dt: 1. / 60., calm: false, jar: r(0., 0., 44., 22.), heart: (0., 0.), step: 11. } }
    fn high(m: &Matter) -> usize { (0..22).find(|y| m.vessel.grid[y * 44..(y + 1) * 44].iter().any(|c| c.shade != 0)).unwrap_or(22) }

    #[test]
    fn grains_are_neither_made_nor_lost_and_come_to_rest() {
        let mut m = Matter::default();
        for i in 0..900 { m.kick = i % 50 == 0 && i < 600; m.update(&now(40., 2, if i < 600 { (i as f32 * 0.2).sin() * 2. } else { 0. })); }
        let there = m.vessel.grid.iter().filter(|c| c.shade != 0).count();
        assert_eq!((there, m.vessel.count), (m.vessel.wants(40.), m.vessel.wants(40.)));
        let still = m.vessel.grid.clone();
        for _ in 0..30 { m.update(&now(40., 2, 0.)); }
        assert_eq!(still, m.vessel.grid, "a jar nobody touches is still");
        // Level, near enough: no taller than a flat fill by more than a few grains.
        let flat = 22 - m.vessel.count.div_ceil(44);
        assert!(high(&m) + 4 >= flat, "heaped to {} where flat is {flat}", high(&m));
    }
    #[test]
    fn ether_shows_when_it_lands_and_a_hundred_is_a_heart() {
        let mut m = Matter::default();
        m.update(&now(20., 2, 0.));
        let before = m.vessel.count;
        m.events(&[Event { kind: Ev::Unravel, n: 60., ..Default::default() }]);
        for _ in 0..20 { m.update(&now(80., 2, 0.)); }
        assert_eq!(m.vessel.count, before, "still in the air");
        for _ in 0..240 { m.update(&now(80., 2, 0.)); }
        assert_eq!(m.vessel.count, m.vessel.wants(80.));
        m.events(&[Event { kind: Ev::Mend, n: 1., ..Default::default() }]);
        m.update(&now(0., 3, 0.));
        assert!(m.built.is_some() && m.vessel.count == 0);
        for _ in 0..120 { m.update(&now(0., 3, 0.)); }
        assert!(m.built.is_none() && m.bits.is_empty());
    }
    fn crossing(c: u64, n: f32) -> Event { Event { kind: Ev::Grain, n, cells: c, ..Default::default() } }
    #[test]
    fn what_comes_in_keeps_its_colour_and_then_forgets_it() {
        let mut m = Matter::default();
        m.update(&now(10., 2, 0.));
        let mut events = vec![Event { kind: Ev::Unravel, n: 30., ..Default::default() }];
        // Far more pixels than are remembered, all at once, and still they land.
        events.extend((0..3000).map(|_| crossing(0xB02030, 0.)));
        m.events(&events);
        for _ in 0..24 { m.update(&now(40., 2, 0.)); }
        assert!(m.vessel.grid.iter().all(|c| c.was == 0), "still in the air");
        for _ in 0..60 { m.update(&now(40., 2, 0.)); }
        let new = m.vessel.count - m.vessel.wants(10.);
        assert!(new > 200, "{new}");
        let red = m.vessel.grid.iter().filter(|c| c.was > 0 && c.hue == [0xB0, 0x20, 0x30]).count();
        assert_eq!(red, new, "every grain that came in is one of those that arrived");
        assert!(m.vessel.grid.iter().any(|c| c.shade != 0 && c.color()[0] > c.color()[1]), "and looks it");
        for _ in 0..720 { m.update(&now(40., 2, 0.)); }
        assert!(m.vessel.grid.iter().all(|c| c.was == 0) && m.hues.is_empty() && m.vessel.fresh.is_empty());
        assert_eq!(m.vessel.count, m.vessel.wants(40.));
    }
    #[test]
    fn a_heart_is_built_of_what_was_in_the_jar() {
        let mut m = Matter::default();
        m.update(&now(1., 2, 0.));
        m.events(&[Event { kind: Ev::Unravel, n: 90., ..Default::default() }, crossing(0xF0E0C0, 0.)]);
        for _ in 0..90 { m.update(&now(91., 2, 0.)); }
        m.events(&[Event { kind: Ev::Mend, n: 1., ..Default::default() }]);
        m.update(&now(0., 3, 0.));
        assert!(m.bits.iter().any(|b| ![ETHER, DEEP, BRIGHT].contains(&b.from)));
    }
    #[test]
    fn the_gems_blink_as_they_land_and_never_fast() {
        let mut m = Matter::default();
        let (mut blinks, mut was) = (0, 9.);
        for i in 0..180 {
            m.events(&[crossing(0x78F0DC, 1.)]);
            m.update(&now(10., 2, 0.));
            if i == 20 { assert_eq!(m.landing(), (0., true), "still in the air"); }
            if m.blink.0 < was { blinks += 1; }
            was = m.blink.0;
        }
        assert!((5..=9).contains(&blinks), "{blinks} in three seconds");
        assert!(m.vessel.fresh.is_empty(), "gems are not ether");
    }
}
