//! Smoke: how thick it hangs under the ceiling, tile by tile. Whatever burns makes it; it goes to where there is less, through
//! any way that is open, and out through the cracks by and by. Nobody's rules go by it: it dims what light there is for the eye.

use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, senses::*};

#[derive(Clone, Default)]
pub struct Smoke {
    /// By tile, as the floor has them: 0 clear, 1 as thick as it gets. Empty of anything when `any` is not set.
    pub thick: Vec<f32>, pub any: bool, /// Goes up whenever it moves.
    pub rev: u32, next: Vec<f32>, turn: u32,
}
// `rev` is for whoever draws it; `next` is written before it is read, and `World::save_again` gives it its size.
crate::pack::pack!(Smoke { thick, any, turn } anew { rev: 0, next: vec![] });
impl Smoke {
    pub(crate) fn next_again(&mut self) { self.next = vec![0.; self.thick.len()]; }
    pub(crate) fn of(f: &Floor, rev: u32) -> Smoke { let n = f.tiles.len(); Smoke { thick: vec![0.; n], next: vec![0.; n], any: false, rev: rev + 1, turn: 0 } }
}

impl World {
    pub(crate) fn smoke_step(&mut self) {
        self.smoke.turn += 1;
        if self.smoke.turn < SMOKE_EVERY { return; }
        self.smoke.turn = 0;
        let secs = SMOKE_EVERY as f32 * DT;
        let mut s = std::mem::take(&mut self.smoke);
        let mut gives = |x: f32, y: f32, much: f32| { let i = self.floor.idx(x, y); if let Some(t) = s.thick.get_mut(i) { *t = (*t + much * SMOKES * secs).min(1.); s.any = true; } };
        for f in self.fires.iter().filter(|f| f.heat > 0.) { gives(f.x as f32 + 0.5, f.y as f32 + 0.5, f.heat); }
        for (x, y, k) in self.gathered_smokes() { gives(x, y, k * 0.5); }
        for m in self.mobs.iter().filter(|m| !m.gone && m.burning()) { gives(m.x, m.y, (m.body.hot as f32 / 300.).min(1.)); }
        for p in self.props.iter().filter(|p| p.body.hot > 0) { let t = &self.floor.things[p.thing]; gives(t.x, t.y, (p.body.hot as f32 / 400.).min(0.7)); }
        if s.any {
            let (w, f) = (self.floor.w as usize, &self.floor);
            let open = |i: usize| f.flags[i] & OPAQUE == 0;
            let keep = 0.5f32.powf(secs / SMOKE_HALF);
            s.any = false;
            for i in w..s.thick.len() - w {
                let was = s.thick[i];
                s.next[i] = 0.;
                if !open(i) { continue; }
                let flows: f32 = [i - 1, i + 1, i - w, i + w].into_iter().filter(|j| open(*j)).map(|j| s.thick[j] - was).sum();
                let now = (was + flows * SMOKE_SPREADS) * keep;
                if now > 0.004 { s.next[i] = now; s.any = true; }
            }
            std::mem::swap(&mut s.thick, &mut s.next);
            s.rev += 1;
        }
        self.smoke = s;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_gathers_spreads_and_goes() {
        let mut w = World::lab(5);
        w.mobs.clear();
        let after = |w: &mut World, s: f32| for _ in 0..(s * 60.) as usize { w.step(&Input::default()); w.player.lives = 9; };
        after(&mut w, 1.);
        assert!(!w.smoke.any);
        w.lab_light(9.5, 6.5);
        after(&mut w, 4.);
        let at = |w: &World, x: f32, y: f32| w.smoke.thick[w.floor.idx(x, y)];
        let (over, beside) = (at(&w, 9.5, 6.5), at(&w, 11.5, 6.5));
        assert!(over > beside && beside > 0.01 && over <= 1., "{over} {beside}");
        assert!((0..w.floor.tiles.len()).all(|i| w.floor.tiles[i].open() || w.smoke.thick[i] == 0.), "not in the walls");
        after(&mut w, 90.);
        assert!(!w.smoke.any && w.smoke.thick.iter().all(|t| *t == 0.));
    }
}
