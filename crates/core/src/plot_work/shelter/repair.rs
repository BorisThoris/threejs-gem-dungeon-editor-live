//! A new roof panel seats on the old frame. A missing shore needs more than a panel.

use super::{CAP_FIT, JOIST, PLANKS, SCREEN, SHELTER_CAP, THICK, Work, span_at, span_of};
use crate::land::{SKY, Soil};
use crate::map::{Thing, Tile};
use crate::state::World;

const LOOK_UP: f32 = 0.4;

impl World {
    fn shelter_ends(&self, span: u16) -> Option<[&Thing; 2]> {
        let mut ends = self.floor.things.iter().filter(|t| !t.gone && span_of(t) == Some(span));
        let (a, b) = (ends.next()?, ends.next()?);
        (a.v != b.v).then_some([a, b])
    }

    pub(super) fn first_missing_panel(&self) -> Option<usize> {
        let f = &self.floor;
        f.things.iter().filter(|t| t.v == SCREEN && !t.gone).filter_map(span_of).find_map(|span| {
            let [a, b] = self.shelter_ends(span)?;
            let ends = [f.idx(a.x, a.y), f.idx(b.x, b.y)];
            [(ends[0] + ends[1]) / 2, ends[0], ends[1]].into_iter().find(|&i| f.deck_over(i).is_none())
        })
    }

    pub(super) fn shelter_patch(&self, tile: usize) -> Option<Work> {
        if self.sim.pitch < LOOK_UP { return None; }
        let f = &self.floor;
        let (x, y) = self.plot_middle(tile);
        let middle_span = span_at(x, y);
        let span = f.things.iter().filter(|t| !t.gone).find_map(|t| {
            let span = span_of(t)?;
            (span == middle_span || f.idx(t.x, t.y) == tile).then_some(span)
        })?;
        if let Some(k) = f.deck_over(tile) {
            if f.decks[k].span != span { return Some(Work::Wait("Clear the boards in that space first")); }
            return Some(Work::Wait("There is already a roof panel here"));
        }
        let Some([a, b]) = self.shelter_ends(span) else { return Some(Work::Wait("Both supports are needed to replace a roof panel")) };
        let [a, b] = [a, b].map(|t| f.ground_at(t.x, t.y));
        let top = f.decks.iter().find(|d| d.span == span).map_or((a + b) * 0.5 + SHELTER_CAP + PLANKS + JOIST, |d| d.top);
        if [a, b].into_iter().any(|ground| (ground + SHELTER_CAP + PLANKS + JOIST - top).abs() > CAP_FIT) {
            return Some(Work::Wait("The supports no longer meet the roof"));
        }
        if f.tiles[tile] != Tile::Floor || f.soil[tile] != Soil::Meadow || f.ceil[tile] < SKY || !self.roof_headroom(tile, top)
            || self.watery(x, y) || self.doused_at(x, y) || !self.sees_plot(x, y, top - THICK)
            || self.mobs.iter().any(|m| !m.gone && f.idx(m.x, m.y) == tile)
            || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == tile && span_of(t) != Some(span))
        {
            return Some(Work::Wait("Clear the gap and face it from the open side"));
        }
        Some(Work::Patch { span, top })
    }
}
