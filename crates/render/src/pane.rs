//! What has got onto the player's eyes, grain by grain. The pane is a sheet of the game's own large pixels right before them, and all that
//! lies on it is a body: so many pixels of one stuff, with a place, a speed and a warmth.
//!
//! No kind is named here. What runs (`flow`) hangs together, runs down once it is heavy enough to let go, leaves some of itself on the way,
//! takes up what it meets, and dries; what does not run lies where it fell until something shakes it off. A head that is thrown round goes
//! on without what is on it, so that is thrown the other way. All of it warms to the face, and turns into what its row says at that warmth:
//! snow into water, slag into crust. Lids push it before them.

use gem_core::brow::Brow;
use gem_matter::Stuff;

/// The most pixels there are across and down; and how many down it goes for.
pub const MOST: (usize, usize) = (480, 240);
const DOWN: f32 = 180.;
/// So many bodies, and seconds to a step.
const BODIES: usize = 1500;
const STEP: f32 = 1. / 60.;
/// Pixels a second, each second: what a drop weighs; what holds one of radius one in its place; and what holds a dry grain.
const PULL: f32 = 260.;
const HOLDS: f32 = 640.;
const CLINGS: f32 = 700.;
/// What holds a drop that moves already, of what holds one that does not.
const SLIDES: f32 = 0.55;
/// A lid presses hardest at its middle. What lies further out than this it slides over, and loosens by so much each time.
const PRESSES: f32 = 0.5;
const LOOSENS: f32 = 0.45;
/// What the largest drop and the largest lump of grit have, in pixels; and how much of what is still to come each of them takes.
const LARGEST: (f32, f32) = (96., 15.);
const EACH: (f32, f32) = (0.08, 0.004);
/// The angle that always leads into the widest gap between those before.
const WIDEST: f32 = std::f32::consts::TAU * 0.381_966;
/// Rime: how much vapour comes in a step, how soon that is even, what of it the bare edge holds against ice, and how much makes a pixel of ice.
const RIMES: (f32, f32, f32, f32) = (0.007, 0.8, 0.05, 0.5);
/// How warm a face is, and how much sooner what is on one warms to it than what lies on a floor. And how much sooner it dries.
const FACE: f32 = 32.;
const WARMS: f32 = 14.;
const DRIES: f32 = 5.;
/// How stiffly what is worn sits on a head, how soon it is still again, and how far it goes, in pixels.
const SITS: (f32, f32, f32) = (190., 9., 11.);
/// Pixels of a rim that are made for when it hangs over to one side.
const OVER: usize = 12;
/// Pixels to one place where the tears are reckoned.
const WELL: usize = 4;
/// Said of a pixel that gives light, where one that only shines has 255: it does so in its own colour.
const GLOWS: u8 = 128;

#[derive(Clone, Copy, Debug)]
pub struct Body { pub of: Stuff, pub at: [f32; 2], pub v: [f32; 2], /// In pixels.
    pub much: f32, pub rgb: [f32; 3], /// How much of what is behind it can not be seen, 0 to 1.
    pub thick: f32, pub warm: f32, /// How far lids have loosened it.
    loose: f32, /// How far it has run since it left something behind.
    ran: f32 }
impl Body {
    /// It is a drop, and not a grain.
    pub fn runs(&self) -> bool { self.of.row().flow.is_some() && self.of.goes().runs > 0. }
    fn wide(&self) -> f32 { (self.much / std::f32::consts::PI).sqrt().max(0.5) }
}

/// What moves it all for so many seconds.
#[derive(Clone, Copy, Default)]
pub struct Moves { /// How much faster the head goes than it did, to the right and down, in pixels a second.
    pub jolt: [f32; 2], /// How fast the air comes against the face, in tiles a second.
    pub wind: f32, /// How warm that is.
    pub warm: f32, /// How far the lids are down now, 0 to 1.
    pub lid: f32, /// Mist, rime and tears there are to be, 0 to 1 each, and breath that goes against what is worn.
    pub mist: f32, pub rime: f32, pub tears: f32, pub breath: f32, /// Nothing is to stir.
    pub still: bool }

#[derive(Default)]
pub struct Pane {
    pub w: usize, pub h: usize, pub bodies: Vec<Body>,
    /// Pixel by pixel: how long a trail stays wet, how thick the mist is, and what is frozen.
    wet: Vec<u8>, dew: Vec<u8>, ice: Vec<bool>, pub frozen: usize, /// The wettest there can be, and whether there may be any mist: mostly there is neither.
    damp: u8, misty: bool,
    /// The vapour before the eye, and how much of it each pixel has taken that is to be ice.
    steam: Vec<f32>, took: Vec<f32>,
    whose: Vec<u16>, lid: f32, left: f32, /// How many have settled, how many steps there were, and mist and rime that do not make a drop yet.
    came: u32, turn: u32, runs_off: f32, thaws: f32, /// Tears along the lower lid: how high they stand, and how fast that changes.
    tears: Vec<[f32; 2]>,
    /// Where what is worn hangs, and how fast it goes. Which of its grains is before each pixel, and what each of those looks like.
    hangs: [f32; 2], swings: [f32; 2], rim: Vec<u16>, plate: Vec<[u8; 4]>, brow: Brow,
    /// Two pictures, one under the other: colours, with how much they hide; and how many pixels off what is seen there really is, how it
    /// shines, and whether anything is there: see `GLOWS`.
    pub look: Vec<[u8; 4]>, pub bend: Vec<[u8; 4]>,
}

