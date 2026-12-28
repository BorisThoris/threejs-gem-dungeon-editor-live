//! What is around a voice: a chest that rings along by what it is of, a helm before the mouth, holes, water in the throat,
//! and the ether, which says everything a second time a moment later.
use crate::dsp::*;
use crate::throat::Throat;
use gem_matter::ring::Timbre;

const MODES: usize = 4;
/// How the tones of a body lie over its lowest.
fn ladder(t: Timbre) -> [f32; MODES] {
    match t {
        Timbre::Bone | Timbre::Wood => [1., 2.57, 4.95, 7.8], Timbre::Stone => [1., 1.72, 2.63, 4.1], Timbre::Iron => [1., 2.76, 5.4, 8.93],
        Timbre::Glass | Timbre::Crystal | Timbre::Bell => [1., 2.32, 4.25, 6.63], Timbre::Skin => [1., 1.59, 2.14, 2.65],
    }
}
const ECHO: usize = 1024;
#[derive(Clone)]
pub struct Chest { modes: [Svf; MODES], out: [Svf; 3], phase: f32, bubble: Svf, rise: f32, past: [f32; ECHO], at: usize, turn: f32 }
impl Default for Chest { fn default() -> Self { Chest { modes: Default::default(), out: Default::default(), phase: 0., bubble: Svf::default(), rise: 0., past: [0.; ECHO], at: 0, turn: 0. } } }
impl Chest {
    pub fn begin(&mut self, t: &Throat, sr: f32) {
        *self = Chest::default();
        let r = t.of.ring();
        let low = r.pitch / t.size.clamp(0.2, 4.);
        for (m, k) in self.modes.iter_mut().zip(ladder(r.timbre)) { m.set((low * k).min(sr * 0.4), (2. + 30. * r.decay * r.hard + 6. * r.hard).min(24.), sr); }
    }
    pub fn run(&mut self, t: &Throat, b: &mut Buf, sr: f32) {
        let along = t.rings * 0.8;
        // A throat with holes in it has lost its low tones first.
        self.out[0].set(t.floor * 0.7 * (1. + 3. * t.holes), 0.7, sr);
        self.out[1].set((11000. * (1. - 0.72 * t.mask)).min(sr * 0.4), 0.6, sr);
        self.out[2].set(820. / t.size.clamp(0.4, 2.5).sqrt(), 2.2, sr);
        // Every other swing fails in a throat that is rough.
        let hz = 38. + 30. * t.rough;
        // Bubbles go up through it one after the other, each higher as it gets smaller.
        self.rise = wrap(self.rise + 11. * b.len() as f32 / sr);
        self.bubble.set(380. * exp2(1.6 * self.rise) / t.size.clamp(0.4, 2.5).sqrt(), 5., sr);
        self.turn = wrap(self.turn + 0.7 * b.len() as f32 / sr);
        let late = (ECHO as f32 * 0.5 * (1. + 0.35 * sine(self.turn))) as usize;
        for x in b.iter_mut() {
            self.phase = wrap(self.phase + hz / sr);
            let mut y = *x * (1. - 0.45 * t.rough * (0.5 + 0.5 * sine(self.phase)));
            let rung: f32 = self.modes.iter_mut().zip([1., 0.7, 0.5, 0.3]).map(|(m, g)| m.band(y) * g).sum();
            y = y * (1. - 0.3 * along) + rung * along;
            if t.mask > 0.01 { y += self.out[2].band(y) * t.mask * 0.9; }
            if t.wet > 0.01 { y = y * (1. - 0.4 * t.wet) + self.bubble.band(y) * t.wet * 1.3 * (1. - self.rise); }
            let again = self.past[(self.at + ECHO - late) % ECHO];
            self.past[self.at] = y + again * 0.3 * t.ether;
            self.at = (self.at + 1) % ECHO;
            *x = y + again * 0.4 * t.ether;
        }
        self.out[0].run(Pass::High, b);
        self.out[1].run(Pass::Low, b);
    }
}
