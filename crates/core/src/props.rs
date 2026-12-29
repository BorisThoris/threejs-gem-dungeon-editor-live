//! Furniture that comes apart where it is hit. Like a creature it is a blueprint full of grains, and like one it has a body
//! of its own only once something has touched it. What is taken out of it stays out; when too little is left to stand, it
//! falls, and what was in it is everybody's.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Blow, Body, Cut};
use crate::map::*;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::{shards::KNOCKS, snow::JOLTED, wet::*};
use gem_matter::{Act, GRAIN, Figure, Part, Stuff, V, Zone, pose, yaw};

#[derive(Clone)]
pub struct Prop { /// Its place in `floor.things`.
    pub thing: usize, pub body: Body, /// What is still in it that runs, and where the hole is.
    pub holds: Option<Stuff>, pub left: f32, pub hole: (f32, f32), /// How far it has come down since its feet went, how far it will, and how fast it is going.
    pub sunk: f32, rests: f32, speed: f32, /// How much of what it bears was asked of it when it was last cut.
    pub strain: f32, /// Let into the floor: it neither stands nor falls.
    laid: bool }
crate::pack::pack_on!(Prop on floor { thing, holds, left, hole, sunk, rests, speed, strain, laid } body { body: stood(floor, thing) });
fn stood(f: &Floor, thing: &usize) -> Option<Figure> { f.things.get(*thing).and_then(stance).map(|s| s.0) }
impl Prop {
    pub(crate) fn new(thing: usize, f: Figure, holds: Option<Stuff>) -> Prop { Prop { thing, body: Body::of(f, true, 0), holds, left: if holds.is_some() { BARREL_HOLDS } else { 0. }, hole: (0., 0.), sunk: 0., rests: 0., speed: 0., strain: 0., laid: crate::traps::laid(f) } }
    /// As it was made, but for what has run out of it.
    pub(crate) fn make_whole(&mut self, f: Figure) { (self.body, self.hole, self.sunk, self.rests, self.speed, self.strain) = (Body::of(f, true, self.body.rev), (0., 0.), 0., 0., 0., 0.); }
    /// It rests on the lowest of what is left of it, as `parts` has it stand now. A splinter or two will not carry it.
    pub(crate) fn settle(&mut self, f: Figure, parts: &[Part]) {
        // What is in a wall does not come down with what was under it.
        if matches!(f, Figure::OreIron | Figure::OreCrystal | Figure::OreGold | Figure::Glim | Figure::OreLight) { return; }
        if self.laid || crate::ropes::is_rope(f) { return; }
        if crate::cages::hangs(f) { return; }
        let (mut at, mut n) = ([0u16; 64], 0);
        for (s, slot) in self.body.skin.iter().zip(&gem_matter::plan(f).slots) { if s.held { at[(((height(slot, parts) + self.sunk).larger(0.) / GRAIN) as usize).min(63)] += 1; } }
        let low = at.iter().position(|k| { n += k; n > PROP_FOOT }).unwrap_or(0);
        // The first few rows are how it was made.
        self.rests = self.rests.larger(if low > 2 { low as f32 * GRAIN } else { 0. });
    }
}