/// Every place of a square, each as far as can be from those just before it. So whoever does a few of them at a time favours no side.
fn turn(k: u32, bits: u32) -> (usize, usize) {
    (0..bits).fold((0, 0), |(x, y), b| { let (d, one) = (k >> (2 * b) & 3, 1 << (bits - 1 - b)); (x | if (d ^ d >> 1) & 1 == 1 { one } else { 0 }, y | if d & 1 == 1 { one } else { 0 }) })
}
/// The number a place has in that order, for four by four: what mist has to reach before it stands there in a bead.
fn bead(x: usize, y: usize) -> u8 { let of = |x: usize, y: usize| ((x ^ y) & 1) * 2 + (y & 1); (of(x, y) * 4 + of(x >> 1, y >> 1)) as u8 * 15 }
fn over(a: [f32; 2]) -> f32 { a[0].hypot(a[1]) }
/// Colours in between two, by how much there is of each.
fn mixed(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] { std::array::from_fn(|c| a[c] + (b[c] - a[c]) * k) }

impl Pane {
    /// A pixel of this pane covers so many of a picture of that size.
    pub fn dot(size: (u32, u32)) -> u32 { (size.1 as f32 / DOWN).round().max(1.).max((size.0 as f32 / MOST.0 as f32).ceil()).max((size.1 as f32 / MOST.1 as f32).ceil()) as u32 }
    pub fn fits(&mut self, size: (u32, u32)) {
        let one = Pane::dot(size);
        let (w, h) = (size.0.div_ceil(one).max(8) as usize, size.1.div_ceil(one).max(8) as usize);
        if (w, h) == (self.w, self.h) { return; }
        *self = Pane { w, h, brow: std::mem::take(&mut self.brow), came: self.came, steam: vec![0.; w * h], took: vec![0.; w * h], wet: vec![0; w * h], dew: vec![0; w * h], ice: vec![false; w * h], whose: vec![0; w * h], tears: vec![[0.; 2]; w / WELL + 1], look: vec![[0; 4]; w * h], bend: vec![[0; 4]; w * h], ..Default::default() };
        self.sets();
    }
    /// How far out a pixel is: 0 in the middle, 1 in a corner.
    fn out(&self, x: f32, y: f32) -> f32 { let (a, b) = (x / self.w as f32 * 2. - 1., y / self.h as f32 * 2. - 1.); ((a * a * 0.9 + b * b * 1.1).sqrt() - 0.3).clamp(0., 1.) }
    /// Where something ends that was on its way there: further out. Whoever blinks keeps the middle clear.
    fn aside(&self, at: [f32; 2]) -> [f32; 2] {
        let (w, h) = (self.w as f32, self.h as f32);
        let to = [at[0] / w * 2. - 1., at[1] / h * 2. - 1.];
        let far = (to[0] * to[0] * 0.9 + to[1] * to[1] * 1.1).sqrt().clamp(0.001, 1.).powf(-0.4);
        [((to[0] * far + 1.) * 0.5 * w).clamp(0., w - 1.), ((to[1] * far + 1.) * 0.5 * h).clamp(0., h - 1.)]
    }
    pub fn lands(&mut self, of: Stuff, rgb: [f32; 3], much: f32, thick: f32, at: [f32; 2], v: [f32; 2]) {
        if self.bodies.len() >= BODIES || self.w == 0 { return; }
        self.bodies.push(Body { of, at, v, much, rgb, thick, warm: of.row().warmth.comes, loose: 0., ran: 0. });
    }
    /// So many pixels of a stuff come at the face at once, from `from`: 0 is straight ahead, -1 the left edge. They go on the way they came.
    /// What is heavy goes straight on, and the smaller it breaks the further it is thrown aside, each into the widest gap there is.
    pub fn splash(&mut self, of: Stuff, rgb: [f32; 3], thick: f32, much: f32, from: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        let (most, each) = if of.row().flow.is_some() { (LARGEST.0, EACH.0) } else { (LARGEST.1, EACH.1) };
        let (mut left, mut k) = (much, 0);
        while left > 0.5 && self.bodies.len() < BODIES {
            let one = (left * each).clamp(1., most).min(left);
            left -= one;
            let (far, way) = ((1. - left / much).sqrt(), k as f32 * WIDEST);
            k += 1;
            let to = [way.cos(), way.sin()];
            let at = [w * (0.5 + 0.5 * from.clamp(-1., 1.) + 0.5 * to[0] * far), h * (0.45 + 0.5 * to[1] * far)];
            if at[0] < 0. || at[1] < 0. || at[0] >= w || at[1] >= h { continue; }
            let fast = 30. + 150. * far;
            self.lands(of, rgb, one, thick, self.aside(at), [to[0] * fast, to[1] * fast]);
        }
    }
    /// The same of what only drifts there, a body at a time. `over` it: off the edge of what is worn, where that keeps the rest of it off.
    pub fn settles(&mut self, of: Stuff, rgb: [f32; 3], thick: f32, much: f32, over: bool) {
        // Air brings it everywhere alike, so each comes where there is most room yet.
        let (x, y) = turn(self.came, 7);
        self.came = self.came.wrapping_add(1);
        let mut at = self.aside([(x as f32 + 0.5) / 128. * self.w as f32, (y as f32 + 0.5) / 128. * self.h as f32]);
        if over { at[1] = (0..self.h).find(|y| self.worn(at[0] as usize, *y).is_none()).unwrap_or(0) as f32 + 1.; }
        self.lands(of, rgb, much, thick, at, [0.; 2]);
    }
    /// All of it is washed off, and the water runs down.
    pub fn washes(&mut self) { self.bodies.clear(); self.dew.fill(0); self.ice.fill(false); self.frozen = 0; self.wet.fill(255); (self.damp, self.misty) = (255, false); }
    /// How many pixels of all that is there runs and is clear, runs and is not, and does not run.
    pub fn holds(&self) -> [f32; 3] { let mut n = [0.; 3]; for b in &self.bodies { n[if !b.runs() { 2 } else if b.thick < 0.3 { 0 } else { 1 }] += b.much; } n }
    /// Whether there is anything to draw.
    pub fn any_there(&self) -> bool { !self.bodies.is_empty() || self.frozen > 0 || !self.brow.bits.is_empty() || self.tears.iter().any(|t| t[0] > 0.4) || self.misty && self.dew.iter().any(|d| *d > 12) }

