//! Windfall timber and the ravine crossing. Repairs follow the bank seats that the seeded bridge was built on.

use crate::decks::{HEADROOM, THICK};
use crate::heights::{CLIMB, HEAD, WAYS};
use crate::map::{Floor, SOLID, Thing, ThingKind, Tile};
use crate::ravine::Cut;
use crate::sim::{Target, angle_gap};
use crate::state::{Ev, Prompt, World};
use crate::support::{Load, On, Rest};
use crate::tuning::{USE_REACH, noise};
use gem_matter::same::Same;
use gem_matter::{Figure, Stuff, plan};

mod saw;
mod brushwood;
pub(crate) use brushwood::is_brushwood;
pub use saw::bench_figure;
pub(crate) use saw::is_saw;

const SPAN: u16 = 1;
const REPAIR: u8 = 1;
const WINDFALL: u8 = 1;
const PENDING: i32 = 1;
const WITHDRAWN: i32 = -1;

pub fn boards_figure(t: &Thing) -> Figure {
    if t.v == REPAIR { Figure::RepairBoards } else { Figure::Boards }
}

fn was_windfall(t: &Thing) -> bool { t.kind == ThingKind::Log && t.v == WINDFALL }
pub(crate) fn is_windfall(t: &Thing) -> bool { was_windfall(t) && t.n != WITHDRAWN }
pub(crate) fn log_figure(t: &Thing) -> Figure { if is_brushwood(t) { Figure::Brushwood } else { Figure::Log } }

/// Every held grain on the replacement has been paid for. Nothing is owed against another piece of furniture.
pub fn bridge_wood() -> u16 { plan(Figure::RepairBoards).slots.iter().filter(|s| s.stuff == Stuff::Wood).count() as u16 }

fn seat(f: &Floor, cut: &Cut, t: &Thing) -> bool {
    let (left, top, right, bottom) = cut.heads();
    let (x, y) = (t.x as i32, t.y as i32);
    let tile = f.idx(t.x, t.y);
    (left as i32..=right as i32).contains(&x) && (top as i32..bottom as i32).contains(&y)
        && cut.floor(x, y).is_some()
        && f.tiles[tile] == Tile::Floor
        && f.ground[tile] <= cut.high - THICK - HEADROOM
        && f.ceil[tile] >= cut.high + HEADROOM
}

/// The old boards on one edge came down before anybody was there. The row next to them remains as it was.
pub(crate) fn lay(f: &mut Floor) {
    if !f.is_country() { return; }
    let cut = Cut::new(f.seed);
    let (cx, cy) = cut.run[2];
    let tile = f.idx(cx - 1., cy - 1.);
    if let Some(i) = f.things.iter().position(|t| t.kind == ThingKind::Boards && f.idx(t.x, t.y) == tile)
        && f.lift_deck(tile).is_some()
    {
        f.things[i].gone = true;
    }
    let _ = lay_windfall(f);
    let _ = brushwood::lay(f);
}

fn lay_windfall(f: &mut Floor) -> Option<usize> {
    if f.things.iter().any(is_windfall) { return None; }
    let (x, y) = crate::land::STACKED[0];
    let stood = (x - 3., y + 4.);
    let paths = f.steps(stood);
    let fit = |x, y| {
        let i = f.idx(x, y);
        matches!(f.soil_at(x, y), crate::land::Soil::Meadow | crate::land::Soil::Wood)
            && (-1i32..=1).all(|b| (-1i32..=1).all(|a| {
                let j = f.idx(x + a as f32, y + b as f32);
                f.tiles[j] == Tile::Floor && f.flags[j] & SOLID == 0 && paths[j] < u16::MAX
                    && (a.abs() + b.abs() != 1 || f.feet(i, j) == crate::heights::Go::Walk)
            }))
            && !f.things.iter().any(|t| !t.gone && (t.x - x).hypotenuse(t.y - y) < 1.65)
    };
    let shoulder = (1..=10).flat_map(|b| (4..=13).map(move |a| (a, b)))
        .filter(|&(a, b)| fit(x - a as f32, y + b as f32))
        .min_by_key(|&(a, b)| (a - 3) * (a - 3) + (b - 3) * (b - 3));
    let (a, b) = shoulder?;
    let (x, y) = (x - a as f32, y + b as f32);
    let room = f.room_of(x, y).max(0) as usize;
    let withdrawn = f.things.iter().position(|t| was_windfall(t) && t.n == WITHDRAWN);
    let new = f.add_thing(ThingKind::Log, x, y, room);
    new.v = WINDFALL;
    let at = new.id;
    if let Some(i) = withdrawn {
        let mut log = f.things.pop().expect("a new windfall");
        log.id = i;
        f.things[i] = log;
        return Some(i);
    }
    Some(at)
}