/// What a thing that can be chipped is made to, and which way it stands: nothing carried down by hand stands quite straight.
pub fn stance(t: &Thing) -> Option<(Figure, f32)> {
    if let Some(f) = crate::plot_work::shelter::figure(t) { return Some((f, t.face)); }
    if crate::garden_work::nursery::is_marker(t) { return Some((crate::garden_work::nursery::STAKE, t.face)); }
    if crate::garden_work::creel::is_creel(t) { return Some((Figure::Creel, t.face)); }
    if in_floor(t.kind) { return crate::traps::figure(t).map(|f| (f, if t.kind == ThingKind::Line { t.face } else { 0. })); }
    if matches!(t.kind, ThingKind::Bars | ThingKind::Cage) { return Some((crate::cages::made(t), t.face)); }
    Some(match t.kind { ThingKind::Barrel => (Figure::Barrel, askew(t)), ThingKind::Crate => (Figure::Crate, askew(t)), ThingKind::Table => (Figure::Table, askew(t)), ThingKind::Shelf => (Figure::Shelf, t.face), ThingKind::Pillar => (Figure::Pillar, t.face), ThingKind::Tub => (tub(t), askew(t)), ThingKind::Cask => (Figure::Cask, t.face), ThingKind::Sac => (Figure::Sac, askew(t)),
        ThingKind::Sluice => (Figure::Sluice, t.face), ThingKind::Post => (Figure::Post, askew(t)), ThingKind::Lamppost => (Figure::Lamppost, t.face), ThingKind::Cleat => (if t.on { Figure::CleatBare } else { Figure::Cleat }, t.face), ThingKind::Rope => (crate::ropes::figure(t), t.face), ThingKind::Boards => (crate::west::boards_figure(t), t.face), ThingKind::Bench => (crate::west::bench_figure(t), t.face),
        ThingKind::Lode => (Figure::Lode, t.face),
        ThingKind::Gland => (Figure::Gland, askew(t)),
        ThingKind::Rind => (Figure::Rind, t.face),
        ThingKind::Icefast => (Figure::Icefast, askew(t)),
        ThingKind::Bulge => (Figure::Bulge, t.face),
        ThingKind::Coffer => (crate::hoard::Case::of(t).figure(), t.face),
        // The bell gives nothing away: see `wonder_struck`.
        ThingKind::Wonder if t.n > 0 => (crate::wonders::part(t), t.face),
        ThingKind::Oak => (gem_matter::tree::look(Figure::Oak, t.v), t.face), ThingKind::Pine => (gem_matter::tree::look(Figure::Pine, t.v), t.face), ThingKind::Birch => (gem_matter::tree::look(Figure::Birch, t.v), t.face), ThingKind::Bush => (Figure::Bush, t.face), ThingKind::Stump => (Figure::Stump, t.face), ThingKind::Log => (crate::west::log_figure(t), t.face),
        ThingKind::Cabbage => (Figure::Cabbage, t.face), ThingKind::Herbs => (Figure::Herbs, t.face),
        ThingKind::Sunflower => (if t.v == 1 { Figure::SunflowerLow } else { Figure::Sunflower }, t.face), ThingKind::Beans => (Figure::Beans, t.face), ThingKind::Trellis => (Figure::Trellis, t.face), ThingKind::Well => (Figure::Well, t.face), ThingKind::Wicket => (Figure::Wicket, t.face),
        ThingKind::Statue => (Figure::Statue, t.face), ThingKind::Ore | ThingKind::Glim => (crate::secrets::Ore::of(t).figure(), t.face), ThingKind::Sporecap => (Figure::Sporecap, askew(t)),
        ThingKind::Lodestone => (Figure::Lodestone, askew(t)),
        ThingKind::Elder => (crate::elder::figure(t), t.face),
        ThingKind::Torch => (Figure::Torch, t.face), ThingKind::Brazier => (Figure::Brazier, t.face),
        ThingKind::Wallbow => (Figure::Wallbow, t.face), ThingKind::Sinker => (Figure::Sinker, t.face), ThingKind::Lever => (Figure::Lever, t.face), ThingKind::Chime => (Figure::Chime, t.face), ThingKind::Pipe => (Figure::Pipe, t.face), ThingKind::Hatch => (Figure::Hatch, 0.), ThingKind::Cart => (crate::worksite::cart_figure(t), t.face - std::f32::consts::FRAC_PI_2),
        ThingKind::Ledge => (Figure::Ledge, t.face), ThingKind::Bed => (Figure::Bed, t.face),
        ThingKind::Hook => (if t.on { Figure::HookLamp } else { Figure::Hook }, t.face),
        _ => return None })
}
fn height(slot: &gem_matter::Slot, parts: &[Part]) -> f32 { parts[slot.part as usize].put(slot.at).2 }
/// Poses it where it is, `sunk` lower than it was put there.
pub fn stand(t: &Thing, sunk: f32, parts: &mut Vec<Part>) -> Option<Figure> {
    let (f, face) = stance(t)?;
    let turn = yaw(face);
    // A lid that is up stays up.
    if let Some((act, k)) = crate::gullet::pulse(t) { pose(f, act, k, parts); } else if t.kind == ThingKind::Coffer && t.on { pose(f, Act::Open, 1., parts); } else if let Some(angle) = shutter_angle(t) { pose(f, Act::Open, angle, parts); } else if f == Figure::Bulge { pose(f, Act::Open, t.state as f32 / 3., parts); } else if matches!(f, Figure::Cart | Figure::CartWorn | Figure::CartBraced) { pose(f, Act::Open, crate::carts::turned(t), parts); } else if matches!(f, Figure::Wallbow | Figure::Sinker | Figure::Lever | Figure::Sluice | Figure::Chime) { pose(f, Act::Open, t.t.smaller(1.), parts); } else { pose(f, Act::Idle, 0., parts); }
    let sunk = if in_floor(t.kind) { crate::traps::stand(t, f, sunk, parts) } else { sunk };
    for q in parts.iter_mut() { *q = Part { at: turn.go(q.at) + V(t.x, t.y, crate::cages::lift(t) - sunk), turn: turn.then(q.turn) }; }
    Some(f)
}
/// The hood swings independently of the post and its hanging arm.
pub fn shutter_angle(t: &Thing) -> Option<f32> { (t.kind == ThingKind::Lamppost && t.n == 2).then_some(t.t) }