    pub fn goes(&mut self, m: &Moves, dt: f32) {
        self.left = (self.left + dt).min(STEP * 6.);
        let steps = (self.left / STEP) as u32;
        if steps == 0 { return; }
        // The jolt came in all of this time, and so did the lid.
        let from = self.lid;
        for k in 1..=steps {
            self.left -= STEP;
            let to = from + (m.lid - from) * k as f32 / steps as f32;
            let push = m.jolt.map(|j| if m.still { 0. } else { -j / dt.max(STEP) });
            self.step(m, push, to);
        }
    }
    fn step(&mut self, m: &Moves, push: [f32; 2], lid: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        let sweeps = (lid > self.lid).then_some((self.lid * h, lid * h));
        self.lid = lid;
        self.turn = self.turn.wrapping_add(1);
        let mut left = vec![];
        let mut all = std::mem::take(&mut self.bodies);
        all.retain_mut(|b| {
            let runs = b.runs();
            let r = b.wide();
            // Warm, and what comes of that.
            let warmth = b.of.row().warmth;
            b.warm += (FACE + m.warm - b.warm) * (1. - (-warmth.takes.max(0.02) * WARMS * STEP / r.sqrt()).exp());
            if let Some((_, to)) = warmth.melts.filter(|t| b.warm > t.0).or(warmth.freezes.filter(|t| b.warm < t.0)) {
                b.of = to;
                if let Some(f) = to.row().flow { b.rgb = f.rgb.map(|c| c as f32); b.thick = colours(f.rgb); } else { b.thick = 1.; b.rgb = mixed(b.rgb, [40.; 3], 0.75); }
                return true;
            }
            if runs { b.much -= (0.12 + b.much / b.of.row().flow.map_or(60., |f| f.lasts.clamp(4., 90.)) * DRIES) * (1. + m.warm / 12.) * STEP; }
            if b.much < 0.5 { return false; }
            // The lid takes it along, until it comes to where a lid does not press. What that slides over sits looser from then on.
            let pressed = sweeps.filter(|(a, z)| b.at[1] >= a - 1. && b.at[1] < *z).map(|(_, z)| (z, self.out(b.at[0], b.at[1]) - b.loose < PRESSES));
            // Where nothing is to stir, one that is not seen to fall takes it away from where it lies.
            if m.still { if let Some((_, takes)) = pressed { b.loose += LOOSENS; return !takes; } return true; }
            if let Some((z, takes)) = pressed {
                if takes { b.at[1] = z + 0.5; b.v[1] = b.v[1].max(40.); b.much *= 0.94; b.ran = 0.; } else { b.loose += LOOSENS; }
            }
            let mid = [b.at[0] / w * 2. - 1., b.at[1] / h * 2. - 1.];
            let gust = m.wind * m.wind * 1.6;
            let f = [push[0] + mid[0] * gust, push[1] + if runs { PULL } else { PULL * 0.6 } + (mid[1] - 0.2) * gust];
            let stiff = b.of.row().flow.map_or(1., |f| 0.6 + f.stands);
            let holds = if runs { HOLDS * stiff / r } else { CLINGS * (0.6 + 1.2 * (self.out(b.at[0], b.at[1]) - b.loose).max(0.)) };
            let fast = over(b.v);
            if fast < 2. && over(f) <= holds { b.v = [0.; 2]; return true; }
            let way = if fast < 2. { f.map(|c| c / over(f).max(1.)) } else { b.v.map(|c| c / fast) };
            let drag = if runs { 3.4 * stiff } else { 2.2 };
            for c in 0..2 { b.v[c] += (f[c] - way[c] * holds * SLIDES - b.v[c] * drag) * STEP; }
            // What holds it can stop it, and not turn it round.
            if fast >= 2. && over(f) < holds * SLIDES && b.v[0] * way[0] + b.v[1] * way[1] <= 0. { b.v = [0.; 2]; }
            if runs && fast > 6. {
                // It goes where it is wet already.
                let wet = |dx: f32| { let (x, y) = (b.at[0] + dx, b.at[1] + r + 1.); if x < 0. || y < 0. || x >= w || y >= h { 0. } else { self.wet[y as usize * self.w + x as usize] as f32 } };
                let lean = (wet(r + 1.) - wet(-r - 1.)) / 255.;
                b.v[0] += lean * 90. * STEP * 4.;
                let (x, y) = (b.at[0] as usize, b.at[1] as usize);
                for x in x.saturating_sub(r as usize / 2)..=(x + r as usize / 2).min(self.w - 1) { let i = y.min(self.h - 1) * self.w + x; self.wet[i] = 255; self.dew[i] = 0; }
                self.damp = 255;
                b.ran += fast * STEP;
                if b.ran > 5. + 2. * r && b.much > 5. {
                    b.ran = 0.;
                    let bit = (b.much * 0.09).clamp(0.8, 3.);
                    b.much -= bit;
                    left.push(Body { much: bit, at: [b.at[0], b.at[1] - r], v: [0.; 2], ran: 0., loose: 0., ..*b });
                }
            }
            for c in 0..2 { b.at[c] += b.v[c] * STEP; }
            b.at[0] > -r && b.at[1] > -r && b.at[0] < w + r && b.at[1] < h + r
        });
        all.extend(left);
        all.truncate(BODIES);
        self.bodies = all;
        self.meets();
        if self.damp > 0 { self.damp = self.damp.saturating_sub(3); for v in &mut self.wet { *v = v.saturating_sub(3); } }
        self.mists(m);
        self.freezes(m);
        self.wells(m, push);
        for c in 0..2 { self.swings[c] += (push[c] * 0.55 - self.hangs[c] * SITS.0 - self.swings[c] * SITS.1) * STEP; self.hangs[c] = (self.hangs[c] + self.swings[c] * STEP).clamp(-SITS.2, SITS.2); }
        if m.still { (self.hangs, self.swings) = ([0.; 2], [0.; 2]); }
    }
    /// A drop that touches another is one with it: all there was of both, and going as fast as both together did. Dry grains go into it.
    fn meets(&mut self) {
        self.whose.fill(0);
        self.bodies.sort_unstable_by(|a, b| b.runs().cmp(&a.runs()).then(b.much.total_cmp(&a.much)));
        for k in 0..self.bodies.len() {
            let b = self.bodies[k];
            let (x, y) = (b.at[0] as i32, b.at[1] as i32);
            if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { continue; }
            let had = self.whose[y as usize * self.w + x as usize];
            if had > 0 {
                let a = &mut self.bodies[had as usize - 1];
                let k_ = b.much / (a.much + b.much);
                if !b.runs() || b.of == a.of || b.much < a.much {
                    a.v = [a.v[0] + (b.v[0] - a.v[0]) * k_, a.v[1] + (b.v[1] - a.v[1]) * k_];
                    a.at = [a.at[0] + (b.at[0] - a.at[0]) * k_, a.at[1] + (b.at[1] - a.at[1]) * k_];
                    // A little of what is not clear is seen in much that is.
                    let shows = (b.much * b.thick / (a.much * a.thick + b.much * b.thick).max(0.01)).clamp(0., 1.);
                    a.rgb = mixed(a.rgb, b.rgb, shows);
                    a.thick = (a.thick + (b.thick - a.thick) * k_.sqrt()).clamp(0., 1.);
                    a.warm += (b.warm - a.warm) * k_;
                    a.much += b.much;
                    self.bodies[k].much = 0.;
                    continue;
                }
            }
            if !b.runs() { continue; }
            let r = b.wide() as i32;
            for y in (y - r).max(0)..=(y + r).min(self.h as i32 - 1) { for x in (x - r).max(0)..=(x + r).min(self.w as i32 - 1) { let i = y as usize * self.w + x as usize; if self.whose[i] == 0 { self.whose[i] = k as u16 + 1; } } }
        }
        self.bodies.retain(|b| b.much > 0.);
    }
    /// It gathers from the air on what is cold, thickest far out, and runs together into drops where there is enough of it.
    fn mists(&mut self, m: &Moves) {
        self.misty = m.mist >= 0.01 || m.breath >= 0.01 || self.misty && self.dew.iter().any(|d| *d > 0);
        if !self.misty { return; }
        let (ox, oy) = turn(self.turn % 16, 2);
        for y in (oy..self.h).step_by(4) { for x in (ox..self.w).step_by(4) {
            let i = y * self.w + x;
            let low = (y as f32 / self.h as f32 * 1.8 - 0.9).max(0.);
            let to = ((m.mist * (0.2 + 1.1 * self.out(x as f32, y as f32)) + m.breath * low) * 255.).min(255.) as i32;
            let had = self.dew[i] as i32;
            self.dew[i] = if self.wet[i] > 0 { 0 } else { (had + (to - had).clamp(-25, 39)) as u8 };
            if self.dew[i] > 170 { self.runs_off += 0.004; }
            if self.dew[i] > 170 && self.runs_off >= 1. {
                self.runs_off -= 1.;
                let mut took = 0.;
                for y in y.saturating_sub(2)..(y + 3).min(self.h) { for x in x.saturating_sub(2)..(x + 3).min(self.w) { let d = &mut self.dew[y * self.w + x]; took += *d as f32 / 255.; *d = 0; } }
                self.lands(Stuff::Water, water(), took * 0.35, 0., [x as f32, y as f32], [0.; 2]);
            }
        } }
    }
    /// Rime grows from the edge inwards, out of the vapour before the eye. Whatever freezes has taken it from beside it, so a tip that
    /// reaches further gets more: it grows in needles and not in a sheet. What thaws of it runs down.
    fn freezes(&mut self, m: &Moves) {
        let (w, h, to) = (self.w, self.h, (m.rime * 0.3 * (self.w * self.h) as f32) as usize);
        if to == 0 && self.frozen == 0 { return; }
        if self.frozen > to + 30 || m.warm > 6. {
            let (ox, oy) = turn(self.turn % 64, 3);
            for y in (oy..h).step_by(8) { for x in (ox..w).step_by(8) {
                let i = y * w + x;
                let n = (y.saturating_sub(1)..(y + 2).min(h)).flat_map(|y| (x.saturating_sub(1)..(x + 2).min(w)).map(move |x| y * w + x)).filter(|j| self.ice[*j]).count();
                if !self.ice[i] || n > 7 { continue; }
                (self.ice[i], self.took[i]) = (false, 0.);
                self.frozen -= 1;
                self.thaws += 0.3;
                if self.thaws >= 2.5 { self.lands(Stuff::Water, water(), self.thaws, 0., [x as f32, y as f32], [0.; 2]); self.thaws = 0.; }
            } }
            return;
        }
        if self.frozen >= to { return; }
        let (comes, evens, bare, makes) = RIMES;
        let had = self.steam.clone();
        for y in 0..h { for x in 0..w {
            let i = y * w + x;
            if self.ice[i] { self.steam[i] = 0.; continue; }
            let beside = [if y > 0 { i - w } else { i }, if y + 1 < h { i + w } else { i }, if x > 0 { i - 1 } else { i }, if x + 1 < w { i + 1 } else { i }];
            let v = had[i] + (beside.iter().map(|j| had[*j]).sum::<f32>() * 0.25 - had[i]) * evens + comes * m.rime * self.out(x as f32, y as f32);
            let holds = if beside.iter().any(|j| self.ice[*j]) { 0.5 } else if beside.contains(&i) { bare * 0.5 } else { 0. };
            self.steam[i] = v * (1. - holds);
            self.took[i] += v * holds;
        } }
        for i in 0..w * h { if self.took[i] > makes && !self.ice[i] && self.frozen < to { self.ice[i] = true; self.frozen += 1; } }
    }
    /// Tears stand along the lower lid. They are water, and swing to and fro in it.
    fn wells(&mut self, m: &Moves, push: [f32; 2]) {
        let n = self.tears.len();
        if m.tears < 0.02 && self.tears.iter().all(|t| t[0] < 0.05) { return; }
        let mid = n as f32 * 0.5;
        let level = m.tears * 13.;
        for i in 0..n {
            let side = (i as f32 - mid) / mid;
            let at = |k: usize| self.tears[k][0];
            let bow = at(i.saturating_sub(1)) + at((i + 1).min(n - 1)) - 2. * at(i);
            let to = level * (0.45 + 0.9 * side * side);
            self.tears[i][1] += (bow * 210. + (to - at(i)) * 16. + side * push[0] * level * 0.03 - self.tears[i][1] * 1.6) * STEP;
        }
        for t in &mut self.tears { t[0] += t[1] * STEP; if t[0] < 0. { *t = [0., t[1].max(0.)]; } if t[0] > 34. { *t = [34., 0.]; } }
    }

