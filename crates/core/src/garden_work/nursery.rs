//! A wooden stake marks three squares of reed roots that can be replanted and cut again.

use crate::World;
use crate::green::Sort;
use crate::heights::Go;
use crate::land::SKY;
use crate::map::{SOLID, Thing, ThingKind};
use crate::state::{Ev, Prompt};
use crate::tuning::{DT, reed_nursery::*};
use gem_matter::{Figure, Stuff, plan, same::{Alike, Same}};

const MARK: i32 = -744;
pub(crate) const STAKE: Figure = Figure::ShelterPost;
/// The stake is a square behind the delver who marks the row, away from the swing of a blade.
const STAKE_BACK: i32 = 2;

struct Bank { x: f32, y: f32, face: f32, along_x: bool }

pub(crate) fn is_marker(t: &Thing) -> bool { t.kind == ThingKind::Trellis && t.n == MARK }

pub(super) fn wood() -> u16 { plan(STAKE).slots.iter().filter(|s| s.stuff == Stuff::Wood).count() as u16 }

impl World {
    fn nursery_at(&self) -> Option<&Thing> {
        self.garden_work_here().then(|| self.floor.things.iter().find(|t| is_marker(t) && !t.gone))?
    }

    fn reed_heads_here(&self, tile: usize) -> u64 {
        self.green.tufts.get(tile).map_or(0, |t| self.shore_reed_heads(tile, t.sort))
    }

    fn reed_row(&self, tile: usize, along_x: bool) -> Option<[usize; 3]> {
        let f = &self.floor;
        let w = f.w as usize;
        let (x, y) = ((tile % w) as i32, (tile / w) as i32);
        let (a, b) = if along_x { (1, 0) } else { (0, 1) };
        if !f.inside(x - a, y - b) || !f.inside(x + a, y + b) { return None; }
        let d = if along_x { 1 } else { w };
        Some([tile - d, tile, tile + d])
    }

