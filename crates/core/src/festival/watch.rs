//! The terrace chart makes a time to wait for a real fall. The lantern oil pays for the watch, and the star lies where it fell.

use crate::World;
use crate::heights::Go;
use crate::map::{SOLID, Thing, ThingKind, Tile};
use crate::tuning::stars::{CHART_CLEAR, WATCH_OIL};
use gem_matter::{Stuff, same::Same};

const CHART: i32 = -764;

pub(crate) fn is_star_chart(t: &Thing) -> bool { t.kind == ThingKind::Lever && t.n == CHART }

impl World {
    /// Bram leaves one chart at the lookout he reaches. The spot in front stays open for the delver.
    pub(crate) fn stands_star_chart(&mut self, from: (f32, f32)) {
        if self.floor.things.iter().any(is_star_chart) { return; }
        let f = &self.floor;
        let here = f.idx(from.0, from.1);
        for (dx, dy) in crate::building::SIDES {
            let (x, y) = (from.0 + dx as f32, from.1 + dy as f32);
            let i = f.idx(x, y);
            if f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0 || !f.under_sky(x, y) || f.feet(here, i) != Go::Walk
                || f.things.iter().any(|t| !t.gone && (t.x - x).hypotenuse(t.y - y) < CHART_CLEAR) { continue; }
            let room = f.room_at[i].max(0) as usize;
            let Some((a, b)) = crate::building::SIDES.into_iter().find(|&(a, b)| {
                let (u, v) = (x + a as f32, y + b as f32);
                let front = f.idx(u, v);
                (u, v) != from && f.tiles[front] == Tile::Floor && f.flags[front] & SOLID == 0 && f.feet(i, front) == Go::Walk
                    && f.things.iter().all(|t| t.gone || (t.x - u).hypotenuse(t.y - v) >= CHART_CLEAR)
            }) else { continue; };
            let t = self.floor.add_thing(ThingKind::Lever, x, y, room);
            (t.n, t.face) = (CHART, (b as f32).arctangent2(a as f32));
            return;
        }
    }

    pub fn village_watch_at(&self) -> Option<(f32, f32)> {
        if !self.has_village_festival() { return None; }
        self.floor.things.iter().find(|t| is_star_chart(t) && !t.gone && self.has_arm(t.id)).map(|t| (t.x, t.y))
    }

    pub(crate) fn star_chart_line(&self, t: &Thing) -> Option<(String, bool)> {
        if !self.has_village_festival() { return None; }
        Some(if !self.solo_procession() { ("Keep the star watch on a solo visit".into(), false) }
            else if !self.has_arm(t.id) { ("The chart stand has broken".into(), false) }
            else if self.star_at().is_some() { ("A star is on its way. Look up from the terrace.".into(), false) }
            else if self.village_star_at().is_some() { ("Follow the star marked where it landed".into(), false) }
            else if self.watch_nights().next().is_none() { ("No fall is due in the chart’s next nights. Check back after a dive.".into(), false) }
            else if self.player.gear.fuel != Stuff::Oil || self.player.oil < WATCH_OIL {
                (format!("Keep a star watch\nBring {WATCH_OIL} lamp oil. One sunflower harvest fills the measure."), false)
            } else {
                (format!("Keep a star watch\nSpend {WATCH_OIL} lamp oil to wait for a forecast fall"), true)
            })
    }

    pub(crate) fn use_star_chart(&mut self, t: &Thing) {
        if t.gone || !self.star_chart_line(t).is_some_and(|(_, ok)| ok) { return; }
        let step = self.floor.steps((self.player.x, self.player.y));
        let next = self.watch_nights().find_map(|night| {
            let (x, y) = self.star_spot(night)?;
            (step[self.floor.idx(x, y)] != u16::MAX).then_some((night, (x, y)))
        });
        let Some((night, at)) = next else { return self.say("There is no clear trail to the predicted falls from here."); };
        if !self.watch_star(night, at) { return; }
        self.player.oil -= WATCH_OIL;
        self.say("The watch ends as a star comes down. The terrace chart will mark where it lands.");
    }
}