    /// Something else is worn, or some of it is gone.
    pub fn wears(&mut self, brow: Brow) {
        let same = brow.bits.len() == self.brow.bits.len() && brow.bits.iter().zip(&self.brow.bits).all(|(a, b)| a.to == b.to);
        self.brow = brow;
        if !same { self.sets(); } else { self.plates(); }
    }
    pub fn brow(&self) -> &Brow { &self.brow }
    /// Which grain of what is worn is before each pixel: it is seen from the inside, so near that its middle is open and the rest lies round it.
    fn sets(&mut self) {
        self.rim.clear();
        self.plate.clear();
        if self.brow.bits.is_empty() || self.w == 0 { return; }
        // Straight ahead is the middle, and what is to the side of the face is as far out as it is to the side.
        let flat: Vec<[f32; 2]> = self.brow.bits.iter().map(|b| { let far = b.to[1].hypot(b.to[2]).max(0.001); let k = far.atan2(b.to[0]) / far; [b.to[1] * k, -b.to[2] * k] }).collect();
        let (w, h) = (self.w as f32, self.h as f32);
        let wide = self.w + 2 * OVER;
        for y in 0..self.h + 2 * OVER { for x in 0..wide {
            // By twos: its steps are as large as its grains deserve, and there are fewer to ask about.
            if y % 2 == 1 { self.rim.push(self.rim[(y - 1) * wide + x]); continue; }
            if x % 2 == 1 { self.rim.push(self.rim[y * wide + x - 1]); continue; }
            let s = [(x as f32 + 1. - OVER as f32) / w * 2. - 1., (y as f32 + 1. - OVER as f32) / h * 2. - 1.];
            let nose = 0.1 * self.brow.hard * (-s[0] * s[0] * 110.).exp() + 0.05 * s[0] * s[0];
            let open = [0.93, if s[1] < 0. { 0.83 - nose } else { 0.97 }];
            let into = ((s[0] / open[0]).powi(6) + (s[1] / open[1]).powi(6)).powf(1. / 6.);
            if into < 1. { self.rim.push(0); continue; }
            let len = over(s).max(0.001);
            let far = 0.85 + (into - 1.) * 1.2;
            let p = [s[0] / len * far, s[1] / len * far];
            let (k, _) = flat.iter().enumerate().map(|(i, f)| (i, (f[0] - p[0]).abs().max((f[1] - p[1]).abs()))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.));
            self.rim.push(k as u16 + 1);
        } }
        self.plates();
    }
    /// What each pixel of the rim looks like, which stays until a grain goes. Each grain is a block: light on the edge that is turned
    /// to the lamp below, dark in the joint over it.
    fn plates(&mut self) {
        let (wide, high) = ((self.w + 2 * OVER) as i32, (self.h + 2 * OVER) as i32);
        self.plate = (0..self.rim.len() as i32).map(|i| {
            let (x, y) = (i % wide, i / wide);
            let at = |dx: i32, dy: i32| { let k = self.rim[((y + dy).clamp(0, high - 1) * wide + (x + dx).clamp(0, wide - 1)) as usize]; (k > 0 && self.brow.bits[k as usize - 1].held).then(|| k - 1) };
            let Some(k) = at(0, 0) else { return [0; 4] };
            let (under, beside, above) = (at(0, 1), at(if x < wide / 2 { 1 } else { -1 }, 0), at(0, -1));
            let lit = if under.is_none() || beside.is_none() { 1.25 } else if above != Some(k) || at(-1, 0) != Some(k) { 0.2 } else if under != Some(k) || beside != Some(k) { 0.62 } else { 0.43 };
            let [r, g, b] = self.brow.bits[k as usize].rgb.map(|c| (c as f32 * lit).clamp(0., 255.) as u8);
            [r, g, b, 255]
        }).collect();
    }
    /// The grain of what is worn that is before a pixel, if there is one and it is still there.
    fn worn(&self, x: usize, y: usize) -> Option<u16> {
        if self.rim.is_empty() { return None; }
        let at = |v: usize, by: f32| (v as i32 + OVER as i32 - by.round() as i32).max(0) as usize;
        let (x, y) = (at(x, self.hangs[0]), at(y, self.hangs[1]));
        if x >= self.w + 2 * OVER || y >= self.h + 2 * OVER { return None; }
        let k = self.rim[y * (self.w + 2 * OVER) + x];
        (k > 0 && self.brow.bits[k as usize - 1].held).then(|| k - 1)
    }

    /// Both pictures anew. A pixel is of one colour, of three or four that its stuff has, and has a hard edge.
    pub fn draws(&mut self) {
        self.look.fill([0; 4]);
        self.bend.fill([128, 128, 0, 0]);
        let (w, h) = (self.w, self.h);
        let shade = |rgb: [f32; 3], k: f32| rgb.map(|c| (c * k).clamp(0., 255.) as u8);
        if self.misty || self.damp > 0 || self.frozen > 0 { for i in 0..w * h {
            let (x, y) = (i % w, i / w);
            if self.dew[i] > 26 + bead(x, y) { self.look[i] = [172, 184, 190, 74]; self.bend[i][3] = 255; }
            if self.wet[i] > 0 { self.bend[i] = [128, 136, 0, 0]; self.look[i] = [0; 4]; }
            if self.ice[i] {
                // Thick where there is ice all round it, and it bends what is behind it the way it slopes.
                let lone = |j: usize| !self.ice.get(j).copied().unwrap_or(true);
                let (over, under, left, right) = (lone(i.wrapping_sub(w)), lone(i + w), x > 0 && lone(i - 1), x + 1 < w && lone(i + 1));
                let edge = over || under;
                let [r, g, b] = shade([176., 210., 232.], if edge { 1.1 } else if left || right { 0.96 } else { 0.76 });
                self.look[i] = [r, g, b, if edge { 225 } else { 150 }];
                self.bend[i] = [128 + if right { 16 } else { 0 } - if left { 16 } else { 0 }, 124, if over && left && right { 150 } else { 0 }, 255];
            }
        } }
        for b in &self.bodies {
            let r = b.wide();
            let hot = ((b.warm - 300.) / 500.).clamp(0., 1.);
            if !b.runs() {
                // A grain, or a few in a lump.
                let n = b.much.sqrt().ceil().max(1.) as i32;
                for k in 0..(b.much.round().max(1.) as i32).min(n * n) {
                    let (x, y) = (b.at[0] as i32 + k % n, b.at[1] as i32 + k / n);
                    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { continue; }
                    let i = y as usize * w + x as usize;
                    let [r, g, c] = shade(b.rgb, 0.95 - 0.18 * (k / n) as f32);
                    self.look[i] = [r, g, c, 255]; self.bend[i] = [128, 128, (hot * 255.) as u8, if hot > 0. { GLOWS } else { 255 }];
                }
                continue;
            }
            // Drawn out along the way it goes, and heavy at its lower end.
            let fast = over(b.v);
            let way = if fast > 4. { b.v.map(|c| c / fast) } else { [0., 1.] };
            let long = 1.12 + (fast / 90.).min(0.9);
            let reach = (r * long).ceil() as i32 + 1;
            for y in (b.at[1] as i32 - reach).max(0)..=(b.at[1] as i32 + reach).min(h as i32 - 1) { for x in (b.at[0] as i32 - reach).max(0)..=(b.at[0] as i32 + reach).min(w as i32 - 1) {
                let d = [x as f32 + 0.5 - b.at[0], y as f32 + 0.5 - b.at[1]];
                let (along, across) = ((d[0] * way[0] + d[1] * way[1]) / long, d[0] * way[1] - d[1] * way[0]);
                let thin = r * (1. + 0.28 * (along / r).clamp(-1., 0.7)) / long.sqrt();
                let q = ((along / r).powi(2) + (across / thin).powi(2)).sqrt();
                if q > 1. && (x != b.at[0] as i32 || y != b.at[1] as i32) { continue; }
                let i = y as usize * w + x as usize;
                let lit = (d[0] + d[1]) / r.max(1.);
                let k = if q > 0.72 && lit > 0.2 { 0.62 } else if lit < -0.55 { 1.3 } else { 1. };
                let [cr, g, c] = shade(b.rgb, k);
                let edge = q > 0.72 && lit > 0. && r > 1.6;
                self.look[i] = [cr, g, c, ((b.thick * 0.82 + if edge { 0.5 } else { 0.1 }).min(0.95) * 255.) as u8];
                // Through a drop the world is upside down.
                let bends = |v: f32| (128. - (v * 1.9).round().clamp(-14., 14.) * 8.) as u8;
                let spark = r > 1.4 && (d[0] / r + 0.42).abs() < 0.5 / r + 0.08 && (d[1] / r + 0.45).abs() < 0.5 / r + 0.08;
                self.bend[i] = [bends(d[0]), bends(d[1]), if hot > 0. { (hot * 255.) as u8 } else if spark { 190 } else { 0 }, if hot > 0. { GLOWS } else { 255 }];
            } }
        }
        for x in 0..w {
            let high = self.tears.get(x / WELL).map_or(0., |t| t[0]) as usize;
            for up in 0..high.min(h) { let i = (h - 1 - up) * w + x; let top = up + 1 == high; self.look[i] = [150, 176, 190, if top { 90 } else { 26 }]; self.bend[i] = [128 + 8 * ((up + x / 3) % 3) as u8, (128 + 8 * (high - up).min(12)) as u8, if top && x % 7 < 3 { 130 } else { 0 }, 255]; }
        }
        if self.plate.is_empty() { return; }
        let wide = w + 2 * OVER;
        let [dx, dy] = self.hangs.map(|v| (OVER as i32 - v.round() as i32).clamp(0, 2 * OVER as i32) as usize);
        for y in 0..h {
            let from = &self.plate[(y + dy) * wide + dx..][..w];
            for (x, c) in from.iter().enumerate() { if c[3] > 0 { self.look[y * w + x] = *c; self.bend[y * w + x] = [128, 128, 0, 255]; } }
        }
    }
}
/// The rows of a picture that are not as they were when they were last asked for, from the first to the last of them. From now on `had` is what
/// is there now. Most of what lies on an eye lies still.
pub fn news(had: &mut Vec<[u8; 4]>, now: &[[u8; 4]], w: usize) -> std::ops::Range<usize> {
    if had.len() != now.len() { *had = now.to_vec(); return 0..now.len() / w; }
    let other = |(a, b): (&[[u8; 4]], &[[u8; 4]])| a != b;
    let Some(from) = had.chunks_exact(w).zip(now.chunks_exact(w)).position(other) else { return 0..0 };
    let to = had.chunks_exact(w).zip(now.chunks_exact(w)).rposition(other).unwrap_or(from) + 1;
    had[from * w..to * w].copy_from_slice(&now[from * w..to * w]);
    from..to
}
/// How much a fluid colours what is seen through it: water hardly, blood altogether.
pub fn colours(rgb: [u8; 3]) -> f32 {
    let (lo, hi) = (rgb.into_iter().min().unwrap_or(0) as f32, rgb.into_iter().max().unwrap_or(0).max(1) as f32);
    ((1. - lo / hi - 0.52) / 0.15).clamp(0., 1.)
}
pub fn water() -> [f32; 3] { Stuff::Water.row().flow.map_or([90., 130., 150.], |f| f.rgb.map(|c| c as f32)) }