pub fn askew(t: &Thing) -> f32 { t.face + ((t.id * 37 % 11) as f32 - 5.) * 0.05 }
/// What a jar looks like, by what is in it.
pub fn jar(t: &Thing) -> Figure { match holds(t) { Some(Stuff::Balm) => Figure::JarBalm, Some(Stuff::Void) => Figure::JarVoid, Some(Stuff::Quicksilver) => Figure::JarQuicksilver, _ => Figure::JarVenom } }
/// How much there is in a thing that has not been touched.
pub fn full(t: &Thing) -> f32 { if t.kind == ThingKind::Jar { JAR_HOLDS } else { BARREL_HOLDS } }
/// `Thing::n` of a tub with lamp oil in it. Any other is full of water.
pub const OILED: i32 = 2;
pub fn tub(t: &Thing) -> Figure { if t.n == OILED { Figure::OilTub } else { Figure::Tub } }
/// What a barrel's `n` is for it to hold this.
pub const fn barrel_of(s: Stuff) -> i32 { 4 + s as i32 }
/// What is in a barrel: `n` says (1 water, 2 lamp oil, 3 nothing, and `barrel_of` any other), or else a third of them are each. It cannot be seen.
pub fn holds(t: &Thing) -> Option<Stuff> {
    // These say for themselves what is in them.
    match t.kind { ThingKind::Tub => return Some(if t.n == OILED { Stuff::Oil } else { Stuff::Water }), ThingKind::Cask => return Some(Stuff::Oil), ThingKind::Sac => return Some(Stuff::Bile), ThingKind::Barrel => {}
        ThingKind::Jar => return Stuff::ALL.get(t.n as usize).copied().filter(|s| s.row().flow.is_some()),
        _ => return None }
    if t.n >= barrel_of(Stuff::ALL[0]) { return Stuff::ALL.get((t.n - barrel_of(Stuff::ALL[0])) as usize).copied().filter(|s| s.row().flow.is_some()); }
    let n = if t.n > 0 { t.n as usize - 1 } else { t.id * 7 + t.x as usize * 3 + t.y as usize };
    [Some(Stuff::Water), Some(Stuff::Oil), None][n % 3]
}

impl World {
    /// What a light that hangs or stands feeds its flame with, and how much of it is left. None for what has none.
    pub fn feeds_on(&self, t: &Thing) -> Option<(Stuff, f32)> { (t.kind == ThingKind::Lamp).then_some((Stuff::Oil, crate::tuning::support::LAMP_OIL)) } // kind: what it is filled with, until a lamp keeps count of its oil.
    pub fn prop(&self, thing: usize) -> Option<&Prop> { self.props.iter().find(|p| p.thing == thing) }

