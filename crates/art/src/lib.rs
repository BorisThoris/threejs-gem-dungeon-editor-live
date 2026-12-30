//! The pictures of things in the menus. Each is taken once, when the game starts, of the grains of the figure itself: nothing here is
//! kept in a file, and who is made of something else looks it here as well.
//!
//! `taken` says how a thing is looked at, `scenery` has the wall, the ground, the stair and the torch behind the title, and `tools` what
//! somebody holds.

mod scenery;
mod taken;
mod tools;

use gem_matter::{Act, Figure};
use taken::{Eye, Shot};
pub use taken::{Picture, alone};

/// Pixels per world unit.
pub const PPU: f32 = 32.;
/// The same for the five who go down: they are drawn twice as large on their cards, and that is all there is room for.
const STANDS: f32 = PPU / 1.2;

/// One picture's place on the page. (ax, ay) is the anchor, measured from the rect's top-left corner; it may lie outside.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x: u16, pub y: u16, pub w: u16, pub h: u16, pub ax: i16, pub ay: i16 }

/// One of the five who go down: facing the viewer, facing away, and lying where they fell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Delver { pub front: [Rect; 4], pub back: [Rect; 4], pub fallen: Rect }

/// The page they all lie on: RGB, and A = 0 where the pixel is empty.
#[derive(Default)]
pub struct Atlas { pub w: u32, pub h: u32, pub color: Vec<u8>, /// Whether the Crown is on it: see `first`.
    pub whole: bool, pub delvers: [Delver; 5], pub crown: [Rect; 4], pub torch: [Rect; 6], pub stairs: Rect, pub wall: Rect, pub floor: Rect,
    /// What lies about and is carried, by figure.
    things: Vec<Rect>,
    /// Where the next picture goes: along, down, and how high this row is.
    next: (u32, u32, u32) }

/// Who can be chosen, in their order.
const DELVERS: [Figure; 5] = [Figure::Vagrant, Figure::Robber, Figure::Ratcatcher, Figure::Courier, Figure::Pilgrim];
/// What is carried in a satchel or won.
const THINGS: [Figure; 15] = { use Figure::*; [Potion0, Potion1, Potion2, Potion3, Scroll, Snare, Rattle, Ward, Bomb, RChit, RHook, RGlove, RFlint, RCant, RCut] };
const WIDE: u32 = 1024;
/// The room that is kept for the Crown: how wide and how high, in pixels, and where in it its feet are.
const CROWN: (u32, u32, i32, i32) = (100, 118, 50, 116);
/// The Crown as it stands there at one of four moments, as large as the room that is kept for it.
pub fn crown(i: usize) -> Picture { taken::within(CROWN, &Shot::default().take(Figure::Crown, Act::Idle, i as f32 / 4., Eye::FRONT)) }

impl Atlas {
    /// Takes them all.
    pub fn load() -> Atlas { Atlas::take(&[0, 1, 2, 3].map(crown)) }
    /// All but the Crown, whose place on the page is kept. It has more grains than all the others together, and nobody meets it in a menu
    /// before its figure has long been made: then `crown` takes it, and it goes where `Atlas::crown` says.
    pub fn first() -> Atlas { Atlas::take(&[]) }
    fn take(crowns: &[Picture]) -> Atlas {
        let mut a = Atlas { w: WIDE, whole: !crowns.is_empty(), things: vec![Rect::default(); Figure::ALL.len()], ..Default::default() };
        a.crown = std::array::from_fn(|i| a.lay(crowns.get(i).unwrap_or(&taken::room(CROWN))));
        let mut shot = Shot::default();
        for (f, k) in DELVERS.into_iter().zip(0..) {
            // Whatever hangs out over the ground is above what is written under it.
            let mut down = shot.take(f, Act::Dead, 1., Eye::BESIDE.at(STANDS));
            (down.ax, down.ay) = (down.w as i32 / 2, down.h as i32);
            let mut take = |act, t, eye: Eye| a.lay(&shot.take(f, act, t, eye.at(STANDS)));
            let front = std::array::from_fn(|i| take(Act::Idle, i as f32 / 4., Eye::FRONT));
            let back = std::array::from_fn(|i| take(Act::Idle, i as f32 / 4., Eye::BACK));
            a.delvers[k] = Delver { front, back, fallen: a.lay(&down) };
        }
        for f in THINGS { a.things[f as usize] = a.lay(&shot.take(f, Act::Idle, 0., Eye::of(f))); }
        a.scenery(&mut shot);
        a.stock();
        a
    }
    /// Puts one on the page, beside the last.
    fn lay(&mut self, p: &Picture) -> Rect {
        if self.next.0 + p.w > self.w { self.next = (0, self.next.1 + self.next.2 + 1, 0); }
        let (x, y, high) = self.next;
        self.next = (x + p.w + 1, y, high.max(p.h));
        self.h = self.h.max(y + p.h);
        self.color.resize((self.w * self.h * 4) as usize, 0);
        for (row, from) in p.rgba.chunks_exact(p.w as usize * 4).enumerate() {
            let to = ((y as usize + row) * self.w as usize + x as usize) * 4;
            self.color[to..to + from.len()].copy_from_slice(from);
        }
        Rect { x: x as u16, y: y as u16, w: p.w as u16, h: p.h as u16, ax: p.ax as i16, ay: p.ay as i16 }
    }
    /// What lies about, or what somebody holds.
    pub fn thing(&self, f: Figure) -> Rect { self.things[f as usize] }
}
