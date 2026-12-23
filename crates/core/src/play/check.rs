//! What must be true on every step of every run, whoever plays it.

use crate::state::*;
use crate::tuning::*;

/// Cheap, and good after every step. `Err` says what is wrong and nothing of where.
pub fn step(w: &World) -> Result<(), String> {
    let p = &w.player;
    if ![p.x, p.y, p.vx, p.vy, p.face, p.oil, w.time, w.heat].iter().all(|v| v.is_finite()) { return Err(format!("the player is nowhere: {p:?}")); }
    if !w.floor.tile(p.x, p.y).open() { return Err(format!("the player is inside a wall at {},{}", p.x, p.y)); }
    if p.gems < 0 || p.lives < 0 || p.oil < 0. || p.items.len() > p.slots { return Err(format!("{p:?}")); }
    if !(0. ..=ALARM_MAX).contains(&w.alarm) { return Err(format!("an alarm of {}", w.alarm)); }
    if let Some(m) = w.mobs.iter().find(|m| ![m.x, m.y, m.h, m.face].iter().all(|v| v.is_finite()) || m.hp > m.max_hp) { return Err(format!("{:?} {} at {},{} with {} of {}", m.kind, m.id, m.x, m.y, m.hp, m.max_hp)); }
    Ok(())
}
/// The same and all the books, which is dear: every fortieth step or so.
pub fn all(w: &World) -> Result<(), String> { step(w)?; w.audit() }