    /// An intact piece of furniture pushes back on what just struck it.
    pub(crate) fn checks_prop(&mut self, i: usize) {
        let t = &self.floor.things[i];
        if t.gone || !t.solid { return; }
        if let Some((f, _)) = stance(t) {
            let of = self.prop(i).map_or_else(|| crate::groan::mostly(f), |p| p.body.mostly(f));
            self.meets_surface(of);
        }
    }

    /// Lifts the body of a piece of furniture out of the world, whole if nothing had touched it. Whoever does so puts it back.
    pub(crate) fn unprop(&mut self, i: usize) -> Prop {
        if let Some(k) = self.props.iter().position(|p| p.thing == i) { return self.props.swap_remove(k); }
        let t = &self.floor.things[i];
        self.now_new(i, stance(t).expect("furniture").0)
    }
    /// A body for what nobody has touched yet, as it is today: petals that are not out are not on it.
    fn now_new(&self, i: usize, f: Figure) -> Prop { let mut p = Prop::new(i, f, holds(&self.floor.things[i])); if self.floor.things[i].kind == ThingKind::Bush { crate::petals::only_out(f, &mut p.body, self.leaves.of(i)); } p }
    /// A blow on a piece of furniture. It takes out what is nearest to it, as deep as the stuff lets it.
    pub(crate) fn chip(&mut self, i: usize, damage: i32, angle: f32, cut: Cut) {
        self.chip_with(i, damage, angle, cut, 1.);
    }

    /// The point takes a narrow bite in timber while leaving its surrounding boards intact.
    pub(crate) fn chip_arrow(&mut self, i: usize, damage: i32, angle: f32, cut: Cut) {
        self.chip_with(i, damage, angle, cut, crate::tuning::arms::SHAFT_WOOD_BITE);
    }

    /// A blow of what the player has in hand: it says how well it suits the stuff. What sits in a wall is dug, and asks that itself.
    pub(crate) fn chip_by_hand(&mut self, i: usize, damage: i32, angle: f32, cut: Cut) {
        let t = &self.floor.things[i];
        let of = stance(t).filter(|_| !is_set(t.kind)).map(|(f, _)| self.prop(i).map_or_else(|| crate::groan::mostly(f), |p| p.body.mostly(f)));
        let bite_scale = of.map_or(1., |s| self.suited(s));
        self.chip_with(i, damage, angle, cut, bite_scale);
    }

