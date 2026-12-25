//! As much as the lab will hold, one kind of thing at a time and then all of it: what `examples/cost.rs` measures, and the
//! lab's own stress button.

use gem_matter::same::Same;
use crate::map::MobKind;
use crate::state::*;
use crate::tuning::ether::GRAINS_MAX;
use gem_matter::Stuff;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Load { Guards, Flood, Ice, BurningOil, Dust, Air, All }
impl Load {
    pub const ALL: [Load; 7] = [Load::Guards, Load::Flood, Load::Ice, Load::BurningOil, Load::Dust, Load::Air, Load::All];
    pub fn name(self) -> &'static str { match self { Load::Guards => "eight guards", Load::Flood => "a flood", Load::Ice => "ice", Load::BurningOil => "burning oil", Load::Dust => "16000 grains", Load::Air => "bad air, and a flame", Load::All => "all of it" } }
}
impl World {
    pub fn lab_load(&mut self, l: Load) {
        match l {
            Load::Guards => guards(self), Load::Flood => flood(self), Load::BurningOil => { oil(self); self.lab_light(9.5, 6.5); } Load::Dust => dust(self),
            Load::Ice => { flood(self); for c in &mut self.pools.cells { c.stuff = Stuff::Ice; c.warm = -30.; } self.pools.rev += 1; }
            Load::Air => { air(self); breathers(self); self.lab_light(9.5, 6.5); }
            Load::All => { air(self); guards(self); oil(self); dust(self); self.lab_light(9.5, 6.5); }
        }
    }
}
pub fn guards(w: &mut World) {
    for k in 0..7 { w.lab_guard(4.5 + k as f32 * 1.4, 7.5, true); }
    for m in &mut w.mobs { m.strip(&[gem_matter::Zone::ArmL]); m.set(Mode::Chase); m.timer = 9.; }
}
pub fn flood(w: &mut World) { for y in 0..10 { for x in 0..15 { for _ in 0..3 { w.lab_pour(Stuff::Water, 2.5 + x as f32, 2.5 + y as f32); } } } }
pub fn oil(w: &mut World) { for y in 0..10 { for x in 0..15 { for _ in 0..2 { w.lab_pour(Stuff::Oil, 2.5 + x as f32, 2.5 + y as f32); } } } }
/// Every kind of gas there is, wall to wall.
pub fn air(w: &mut World) { for s in crate::smoke::HANGS { for x in [5.5, 13.5] { w.lab_gas(s, x, 6.5, 90., 0.9); } } }
fn breathers(w: &mut World) { for k in 0..12 { w.lab_beast([MobKind::Rat, MobKind::Stoat, MobKind::Bonehand][k % 3], 3.5 + k as f32, 4.5 + (k % 4) as f32); } }
pub fn dust(w: &mut World) {
    for k in w.grains.len()..GRAINS_MAX { let a = k as f32 * 2.4; let r = 4.5 * (k as f32 / GRAINS_MAX as f32).sqrt(); let mut g = w.grain_for_tools(Stuff::Bone); (g.x, g.y, g.h, g.worth) = (9.5 + a.cosine() * r, 7. + a.sine() * r * 0.9, 0.5 + (k % 7) as f32 * 0.1, 1.); w.grains.push(g); }
}
