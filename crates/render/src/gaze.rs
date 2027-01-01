//! What is between the player and the world: lids that blink, what is worn over the face, and whatever has landed there. It is read off the
//! world and decides nothing in it. This says what gets there and when; what it does once it is there is in pane.rs, and that goes by its
//! stuff: here too no kind is named. What flies off something flies on into an eye, what hangs in the air settles there, rain falls on it.
//!
//! Whoever has more in their eyes blinks more often. Nobody blinks of themselves while a blow is on its way to them.

use crate::pane::{Moves, Pane, colours, water};
use gem_core::flakes::{EVERY_WAY, Flakes, How};
use gem_core::smoke::{HANGS, KINDS, airs, only_air};
use gem_core::tuning::EYE_H;
use gem_core::wounds::Ail;
use gem_core::{Ev, Event, Mode, World};
use gem_matter::{Figure, Stuff, anatomy, bank::sears};

/// So many rows of numbers go to the shaders: see `gaze` in `common.wgsl`.
pub const ROWS: usize = 3;
/// Seconds a lid takes to fall, stays down and takes to rise.
const LID: [f32; 3] = [0.06, 0.03, 0.15];
/// Seconds between two blinks of a clean eye and of one full of grit; and the least between two that something makes happen.
const APART: (f32, f32) = (5.6, 1.3);
const REFLEX: f32 = 0.45;
/// How far off, in tiles, what flies still gets into an eye, and how much further for each tile a second; the most of that; how many grains
/// of it fill one; and how near a blow holds the lids up.
const REACH: (f32, f32, f32) = (1.3, 0.45, 4.5);
const FILLS: f32 = 30.;
const WARY: f32 = 3.2;
/// How many pixels an eye full of something has of it, if that runs, and if it does not.
const FULL: (f32, f32) = (3200., 2600.);
/// What comes back from a cut, if it were made at no distance at all.
const SPATTER: f32 = 0.4;
/// Pixels that the air over a whole fire rises in a second.
const RISES_IN: f32 = 24.;
/// How high what is thrown up goes, for the square of its speed.
const RISES: f32 = 0.055;
/// How far the lids hang of somebody who is ill or has one heart left.
const TIRED: f32 = 0.16;
/// Shares lost in a second: sting, what a flash left, mist and rime.
const FADES: [f32; 4] = [0.45, 0.8, 0.5, 0.2];
/// Less than this of anything is not to be seen, and not drawn. It is kept all the same: rain comes a little at a time.
const SEEN: f32 = 0.004;
/// Pixels a second that a head turning by a radian a second is worth, and one that is carried along by a tile a second; and how soon a turn
/// is felt.
const THROWS: (f32, f32) = (17., 22.);
const FELT: f32 = 26.;

pub struct Seen<'a> {
    pub world: Option<&'a World>, pub events: &'a [Event], pub eye: [f32; 3], pub fwd: [f32; 3], pub dt: f32,
    /// The player wants this; and a menu is open: what is there stays, and the lids are up.
    pub on: bool, pub rests: bool, /// Nothing is to stir; no light is to come and go; and what hides is to hide less.
    pub still: bool, pub steady: bool, pub plain: bool, /// A picture is taken: no blink is to hide what it is of.
    pub stares: bool,
}

#[derive(Default)]
pub struct Gaze {
    pane: Pane,
    /// 0 to 1 each. `mist` and `rime` are how much of them there is to be: how much there is, is on the pane.
    mist: f32, rime: f32, sting: f32, after: f32, heat: f32, after_rgb: [f32; 3], /// How far the air over a fire has risen before them, in pixels.
    risen: f32,
    /// Pixels that have come, of each kind that hangs in the air and then of rain and snow, and do not make a grain yet.
    owed: [f32; KINDS + 2], /// Every other one comes down from the edge of what is worn.
    drips: bool,
    /// Seconds into a blink, if there is one; seconds since the last; how many there have been.
    lid: Option<f32>, since: f32, blinks: u32,
    worn: Option<(Figure, u32)>,
    /// Where the head was and which way it was turned; how fast it went, as it is felt.
    was: Option<([f32; 2], [f32; 3])>, went: [f32; 2], breath: f32, effort: f32,
}

