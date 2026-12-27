//! The handful of real sprites the menus show, picked out of the atlas once.

use gem_art::{Atlas, Rect, Sprite, anim};
use gem_core::{Family, Item, Lore, Relic, Weapon};

#[derive(Clone)]
pub struct Art {
    /// Facing the viewer, facing away, and lying down, by delver.
    pub front: [[Rect; 4]; 5], pub back: [[Rect; 4]; 5], pub fallen: [Rect; 5],
    pub crown: [Rect; 4], pub torch: [Rect; 6],
    potion: [Rect; 4], scroll: Rect, devices: [Rect; 3], bomb: Rect, throwing_star: Rect, weapon: [Rect; Weapon::ALL.len()], pick: Rect, relic: [Rect; 6],
    pub stairs: Rect, pub wall: Rect, pub floor: Rect,
}
const DELVERS: [Sprite; 5] = [Sprite::Vagrant, Sprite::Robber, Sprite::Ratcatcher, Sprite::Courier, Sprite::Pilgrim];

fn run<const N: usize>(a: &Atlas, s: Sprite, name: &str, dir: usize) -> [Rect; N] { let k = anim(s, name); std::array::from_fn(|f| a.rect(s, k, dir, f)) }

impl Art {
    pub fn new(a: &Atlas) -> Art {
        let one = |s| a.rect(s, 0, 0, 0);
        Art {
            front: DELVERS.map(|s| run(a, s, "idle", 2)), back: DELVERS.map(|s| run(a, s, "idle", 6)), fallen: DELVERS.map(|s| a.rect(s, anim(s, "dead"), 2, 3)),
            crown: run(a, Sprite::Crown, "idle", 0), torch: run(a, Sprite::Torch, "idle", 0),
            potion: std::array::from_fn(|v| a.rect(Sprite::Potion, v, 0, 0)), scroll: one(Sprite::Scroll), devices: [Sprite::Snare, Sprite::Rattle, Sprite::Ward].map(one), bomb: one(Sprite::Bomb),
            throwing_star: a.weapon(gem_matter::Figure::ThrowingStar),
            weapon: std::array::from_fn(|i| a.weapon(Weapon::ALL[i].figure())), pick: one(Sprite::WPick), relic: [Sprite::RChit, Sprite::RHook, Sprite::RGlove, Sprite::RFlint, Sprite::RCant, Sprite::RCut].map(one),
            stairs: one(Sprite::Stairs), wall: one(Sprite::WallStone), floor: one(Sprite::FloorStone), 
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