#[cfg(test)]
mod tests {
    use super::*;
    fn pane() -> Pane { let mut p = Pane::default(); p.fits((1280, 720)); p }
    fn runs(p: &mut Pane, m: Moves, secs: f32) { for _ in 0..(secs * 60.) as u32 { p.goes(&m, STEP); } }
    fn drop(p: &mut Pane, of: Stuff, much: f32, at: [f32; 2]) { p.lands(of, [90.; 3], much, 0., at, [0.; 2]); }

    /// The card has the whole picture though only the rows that changed are sent, and nothing at all is sent of what lies still.
    #[test]
    fn only_what_changed_is_sent_and_it_is_the_same_picture() {
        let mut p = pane();
        let (mut had, mut card, mut sent) = (vec![], vec![[9; 4]; p.w * p.h], 0);
        p.splash(Stuff::Blood, [150., 20., 20.], 0.9, 400., 0.);
        p.splash(Stuff::Stone, [90.; 3], 1., 200., 0.3);
        for k in 0..400 {
            p.goes(&Moves { mist: if (100..200).contains(&k) { 0.6 } else { 0. }, rime: if k > 300 { 0.3 } else { 0. }, ..Default::default() }, STEP);
            p.draws();
            let rows = news(&mut had, &p.look, p.w);
            sent += rows.len();
            card[rows.start * p.w..rows.end * p.w].copy_from_slice(&p.look[rows.start * p.w..rows.end * p.w]);
            assert!(card == p.look, "step {k}");
        }
        assert!(sent < 400 * p.h, "{sent}");
        assert_eq!(news(&mut had, &p.look, p.w), 0..0);
    }

