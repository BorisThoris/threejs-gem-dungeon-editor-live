//! Weapons that were put together (`gem_matter::wrought`) and not left by anybody. What one of them is good for is `Piece::of` its
//! body, as for whatever else lies about.

use super::{Piece, Wear, lying};
use crate::ether::Body;
use crate::state::World;
use crate::tuning::takes::LAYS_FROM;
use gem_matter::wrought::Recipe;
use gem_matter::{Figure, R, V, plan};

/// Its body: what the recipe names is there, and of its stuff.
pub fn body(r: &Recipe) -> Body {
    let mut b = Body::of(Figure::Wrought, true, 0);
    for (i, slot) in plan(Figure::Wrought).slots.iter().enumerate() {
        let Some(stuff) = r.holds(slot) else { b.drop(slot, i); continue };
        if stuff == slot.stuff { continue; }
        // It keeps some of the light and shade of the iron that was drawn there.
        let rgb = stuff.rgb().map_or(slot.rgb, |c| [0, 1, 2].map(|k| ((slot.rgb[k] as u16 + c[k] as u16 * 2) / 3) as u8));
        b.becomes(i, stuff, rgb);
    }
    b
}

impl World {
    /// Lays one there, and says which it is; None if it is too little for a hand to hold.
    pub fn lab_wrought(&mut self, r: &Recipe, x: f32, y: f32) -> Option<u32> {
        let p = Piece::of(Figure::Wrought, body(r))?;
        let parts = lying(p.figure, p.grip, R(V(1., 0., 0.), V(0., 0., 1.), V(0., -1., 0.)));
        self.falls(p.figure, p.body, &parts, V(x, y, LAYS_FROM), Some(Wear { laid: true, ..Default::default() }));
        self.lost.last().map(|l| l.id)
    }
}