/// How far a lid is down, so long after it began to fall. None when it is up again.
fn lid(t: f32) -> Option<f32> {
    let ease = |k: f32| k * k * (3. - 2. * k);
    if t < LID[0] { Some(ease(t / LID[0])) } else if t < LID[0] + LID[1] { Some(1.) } else if t < LID.iter().sum() { Some(1. - ease((t - LID[0] - LID[1]) / LID[2])) } else { None }
}
fn plain(rgb: [u8; 3]) -> [f32; 3] { rgb.map(|c| c as f32) }

impl Gaze {
    fn hard(&self) -> f32 { self.pane.brow().shut * self.pane.brow().hard }
    /// So much of a stuff gets there, 0 to 1, from one side or the other.
    fn lands(&mut self, of: Stuff, rgb: [u8; 3], how: How, much: f32, from: f32) {
        // A helmet keeps most of it out.
        let much = much * (1. - 0.45 * self.hard());
        if much <= 0. { return; }
        if how == How::Glowing || sears(of) { self.sting = (self.sting + much * 0.6).min(1.); self.flinches(); }
        if let Some(f) = of.row().flow { self.pane.splash(of, plain(f.rgb), colours(f.rgb), much * FULL.0, from); }
        else { self.pane.splash(of, plain(rgb), 1., much * FULL.1 * if how == How::Glowing { 0.12 } else { 1. }, from); self.sting = (self.sting + much * 0.5).min(1.); }
        if much > 0.12 { self.flinches(); }
    }
    /// The lids fall by themselves, if they have not just done so.
    fn flinches(&mut self) { if self.lid.is_none() && self.since > REFLEX { self.falls(); } }
    fn falls(&mut self) { self.lid = Some(0.); self.since = 0.; self.blinks = self.blinks.wrapping_add(1); }
    fn flash(&mut self, rgb: [f32; 3], much: f32) { if much > self.after { (self.after, self.after_rgb) = (much.min(1.), rgb); } }

    fn hears(&mut self, e: &Event, s: &Seen) {
        let (dx, dy) = (e.x - s.eye[0], e.y - s.eye[1]);
        let d = (dx * dx + dy * dy).sqrt();
        let near = |r: f32| (1. - d / r).max(0.);
        // How squarely it is looked at, and how far to the right it is.
        let ahead = if d < 0.4 { 1. } else { ((dx * s.fwd[0] + dy * s.fwd[1]) / d).max(0.) };
        let from = (dy * s.fwd[0] - dx * s.fwd[1]) / d.max(0.3);
        let k = if s.plain { 0.5 } else { 1. };
        match e.kind {
            Ev::Off => if let Some(f) = Flakes::of(e.cells) {
                // Little of what flies away from somebody gets into their eyes, and what lies low has to be thrown up as high as they are.
                let to = if e.n >= EVERY_WAY || d < 0.6 { 0.6 } else { (0.35 - 0.65 * (dx * e.n.cos() + dy * e.n.sin()) / d).max(0.12) };
                let up = ((e.h + f.up * f.up * RISES) / EYE_H).min(1.).powi(2);
                self.lands(f.of, f.rgb, f.how, k * near((REACH.0 + REACH.1 * f.speed).min(REACH.2)) * to * up * (0.25 + 0.75 * ahead) * (f.lost as f32 / FILLS).min(1.), from);
            },
            // Whoever is cut close by bleeds what they bleed, and some of it comes back along the blade.
            Ev::Hit if e.n > 0. => {
                let runs = s.world.and_then(|w| w.mobs.iter().find(|m| (m.x - e.x).hypot(m.y - e.y) < 0.4)).and_then(|m| anatomy(m.figure()).bleeds);
                if let Some(of) = runs { self.lands(of, [128; 3], How::Broken, k * SPATTER * near(2.4) * ahead * (0.6 + 0.2 * e.n).min(1.), from); }
            }
            Ev::Drip if e.h > 0.3 && d < 0.4 => if let Some(of) = Stuff::ALL.get(e.cells as usize) { self.lands(*of, [128; 3], How::Broken, k * 0.05, 0.); },
            Ev::Splash => self.lands(Stuff::Water, [128; 3], How::Broken, k * 0.12 * near(1.2) * e.n.clamp(0., 1.), from),
            Ev::Quench => self.mist = (self.mist + 0.45 * near(2.5)).min(1.),
            Ev::Hurt if d < 3. => { self.sting = self.sting.max(0.25); self.flinches(); }
            Ev::Cough if d < 0.6 => { self.sting = (self.sting + 0.4).min(1.); self.flinches(); }
            Ev::Boom | Ev::Flash if d < 8. => { self.flash([1., 0.62, 0.25], ahead * near(8.)); if near(8.) > 0.4 { self.flinches(); } }
            Ev::Arc | Ev::EtherShot if d < 6. => self.flash([0.2, 1., 0.85], 0.8 * ahead * near(6.)),
            Ev::WallFall | Ev::RoofFall if near(5.) > 0.3 => self.flinches(),
            _ => {}
        }
    }

