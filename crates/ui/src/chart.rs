//! The map. One image serves the corner, the overlay and the full sheet; it is redrawn only when what it shows changes.

use crate::MapImage;
use gem_core::map::{Door, DoorKind, RoomKind, ThingKind, Tile};
use gem_core::nature::{Bent, Nature};
use gem_core::World;

/// Light on dark for the corner, ink on parchment for the sheet, thin washes over the view.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style { #[default] Corner, Sheet, Overlay }

#[derive(Default)]
pub struct Chart { key: u64, pub k: i32, known: Vec<u8>, walk: Vec<(i32, i32, i32)>, /// Which kinds of ground are on it, in the order of `Bent`.
    pub ground: [bool; 4] }

/// What the ground was like where the player has been, drawn as an engraver would: each kind a hatching of its own, so that it is
/// told by its shape, and closer where there is more of it. Which kind it is at a point, and how much.
fn ground(n: &Nature, x: f32, y: f32) -> Option<(Bent, f32)> { Bent::ALL.into_iter().map(|b| (b, n.at(x, y, b))).filter(|g| g.1 > 0.4).max_by(|a, b| a.1.total_cmp(&b.1)) }
/// Whether there is ink at a pixel of it.
pub fn hatch(b: Bent, much: f32, x: i32, y: i32) -> bool {
    let p = if much > 0.7 { 4 } else { 6 };
    let row = |a: i32, b: i32| a % p == 0 && (b + a / p % 2 * 3) % 6 < 3;
    match b { Bent::Wet => row(y, x), Bent::Hot => row(x, y), Bent::Ore => (x + y) % p == 0 && (x - y).rem_euclid(8) < 5,
        // Small crosses, set as bricks are.
        Bent::Ether => { let q = p + 2; let (a, b) = ((x + y / q % 2 * (q / 2)) % q, y % q); a == 1 && b < 3 || b == 1 && a < 3 } }
}
/// A shade under the paper, each its own colour as well for whoever can tell them apart.
pub fn hatched(b: Bent) -> [u8; 3] { match b { Bent::Wet => [104, 132, 138], Bent::Hot => [184, 108, 72], Bent::Ore => [128, 110, 84], Bent::Ether => [92, 140, 116] } }
pub fn ground_name(b: Bent) -> &'static str { match b { Bent::Wet => "Wet ground", Bent::Hot => "Warm rock", Bent::Ore => "Ore in the rock", Bent::Ether => "Ether comes up" } }

/// How much of a room the player may be shown: 0 nothing, 1 that it is there, 2 all of it.
pub fn known(w: &World, id: usize) -> u8 { let r = &w.floor.rooms[id]; if r.visited { 2 } else if r.charted { 1 } else { 0 } }
pub fn dark(w: &World) -> bool { w.time < w.player.gloom_until }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DoorLook { Open, Locked, Barred, Grate }
pub fn look(w: &World, d: &Door) -> DoorLook {
    if d.barred { DoorLook::Barred } else if d.grate_until > w.time { DoorLook::Grate } else if d.locked { DoorLook::Locked } else { DoorLook::Open }
}
fn door_known(w: &World, d: &Door) -> bool { (d.kind != DoorKind::Crack || d.open > 0.) && known(w, d.room) > 0 }
fn door_tiles(d: &Door) -> [(i32, i32); 2] { [(d.x, d.y), if d.across { (d.x, d.y + 1) } else { (d.x + 1, d.y) }] }

impl Chart {
    /// Redraws `out` at `k` pixels a tile if anything on it moved.
    pub fn update(&mut self, w: &World, style: Style, k: i32, contrast: bool, out: &mut MapImage) {
        let mut h = 0xcbf29ce484222325u64;
        let mut eat = |v: u64| h = (h ^ v).wrapping_mul(0x100000001b3);
        for v in [w.seed as u64, k as u64, style as u64, dark(w) as u64, contrast as u64, w.player.room as u64] { eat(v); }
        for r in &w.floor.rooms { eat(r.visited as u64 | (r.charted as u64) << 1); }
        for d in &w.floor.doors { eat(look(w, d) as u64 | ((d.open > 0. && d.kind == DoorKind::Crack) as u64) << 3); }
        eat(w.floor.opened.len() as u64);
        eat(w.streams.rev as u64);
        let of = w.floor.which();
        for v in [of.seed as u64, of.place.0 as u64, of.anew as u64] { eat(v); }
        if h == self.key && out.w > 0 { return; }
        (self.key, self.k) = (h, k);
        self.draw(w, style, k, contrast, out);
        out.version = out.version.wrapping_add(1);
    }

