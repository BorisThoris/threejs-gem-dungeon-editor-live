//! Light out of matter that no rule goes by: bodies that glow, are hot or burn, loose grains that do, and pools that shine a little. The
//! rules' own lights are drawn by `scene.rs`; what stands at one of those adds nothing to it here. There are twelve of these at once
//! and no more: each asks for shadows on every pixel it falls on.

use crate::camera::V3;
use crate::cast::Seen;
use crate::places::{Places, Want};
use gem_core::ether::Mind;
use gem_core::shine::{Shine, clear, light};
use gem_core::{LightKind, World};
use gem_matter::{Stuff, V};

/// How many there may be.
pub const MOST: usize = 12;
/// How far off they are looked for.
const FAR: f32 = 10.;
/// Loose grains within so many tiles of each other are one light, and floors are no larger than so many of those across.
const HEAP: f32 = 1.5;
const ACROSS: usize = 86;
/// So many grains, shining as hard as they can, are as good as it gets, by what they shine for: a glow, heat, fire.
const FULL: [f32; 3] = [200., 240., 700.];
/// A quarter of a tile that is full to the brim counts for so many grains: it is all one surface, and a single splash of bile is to be seen by.
const BRIM: f32 = 100.;
/// Heaps are told apart from bodies by this.
const HEAPS: u64 = 1 << 40;

/// One of them: where, how far it reaches, its colour.
#[derive(Clone, Copy, Debug)]
pub struct Lamp { pub at: V3, pub r: f32, pub color: V3, /// How much of that is flame, and wavers.
    pub fire: f32 }
/// Something clear: its colour, and where it is.
#[derive(Clone, Copy, Debug)]
pub struct Clear { pub key: u64, pub rgb: [u8; 3], pub at: V3 }
#[derive(Clone, Copy, Default)]
struct Heap { shine: Shine, at: V, clear: Option<([u8; 3], V)> }

#[derive(Default)]
pub struct Lit { places: Places<Lamp, MOST>, wants: Vec<Want<Lamp>>, heaps: Vec<Heap>, used: Vec<u32>, pub clear: Vec<Clear> }

fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
/// What so much shining is as a light; None when it is next to nothing.
fn lamp(s: &Shine, at: V3) -> Option<Lamp> {
    // A few sparks light nothing, and there is no step from there to where they do.
    let [glow, heat, fire] = [s.glow / FULL[0], s.heat / FULL[1], s.fire / FULL[2]].map(|k| { let k = k.min(1.).sqrt(); k * smooth(0.12, 0.32, k) });
    let top = s.rgb.iter().fold(1e-6f32, |a, c| a.max(*c));
    let (hot, flame) = ([1.5, 0.42, 0.1], [3.6, 1.5, 0.4]);
    let r = [(glow, 1.2, 1.3), (heat, 1.4, 1.6), (fire, 1.6, 2.6)].iter().map(|(k, a, b)| if *k > 0. { a + b * k } else { 0. }).fold(0., f32::max);
    (glow + heat + fire > 0.01).then(|| Lamp { at, r, color: std::array::from_fn(|i| s.rgb[i] / top * 1.4 * glow + hot[i] * heat + flame[i] * fire), fire: fire / (glow + heat + fire) })
}
/// Leaves out what a light of the rules shows already: fire beside a fire, and a glow at whatever has a light of its own.
fn spoken(w: &World, s: &mut Shine, x: f32, y: f32) {
    let near = |of: &dyn Fn(LightKind) -> bool| smooth(0.5, 1.4, w.lights.iter().filter(|l| of(l.kind)).map(|l| (l.x - x).hypot(l.y - y)).fold(9., f32::min));
    if s.fire > 0. { s.fire *= near(&|k| matches!(k, LightKind::Fire | LightKind::Brazier | LightKind::Torch)); }
    if s.glow > 0. { let k = near(&|k| k != LightKind::Lamp); s.glow *= k; s.rgb = s.rgb.map(|c| c * k); }
}