    /// So many pixels more of something settle there, as grains of about `each`.
    fn comes(&mut self, k: usize, of: Stuff, rgb: [f32; 3], thick: f32, much: f32, each: f32, over: bool) {
        self.owed[k] += much;
        while self.owed[k] > 0. {
            self.owed[k] -= each;
            self.drips = !self.drips;
            self.pane.settles(of, rgb, thick, each, over && self.drips);
        }
    }

    /// What the air, the weather and the fires about them do in so many seconds.
    fn weathers(&mut self, w: &World, s: &Seen) {
        let (dt, (x, y)) = (s.dt, (s.eye[0], s.eye[1]));
        let open = (1. - 0.5 * self.hard()) * if s.plain { 0.5 } else { 1. };
        let mut damp: f32 = 0.;
        for (k, thick) in w.before_eyes(x, y, s.eye[2]).into_iter().enumerate().filter(|a| a.1 > 0.) {
            let (a, of) = (airs(k), HANGS[k]);
            self.sting = (self.sting + thick * a.chokes * 1.1 * open * dt).min(1.);
            if of.row().flow.is_some() { damp = damp.max(thick * a.hides * 1.6); }
            if !only_air(of) && of != Stuff::Water { let run = of.row().flow; self.comes(k, of, plain(a.rgb), run.map_or(1., |f| colours(f.rgb)), thick * a.hides * open * dt * FULL.1 * if run.is_some() { 0.15 } else { 0.9 }, 1.3, false); }
        }
        let out = w.floor.under_sky(x, y);
        // Whoever looks up has it straight in the eyes; a brow over them keeps some of it off, and that comes down from its edge.
        let brow = self.hard();
        let up = (0.45 + s.fwd[2]).clamp(0.12, 1.) * (1. - 0.4 * brow) * open;
        let rain = w.rains_on(x, y);
        let snow = if out { w.sky.snow } else { 0. };
        if rain > 0. { self.comes(KINDS, Stuff::Water, water(), 0., rain * up * 420. * dt, 15., brow > 0.3); }
        if snow > 0. { self.comes(KINDS + 1, Stuff::Ice, [226., 236., 244.], 1., snow * up * 150. * dt, 9., brow > 0.3); }
        damp = damp.max(if out { w.sky.mist * 0.6 + rain * 0.1 } else { 0. } + if w.wades(x, y) { 0.12 } else { 0. });
        if self.mist < damp { self.mist = (self.mist + 1.2 * dt).min(damp.min(1.)); }
        let chill = w.player.wounds.of(Ail::Chill).max(snow * 0.35);
        if self.rime < chill { self.rime = (self.rime + 0.3 * dt).min(chill); }
        // Under water all of it comes off, and what is left when they come up runs down.
        if w.under_water(x, y, s.eye[2]) > 0. { self.pane.washes(); self.pane.splash(Stuff::Water, water(), 0., 500., 0.); self.sting *= (-3. * dt).exp(); }
        let heat = w.fires.iter().map(|f| { let (dx, dy) = (f.x as f32 + 0.5 - x, f.y as f32 + 0.5 - y); f.heat * (1. - (dx * dx + dy * dy).sqrt() / 2.6).max(0.) }).sum::<f32>().min(1.);
        self.heat += (heat - self.heat) * (1. - (-4. * dt).exp());
        self.risen = if self.heat < SEEN { 0. } else { self.risen + RISES_IN * self.heat * dt };
        let dries = (-1.4 * self.heat * dt).exp();
        for v in [&mut self.mist, &mut self.rime] { *v *= dries; }
        // Air goes in and out faster after a run, and shows on what is before the mouth: on iron always, more in the cold.
        self.effort += (w.player.sprinting as u8 as f32 - self.effort) * (1. - (-0.35 * dt).exp());
        self.breath = (self.breath + dt * (0.24 + 0.42 * self.effort)).fract();
    }