    fn reed_row_waits(&self, row: [usize; 3]) -> Option<&'static str> {
        let f = &self.floor;
        if row.into_iter().any(|i| self.reed_heads_here(i) == 0 || f.flags[i] & SOLID != 0 || f.ceil[i] < SKY || f.deck_over(i).is_some()) {
            return Some("A nursery needs three open squares of reeds in a row.");
        }
        if row.into_iter().any(|i| { let (x, y) = self.plot_middle(i); self.watery(x, y) || self.doused_at(x, y) }) {
            return Some("The reed bed is under water. Wait for it to drain.");
        }
        None
    }

    fn nursery_site(&self) -> Option<(usize, Option<Bank>)> {
        let p = &self.player;
        if !self.garden_work_here() || p.motion.bend < 0.5 || self.sim.pitch > AIM { return None; }
        let f = &self.floor;
        let tile = self.aimed_plot(|i, _, _| self.reed_heads_here(i) != 0)?;
        if self.nursery_at().is_some() { return None; }
        let (x, y) = self.plot_middle(tile);
        let from = f.idx(p.x, p.y);
        let reaches = f.feet(from, tile) == Go::Walk && self.sees_plot(x, y, f.ground_at(x, y));
        if !reaches { return None; }
        let w = f.w as usize;
        let (dx, dy) = ((tile % w) as i32 - (from % w) as i32, (tile / w) as i32 - (from / w) as i32);
        let (sx, sy) = (x.floor() as i32 - dx * STAKE_BACK, y.floor() as i32 - dy * STAKE_BACK);
        let stake = (sx as f32 + 0.5, sy as f32 + 0.5);
        let bank = f.idx(stake.0, stake.1);
        let along_x = dx == 0;
        let free = |i| !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i);
        let safe = f.inside(sx, sy) && f.tiles[bank] == crate::map::Tile::Floor && f.flags[bank] & SOLID == 0
            && f.feet(from, bank) == Go::Walk && f.deck_over(bank).is_none()
            && !self.watery(stake.0, stake.1) && !self.doused_at(stake.0, stake.1) && free(bank)
            && self.reed_row(tile, along_x).is_some_and(|row| self.reed_row_waits(row).is_none() && row.into_iter().all(free));
        Some((tile, safe.then(|| Bank { x: stake.0, y: stake.1, face: (dy as f32).arctangent2(dx as f32), along_x })))
    }

    pub(crate) fn reed_nursery_offer(&self) -> Option<(usize, Prompt)> {
        let (tile, bank) = self.nursery_site()?;
        let (x, y) = self.plot_middle(tile);
        let price = wood();
        let held = self.player.craft.store.of(Stuff::Wood);
        let (text, ok) = if bank.is_some() {
            (format!("Mark a reed nursery\n{held}/{price} loose wood. Replant around the stake after a harvest."), held >= price)
        } else { ("Face a dry row of three reed squares with clear bank behind you.".into(), false) };
        Some((tile, Prompt { text, x, y, ok }))
    }

    pub(crate) fn mark_reed_nursery(&mut self, tile: usize) -> bool {
        let Some((_, bank)) = self.nursery_site().filter(|(at, _)| *at == tile) else { return false };
        if let Some(Bank { x, y, face, along_x }) = bank && self.stock_used(Stuff::Wood, wood()) {
            let room = self.floor.room_of(x, y).max(0) as usize;
            let t = self.floor.add_thing(ThingKind::Trellis, x, y, room);
            (t.n, t.v, t.face) = (MARK, along_x as u8, face);
            self.emit(Ev::Bar, x, y, 0.);
            self.say("The stake is on the bank behind you. Bring cuttings to it after the harvest.");
        }
        true
    }

    pub(super) fn marked_reed_row(&self, t: &Thing) -> Option<[usize; 3]> {
        let (dx, dy) = t.out();
        let (x, y) = (t.x + dx * STAKE_BACK as f32, t.y + dy * STAKE_BACK as f32);
        if !self.floor.inside(x.floor() as i32, y.floor() as i32) { return None; }
        self.reed_row(self.floor.idx(x, y), t.v == 1)
    }

    fn nursery_waits(&self, row: [usize; 3]) -> Option<&'static str> {
        if let Some(why) = self.reed_row_waits(row) { return Some(why); }
        let (x, y) = self.plot_middle(row[1]);
        (self.sky_air(x, y) < WARM).then_some("The shoots need warmer ground.")
    }

    fn spent_heads(&self, tile: usize) -> u32 {
        let was = self.touched(tile);
        let grows = (1 << crate::blades::most(Sort::Reed)) - 1;
        (self.reed_heads_here(tile) & grows & was.gone & !was.black).count_ones()
    }

    pub(super) fn reed_nursery_line(&self, t: &Thing) -> Option<(String, bool)> {
        if t.gone || !self.garden_work_here() { return None; }
        let row = self.marked_reed_row(t)?;
        if let Some(why) = self.nursery_waits(row) { return Some((why.into(), false)); }
        if t.t > 0. { return Some((format!("The new reeds are rooting\nReady in {} s", t.t.ceil() as u32), false)); }
        let spent = row.into_iter().map(|i| self.spent_heads(i)).sum::<u32>();
        if spent < CUT_HEADS { return Some((format!("Cut the brown heads in the marked row\n{spent}/{CUT_HEADS} cut"), false)); }
        let held = self.player.craft.store.of(Stuff::Leaf);
        Some((format!("Replant the reed bed\n{held}/{CUTTINGS} loose leaf"), held >= CUTTINGS))
    }

    pub(super) fn replant_reeds(&mut self, i: usize) {
        if !self.reed_nursery_line(&self.floor.things[i]).is_some_and(|(_, ok)| ok) || !self.stock_used(Stuff::Leaf, CUTTINGS) { return; }
        let t = &mut self.floor.things[i];
        t.t = ROOTS;
        let (x, y) = (t.x, t.y);
        self.emit(Ev::Buy, x, y, 0.);
        self.say("The cuttings are in. The bed will root while the yard is awake.");
    }

    pub fn reed_nursery_order(&self) -> Option<String> {
        if !self.garden_work_here() { return None; }
        Some(match self.nursery_at() {
            None => format!("Bring {} wood to mark a reed nursery on the Shore.", wood()),
            Some(t) if t.t > 0. => "The Shore cuttings are rooting. Come back to cut the new reeds.".into(),
            Some(_) => format!("Cut the reeds on the Shore, then take {CUTTINGS} leaf back to the stake to replant."),
        })
    }

    /// Once the bank has a stake, it is the sight to follow. Before then, point to dry reeds near the garden road.
    pub(crate) fn reed_nursery_mark(&self) -> Option<(f32, f32)> {
        if let Some(t) = self.nursery_at() { return Some((t.x, t.y)); }
        let (gx, gy) = crate::garden::GATE;
        self.green.tufts.iter().enumerate().filter(|&(i, tuft)| {
            if self.shore_reed_heads(i, tuft.sort) == 0 || self.floor.flags[i] & SOLID != 0 { return false; }
            let (x, y) = self.plot_middle(i);
            !self.watery(x, y) && !self.doused_at(x, y)
        }).map(|(i, _)| self.plot_middle(i)).min_by(|a, b| {
            let away = |p: &(f32, f32)| (p.0 - gx).hypotenuse(p.1 - gy);
            away(a).against(&away(b))
        })
    }

    pub(super) fn reed_nursery_step(&mut self) {
        let Some(t) = self.nursery_at().filter(|t| t.t > 0.) else { return };
        let Some(row) = self.marked_reed_row(t) else { return };
        let id = t.id;
        if self.nursery_waits(row).is_some() { return; }
        let t = &mut self.floor.things[id];
        t.t = (t.t - DT).larger(0.);
        if t.t > 0. { return; }
        for tile in row {
            let heads = self.reed_heads_here(tile);
            self.grow_reed_heads(tile, heads);
        }
    }
}
