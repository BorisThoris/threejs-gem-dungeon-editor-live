//! The handful of pictures the menus show, picked off the page once.

use gem_art::{Atlas, Rect};
use gem_core::{Family, Item, Lore, Relic, Weapon};
use gem_matter::Figure;

#[derive(Clone)]
pub struct Art {
    /// Facing the viewer, facing away, and lying down, by delver.
    pub front: [[Rect; 4]; 5], pub back: [[Rect; 4]; 5], pub fallen: [Rect; 5],
    pub crown: [Rect; 4], pub torch: [Rect; 6],
    potion: [Rect; 4], scroll: Rect, devices: [Rect; 3], bomb: Rect, throwing_star: Rect, weapon: [Rect; Weapon::ALL.len()], pick: Rect, relic: [Rect; 6],
    pub stairs: Rect, pub wall: Rect, pub floor: Rect,
}

impl Art {
    pub fn new(a: &Atlas) -> Art {
        use Figure::*;
        Art {
            front: a.delvers.map(|d| d.front), back: a.delvers.map(|d| d.back), fallen: a.delvers.map(|d| d.fallen), crown: a.crown, torch: a.torch,
            potion: [Potion0, Potion1, Potion2, Potion3].map(|f| a.thing(f)), scroll: a.thing(Scroll), devices: [Snare, Rattle, Ward].map(|f| a.thing(f)), bomb: a.thing(Bomb), throwing_star: a.thing(ThrowingStar),
            weapon: std::array::from_fn(|i| a.thing(Weapon::ALL[i].figure())), pick: a.thing(WPick), relic: [RChit, RHook, RGlove, RFlint, RCant, RCut].map(|f| a.thing(f)),
            stairs: a.stairs, wall: a.wall, floor: a.floor,
        }
    }
    pub fn item(&self, i: Item, lore: &Lore) -> Rect {
        match i.info().family {
            Family::Potion => self.potion[lore.tint.get(i as usize).map_or(0, |t| *t as usize % 4)],
            Family::Scroll => self.scroll, Family::Bomb => self.bomb, Family::Throw => self.throwing_star,
            Family::Device => self.devices[(i as usize).saturating_sub(Item::Snare as usize).min(2)],
        }
    }
    pub fn weapon(&self, w: Weapon) -> Rect { self.weapon[w as usize] }
    /// What somebody has there: one off the floor as what it is most like.
    pub fn held(&self, g: &gem_core::gear::Gear, w: Weapon) -> Rect { if w == Weapon::Found && g.piece.as_ref().is_some_and(|p| p.digs()) { self.pick } else { self.weapon(g.like(w)) } }
    pub fn relic(&self, r: Relic) -> Rect { self.relic[r as usize] }
}
/// Which frame of a loop shows at `t`.
pub fn tick<const N: usize>(all: &[Rect; N], t: f32, fps: f32) -> Rect { all[(t.max(0.) * fps) as usize % N] }