    /// So much is the matter with the eyes, 0 to 1.
    fn bothers(&self) -> f32 { let [clear, stain, grit] = self.pane.holds(); (grit * 2.5 / FULL.1).max(stain * 2. / FULL.0).max(clear * 0.6 / FULL.0).max(self.sting).max(self.rime * 0.5).min(1.) }
    /// Seconds from the last blink to the next. They fall sooner while air goes out, so no two are alike.
    fn waits(&self) -> f32 { (APART.0 + (APART.1 - APART.0) * self.bothers()) * (1.05 - 0.3 * (self.breath * std::f32::consts::TAU).sin()) }

    fn blinks(&mut self, w: &World, dt: f32) {
        self.since += dt;
        if let Some(t) = &mut self.lid { *t += dt; if *t >= LID.iter().sum() { self.lid = None; } return; }
        let p = &w.player;
        let wary = p.arms.draw > 0. || w.mobs.iter().any(|m| m.fightable() && matches!(m.mode, Mode::Windup | Mode::Attack) && (m.x - p.x).powi(2) + (m.y - p.y).powi(2) < WARY * WARY);
        if !wary && self.since > self.waits() { self.falls(); }
    }

    /// How much faster the head goes than it did, on the pane, and how fast it goes on.
    fn thrown(&mut self, s: &Seen) -> ([f32; 2], f32) {
        let turned = [s.fwd[1].atan2(s.fwd[0]), s.fwd[2].clamp(-1., 1.).asin()];
        let Some((had, at)) = self.was.replace((turned, s.eye)).filter(|_| s.dt > 0.) else { return ([0.; 2], 0.) };
        let half = std::f32::consts::PI;
        let v: [f32; 3] = std::array::from_fn(|c| (s.eye[c] - at[c]) / s.dt);
        // Whoever is set down somewhere else has not been carried there.
        if v.iter().any(|c| c.abs() > 30.) { return ([0.; 2], 0.); }
        let flat = s.fwd[0].hypot(s.fwd[1]).max(0.01);
        let (ahead, right) = ((v[0] * s.fwd[0] + v[1] * s.fwd[1]) / flat, (v[1] * s.fwd[0] - v[0] * s.fwd[1]) / flat);
        let goes = [((turned[0] - had[0] + half).rem_euclid(2. * half) - half) / s.dt * THROWS.0 + right * THROWS.1 * 0.5, (had[1] - turned[1]) / s.dt * THROWS.0 - v[2] * THROWS.1];
        let k = 1. - (-FELT * s.dt).exp();
        let jolt = std::array::from_fn(|c| (goes[c] - self.went[c]) * k);
        for c in 0..2 { self.went[c] += jolt[c]; }
        (jolt, ahead.max(0.))
    }