    fn draw(&mut self, w: &World, style: Style, k: i32, contrast: bool, out: &mut MapImage) {
        let f = &w.floor;
        (out.w, out.h) = ((f.w * k) as u32, (f.h * k) as u32);
        out.rgba.clear();
        out.rgba.resize((out.w * out.h * 4) as usize, 0);
        self.ground = [false; 4];
        if dark(w) { return; }
        let at = |x: i32, y: i32| (x >= 0 && y >= 0 && x < f.w && y < f.h).then(|| (y * f.w + x) as usize);

        // What is known, tile by tile: 1 heard of, 2 seen, 3 where the player is.
        self.known.clear();
        self.known.resize(f.tiles.len(), 0);
        for (i, &r) in f.room_at.iter().enumerate() {
            if r >= 0 && f.tiles[i].open() { let v = known(w, r as usize); self.known[i] = if v == 2 && r as i32 == w.player.room { 3 } else { v }; }
        }
        // Passages are followed out from their doors: all the way if both ends are known, a few paces if not.
        for d in f.doors.iter().filter(|d| door_known(w, d)) {
            let end = known(w, d.other);
            let (v, reach) = if known(w, d.room) == 2 && end == 2 { (2, 999) } else if end > 0 { (1, 999) } else { (1, 5) };
            self.walk.clear();
            for (x, y) in door_tiles(d) { self.walk.push((x, y, 0)); }
            let mut n = 0;
            while n < self.walk.len() {
                let (x, y, gone) = self.walk[n];
                n += 1;
                let Some(i) = at(x, y) else { continue };
                if !f.tiles[i].open() || f.room_at[i] >= 0 || self.known[i] >= v && gone > 0 { continue; }
                self.known[i] = self.known[i].max(v);
                if gone < reach { for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { self.walk.push((x + dx, y + dy, gone + 1)); } }
            }
        }

        let (fill, water, line) = match (style, contrast) {
            (Style::Overlay, false) => ([[28, 27, 38], [35, 38, 48], [55, 45, 37]], [42, 114, 148], [[165, 154, 142], [246, 208, 148], [255, 242, 188]]),
            (Style::Corner, false) => ([[38, 33, 45], [62, 53, 68], [96, 78, 70]], [40, 66, 84], [[104, 92, 92], [202, 178, 132], [255, 226, 160]]),
            (Style::Corner | Style::Overlay, true) => ([[30, 30, 30], [70, 70, 70], [120, 110, 80]], [30, 70, 130], [[170, 170, 170], [255, 255, 255], [255, 240, 120]]),
            (Style::Sheet, _) => ([[190, 168, 124], [222, 203, 162], [240, 224, 184]], [168, 184, 172], [[136, 108, 80], [66, 44, 34], [66, 44, 34]]),
        };
        let mut px = |x: i32, y: i32, c: [u8; 3], alpha: u8| {
            if x < 0 || y < 0 || x >= out.w as i32 || y >= out.h as i32 { return; }
            let i = ((y * out.w as i32 + x) * 4) as usize;
            out.rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], alpha]);
        };
        let floor_alpha = if style != Style::Overlay { 255 } else if contrast { 146 } else { 80 };
        // Walls first, drawn just outside the floor so rooms keep their true size; then floors, which no corner may bite.
        for walls in [true, false] { for y in 0..f.h { for x in 0..f.w {
            let i = (y * f.w + x) as usize;
            let v = self.known[i];
            if v == 0 { continue; }
            if !walls {
                let c = if w.watery(x as f32 + 0.5, y as f32 + 0.5) && v > 1 { water } else { fill[v as usize - 1] };
                for a in 0..k { for b in 0..k { px(x * k + a, y * k + b, c, floor_alpha); } }
                // Only on the sheet, and only where the player has been: what lies further on is theirs to reckon.
                if style == Style::Sheet && v > 1 && f.tiles[i] != Tile::Water && let Some((b, much)) = ground(&f.nature, x as f32, y as f32) {
                    self.ground[b as usize] = true;
                    for n in 0..k * k { let (x, y) = (x * k + n % k, y * k + n / k); if hatch(b, much, x, y) { px(x, y, hatched(b), 255); } }
                }
                continue;
            }
            let l = line[v as usize - 1];
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if at(x + dx, y + dy).is_some_and(|n| f.tiles[n].open()) { continue; }
                for a in -1..=k {
                    match (dx, dy) { (1, 0) => px(x * k + k, y * k + a, l, 255), (-1, 0) => px(x * k - 1, y * k + a, l, 255), (0, 1) => px(x * k + a, y * k + k, l, 255), _ => px(x * k + a, y * k - 1, l, 255) }
                }
            }
        } } }

        let ink = |c: [u8; 3], d: [u8; 3]| if style == Style::Sheet { d } else { c };
        for d in f.doors.iter().filter(|d| door_known(w, d) && !matches!(d.kind, DoorKind::Crack | DoorKind::Arch)) {
            let what = look(w, d);
            if what == DoorLook::Open {
                let (c, m) = (ink([148, 108, 62], [150, 96, 52]), (k - 1) / 2);
                for (x, y) in door_tiles(d) { for a in 0..k { if d.across { px(x * k + m, y * k + a, c, 255) } else { px(x * k + a, y * k + m, c, 255) } } }
                continue;
            }
            // Five by five signs, each its own shape: a block with a hole, a cross, three bars.
            let (cx, cy) = if d.across { (d.x * k + k / 2, (d.y + 1) * k) } else { ((d.x + 1) * k, d.y * k + k / 2) };
            let c = match what { DoorLook::Locked => ink([244, 190, 84], [160, 92, 20]), DoorLook::Barred => ink([240, 214, 170], [120, 40, 30]), _ => ink([190, 196, 214], [60, 56, 74]) };
            for y in -3..=3i32 { for x in -3..=3i32 {
                let far = x.abs().max(y.abs());
                let on = far <= 2 && match what { DoorLook::Locked => far > 0, DoorLook::Barred => x.abs() == y.abs(), _ => x % 2 == 0 };
                px(cx + x, cy + y, if on { c } else { ink([14, 11, 16], [222, 203, 162]) }, 255);
            } }
        }
    }
}

