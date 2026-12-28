//! Who is to be thanked for a fire. A fire does not care, but the last line of a run should be able to say.

use crate::state::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Spark { /// Something that was burning already carried it here.
    #[default] Stray, /// The player's own hand.
    You, /// What sears whatever it touches.
    Slag, /// Quicklime that somebody has wetted.
    Lime }
crate::pack::pack_enum!(Spark { Stray, You, Slag, Lime });
impl Spark {
    /// As the end of "Ended by".
    pub fn says(self) -> &'static str { match self { Spark::Stray => "a fire that got loose", Spark::You => "a fire of your own lighting", Spark::Slag => "a fire that running slag had lit", Spark::Lime => "a fire that wet quicklime had lit" } }
}

impl World {
    /// `ignite`, and remembers whose doing it was.
    pub(crate) fn ignite_by(&mut self, x: f32, y: f32, fuel: f32, by: Spark) -> bool {
        // What lies there meets the fire before it is known whose it is.
        let was = by == Spark::You && !self.fate_lights(true);
        let lit = self.ignite(x, y, fuel);
        if was { self.fate_lights(false); }
        if !lit { return false; }
        let at = (x.floor() as i32, y.floor() as i32);
        self.sim.sparks.retain(|s| s.0 != at);
        if by == Spark::Slag { self.came_to(gem_matter::Stuff::Slag, gem_matter::Meet::Light, at.0, at.1); }
        if by != Spark::Stray { self.sim.sparks.push((at, by)); }
        true
    }
    pub fn lit_by(&self, x: i32, y: i32) -> Spark { self.sim.sparks.iter().find(|s| s.0 == (x, y)).map_or(Spark::Stray, |s| s.1) }
    /// Forgets the fires that are out.
    pub(crate) fn forget_sparks(&mut self) { let fires = &self.fires; self.sim.sparks.retain(|s| fires.iter().any(|f| (f.x, f.y) == s.0)); }
}