impl World {
    pub(crate) fn stands_windfall(&mut self) {
        if !self.home.road || !self.floor.is_country() || self.seats() != 1 { return; }
        for t in self.floor.things.iter_mut().filter(|t| is_windfall(t) && t.n == PENDING) { t.n = 0; }
        if let Some(i) = lay_windfall(&mut self.floor) { self.floor.things[i].n = PENDING; }
        self.stands_brushwood();
    }

    /// Only the storm timber drawn by the attempted sale is taken back when the receipt cannot be saved.
    pub(crate) fn withdraw_windfall(&mut self) {
        self.withdraw_brushwood();
        let Some(i) = self.floor.things.iter().position(|t| is_windfall(t) && t.n == PENDING && !t.gone) else { return };
        if self.prop(i).is_some() { return; }
        if i + 1 == self.floor.things.len() { self.floor.things.pop(); }
        else { (self.floor.things[i].gone, self.floor.things[i].n) = (true, WITHDRAWN); }
    }

    /// A repair must have a way to ground through one of its joints.
    fn bears_bridge(&self, t: &Thing, top: f32) -> bool {
        let f = &self.floor;
        let loose = f.unborne();
        WAYS.into_iter().any(|(a, b)| {
            let (x, y) = (t.x + a as f32, t.y + b as f32);
            let tile = f.idx(x, y);
            (f.flags[tile] & SOLID == 0 && (f.ground_at(x, y) - top).abs() <= CLIMB)
                || f.deck_over(tile).is_some_and(|k| {
                    let d = &f.decks[k];
                    d.raft == 0 && d.span == SPAN && (d.top - top).abs() <= CLIMB && !loose.contains(&tile)
                })
        })
    }

    pub(crate) fn west_offer(&self) -> Option<(Target, Prompt)> {
        if !self.home.road || !self.ways.above || !self.floor.is_country() || self.player.vz != 0. { return None; }
        let p = &self.player;
        // Look for a known empty seat before surveying the bridge again.
        let mut close = self.floor.things.iter().filter_map(|t| {
            if !t.gone || t.kind != ThingKind::Boards || self.floor.deck_over(self.floor.idx(t.x, t.y)).is_some() { return None; }
            let (dx, dy) = (t.x - p.x, t.y - p.y);
            let d = dx.hypotenuse(dy);
            (d <= USE_REACH && angle_gap(dy.arctangent2(dx), p.face) <= 0.8).then_some((t, d))
        }).peekable();
        close.peek()?;
        let cut = Cut::new(self.floor.seed);
        if (p.z - cut.high).abs() > CLIMB { return None; }
        let sees = |t: &Thing| crate::nav::sees(&self.floor, (p.x, p.y, p.z + HEAD * 0.7), (t.x, t.y, cut.high + 0.15), true);
        let (t, _) = close.filter(|(t, _)| seat(&self.floor, &cut, t) && sees(t))
            .min_by(|a, b| a.1.against(&b.1).then(a.0.id.cmp(&b.0.id)))?;
        let cost = bridge_wood();
        let held = p.craft.store.of(Stuff::Wood);
        let (text, ok) = if !self.bears_bridge(t, cut.high) {
            ("Bridge has nothing to rest on here".into(), false)
        } else if held < cost {
            (format!("Replace the missing boards\n{held}/{cost} wood. Split a windfall by the lean-to"), false)
        } else {
            (format!("Lay boards across the gap\nSpend {cost} loose wood"), true)
        };
        Some((Target::Bridge(t.id), Prompt { text, x: t.x, y: t.y, ok }))
    }

    pub(crate) fn west_build(&mut self, i: usize) {
        if !matches!(self.west_offer(), Some((Target::Bridge(j), p)) if j == i && p.ok) { return; }
        if !self.player.craft.store.spend(Stuff::Wood, bridge_wood()) { return; }
        let t = &self.floor.things[i];
        let (x, y) = (t.x, t.y);
        self.lay_paid_boards(x, y, Cut::new(self.floor.seed).high, SPAN);
        self.emit(Ev::Bar, x, y, 0.);
        self.noise(x, y, noise::BAR, true);
        self.say("New boards span the gap.");
    }

    /// What paid-for boards are made of, with the same structural record wherever they are laid.
    pub(crate) fn lay_paid_boards(&mut self, x: f32, y: f32, top: f32, span: u16) {
        let tile = self.floor.idx(x, y);
        let id = self.floor.lay_boards(x as i32, y as i32, top, span);
        self.floor.things[id].v = REPAIR;
        self.props.retain(|p| p.thing != id);
        let load = Load::Boards(tile);
        self.building.rests.retain(|r| r.load != load);
        self.building.falls.retain(|r| r.load != load);
        self.building.rests.push(Rest { load, on: On::Thing(id) });
        (self.sim.dirty, self.sim.spans_ask) = (true, true);
        self.building.rev = self.building.rev.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input};
    use crate::tuning::DT;