    /// One picture further on, as the shaders have it: all nothing for a clean eye in a bare head. `size` is that of the picture.
    pub fn frame(&mut self, s: &Seen, size: (u32, u32)) -> [[f32; 4]; ROWS] {
        let Some(w) = s.world.filter(|_| s.on) else { *self = Gaze::default(); return [[0.; 4]; ROWS]; };
        self.pane.fits(size);
        let worn = w.player.gear.plates.as_ref().map(|(f, b)| (*f, b.rev));
        if worn != self.worn { self.pane.wears(w.player.gear.brow()); self.worn = worn; }
        if s.rests { (self.lid, self.was) = (None, None); return self.rows(w, s, size); }
        for e in s.events { self.hears(e, s); }
        self.weathers(w, s);
        self.blinks(w, s.dt);
        for (v, k) in [&mut self.sting, &mut self.after, &mut self.mist, &mut self.rime].into_iter().zip(FADES) { *v *= (-k * s.dt).exp(); if *v < 1e-6 { *v = 0.; } }
        let cold = if w.sky.on && w.floor.under_sky(s.eye[0], s.eye[1]) { ((9. - w.sky.warm) / 14.).clamp(0., 1.) } else { 0. }.max(w.player.wounds.of(Ail::Chill).min(1.));
        let out = (self.breath * std::f32::consts::TAU).sin().max(0.);
        let breath = if s.still { 0. } else { out * self.hard() * (0.12 + 0.35 * self.effort + 0.5 * cold).min(1.) };
        let (jolt, wind) = self.thrown(s);
        self.pane.goes(&Moves { jolt, wind, warm: self.heat * 40. - cold * 12., lid: self.lid.and_then(lid).unwrap_or(0.), mist: self.mist, rime: self.rime, tears: ((self.sting - 0.15) * 1.2).max(0.), breath, still: s.still }, s.dt);
        self.rows(w, s, size)
    }
    /// What is there, drawn.
    pub fn pane(&mut self) -> &Pane { self.pane.draws(); &self.pane }

    /// So much of one of them, for whoever takes pictures. Says whether there is such a thing.
    pub fn put(&mut self, what: &str, much: f32) -> bool {
        let runs = match what { "film" => Stuff::Water, "blood" => Stuff::Blood, "bile" => Stuff::Bile, "oil" => Stuff::Oil, "slag" => Stuff::Slag, "venom" => Stuff::Venom, "grit" => Stuff::Stone, "soot" => Stuff::Ash, "snow" => Stuff::Ice, _ => Stuff::Ether };
        match what {
            "mist" => self.mist = much, "rime" => self.rime = much, "sting" => self.sting = much,
            "after" => (self.after, self.after_rgb) = (much, [0.2, 1., 0.85]),
            // Held so far down: what a picture of a blink needs.
            "lids" => self.lid = Some(LID[0] * much),
            _ if runs != Stuff::Ether => match runs.row().flow { Some(f) if what != "snow" => self.pane.splash(runs, plain(f.rgb), colours(f.rgb), much * FULL.0, 0.), _ => self.pane.splash(runs, match what { "soot" => [66., 58., 54.], "snow" => [226., 236., 244.], _ => [150., 143., 132.] }, 1., much * FULL.1, 0.) },
            _ => return false,
        }
        true
    }

    /// What is there now, in words, for the same.
    pub fn told(&self) -> String { let [a, b, c] = self.pane.holds(); format!("clear {a:.0} stain {b:.0} grit {c:.0} in {} bodies, {} frozen, mist {:.2} rime {:.2} sting {:.2} after {:.2} heat {:.2}, {} blinks", self.pane.bodies.len(), self.pane.frozen, self.mist, self.rime, self.sting, self.after, self.heat, self.blinks) }