/// A sign on the map: what it is, where in tiles, and a number to write beside it (0 for none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sign { pub icon: crate::icons::Icon, pub x: f32, pub y: f32, pub n: i32, /// Spent, or only heard of.
    pub faint: bool }

pub fn signs(w: &World, mut each: impl FnMut(Sign)) {
    use crate::icons::Icon::*;
    if dark(w) { return; }
    for r in &w.floor.rooms {
        let v = known(w, r.id);
        let done = |k: ThingKind| w.floor.things.iter().any(|t| t.room == r.id && t.kind == k && t.on);
        if v > 0 {
            let (icon, used) = match r.kind {
                RoomKind::Exit => (Some(MStairs), false), RoomKind::Shop => (Some(MShop), false), RoomKind::Shrine => (Some(MShrine), done(ThingKind::Font)),
                RoomKind::Vault => (Some(MVault), v == 2), RoomKind::Arena => (Some(MArena), done(ThingKind::Plinth)),
                RoomKind::Memory | RoomKind::Ledger => (Some(MRune), done(ThingKind::Lectern)), RoomKind::Treasure => (Some(MChest), done(ThingKind::Chest)),
                RoomKind::Boss => (Some(MSkull), false), RoomKind::Start => (Some(MStart), true), _ => (None, false),
            };
            let (x, y) = (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.);
            // Standing on the way in, you are the better mark for it.
            let under = r.kind == RoomKind::Start && (w.player.x - x).hypot(w.player.y - y) < 3.;
            if let Some(icon) = icon && !under { each(Sign { icon, x, y, n: 0, faint: used || v == 1 }); }
        }
        if r.marked { each(Sign { icon: MMark, x: r.x as f32 + 1.5, y: r.y as f32 + 1.5, n: 0, faint: false }); }
        if r.felt && let Some(d) = w.floor.doors.iter().find(|d| d.kind == DoorKind::Crack && d.room == r.id && d.open <= 0.) {
            let c = d.center();
            each(Sign { icon: MDraft, x: c.0, y: c.1, n: 0, faint: false });
        }
    }
    // The signs point to landmarks without filling in the country between them.
    let above = w.ways.above && w.floor.is_country();
    let lamp = w.lamp_for_signs().map(|t| t.id);
    for t in w.floor.things.iter().filter(|t| !t.gone) {
        let (icon, n) = match t.kind {
            ThingKind::Nest if t.n > 0 && known(w, t.room) == 2 => (MNest, t.n),
            ThingKind::Lamppost if above && !w.home.road && (lamp == Some(t.id) || known(w, t.room) == 2) => (MLamp, 0),
            ThingKind::Stairs if above && w.home.road => {
                let icon = match t.n { 1 => MCave, 2 => MCellar, _ => continue };
                (icon, gem_core::ways::DEEP[t.n as usize] as i32)
            }
            _ => continue,
        };
        each(Sign { icon, x: t.x, y: t.y, n, faint: false });
    }
    if let Some((x, y)) = w.village_bell_at() { each(Sign { icon: MBell, x, y, n: 0, faint: false }); }
    if let Some((x, y)) = w.village_watch_at() { each(Sign { icon: MLookout, x, y, n: 0, faint: false }); }
    if let Some((x, y)) = w.village_star_at() { each(Sign { icon: Star, x, y, n: 0, faint: false }); }
    let tow = w.tow_survey_mark();
    for (post, x, y) in w.east_marks() {
        let icon = match post { gem_core::east::Post::Shore if tow.is_some() => continue,
            gem_core::east::Post::Shore => MShore, gem_core::east::Post::Pass => MFootpath };
        each(Sign { icon, x, y, n: 0, faint: false });
    }
    if let Some((x, y)) = tow { each(Sign { icon: MShore, x, y, n: 0, faint: false }); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_village_bell_enters_the_chart_after_the_crown() {
        use gem_core::{Deed, Delver, Records, World, house::Shown};
        for crowned in [false, true] {
            let records = Records { deeds: if crowned { vec![Deed::Crowned] } else { vec![] }, ..Default::default() };
            let w = World::above_as(7, Delver::ALL[0], 7, Default::default(), Shown::of(&records));
            let mut bell = vec![];
            signs(&w, |g| if g.icon == crate::icons::Icon::MBell { bell.push((g.x, g.y)); });
            assert_eq!(bell, w.village_bell_at().into_iter().collect::<Vec<_>>());
            assert_eq!(bell.len(), crowned as usize);
        }
    }

    #[test]
    fn road_signs_give_away_the_back_stairs_but_not_the_ground() {
        use crate::icons::Icon::{MCave, MCellar, MLamp};
        let road = |w: &World| {
            let mut marks = vec![];
            signs(w, |g| if matches!(g.icon, MCave | MCellar | MLamp) { marks.push(g); });
            marks
        };
        let ground = |w: &World| {
            let mut out = MapImage::default();
            Chart::default().update(w, Style::Sheet, 2, false, &mut out);
            out.rgba
        };
        let mut w = World::above(7, gem_core::Delver::ALL[0]);
        for r in &mut w.floor.rooms { (r.visited, r.charted) = (false, true); }
        assert!(road(&w).is_empty());
        for r in &mut w.floor.rooms { r.charted = false; }
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Lamppost) { w.floor.rooms[t.room].visited = true; }
        let lamps = road(&w);
        assert!(lamps.len() == 2 && lamps.iter().all(|g| g.icon == MLamp));
        for r in &mut w.floor.rooms { r.visited = false; }
        let before = ground(&w);
        w.lab_store(gem_matter::Stuff::Wood, 1);
        let first = w.lamp_for_signs().expect("wood gives one lamp direction").id;
        let mark = lamps.iter().find(|g| (g.x, g.y) == (w.floor.things[first].x, w.floor.things[first].y)).unwrap();
        assert_eq!(road(&w), vec![*mark]);
        assert_eq!(before, ground(&w));
        w.floor.things[first].gone = true;
        let other = road(&w);
        assert!(other.len() == 1 && other[0].icon == MLamp && other[0] != *mark);
        w.floor.things[first].gone = false;
        w.home.road = true;
        let marks = road(&w);
        assert_eq!(marks.len(), 2);
        for (n, icon) in [(1, MCave), (2, MCellar)] {
            let stair = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == n).unwrap();
            assert!(marks.contains(&Sign { icon, x: stair.x, y: stair.y, n, faint: false }));
        }
        assert!(before == ground(&w));
        w.ways.above = false;
        assert!(road(&w).is_empty());
        w.ways.above = true;
        w.player.gloom_until = w.time + 1.;
        assert!(road(&w).is_empty());
    }

    /// The ground is drawn where somebody has been and nowhere else, and each kind can be told by its shape alone.
    #[test]
    fn the_map_says_what_the_ground_was_like_and_not_what_it_will_be() {
        let mut w = World::new(7, gem_core::Delver::ALL[0]);
        let n = w.floor.rooms.len();
        // Two maps of a floor that differ only in the ground. Whatever is not the same on both was drawn from it.
        let told = |w: &mut World| {
            let (mut a, mut b) = (MapImage::default(), MapImage::default());
            Chart::default().update(w, Style::Sheet, 4, false, &mut a);
            let was = std::mem::take(&mut w.floor.nature);
            Chart::default().update(w, Style::Sheet, 4, false, &mut b);
            w.floor.nature = was;
            (0..(a.w * a.h) as usize).filter(|i| a.rgba[i * 4..i * 4 + 4] != b.rgba[i * 4..i * 4 + 4]).map(|i| (i as i32 % a.w as i32 / 4, i as i32 / a.w as i32 / 4)).collect::<Vec<_>>()
        };
        let mut last = 0;
        for r in 0..n {
            for (k, o) in w.floor.rooms.iter_mut().enumerate() { (o.visited, o.charted) = (k <= r, true); }
            let all = told(&mut w);
            for (x, y) in &all { let at = w.floor.room_of(*x as f32, *y as f32); assert!(at <= r as i32, "room {at} is given away before anybody has been in it"); }
            assert!(all.len() >= last);
            last = all.len();
        }
        assert!(last > 200, "{last} pixels of ground");
        for a in Bent::ALL { for b in Bent::ALL {
            let same = (0..576).filter(|i| hatch(a, 0.9, i % 24, i / 24) && hatch(b, 0.9, i % 24, i / 24)).count();
            let ink = (0..576).filter(|i| hatch(a, 0.9, i % 24, i / 24)).count();
            assert!((60..260).contains(&ink) && (a == b || same * 2 < ink), "{a:?} and {b:?} look alike: {same} of {ink}");
        } }
    }

    /// A wall that comes down is on the map without anybody asking for a new one.
    #[test]
    fn a_gap_is_drawn_once_it_is_there() {
        let mut w = World::lab_weak(1);
        for r in &mut w.floor.rooms { r.visited = true; }
        let (mut chart, mut out) = (Chart::default(), MapImage::default());
        chart.update(&w, Style::Corner, 4, false, &mut out);
        let (was, version) = (out.rgba.clone(), out.version);
        let input = |attack| gem_core::Input { aim: Some(w.player.face), attack, ..Default::default() };
        let (strike, wait) = (input(true), input(false));
        for _ in 0..30 {
            if !w.floor.opened.is_empty() { break; }
            w.step(&strike);
            for _ in 0..50 { w.step(&wait); }
        }
        let i = w.floor.opened[0] as i32;
        let wide = out.w as i32;
        let mid = |rgba: &[u8]| { let at = (((i / w.floor.w) * 4 + 2) * wide + (i % w.floor.w) * 4 + 2) as usize * 4; rgba[at..at + 4].to_vec() };
        assert_eq!(mid(&was)[3], 0, "it was wall");
        chart.update(&w, Style::Corner, 4, false, &mut out);
        assert!(out.version != version && mid(&out.rgba)[3] == 255, "and now it is floor");
    }
}