    fn at(w: &mut World, from: (f32, f32), to: (f32, f32), z: f32) {
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py, p.z, p.pz, p.vz, p.stood) = (from.0, from.1, from.0, from.1, z, z, 0., from);
        p.face = (to.1 - from.1).arctangent2(to.0 - from.0);
    }

    fn paid_yard(seed: u32) -> World {
        World::above_as(seed, Delver::ALL[0], 7, crate::home::Home { road: true, ..Default::default() }, Default::default())
    }

    fn stock(w: &World) -> u16 { w.player.craft.store.of(Stuff::Wood) }

    fn gap(w: &World) -> &Thing {
        let cut = Cut::new(w.floor.seed);
        w.floor.things.iter().find(|t| t.kind == ThingKind::Boards && t.gone && seat(&w.floor, &cut, t)).unwrap()
    }

    fn walk(w: &mut World, to: (f32, f32), high: f32) {
        for _ in 0..(5. / DT) as usize {
            let (dx, dy) = (to.0 - w.player.x, to.1 - w.player.y);
            if dx.hypotenuse(dy) < 0.25 { return; }
            let a = dy.arctangent2(dx);
            w.step(&Input { mx: a.cosine(), my: a.sine(), aim: Some(a), ..Default::default() });
            assert!(w.player.z >= high - CLIMB, "fell off the dry way at {:.2},{:.2}, z {:.2}", w.player.x, w.player.y, w.player.z);
        }
        panic!("no crossing to {to:?} from reachable approach: {},{}", w.player.x, w.player.y);
    }

    fn middle(f: &Floor, i: usize) -> (f32, f32) {
        let w = f.w as usize;
        ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5)
    }

    fn route(w: &mut World, to: (f32, f32), z: f32) {
        let mut path = crate::nav::Field::new(&w.floor);
        path.flood_from(w.floor.place(to.0, to.1, z), &w.sim.walk, crate::nav::FAR - 1);
        assert_ne!(path.at_place(w.player_place()), crate::nav::FAR, "no route from ({:.2}, {:.2}) to {to:?}", w.player.x, w.player.y);
        for _ in 0..(60. / DT) as usize {
            let p = &w.player;
            if (to.0 - p.x).hypotenuse(to.1 - p.y) < 0.2 && (z - p.z).abs() <= CLIMB { return; }
            let aim = path.step_from(w.player_place(), false).map_or(to, |n| n.0);
            let a = (aim.1 - p.y).arctangent2(aim.0 - p.x);
            w.step(&Input { mx: a.cosine(), my: a.sine(), aim: Some(a), ..Default::default() });
            w.events.clear();
        }
        panic!("blocked walking to {to:?} at {}, {}", w.player.x, w.player.y);
    }

    fn approach(w: &mut World, at: (f32, f32), but: Option<usize>) {
        let f = &w.floor;
        let paths = f.steps((w.player.x, w.player.y));
        let tile = f.idx(at.0, at.1);
        let i = f.beside(tile).filter(|i| Some(*i) != but && paths[*i] < u16::MAX)
            .min_by_key(|i| paths[*i]).expect("a reachable approach");
        let (x, y) = middle(f, i);
        let z = f.ground_at(x, y);
        route(w, (x, y), z);
    }

    fn use_facing(w: &mut World, (x, y): (f32, f32)) {
        let aim = Some((y - w.player.y).arctangent2(x - w.player.x));
        w.step(&Input { aim, use_: true, ..Default::default() });
    }

    fn pay_at_a_lamp(w: &mut World) {
        let cost = crate::tuning::road::WOOD;
        w.player.craft.store.add(Stuff::Wood, cost.saturating_sub(stock(w)));
        let lamp = w.floor.things.iter().find(|t| t.kind == ThingKind::Lamppost).unwrap();
        let (dx, dy) = lamp.out();
        let (from, to) = ((lamp.x + dx, lamp.y + dy), (lamp.x, lamp.y));
        w.lab_stand(from.0, from.1);
        use_facing(w, to);
        assert!(w.home.road);
    }

    #[test]
    fn a_first_road_payment_places_a_single_windfall_without_cutting_the_bridge() {
        let mut w = World::above_as(7, Delver::ALL[0], 7, Default::default(), Default::default());
        let decks = w.floor.decks.clone();
        assert!(w.floor.things.iter().all(|t| !is_windfall(t)));
        pay_at_a_lamp(&mut w);
        assert_eq!(w.floor.decks, decks);
        assert_eq!(w.floor.things.iter().filter(|t| is_windfall(t) && !t.gone).count(), 1);
        w.refund_road();
        assert_eq!(stock(&w), crate::tuning::road::WOOD);
        assert!(w.floor.things.iter().all(|t| !is_windfall(t)));
        pay_at_a_lamp(&mut w);
        assert_eq!(w.floor.decks, decks);
        let logs: Vec<_> = w.floor.things.iter().filter(|t| was_windfall(t)).collect();
        assert_eq!(logs.len(), 1);
        assert!(is_windfall(logs[0]) && !logs[0].gone);
        assert_eq!(stock(&w), 0);
        let at = (logs[0].x, logs[0].y);
        let [wood, iron] = saw::saw_cost();
        w.player.craft.store.add(Stuff::Wood, wood);
        w.player.craft.store.add(Stuff::Iron, iron);
        approach(&mut w, at, None);
        use_facing(&mut w, at);
        assert_eq!(w.floor.things.iter().filter(|t| is_saw(t)).count(), 1);
        assert_eq!((stock(&w), w.player.craft.store.of(Stuff::Iron)), (0, 0));
        assert_eq!(w.floor.decks, decks);
    }

    #[test]
    fn a_refused_road_payment_preserves_earlier_windfall_damage_and_bridge_work() {
        let mut w = paid_yard(7);
        let cut = Cut::new(w.floor.seed);
        let t = gap(&w);
        let socket = (t.x, t.y);
        let repair = w.floor.idx(t.x, t.y);
        at(&mut w, (socket.0, socket.1 + 1.), socket, cut.high);
        w.player.craft.store.add(Stuff::Wood, bridge_wood());
        use_facing(&mut w, socket);
        assert!(w.floor.deck_over(repair).is_some());
        let decks = w.floor.decks.clone();
        let log = w.floor.things.iter().find(|t| is_windfall(t)).unwrap().id;
        w.lab_wear(log, 0.6);
        let left = w.prop(log).unwrap().body.left;
        w.set_road(false);
        pay_at_a_lamp(&mut w);
        w.refund_road();
        assert!(!w.floor.things[log].gone);
        assert_eq!(w.prop(log).unwrap().body.left, left);
        assert_eq!(w.floor.decks, decks);

        w.smash(log);
        pay_at_a_lamp(&mut w);
        w.refund_road();
        assert!(w.floor.things[log].gone);
        assert_eq!(w.floor.things.iter().filter(|t| was_windfall(t)).count(), 1);
        assert_eq!(w.floor.decks, decks);
    }

    #[test]
    fn fallen_branches_pay_for_a_ravine_repair_once() {
        use crate::garden::GATE;
        use crate::sky::Weather;
        let mut w = World::above_as(7, Delver::Vagrant, 7, Default::default(), Default::default());
        let pile = |w: &World| w.floor.things.iter().find(|t| is_brushwood(t) && t.n != WITHDRAWN).map(|t| t.id);
        assert!(pile(&w).is_none());
        pay_at_a_lamp(&mut w);
        let id = pile(&w).expect("the paid signs point to the branches");
        let spot = (w.floor.things[id].x, w.floor.things[id].y);
        w.refund_road();
        assert!(pile(&w).is_none(), "a refused road receipt does not leave extra brushwood");
        pay_at_a_lamp(&mut w);
        let id = pile(&w).expect("a second attempt to pay may finish");
        assert_eq!((w.floor.things[id].x, w.floor.things[id].y), spot);
        w.finish_ahead();
        let mut w = World::above_as(7, Delver::Vagrant, 7, w.home.clone(), Default::default());
        let id = pile(&w).expect("a freshly drawn funded yard has its own branches");
        let spot = (w.floor.things[id].x, w.floor.things[id].y);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        assert_eq!(w.brushwood_project().0, Some(spot));
        w.sky.fix(Some(Weather { hour: 10.5, warm: 14., ..Default::default() }));

        w.lab_stand(GATE.0, GATE.1);
        let start = w.time;
        approach(&mut w, spot, None);
        let walk = w.time - start;
        let total = |w: &World| stock(w) as usize + w.grains.iter().filter(|g| g.stuff == Stuff::Wood).count();
        let wood = plan(Figure::Brushwood).slots.iter().filter(|s| s.stuff == Stuff::Wood).count();
        let before = total(&w);
        let mut full = w.clone();
        full.player.craft.store.add(Stuff::Wood, crate::tuning::craft::STORE_HOLDS);
        use_facing(&mut full, spot);
        assert!(!full.floor.things[id].gone && !full.brushwood_line(&full.floor.things[id]).unwrap().1);
        use_facing(&mut w, spot);
        assert!(w.floor.things[id].gone, "{}", w.notice);
        assert_eq!(total(&w) - before, wood);
        use_facing(&mut w, spot);
        assert_eq!(total(&w) - before, wood);
        let ground = w.floor.ground_at(spot.0, spot.1);
        route(&mut w, spot, ground);
        for _ in 0..360 { w.step(&Input::default()); }
        let held = stock(&w);
        assert!(held >= bridge_wood(), "carried {held} from {wood} grains");
        println!("Seed 7: {walk:.1} seconds of scripted walking from the garden gate, {wood} wood in the pile at {spot:?}, {held} gathered.");

        let t = gap(&w);
        let socket = (t.x, t.y);
        let high = Cut::new(w.floor.seed).high;
        route(&mut w, (socket.0, socket.1 + 1.), high);
        use_facing(&mut w, socket);
        let repair = w.floor.idx(socket.0, socket.1);
        assert_eq!(stock(&w), held - bridge_wood());
        assert!(w.floor.deck_over(repair).is_some());
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        assert!(w.floor.things[id].gone && w.floor.deck_over(repair).is_some());
        assert!(w.brushwood_project().0.is_none());
        w.lab_under();
        w.lab_up();
        assert!(w.floor.things[id].gone && w.floor.deck_over(repair).is_some());
        w.audit().unwrap();
        w.finish_ahead();
    }

    #[test]
    fn the_saw_turns_the_windfall_on_the_meadow_route_into_a_crossing() {
        let mut w = paid_yard(7);
        let [wood, iron] = saw::saw_cost();
        assert!((8..=bridge_wood()).contains(&wood) && (4..=22).contains(&iron), "saw costs {wood} wood and {iron} iron");
        assert_eq!((wood + iron) as usize, plan(Figure::TimberSaw).slots.len());
        assert!(w.timber_saw_note().unwrap().ends_with(&format!("{wood} wood and {iron} iron.")));
        let t = w.floor.things.iter().find(|t| is_windfall(t)).unwrap();
        let (log, windfall) = (t.id, (t.x, t.y));
        let meadow = crate::garden::MEADOW;
        w.lab_stand(meadow.0, meadow.1);
        approach(&mut w, windfall, None);
        w.player.craft.store.add(Stuff::Wood, wood);
        w.player.craft.store.add(Stuff::Iron, iron - 1);
        use_facing(&mut w, windfall);
        assert!(w.floor.things.iter().all(|t| !is_saw(t)));
        assert_eq!((stock(&w), w.player.craft.store.of(Stuff::Iron)), (wood, iron - 1));
        w.player.craft.store.add(Stuff::Iron, 1);
        use_facing(&mut w, windfall);
        let t = w.floor.things.iter().find(|t| is_saw(t)).expect("the windfall has a paid saw");
        let (saw, table) = (t.id, (t.x, t.y));
        assert_eq!((bench_figure(t), stock(&w), w.player.craft.store.of(Stuff::Iron)), (Figure::TimberSaw, 0, 0));
        assert_eq!(w.timber_saw_note().as_deref(), Some("The timber saw is ready at the lean-to."));
        w.lab_wear(log, 0.75);
        let left = w.prop(log).unwrap().body.left as usize;
        assert!(left < plan(Figure::Log).slots.len() && left >= bridge_wood() as usize);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        let log_tile = w.floor.idx(windfall.0, windfall.1);
        approach(&mut w, table, Some(log_tile));
        let total = |w: &World| stock(w) as usize + w.grains.iter().filter(|g| g.stuff == Stuff::Wood).count();
        let before = total(&w);
        use_facing(&mut w, table);
        assert!(w.floor.things[log].gone && !w.floor.things[saw].gone);
        assert_eq!(total(&w) - before, left);
        use_facing(&mut w, table);
        assert_eq!(total(&w) - before, left);

        let z = w.floor.ground_at(windfall.0, windfall.1);
        route(&mut w, windfall, z);
        for _ in 0..360 {
            if stock(&w) >= bridge_wood() { break; }
            w.step(&Input::default());
        }
        assert!(stock(&w) >= bridge_wood(), "collected {} wood", stock(&w));

        let cut = Cut::new(w.floor.seed);
        let (socket, high) = ({ let t = gap(&w); (t.x, t.y) }, cut.high);
        route(&mut w, (socket.0, socket.1 + 1.), high);
        let before = stock(&w);
        use_facing(&mut w, socket);
        assert_eq!(stock(&w), before - bridge_wood());
        assert!(w.floor.deck_over(w.floor.idx(socket.0, socket.1)).is_some());
        let (cx, _) = cut.run[2];
        walk(&mut w, (cx - 2., socket.1), high);
        walk(&mut w, (cx + 2., socket.1), high);
        w.finish_ahead();
        let saved = World::resume(&w.save_exact()).unwrap();
        assert!(saved.floor.things[log].gone && is_saw(&saved.floor.things[saw]));
        assert!(!saved.saw_line(&saved.floor.things[saw]).1);
        assert_eq!(saved.timber_saw_note().unwrap(), saved.saw_line(&saved.floor.things[saw]).0.replace('\n', " "));
        saved.audit().unwrap();
        println!("seed 7: {wood} wood and {iron} iron for the saw, {left} grains in the damaged windfall, {before} wood carried to the bridge");
    }

    #[test]
    fn a_coppice_turns_two_paid_plantings_into_boards_at_the_ravine() {
        use crate::sky::Weather;
        use crate::tuning::coppice::{CUTTINGS, ROOTS};
        const FAIR: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 0., warm: 14. };
        let mut w = paid_yard(7);
        w.sky.fix(Some(FAIR));
        let t = w.floor.things.iter().find(|t| is_windfall(t)).unwrap();
        let (log, plot) = (t.id, (t.x, t.y));
        let [wood, iron] = saw::saw_cost();
        w.player.craft.store.add(Stuff::Wood, wood);
        w.player.craft.store.add(Stuff::Iron, iron);
        w.lab_stand(crate::garden::MEADOW.0, crate::garden::MEADOW.1);
        approach(&mut w, plot, None);
        use_facing(&mut w, plot);
        let bench = w.floor.things.iter().find(|t| is_saw(t)).expect("a paid timber saw");
        let (saw, table) = (bench.id, (bench.x, bench.y));
        // Start with an exhausted clearing, and nothing left from its windfall to pay for the bridge.
        w.lab_wear(log, 0.);
        w.smash(log);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        w.sky.fix(Some(FAIR));
        approach(&mut w, table, None);
        assert_eq!(stock(&w), 0);
        use_facing(&mut w, table);
        assert_eq!(w.floor.things[saw].t, 0.);
        w.lab_store(Stuff::Leaf, 2 * CUTTINGS);
        use_facing(&mut w, table);
        let leaf = |w: &World| w.player.craft.store.of(Stuff::Leaf);
        assert_eq!(leaf(&w), CUTTINGS);
        use_facing(&mut w, table);
        assert_eq!(leaf(&w), CUTTINGS);
        let before = w.floor.things[saw].t;
        assert!(before > ROOTS - 1. && before < ROOTS);

        w.sky.fix(Some(Weather { warm: -1., ..FAIR }));
        w.step(&Input::default());
        assert_eq!(w.floor.things[saw].t, before);
        let mut flooded = w.clone();
        flooded.sky.fix(Some(FAIR));
        flooded.lab_pour(Stuff::Water, plot.0, plot.1);
        assert!(flooded.doused_at(plot.0, plot.1));
        flooded.step(&Input::default());
        assert_eq!(flooded.floor.things[saw].t, before);
        flooded.finish_ahead();
        w.lab_under();
        w.phase = crate::Phase::Play;
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        w.lab_up();
        w.phase = crate::Phase::Play;
        assert_eq!(w.floor.things[saw].t, before);
        w.sky.fix(Some(FAIR));
        let crop = |w: &World| w.floor.things.iter().position(|t| t.kind == ThingKind::Bush && t.n == saw as i32 && (t.x, t.y) == plot && !t.gone);
        let total = |w: &World| stock(w) as usize + w.grains.iter().filter(|g| g.stuff == Stuff::Wood).count();
        let mut yields = vec![];
        let mut grown = None;
        for harvest in 0..2 {
            for _ in 0..(ROOTS / DT) as usize + 8 {
                if crop(&w).is_some() { break; }
                w.step(&Input::default());
            }
            let id = crop(&w).unwrap_or_else(|| {
                let bench = &w.floor.things[saw];
                panic!("crop {} at {plot:?}, saw {table:?}, timer {}: {:?}", harvest + 1, bench.t, w.saw_line(bench));
            });
            assert_eq!(grown.get_or_insert(id), &id);
            let plan = plan(Figure::Bush);
            let mut shrub = w.unprop(id);
            if harvest == 1 {
                for (i, s) in plan.slots.iter().enumerate().filter(|(_, s)| s.stuff == Stuff::Wood).take(7) { shrub.body.drop(s, i); }
            }
            let held = shrub.body.skin.iter().filter(|s| s.held && s.stuff == Stuff::Wood).count();
            w.props.push(shrub);
            approach(&mut w, table, None);
            let before = total(&w);
            assert!(w.saw_line(&w.floor.things[saw]).0.contains(&format!("{held} wood")));
            use_facing(&mut w, table);
            assert!(w.floor.things[id].gone);
            assert_eq!(total(&w) - before, held);
            yields.push(held);
            let z = w.floor.ground_at(plot.0, plot.1);
            route(&mut w, plot, z);
            for _ in 0..180 { w.step(&Input::default()); }
            if harvest == 0 {
                let before_reeds = leaf(&w);
                for x in [61.5, 62.5, 63.5] {
                    w.lab_stand(x, 65.5);
                    let aim = Some(std::f32::consts::FRAC_PI_2);
                    for turn in 0..48 { w.step(&Input { aim, pitch: -0.5, attack: turn == 0, ..Default::default() }); }
                    w.lab_stand(x, 66.5);
                    for _ in 0..120 { w.step(&Input::default()); }
                }
                assert!(leaf(&w) >= before_reeds + CUTTINGS, "only {} new cuttings came in", leaf(&w) - before_reeds);
                approach(&mut w, table, None);
                let before_plant = leaf(&w);
                use_facing(&mut w, table);
                assert_eq!(leaf(&w), before_plant - CUTTINGS);
                assert!(w.floor.things[saw].t > 0., "the next crop is rooting");
            }
        }
        assert_eq!(yields[0] - yields[1], 7);
        let (socket, high) = ({ let t = gap(&w); (t.x, t.y) }, Cut::new(w.floor.seed).high);
        route(&mut w, (socket.0, socket.1 + 1.), high);
        let paid = stock(&w);
        assert!(paid >= bridge_wood(), "{paid} wood gathered from the two crops {yields:?}");
        use_facing(&mut w, socket);
        assert_eq!(stock(&w), paid - bridge_wood());
        let tile = w.floor.idx(socket.0, socket.1);
        assert!(w.floor.deck_over(tile).is_some());
        w.finish_ahead();
        let mut saved = World::resume(&w.save_exact()).unwrap();
        assert!(saved.floor.things[grown.unwrap()].gone && saved.floor.deck_over(tile).is_some());
        assert_eq!(stock(&saved), stock(&w));
        saved.audit().unwrap();
        saved.finish_ahead();
        println!("Seed 7 coppice at {plot:?}, saw at {table:?}. Harvested {yields:?} wood and carried {paid} to the ravine.");
    }

    #[test]
    fn a_starter_crate_and_the_road_cart_fund_the_saw_during_one_visit() {
        let mut w = World::above(7, Delver::ALL[0]);
        let [wood, iron] = saw::saw_cost();
        let signs = crate::tuning::road::WOOD;
        let at = crate::land::STACKED[0];
        let id = w.floor.things.iter().find(|t| t.kind == ThingKind::Crate && (t.x, t.y) == at).unwrap().id;
        assert_eq!((stock(&w), w.player.craft.store.of(Stuff::Iron)), (0, 0));
        w.lab_stand(at.0, at.1 - 1.1);
        let mut swings = 0;
        for n in 0..1800 {
            if w.floor.things[id].gone && stock(&w) >= signs + wood { break; }
            let aim = Some((at.1 - w.player.y).arctangent2(at.0 - w.player.x));
            let attack = n % 60 == 0;
            swings += usize::from(attack);
            w.step(&Input { aim, pitch: -0.5, attack, ..Default::default() });
            w.events.clear();
        }
        let crate_wood = stock(&w);
        assert!(w.floor.things[id].gone && crate_wood >= signs + wood, "{crate_wood} from the starter crate after {swings} swings");

        let lamp = w.floor.things.iter().find(|t| t.kind == ThingKind::Lamppost).unwrap();
        let (dx, dy) = lamp.out();
        let (from, to) = ((lamp.x + dx, lamp.y + dy), (lamp.x, lamp.y));
        let z = w.floor.ground_at(from.0, from.1);
        route(&mut w, from, z);
        let at_the_lamp = stock(&w);
        use_facing(&mut w, to);
        assert!(w.home.road && stock(&w) == at_the_lamp - signs);
        let log = w.floor.things.iter().find(|t| is_windfall(t)).unwrap().id;
        assert!(w.prop(log).is_none());

        let cart = w.worksite_at().unwrap();
        approach(&mut w, cart, None);
        let kits = w.player.kits;
        let prior_iron = w.player.craft.store.of(Stuff::Iron);
        use_facing(&mut w, cart);
        assert_eq!(w.player.kits, kits - 1);
        use_facing(&mut w, cart);
        for _ in 0..180 {
            if w.player.craft.store.of(Stuff::Iron) == prior_iron + 22 { break; }
            w.step(&Input::default());
        }
        let cart_iron = w.player.craft.store.of(Stuff::Iron) - prior_iron;
        assert_eq!(cart_iron, 22);

        let t = &w.floor.things[log];
        let windfall = (t.x, t.y);
        approach(&mut w, windfall, None);
        let in_hand = stock(&w);
        use_facing(&mut w, windfall);
        assert_eq!((stock(&w), w.player.craft.store.of(Stuff::Iron)), (in_hand - wood, prior_iron + cart_iron - iron));
        assert!(w.floor.things.iter().any(|t| is_saw(t) && t.n == log as i32));
        assert!(!w.floor.things[log].gone && w.prop(log).is_none());
        println!("seed 7: {crate_wood} wood gathered from the starter crate in {swings} swings, {at_the_lamp} at the signs, {cart_iron} iron from the cart, and the windfall is untouched");
    }

    #[test]
    fn another_row_and_the_low_way_home_survive_the_old_gap() {
        for seed in gem_asked::seeds(24).chain([7, u32::MAX]) {
            use crate::heights::Go;
            let w = paid_yard(seed);
            let f = &w.floor;
            let gap = gap(&w);
            let tile = f.idx(gap.x, gap.y);
            assert!(f.deck_over(tile).is_none());
            let cut = Cut::new(seed);
            let (x, y) = cut.run[2];
            let dy = f.w as usize;
            let place = |i| f.deck_over(i).map_or(i, |k| f.tiles.len() + k);
            for x in x as i32 - 2..x as i32 + 2 {
                let i = (y as i32 * f.w + x) as usize;
                assert_eq!((f.feet(place(i), place(i + 1)), f.feet(place(i + 1), place(i))), (Go::Walk, Go::Walk), "seed {seed}: the other row is cut");
            }
            let mouth = cut.run[4];
            let low = f.steps((mouth.0, mouth.1 + 3.));
            assert_ne!(low[tile], u16::MAX, "seed {seed}: the bed is shut");
            assert!(f.unborne().is_empty());
            let log = f.things.iter().find(|t| is_windfall(t)).unwrap_or_else(|| panic!("seed {seed}: no windfall by the lean-to"));
            let reached = f.steps(f.start);
            let log = f.idx(log.x, log.y);
            assert!([log - 1, log + 1, log - dy, log + dy].into_iter().any(|i| reached[i] < u16::MAX), "seed {seed}: timber unreachable");
        }
    }

    #[test]
    fn boards_paid_for_in_wood_hold_a_return_trip_and_give_only_that_wood_back() {
        let mut w = paid_yard(7);
        let cut = Cut::new(w.floor.seed);
        let t = gap(&w);
        let (i, socket) = (t.id, (t.x, t.y));
        let p = (socket.0, socket.1 + 1.);
        at(&mut w, p, socket, cut.high);
        let press = Input { aim: Some(w.player.face), use_: true, ..Default::default() };
        w.step(&press);
        let cost = bridge_wood();
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains(&format!("0/{cost}"))), "{:?}", w.prompt);
        let tile = w.floor.idx(socket.0, socket.1);
        assert!(w.floor.deck_over(tile).is_none());
        let windfall = w.floor.things.iter().find(|t| is_windfall(t)).unwrap();
        let log = (windfall.x, windfall.y);
        let from = (log.0, log.1 + 1.05);
        let z = w.floor.ground_at(from.0, from.1);
        at(&mut w, from, log, z);
        for n in 0..1260 {
            if stock(&w) >= cost { break; }
            let aim = (log.1 - w.player.y).arctangent2(log.0 - w.player.x);
            // The log lies low, and a blow goes in where it is aimed.
            w.step(&Input { aim: Some(aim), pitch: -0.6, attack: n % 44 == 0, ..Default::default() });
            w.events.clear();
        }
        assert!(stock(&w) >= cost, "wood from the windfall at {log:?}: {} of {cost}", stock(&w));
        let before = stock(&w);
        println!("seed 7: {} wood gathered from the windfall for a {cost} wood board", stock(&w));
        let things = w.floor.things.len();
        at(&mut w, p, socket, cut.high);
        w.step(&press);
        let deck = w.floor.deck_over(tile).expect("a stock-paid deck");
        assert_eq!((w.floor.decks[deck].top, stock(&w), w.floor.things.len()), (cut.high, before - cost, things));
        assert_eq!(boards_figure(&w.floor.things[i]), Figure::RepairBoards);
        w.step(&press);
        assert_eq!((stock(&w), w.floor.things.len()), (before - cost, things));
        let (cx, _) = cut.run[2];
        let (left, right) = ((cx - 2., socket.1), (cx + 2., socket.1));
        at(&mut w, left, right, cut.high);
        walk(&mut w, right, cut.high);
        walk(&mut w, left, cut.high);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).expect("the replacement saves");
        assert_eq!(w.floor.deck_over(tile), Some(deck));
        assert!(!w.floor.things[i].gone);
        w.set_stays(true);
        w.lab_under();
        w.lab_up();
        assert!(w.floor.deck_over(tile).is_some(), "the repaired bridge was in the sleeping yard");
        assert_eq!(boards_figure(&w.floor.things[i]), Figure::RepairBoards);
        let saved = stock(&w);
        w.deck_breaks(tile);
        assert!(w.floor.deck_over(tile).is_none());
        let free = w.lost.iter().filter(|l| l.figure == Figure::RepairBoards)
            .flat_map(|l| &l.body.skin).filter(|s| s.held && s.stuff == Stuff::Wood).count();
        let crumbs = w.grains.iter().filter(|g| g.stuff == Stuff::Wood && (g.x - socket.0).hypotenuse(g.y - socket.1) < 2.).count();
        assert_eq!(free + crumbs, cost as usize);
        assert_eq!(stock(&w), saved);
        assert!(w.floor.things[i].gone);
        assert!(!w.building.rests.iter().any(|r| r.load == Load::Boards(tile)));
        w.audit().unwrap();
        w.finish_ahead();
    }
}
