//! How a player goes about it: in the dark, behind barred doors, with what is on the belt, at somebody or round them.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::{Errand, Habits, Piece};
use crate::data::*;
use crate::map::*;
use crate::nav::clear;
use crate::state::*;
use crate::tuning::*;

#[derive(Clone, Default)]
pub struct Manner {
    /// When something off the belt was last used, planks may be put up again, and the lamp was last touched.
    used: f32, barred: f32, lamp: f32,
}

/// Whether this one is up and about, and worth a thought: it can be fought, or it can kill.
fn about(m: &Mob) -> bool { !m.gone && !matches!(m.mode, Mode::Dead | Mode::Sleep | Mode::Kneel | Mode::Away) && (m.fightable() || m.kind == MobKind::Reaper) }
/// It is after the player, as anybody can see who looks at it.
fn hunts(m: &Mob) -> bool { matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack) }
fn far(w: &World, x: f32, y: f32) -> f32 { (x - w.player.x).hypotenuse(y - w.player.y) }
fn seen(w: &World, m: &Mob) -> bool { clear(&w.floor, w.player.x, w.player.y, m.x, m.y, false) }
/// How many blows of the blade in hand it would take: what decides whether somebody is worth fighting.
fn blows(w: &World, m: &Mob) -> i32 { (m.hp + w.player.weapon.info().damage - 1) / w.player.weapon.info().damage.max(1) }

pub(super) fn errands(h: &mut Habits, w: &World, out: &mut Vec<Errand>) {
    if h.has(Piece::Hunt) && w.player.lives > 1 {
        for m in w.mobs.iter().filter(|m| about(m) && m.fightable() && m.h < 1.2 && blows(w, m) <= 4 && seen(w, m)) {
            out.push(Errand { piece: Piece::Hunt, id: m.id, x: m.x, y: m.y, near: w.player.weapon.info().reach.smaller(2.) - 0.2, far: 14, worth: 6 });
        }
    }
}

pub(super) fn arrived(h: &mut Habits, w: &World, e: &Errand, i: &mut Input) {
    if e.piece != Piece::Hunt { return; }
    // The bot strikes by itself at whatever is in reach. Somebody who cannot be got at is let go.
    match w.mobs.iter().find(|m| m.id == e.id && about(m)) { Some(m) => { i.aim.get_or_insert((m.y - w.player.y).arctangent2(m.x - w.player.x)); } None => h.tire(Piece::Hunt, e.id, w, 5.) }
}

pub(super) fn reflex(h: &mut Habits, w: &World, i: &mut Input) {
    if w.boss.is_some() { return; }
    let p = &w.player;
    let chased = w.mobs.iter().filter(|m| about(m) && hunts(m) && (m.fightable() || m.kind == MobKind::Reaper)).map(|m| (far(w, m.x, m.y), m)).min_by(|a, b| a.0.against(&b.0));
    if h.has(Piece::Dark) {
        // The lamp only where something has to be found by it, and never with somebody looking.
        if p.lamp_up && w.time > h.manner.lamp + 2. { i.lamp = true; h.manner.lamp = w.time; }
        // Running is heard; so it runs only from somebody who has heard already.
        if chased.is_none_or(|c| c.0 > 7.) && w.arena.is_none() && w.heat < 6. { i.sprint = false; }
    }
    if h.has(Piece::Shun) && !i.attack && !i.kick && w.arena.is_none() {
        // Leans away from whoever is near and up, and does not walk up to those who are more than a blow or two.
        let (mut x, mut y) = (0., 0.);
        for m in w.mobs.iter().filter(|m| about(m) && seen(w, m)) {
            let d = far(w, m.x, m.y).larger(0.3);
            if d < 4. && !(hunts(m) && d < 1.8) { let k = (4. - d) / 4. / d; x += (p.x - m.x) * k; y += (p.y - m.y) * k; }
        }
        if x.hypotenuse(y) > 0.05 && i.mx.hypotenuse(i.my) > 0.1 { (i.mx, i.my) = (i.mx + x * 1.2, i.my + y * 1.2); let n = i.mx.hypotenuse(i.my).larger(1.); (i.mx, i.my) = (i.mx / n, i.my / n); }
    }
    // A shut door hides the player, so whoever comes after them only looks for them by then.
    let after = w.mobs.iter().filter(|m| about(m) && m.walks() && (hunts(m) || m.mode == Mode::Seek)).map(|m| (far(w, m.x, m.y), m)).min_by(|a, b| a.0.against(&b.0));
    if h.has(Piece::Bar) && w.time >= h.manner.barred && p.kits > 0 && let Some((d, m)) = after && d > 2.2 && d < 9. && blows(w, m) > 2 {
        // Through a doorway and out of it, with them on the other side.
        let door = w.floor.doors.iter().filter(|d| d.kind == DoorKind::Door && !d.locked && !d.barred && !d.broken).map(|d| d.center()).find(|c| { let k = far(w, c.0, c.1); let (a, b) = ((p.x - c.0, p.y - c.1), (m.x - c.0, m.y - c.1)); k > 0.8 && k < 1.8 && a.0 * b.0 + a.1 * b.1 < 0. && b.0.hypotenuse(b.1) > 1. });
        if door.is_some() { i.bar = true; h.manner.barred = w.time + 6.; }
    }
    if h.has(Piece::Belt) && i.slot == 0 && w.time > h.manner.used + 1.5 { if let Some(k) = belt(w, chased.map(|c| (c.0, c.1))) { i.slot = k as u8 + 1; h.manner.used = w.time; } }
}

/// What on the belt would help now. What it does not know it tries when nobody is about and it can afford a surprise.
fn belt(w: &World, chased: Option<(f32, &Mob)>) -> Option<usize> {
    let p = &w.player;
    let warden = chased.filter(|c| c.1.kind == MobKind::Warden);
    let kept = w.mobs.iter().any(|m| m.kind == MobKind::Keeper);
    p.items.iter().position(|&item| {
        if !w.knows(item) { return item.info().family != Family::Device && chased.is_none() && p.lives > 1 && w.alarm < ALARM_HUNTS; }
        match item {
            Item::Healing => p.lives < p.max_lives,
            Item::Swiftness => chased.is_some_and(|c| c.0 < 6. && blows(w, c.1) > 2) || w.heat > 7.,
            Item::Mapping => !w.mapped,
            Item::Avarice => p.gems < w.toll,
            Item::Banish => warden.is_some_and(|c| c.0 < 6.),
            Item::Echoes | Item::Dread => warden.is_some_and(|c| c.0 < 9.),
            Item::Wardstone => warden.is_some_and(|c| c.0 > 2. && c.0 < 7.) && p.room >= 0,
            // At its feet as it comes: whoever set it is not caught by it.
            Item::Snare => chased.is_some_and(|c| c.0 > 2. && c.0 < 5. && blows(w, c.1) > 2) && !w.floor.doors.iter().any(|d| d.locked),
            Item::Bomb => !kept && warden.is_some_and(|c| c.0 > 2. && c.0 < 4.),
            Item::Rattle => w.alarm < 1. && warden.is_some_and(|c| c.0 > 5.),
            Item::Mire | Item::Gloom | Item::ThrowingStar => false,
        }
    }).map(|k| p.place(k))
}