impl Lit {
    pub fn forget(&mut self) { self.places.forget(); }
    /// Looks round for them, once a frame. `sees`: whether any of a ball is in the picture. `shown`: colours
    /// of pools that light the room already. `standing`: whole furniture that glows.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, w: &World, near: &[Seen], standing: &[(u64, Shine, V3)], shown: &[[u8; 3]], eye: V3, dt: f32, ground: impl Fn(f32, f32) -> f32, sees: impl Fn(V3, f32) -> bool) {
        self.wants.clear();
        self.clear.clear();
        self.gather(w, shown, eye);
        for i in std::mem::take(&mut self.used) {
            let h = std::mem::take(&mut self.heaps[i as usize]);
            let (key, n) = (HEAPS + i as u64, h.shine.all());
            if let Some((rgb, p)) = h.clear { self.clear.push(Clear { key, rgb, at: [p.0, p.1, p.2 + ground(p.0, p.1)] }); }
            if n > 0. { let p = h.at * (1. / n); self.want(w, key, h.shine, [p.0, p.1, p.2 + 0.14 + ground(p.0, p.1)], eye, &sees); }
        }
        for s in near {
            // What is all light needs no glint.
            if s.is.clear > 2 && s.is.shine.glow < 0.3 * s.is.n as f32 { let (rgb, p) = s.is.gem; self.clear.push(Clear { key: s.id as u64, rgb, at: [p.0, p.1, p.2] }); }
            if s.is.shine.all() > 0. { self.want(w, s.id as u64, s.is.shine, [s.is.from.0, s.is.from.1, s.is.from.2], eye, &sees); }
        }
        for (key, shine, at) in standing { self.want(w, *key, *shine, *at, eye, &sees); }
        let k = (dt * 7.).min(1.);
        self.places.settle(&mut self.wants, dt, |a, b| {
            // What walks takes its light along; a heap's shifts slowly as grains come and go.
            let far = (0..3).map(|i| (b.at[i] - a.at[i]).powi(2)).sum::<f32>().sqrt();
            for i in 0..3 { a.at[i] += (b.at[i] - a.at[i]) * if far > 0.6 { 1. } else { (dt * 14.).min(1.) }; a.color[i] += (b.color[i] - a.color[i]) * k; }
            a.r += (b.r - a.r) * k;
            a.fire += (b.fire - a.fire) * k;
        });
    }
    /// The lights there are now, each with how far in it has come.
    pub fn now(&self) -> impl Iterator<Item = (Lamp, f32)> + '_ { self.places.held.iter().map(|h| (h.what, h.k)) }

    /// Loose grains and pools, by the heap.
    fn gather(&mut self, w: &World, shown: &[[u8; 3]], eye: V3) {
        self.heaps.resize(ACROSS * ACROSS, Heap::default());
        self.used.clear();
        let (heaps, used) = (&mut self.heaps, &mut self.used);
        let mut put = |p: V, s: Shine, gem: Option<[u8; 3]>| {
            let i = ((p.1 / HEAP).max(0.) as usize).min(ACROSS - 1) * ACROSS + ((p.0 / HEAP).max(0.) as usize).min(ACROSS - 1);
            let h = &mut heaps[i];
            if h.shine.all() == 0. && h.clear.is_none() { used.push(i as u32); }
            h.at = h.at + p * s.all();
            h.shine.add(&s);
            if let (None, Some(rgb)) = (h.clear, gem) { h.clear = Some((rgb, p)); }
        };
        let far = |x: f32, y: f32| (x - eye[0]).powi(2) + (y - eye[1]).powi(2) > FAR * FAR;
        // Whether a stuff matters here at all, for the one last asked about.
        let mut last: Option<(Stuff, bool, bool)> = None;
        for g in &w.grains {
            if g.mind == Mind::Reel || far(g.x, g.y) { continue; }
            let (glows, gem) = match last { Some((s, a, b)) if s == g.stuff => (a, b), _ => { let (a, b) = (g.stuff.row().glow > 0, clear(g.stuff)); last = Some((g.stuff, a, b)); (a, b) } };
            if !glows && !gem && g.heat < 0.3 { continue; }
            let s = Shine::loose(g.stuff, g.rgb, g.heat);
            if s.all() > 0. || gem { put(V(g.x, g.y, g.h), s, (gem && g.mind == Mind::Lie).then_some(g.rgb)); }
        }
        for c in &w.pools.cells {
            let row = c.stuff.row();
            let Some(f) = row.flow.filter(|f| row.glow > 0 && !shown.contains(&f.rgb)) else { continue };
            let (x, y) = w.pools.spot(c.at);
            if !far(x, y) { put(V(x, y, 0.06), Shine::glowing(light(row.glow) * BRIM * (c.deep / f.stands).min(1.), f.rgb), None); }
        }
    }

    fn want(&mut self, w: &World, key: u64, mut s: Shine, at: V3, eye: V3, sees: &impl Fn(V3, f32) -> bool) {
        let far = (at[0] - eye[0]).hypot(at[1] - eye[1]);
        if far > FAR { return; }
        spoken(w, &mut s, at[0], at[1]);
        let Some(l) = lamp(&s, at) else { return };
        let bright = l.color.iter().sum::<f32>() * l.r;
        // It goes out before it is too far off to be asked about.
        let worth = bright / (1. + (far / 4.).powi(2)) * (1. - far / FAR) * if sees(at, l.r) { 1. } else { 0.3 };
        self.wants.push(Want { key, worth, what: l });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: V3 = [9.5, 9., 1.4];
    fn look(l: &mut Lit, w: &World) -> Vec<(Lamp, f32)> { l.frame(w, &[], &[], &[], EYE, 1. / 60., |_, _| 0., |_, _| true); l.now().collect() }
    /// `n` grains of a stuff, as hot as `heat`, round a place.
    fn strew(w: &mut World, s: Stuff, heat: f32, x: f32, y: f32, n: usize) {
        for k in 0..n { let mut g = w.grain_for_tools(s); (g.x, g.y, g.h, g.heat, g.mind) = (x + (k % 9) as f32 * 0.02, y + (k / 9) as f32 * 0.01, 0.03, heat, Mind::Lie); w.grains.push(g); }
    }
    fn room() -> World { let mut w = World::lab(5); w.mobs.clear(); w.grains.clear(); w.lights.clear(); w }

    #[test]
    fn a_room_full_of_embers_keeps_to_the_budget() {
        let mut w = room();
        for y in 0..7 { for x in 0..9 { strew(&mut w, Stuff::Wood, 0.95, 4.5 + x as f32 * 1.5, 1.5 + y as f32 * 1.5, 60); } }
        let mut l = Lit::default();
        for f in 0..90 {
            let n = look(&mut l, &w);
            assert!(!n.is_empty() && n.len() <= MOST, "{f}: {}", n.len());
            assert!(n.iter().all(|(l, _)| l.r < 4.5));
            // Somebody walks through it.
            for g in &mut w.grains { g.x += 0.01; }
        }
        // The nearest are among them.
        let n = look(&mut l, &w);
        assert!(n.iter().any(|(l, _)| (l.at[0] - EYE[0]).hypot(l.at[1] - EYE[1]) < 1.6));
    }

    #[test]
    fn a_heap_shines_by_what_is_in_it_and_dies_with_it() {
        let sum = |v: Vec<(Lamp, f32)>| v.iter().map(|(l, k)| l.color.iter().sum::<f32>() * k).sum::<f32>();
        let lit = |s, heat, n| { let mut w = room(); strew(&mut w, s, heat, 9.2, 6.2, n); sum(look(&mut Lit::default(), &w)) };
        assert_eq!(lit(Stuff::Iron, 0., 300), 0.);
        assert_eq!(lit(Stuff::Wood, 0.95, 3), 0., "a spark or two is no lamp");
        assert!(lit(Stuff::Ether, 0., 200) > 0.3);
        assert!(lit(Stuff::Iron, 0.75, 200) > 0.3);
        assert!(lit(Stuff::Wood, 0.95, 60) > 0.1 && lit(Stuff::Wood, 0.95, 60) < lit(Stuff::Wood, 0.95, 300));
        // It goes down and does not jump, grain by grain.
        let (mut w, mut l) = (room(), Lit::default());
        strew(&mut w, Stuff::Wood, 0.95, 9.2, 6.2, 300);
        let mut was = sum(look(&mut l, &w));
        for _ in 0..300 { w.grains.pop(); let now = sum(look(&mut l, &w)); assert!((now - was).abs() < 0.3, "{was} to {now}"); was = now; }
        for _ in 0..40 { was = sum(look(&mut l, &w)); }
        assert_eq!(was, 0.);
        // Beside a fire there is a light for it already.
        let mut w = room();
        strew(&mut w, Stuff::Wood, 0.95, 9.2, 6.2, 300);
        w.lights.push(gem_core::Light { x: 9.2, y: 6.2, h: 0.8, radius: 5., kind: LightKind::Fire });
        assert_eq!(sum(look(&mut Lit::default(), &w)), 0.);
    }

    #[test]
    fn whatever_shines_a_little_lights_its_pool() {
        for s in Stuff::ALL {
            let mut w = room();
            assert!(w.pools.cells.is_empty());
            w.lab_pour(s, 9.2, 6.2);
            if s.row().flow.is_none() || w.pools.cells.is_empty() { continue; }
            let n = look(&mut Lit::default(), &w).len();
            assert_eq!(n > 0, s.row().glow > 0, "{s:?}: {n} lights over {} cells", w.pools.cells.len());
            let rgb = s.row().flow.unwrap().rgb;
            let mut l = Lit::default();
            l.frame(&w, &[], &[], &[rgb], EYE, 0.1, |_, _| 0., |_, _| true);
            assert_eq!(l.now().count(), 0, "{s:?} has its light from the pools");
        }
    }
}