    fn chip_with(&mut self, i: usize, damage: i32, angle: f32, cut: Cut, bite_scale: f32) {
        let t = &self.floor.things[i];
        let (x, y, kind) = (t.x, t.y, t.kind);
        if self.floor.courtyard_ward(x, y) { return; }
        if in_floor(kind) { return self.trap_chip(i, damage as f32, angle, cut); }
        let Some((f, _)) = stance(t) else { if kind != ThingKind::Wonder || !self.wonder_struck(i, true) { self.smash(i); } return };
        if t.gone || kind == ThingKind::Sluice && t.state == crate::traps::DEAD || self.building.falls.iter().any(|f| f.thing == i) { return; }
        self.snow_shaken(i, JOLTED);
        if kind == ThingKind::Chime { self.chime_rings(i, true); }
        if kind == ThingKind::Cart { self.cart_goes(i); }
        let mut p = self.unprop(i);
        stand(&self.floor.things[i], p.sunk, &mut self.sim.pose);
        let all = p.body.skin.len() as f32;
        let bite = if is_set(kind) { crate::tuning::secrets::SEAM_BITE[crate::secrets::Ore::of(&self.floor.things[i]) as usize] * all } else { crate::shards::bites(f, all) };
        // A ball bores a small hole in ice. Most of the momentum of any blow leaves with the chips.
        let ice = p.body.mostly(f) == Stuff::Ice;
        let bores = ice && matches!(cut, Cut::Ball { .. });
        let bite = if bores { bite.smaller(crate::tuning::icehouse::CHIP * all) } else { bite };
        // The ribs take the force and the heart yields under the edge. It still falls when the last connection is cut.
        let yields = if kind == ThingKind::Gland { crate::tuning::gullet::YIELDS } else { 1. };
        let bite = bite * yields;
        let share = (damage as f32 * bite * bite_scale / p.body.left.max(1) as f32).smaller(1.);
        let share = if matches!(kind, ThingKind::Bars | ThingKind::Cage) { crate::cages::bite(&self.floor.things[i], &p.body, damage) } else { share };
        let blow = Blow { share, cut, push: (angle.cosine(), angle.sine()), at: V(x, y, 0.4), iron: false, built: true, apart: !is_set(kind), weight: 0, who: None };
        // What comes off a basket of coals has them in it, alight.
        let burns = crate::perches::is_perch(kind) && is_alight(&self.floor.things[i]);
        if burns { crate::perches::embers(f, &mut p.body, true); }
        self.carve(f, &mut p.body, &blow, |_| false);
        if !is_set(kind) {
            let face = yaw(stance(&self.floor.things[i]).expect("furniture").1);
            let roof = self.frame_on(i).unwrap_or(0.);
            let knock = damage as f32 * KNOCKS * if ice { crate::tuning::icehouse::IMPULSE } else { yields };
            let weak = self.comes_apart(f, &mut p.body, face, V(angle.cosine(), angle.sine(), 0.), roof, knock);
            p.strain = weak.share;
            self.weakened(i, &weak);
        }
        if burns { crate::perches::embers(f, &mut p.body, false); }
        (p.hole.0, p.hole.1) = (x - angle.cosine() * 0.45, y - angle.sine() * 0.45);
        self.noise(x, y, crate::tuning::noise::HIT, true);
        let falls = if is_set(kind) { p.body.share(Zone::Heart) < 0.2 } else { !self.stands_up(f, &p.body) };
        let ball = matches!(cut, Cut::Ball { .. });
        if is_set(kind) { self.dug(i, &p.body, ball); } else if self.secrets.inside(i).is_some() || self.coffer_full(i) { self.jogs(i); }
        self.props.push(p);
        // One so old is never used up: it loses what is cut off it, and stands.
        if kind == ThingKind::Elder { return self.elder_opens(i); } // kind: only an elder tree has a hollow that opens, and no other is never used up.
        crate::icehouse::struck(self, i);
        crate::caldera::struck(self, i, damage, angle);
        crate::adrift::struck(self, i, damage, angle);
        if crate::perches::is_perch(kind) { self.perch_cut(i, angle); }
        if falls && !holds_roof(kind) { self.leaves_stump(i); }
        if falls { match kind { k if holds_roof(k) => self.give_way(i), k if is_set(k) => self.torn_out(i, if ball { crate::tuning::secrets::BALL } else { crate::tuning::secrets::BLADE }), _ => self.smash(i) } }
    }