    fn rows(&self, w: &World, s: &Seen, size: (u32, u32)) -> [[f32; 4]; ROWS] {
        let tired = if w.player.lives == 1 || w.player.ill > 0.35 { TIRED } else { 0. };
        // A lid that falls is a light that goes out.
        let lids = if s.still || s.steady || s.rests { 0. } else { self.lid.filter(|_| !s.stares).and_then(lid).unwrap_or(0.).max(tired) };
        let after = if s.steady || s.still || self.after < SEEN { 0. } else { self.after };
        let heat = if s.still || self.heat < SEEN { 0. } else { self.heat };
        let any = self.pane.any_there() || after > 0. || heat > 0.;
        let [r, g, b] = self.after_rgb;
        [[lids, Pane::dot(size) as f32, any as u8 as f32, heat], [self.risen, 0., 0., 0.03 + 0.5 * w.player.exposure], [r, g, b, after]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::map::MobKind;
    const DT: f32 = 1. / 60.;
    const SIZE: (u32, u32) = (640, 360);

    fn seen<'a>(w: &'a World, events: &'a [Event]) -> Seen<'a> { Seen { world: Some(w), events, eye: [w.player.x, w.player.y, 1.5], fwd: [0., -1., 0.], dt: DT, on: true, rests: false, still: false, steady: false, plain: false, stares: false } }
    fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w }
    fn flies(w: &World, of: Stuff, rgb: [u8; 3]) -> Event {
        Event { kind: Ev::Off, x: w.player.x, y: w.player.y - 0.5, h: 1.2, n: EVERY_WAY, cells: Flakes { of, rgb, lost: 200, speed: 1., up: 1., how: How::Broken }.pack(), mob: None }
    }

    /// A clean eye in a bare head adds nothing to the picture but a blink now and then, and those are as short as blinks are.
    #[test]
    fn a_clean_eye_only_blinks() {
        let (w, mut g) = (lab(), Gaze::default());
        let (mut shut, mut fell, mut was) = (0, 0, 0.);
        for _ in 0..60 * 60 {
            let r = g.frame(&seen(&w, &[]), SIZE);
            assert!(r[0][2] == 0., "{r:?}");
            shut += (r[0][0] > 0.5) as u32;
            fell += (was == 0. && r[0][0] > 0.) as u32;
            was = r[0][0];
        }
        assert!((7..=16).contains(&fell) && shut < 60 * 60 / 25, "{fell} blinks, shut for {shut} frames");
    }

    /// What lands does what its stuff is: powder is grains, blood a colour that runs, water neither; and lids clear it sooner than time does.
    #[test]
    fn what_lands_is_told_by_its_stuff() {
        let w = lab();
        let after = |of: Stuff, rgb| { let mut g = Gaze::default(); g.frame(&seen(&w, &[flies(&w, of, rgb)]), SIZE); g };
        let (dust, blood, water) = (after(Stuff::Stone, [128, 118, 108]), after(Stuff::Blood, [150, 22, 26]), after(Stuff::Water, [80, 120, 140]));
        let ([a, b, grit], [c, stain, d], [film, e, f]) = (dust.pane.holds(), blood.pane.holds(), water.pane.holds());
        assert!(grit > 60. && a + b == 0. && stain > 60. && c + d == 0. && film > 60. && e + f == 0.);
        assert!(dust.waits() < Gaze::default().waits());
        let ends = |lids: bool| {
            let mut g = after(Stuff::Stone, [128, 118, 108]);
            for _ in 0..60 * 20 { if !lids { (g.lid, g.since) = (None, 0.); } g.frame(&seen(&w, &[]), SIZE); }
            g.pane.holds()[2]
        };
        let (blinked, stared) = (ends(true), ends(false));
        assert!(blinked < stared * 0.5, "{blinked} left with lids and {stared} without");
    }

    /// Whoever wants nothing to stir gets clear eyes all the same.
    #[test]
    fn dust_goes_where_nothing_is_to_stir() {
        let (w, mut g) = (lab(), Gaze::default());
        let mut had = 0.;
        for k in 0..60 * 30 {
            let of = [flies(&w, Stuff::Stone, [128, 118, 108])];
            g.frame(&Seen { still: true, ..seen(&w, if k == 0 { &of } else { &[] }) }, SIZE);
            if k == 0 { had = g.pane.holds()[2]; }
        }
        let left = g.pane.holds()[2];
        assert!(had > 60. && left < had * 0.25, "{left} left of {had} after {} blinks", g.blinks);
    }

    /// A cut throws back what runs in whoever is cut: nothing of a husk, and nothing from out of reach.
    #[test]
    fn a_cut_throws_back_what_they_bleed() {
        let cut = |kind, far: f32| {
            let mut w = lab();
            let (x, y) = (w.player.x, w.player.y - far);
            w.lab_beast(kind, x, y);
            let mut g = Gaze::default();
            g.frame(&seen(&w, &[Event { kind: Ev::Hit, x, y, n: 2., ..Default::default() }]), SIZE);
            g.pane.holds()
        };
        let (rat, slime, husk, off) = (cut(MobKind::Rat, 1.), cut(MobKind::Slime, 1.), cut(MobKind::Husk, 1.), cut(MobKind::Rat, 3.));
        assert!(rat[1] > 60. && slime[1] == 0. && slime[0] > 60.);
        assert!(husk == [0.; 3] && off == [0.; 3]);
    }

    /// What comes a little at a time adds up all the same, however short a picture lasts.
    #[test]
    fn a_little_at_a_time_adds_up() {
        let after = |dt: f32| {
            let (mut w, mut g) = (lab(), Gaze::default());
            let (x, y) = (w.player.x, w.player.y);
            w.lab_gas(Stuff::Stone, x, y, 2., 1.);
            for _ in 0..(1. / dt) as u32 { g.frame(&Seen { dt, ..seen(&w, &[]) }, SIZE); }
            g.pane.holds()[2]
        };
        let (slow, quick) = (after(1. / 30.), after(1. / 240.));
        assert!(slow > 20. && (slow / quick - 1.).abs() < 0.35, "{slow} at 30, {quick} at 240");
    }

    /// Lids stay up while a blow is coming, however long that takes, and whoever wants nothing to stir or to flicker never sees them.
    #[test]
    fn nobody_blinks_before_a_blow_nor_who_wants_none() {
        let mut w = World::lab(5);
        w.mobs.truncate(1);
        let at = (w.player.x, w.player.y - 1.);
        let m = &mut w.mobs[0];
        (m.x, m.y, m.gone, m.mode) = (at.0, at.1, false, Mode::Windup);
        assert!(m.fightable());
        let mut g = Gaze::default();
        for _ in 0..60 * 20 { assert_eq!(g.frame(&seen(&w, &[]), SIZE)[0][0], 0.); }
        w.mobs.clear();
        assert!((0..4).any(|_| g.frame(&seen(&w, &[]), SIZE)[0][0] > 0.));
        for (still, steady, stares) in [(true, false, false), (false, true, false), (false, false, true)] {
            let mut g = Gaze::default();
            for _ in 0..60 * 20 { assert_eq!(g.frame(&Seen { still, steady, stares, ..seen(&w, &[]) }, SIZE)[0][0], 0.); }
            assert!(g.blinks > 0, "what is in the eyes goes all the same");
        }
        assert_eq!(Gaze::default().frame(&Seen { on: false, ..seen(&w, &[flies(&w, Stuff::Stone, [128; 3])]) }, SIZE), [[0.; 4]; ROWS]);
    }
}