    /// A small drop hangs where it is and a heavy one runs down, slower the thicker it is, and leaves some of itself behind.
    #[test]
    fn a_drop_runs_when_it_is_heavy_enough() {
        let after = |of, much| { let mut p = pane(); drop(&mut p, of, much, [160., 20.]); runs(&mut p, Moves::default(), 0.8); p };
        let (small, water, blood) = (after(Stuff::Water, 4.), after(Stuff::Water, 40.), after(Stuff::Blood, 40.));
        assert_eq!(small.bodies[0].at, [160., 20.]);
        assert!(water.bodies[0].at[1] > blood.bodies[0].at[1] && blood.bodies[0].at[1] > 24., "{} {}", water.bodies[0].at[1], blood.bodies[0].at[1]);
        assert!(water.bodies.len() > 1 && water.bodies[0].much < 40.);
    }
    /// A head thrown to the right leaves what is on it behind, on the left; one that turns gently does not shake off a grain of dust.
    #[test]
    fn a_thrown_head_throws_what_is_on_it() {
        for of in [Stuff::Water, Stuff::Stone] {
            let mut p = pane();
            drop(&mut p, of, 3., [160., 90.]);
            for _ in 0..10 { p.goes(&Moves { jolt: [2., 0.], ..Default::default() }, STEP); }
            assert_eq!(p.bodies[0].at, [160., 90.], "{of:?}");
            for _ in 0..8 { p.goes(&Moves { jolt: [45., 0.], ..Default::default() }, STEP); }
            assert!(p.bodies[0].at[0] < 155., "{of:?} at {:?}", p.bodies[0].at);
        }
    }
    /// Two that touch are one, with all there was of both and as fast as both together were.
    #[test]
    fn drops_that_meet_keep_what_they_had() {
        let mut p = pane();
        p.lands(Stuff::Water, [90.; 3], 30., 0., [100., 90.], [60., 0.]);
        p.lands(Stuff::Blood, [90., 10., 10.], 10., 1., [101., 90.], [-20., 0.]);
        p.meets();
        assert_eq!(p.bodies.len(), 1);
        let b = p.bodies[0];
        assert!((b.much - 40.).abs() < 1e-3 && (b.v[0] - 40.).abs() < 1e-3 && b.thick > 0.2 && b.rgb[1] < 40., "{b:?}");
    }
    /// Snow is a grain until the face has warmed it, and a drop from then on; slag goes the other way.
    #[test]
    fn a_face_melts_snow() {
        let mut p = pane();
        drop(&mut p, Stuff::Ice, 9., [160., 40.]);
        drop(&mut p, Stuff::Slag, 9., [60., 40.]);
        assert!(!p.bodies[0].runs() && p.bodies[1].runs());
        runs(&mut p, Moves::default(), 0.3);
        assert!(p.bodies.iter().any(|b| b.of == Stuff::Ice));
        runs(&mut p, Moves::default(), 6.);
        assert!(p.bodies.iter().all(|b| b.of != Stuff::Ice && b.of != Stuff::Slag) && p.bodies.iter().any(|b| b.of == Stuff::Water), "{:?}", p.bodies);
    }
    /// A lid takes what it meets down with it, and most of that right off the eye. What slips under it stays.
    #[test]
    fn a_lid_pushes_what_it_meets() {
        let mut p = pane();
        for k in 0..60 { drop(&mut p, Stuff::Stone, 1., [20. + k as f32 * 4., 60.]); }
        let had = p.bodies.len();
        for k in 1..=5 { p.goes(&Moves { lid: k as f32 / 5., ..Default::default() }, STEP); }
        let (stay, low) = (p.bodies.iter().filter(|b| b.at[1] < 70.).count(), p.bodies.iter().filter(|b| b.at[1] > 70.).count());
        assert!(stay > 0 && stay < had / 2 && low > 0 && stay + low < had, "{stay} stay and {low} went down, of {had}");
    }
    /// Any window gets a pane that fits the picture it is kept in, and one can be drawn on it.
    #[test]
    fn every_window_has_a_pane_that_fits() {
        let mut w = gem_core::World::lab(5);
        w.lab_gear(0., true, false);
        assert!(w.player.gear.brow().hard > 0.);
        for size in [(0, 0), (1, 1), (320, 100), (390, 844), (844, 390), (1080, 2400), (1280, 720), (1366, 768), (5120, 1440), (7680, 4320), (200, 4000), (4000, 200)] {
            assert!(Pane::dot(size) > 0, "{size:?}");
            let mut p = Pane::default();
            p.fits(size);
            assert!(p.w <= MOST.0 && p.h <= MOST.1, "{size:?} makes {} x {}", p.w, p.h);
            p.wears(w.player.gear.brow());
            p.splash(Stuff::Blood, [90.; 3], 1., 300., 0.);
            runs(&mut p, Moves { mist: 0.5, rime: 0.5, tears: 1., ..Default::default() }, 0.5);
            p.draws();
        }
    }
    /// What is thrown at a face leaves the middle clearer than the rest, and no two grains of it lie in one place.
    #[test]
    fn a_splash_keeps_the_middle_clear() {
        let mut p = pane();
        p.splash(Stuff::Stone, [120.; 3], 1., 900., 0.);
        let inner = p.bodies.iter().filter(|b| p.out(b.at[0], b.at[1]) == 0.).count();
        let area = (0..p.w * p.h).filter(|i| p.out((i % p.w) as f32, (i / p.w) as f32) == 0.).count() as f32 / (p.w * p.h) as f32;
        assert!(inner > 0 && (inner as f32) < p.bodies.len() as f32 * area * 0.7, "{inner} of {} in {area} of it", p.bodies.len());
        let places: std::collections::BTreeSet<_> = p.bodies.iter().map(|b| (b.at[0] as i32, b.at[1] as i32)).collect();
        assert!(places.len() * 10 > p.bodies.len() * 9, "{} places for {}", places.len(), p.bodies.len());
    }
    /// Rime stands in needles: a little way in from the edge there is ice and none by turns.
    #[test]
    fn rime_grows_in_needles() {
        let mut p = pane();
        runs(&mut p, Moves { rime: 0.6, ..Default::default() }, 6.);
        let row = 8 * p.w;
        let (ice, starts) = (row..row + p.w).fold((0, 0), |(n, s), i| (n + p.ice[i] as u32, s + (p.ice[i] && !p.ice[i - 1]) as u32));
        assert!(starts > 20 && ice < p.w as u32 * 4 / 5, "{ice} frozen in {starts} needles");
    }
    /// However much there is, there is no more than there is room for; and rime that thaws is water.
    #[test]
    fn rime_thaws_into_drops() {
        let mut p = pane();
        runs(&mut p, Moves { rime: 0.6, ..Default::default() }, 6.);
        let had = p.frozen;
        assert!(had > 800 && p.bodies.is_empty(), "{had}");
        runs(&mut p, Moves { warm: 10., ..Default::default() }, 2.);
        assert!(p.frozen < had && p.bodies.iter().any(|b| b.of == Stuff::Water));
        p.splash(Stuff::Stone, [120.; 3], 1., 1e6, 0.);
        assert!(p.bodies.len() <= BODIES);
        p.draws();
    }
}
