//! Whoever was struck of late, as they are seen in this picture: see `gem_matter::struck`. Nobody is in here as long as that is off.

use gem_core::{World, lost::Lost};
use gem_matter::{Part, struck::Shaken};

#[derive(Default)]
pub struct Struck { all: Vec<(u32, Vec<Part>)>, many: usize }
impl Struck {
    /// `ahead`: how far this picture is between the last two beats of the clock, whether the world stood still in them or not.
    pub fn takes(&mut self, of: Option<(&Shaken, f32)>) {
        self.many = 0;
        let Some((of, ahead)) = of else { return };
        for who in of.who() {
            if self.many == self.all.len() { self.all.push((who, Vec::new())); }
            let at = &mut self.all[self.many];
            at.0 = who;
            if of.drawn(who, ahead, &mut at.1) { self.many += 1; }
        }
    }
    /// Where the parts of somebody are seen. `many`: how many they have, or it is not the same body any more.
    pub fn of(&self, who: u32, many: usize) -> Option<&Vec<Part>> { self.all[..self.many].iter().find(|s| s.0 == who && s.1.len() == many).map(|s| &s.1) }
    /// The same of what falls of somebody who was killed, which is the largest piece of them.
    pub fn falls(&self, w: &World, l: &Lost) -> Option<&Vec<Part>> {
        l.limp.as_ref()?;
        // What comes off somebody who lives on falls by itself.
        if w.mobs.iter().any(|m| m.id == l.owner && !m.gone && m.mode != gem_core::Mode::Dead) { return None; }
        let p = self.of(l.owner, l.parts.len())?;
        w.lost.iter().filter(|o| o.owner == l.owner && o.limp.is_some()).max_by_key(|o| o.body.left).filter(|o| o.id == l.id).map(|_| p)
    }
}
