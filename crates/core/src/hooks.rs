//! The row of hooks by the gate, one for each who went down. Whoever came up again has hung their lamp back, and it burns. Whose
//! lamp is not there is still below, and the board of their hook has turned to the stuff that ended them: nobody painted it, and it
//! does all that such a stuff does. It follows from `Home::gone` and gives nothing away for the next dive but where the last ones ended.

use gem_matter::same::Alike;
use crate::home::{Fate, Gone};
use crate::bond::Yard;
use crate::land::{Spot, YARD};
use crate::map::*;
use crate::state::*;
use gem_matter::{GRAIN, MEMORIAL_HOOK_HEIGHT, Stuff};
use std::f32::consts::FRAC_PI_2;

/// So many are hung up side by side, and then the oldest comes down.
pub const HOOKS: usize = 9;
/// Start looking here for a row of stone to the right of the gate, above the coals.
const FIRST: f32 = 58.32;
const APART: f32 = 0.31;

fn backing(yard: &mut Yard<'_>, x: f32, y: f32) -> bool {
    let f = yard.f;
    let z = f.ground_at(x, y) + MEMORIAL_HOOK_HEIGHT;
    f.piece_at(yard, [x, y - 2. * GRAIN, z], &[]).is_some_and(|(piece, stone)| stone.is_some() && piece.of == Stuff::Stone)
}

impl Floor {
    pub(crate) fn hook_bears(&self, wall: usize, t: &Thing) -> bool {
        let (x, y) = (wall as i32 % self.w, wall as i32 / self.w);
        // Ask for the precise mounting grain after a cut or fracture, only on walls with damage.
        self.walls.at(x, y).is_none_or(|w| !self.walls.bitten(w) || backing(&mut Yard::new(self), t.x, t.y))
    }

    pub(crate) fn hang_hooks(&mut self, gone: &[Gone]) {
        if gone.is_empty() { return; }
        let y = YARD.1 as f32 + 0.02;
        // Fit all the boards before putting any up so the existing ones stay put as more names are added.
        let end = (YARD.0 + YARD.2) as f32 - APART * (HOOKS - 1) as f32;
        let mut yard = Yard::new(self);
        let first = (0..=((end - FIRST) / GRAIN).floor() as i32).map(|k| FIRST + k as f32 * GRAIN).find(|&start| {
            (0..HOOKS).all(|k| {
                let x = start + APART * k as f32;
                self.tile(x, y).open() && self.tile(x, y - 0.5) == Tile::Wall && backing(&mut yard, x, y)
            })
        });
        let Some(first) = first else { return };
        let newest = gone.iter().rposition(|g| g.end.fate != Fate::Lost);
        for (k, g) in gone.iter().enumerate().take(HOOKS) {
            let t = self.add_thing(ThingKind::Hook, first + APART * k as f32, y, Spot::Yard as usize);
            (t.n, t.on, t.face) = (k as i32, g.end.fate != Fate::Lost, FRAC_PI_2);
            // One of them lights the wall for all.
            t.v = (newest == Some(k)) as u8;
        }
    }
}
impl World {
    /// The boards of those who are still below.
    pub(crate) fn hooks_turn(&mut self) {
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if t.kind != ThingKind::Hook || t.on { continue; }
            let Some(s) = self.home.gone.get(t.n as usize).and_then(|g| g.by) else { continue };
            let mut p = self.unprop(i);
            let rgb = crate::craft::edge_rgb(s);
            for k in 0..p.body.skin.len() {
                if p.body.skin[k].stuff != Stuff::Wood { continue; }
                // Uneven and dull: it soaked into old wood, and nobody has cleaned it since.
                let up = 0.34 + 0.4 * ((k as u32).wrapping_mul(0x9e37_79b1) >> 24) as f32 / 255.;
                (p.body.skin[k].stuff, p.body.skin[k].rgb) = (s, rgb.map(|c| (c as f32 * up).smaller(255.) as u8));
                if s == Stuff::Ash { p.body.singe(k, 0.7); }
            }
            p.body.rev += 1;
            self.props.push(p);
        }
    }
    /// What there is to know from looking at one.
    pub(crate) fn hook_says(&self, t: &Thing) -> Option<String> {
        let g = self.home.gone.get(t.n as usize)?;
        let who = g.end.who.info().name;
        let floor = g.end.floor();
        Some(match (g.end.fate, g.by) {
            (Fate::Lost, Some(s)) => format!("No lamp. The {who} got to {floor}. The board has gone to {}", s.row().name),
            (Fate::Lost, None) => format!("No lamp. The {who} got to {floor}"),
            (Fate::Out, _) => format!("The lamp of the {who}, back from {floor} with the toll paid"),
            (Fate::Back, _) => format!("The lamp of the {who}, back from {floor} by the stair"),
        })
    }
}