    /// What was in a thing that is gone, all at once.
    pub(crate) fn spill_out(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y) = (t.x, t.y);
        let (stuff, much) = match self.props.iter().position(|p| p.thing == i) { Some(k) => { let p = self.props.swap_remove(k); (p.holds, p.left) } None => (holds(t), full(t)) };
        if let Some(s) = stuff.filter(|_| much > 0.) { self.spilt(s, x, y, much); }
    }
    pub(crate) fn spilt(&mut self, s: Stuff, x: f32, y: f32, much: f32) {
        self.events.push(Event { kind: Ev::Pour, x, y, h: 0.2, n: s as usize as f32, cells: much as u64, mob: None }); self.pour(s, x, y, much); if crate::poison::sickens(s) { self.sim.bursts.push((x, y)); }
    }

    /// The fire goes through it, or goes out.
    fn scorch(&mut self, p: &mut Prop, x: f32, y: f32, turn: u32) {
        let (hot, secs) = (self.hot(x, y), PROP_BURNS as f32 * DT);
        if !hot && p.body.hot > 0 { p.body.douse(); }
        // Hot iron that water comes to, as on anybody.
        if p.body.warm > 0 && self.doused_at(x, y) { self.quench(&mut p.body, x, y, 0.4); }
        if !hot && p.body.warm == 0 { return; }
        let Some((f, _)) = stance(&self.floor.things[p.thing]) else { return };
        let plan = gem_matter::plan(f);
        let mut parts = std::mem::take(&mut self.sim.pose);
        stand(&self.floor.things[p.thing], p.sunk, &mut parts);
        // Its nails and hoops.
        let by = self.fierce(x, y);
        self.soak(f, &mut p.body, &parts, by, false, secs);
        if !hot { self.sim.pose = parts; return; }
        if p.body.hot < 40 {
            // Wherever the feet are now: the lowest that still will burn.
            let will = |i: &usize| { let s = &p.body.skin[*i]; s.held && s.heat <= 200 && s.stuff.row().tinder > 0. };
            let low = (0..plan.slots.len()).filter(will).map(|i| height(&plan.slots[i], &parts)).fold(f32::MAX, Alike::smaller);
            let lit: Vec<usize> = (0..plan.slots.len()).filter(will).filter(|i| height(&plan.slots[*i], &parts) < low + 0.09).step_by(3).take(40).collect();
            for i in lit { p.body.light(i); }
        }
        self.catch(plan, &mut p.body);
        p.settle(f, &parts);
        if turn % (PROP_BURNS * 3) == 0 {
            let to = self.within(x, y);
            let away = p.thing as f32 * 2.4;
            // What is as big as a tree goes over when it is burnt through; a chair falls to crumbs.
            if gem_matter::green::coarse(f) > 1. { self.sim.pose = parts; self.comes_apart(f, &mut p.body, yaw(stance(&self.floor.things[p.thing]).map_or(0., |s| s.1)), V(away.cosine(), away.sine(), 0.) * 0.2, 0., 0.); return; }
            self.come_down(f, &mut p.body, &parts, to);
        }
        self.sim.pose = parts;
    }

    /// Barrels with holes in them run out, and what stands in a fire burns where the fire is.
    pub(crate) fn props_step(&mut self) {
        self.elders_burn();
        let mut props = std::mem::take(&mut self.props);
        props.retain(|p| !self.floor.things[p.thing].gone);
        let mut ash = vec![];
        // Wood that stands in a fire burns from the feet up, and is a body from then on.
        for f in &self.fires { for (i, t) in self.floor.things.iter().enumerate() {
            if f.heat <= 0.35 || t.gone || (t.x as i32, t.y as i32) != (f.x, f.y) || !(crate::ether::takes_fire(t) || t.kind == ThingKind::Coffer) || props.iter().any(|p| p.thing == i) { continue; }
            if let Some((f, _)) = stance(t) { props.push(self.now_new(i, f)); }
        } }
        for p in &mut props {
            if self.floor.things[p.thing].kind == ThingKind::Elder { continue; } // kind: `elders_burn` has burnt it already, slower and never to ash.
            let (x, y, turn) = { let t = &self.floor.things[p.thing]; (t.x, t.y, self.sim.beat.wrapping_add(t.id as u32 * 5)) };
            if p.sunk < p.rests { p.speed += PROP_FALLS * DT; p.sunk = (p.sunk + p.speed * DT).smaller(p.rests); } else { p.speed = 0.; }
            if turn % PROP_BURNS == 0 && (p.body.hot > 0 || p.body.warm > 0 || self.hot(x, y)) { self.scorch(p, x, y, turn); }
            if p.body.hot > 0 && (p.body.left as f32) < p.body.skin.len() as f32 * PROP_ASH { ash.push(p.thing); continue; }
            // Fire is not a hole, but it makes one.
            if p.hole == (0., 0.) { if p.holds.is_some() && p.body.left * 10 < p.body.skin.len() as u32 * 8 { p.hole = (x, y); } else { continue; } }
            let Some(s) = p.holds.filter(|_| p.left > 0.) else { continue };
            if p.left == BARREL_HOLDS { self.events.push(Event { kind: Ev::Pour, x: p.hole.0, y: p.hole.1, h: 0.4, n: s as usize as f32, cells: 1, mob: None }); }
            let n = (BARREL_RUNS * DT).smaller(p.left);
            p.left -= n;
            let at = self.within(p.hole.0, p.hole.1);
            self.pour(s, at.0, at.1, n);
        }
        self.props = props;
        for i in ash { self.burnt(i); }
    }
}
