//! An intact handline joins two sound banks of the eastern lake. It helps whoever swims along it.

use crate::World;
use crate::land::Spot;
use crate::map::{Floor, SOLID, Thing, ThingKind, Tile};
use crate::nav::Field;
use crate::tuning::east::{BANK_TO_CAVE, BANK_TO_POST, TOW_GAIN, TOW_GRAB, TOW_HIGH, TOW_MAX, TOW_MIN, TOW_DEEP, TOW_STEER};
use gem_matter::same::{Alike, Same};

const START: i32 = -758;
const END: i32 = -759;
const LINE: i32 = -760;
type Point = (f32, f32);

pub(crate) fn is_anchor(t: &Thing) -> bool { t.kind == ThingKind::Lever && matches!(t.n, START | END) }
fn is_line(t: &Thing) -> bool { t.kind == ThingKind::Rope && t.n == LINE }

fn clear_ground(f: &Floor, at: Point) -> bool {
    let i = f.idx(at.0, at.1);
    f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.room_at[i] >= 0
        && f.door_at[i] < 0 && f.under_sky(at.0, at.1) && !f.floor_hole(i)
}

fn lake(f: &Floor, i: usize) -> bool {
    f.tiles[i] == Tile::Water && f.room_at[i] == Spot::Lake as i16
}

fn landing(f: &Floor, at: Point, out: Point) -> bool {
    let (near, back) = (f.idx(at.0, at.1), (at.0 - out.0, at.1 - out.1));
    let wet = f.idx(at.0 + out.0, at.1 + out.1);
    clear_ground(f, at) && clear_ground(f, back) && lake(f, wet) && f.flags[wet] & SOLID == 0
        && f.feet(wet, near) == crate::heights::Go::Walk
        && f.feet(near, f.idx(back.0, back.1)) == crate::heights::Go::Walk
}

fn anchor_room(f: &Floor, at: Point) -> bool {
    f.things.iter().all(|t| t.gone || (t.x - at.0).hypotenuse(t.y - at.1) >= crate::tuning::east::CLEAR)
}

fn passage(f: &Floor, from: Point, out: Point) -> Option<(Point, u16)> {
    if !landing(f, from, out) { return None; }
    let (mut deep, mut left_deep) = (0, false);
    for n in 1..=TOW_MAX {
        let to = (from.0 + n as f32 * out.0, from.1 + n as f32 * out.1);
        let i = f.idx(to.0, to.1);
        if !lake(f, i) {
            return (n >= TOW_MIN && deep >= TOW_DEEP && landing(f, to, (-out.0, -out.1))
                && anchor_room(f, to)).then_some((to, n));
        }
        if f.flags[i] & SOLID != 0 {
            if left_deep { return None; }
            deep += 1;
        } else if deep > 0 { left_deep = true; }
    }
    None
}

fn crossing(f: &Floor, from: &Field, to: &Field) -> Option<(Point, Point, u16)> {
    let mut best = None;
    for i in 0..f.tiles.len() {
        let first = from.at_place(i);
        if first > BANK_TO_POST { continue; }
        let start = crate::east::tile(f, i);
        if !clear_ground(f, start) || !anchor_room(f, start) { continue; }
        for (x, y) in crate::building::SIDES {
            let Some((end, n)) = passage(f, start, (x as f32, y as f32)) else { continue };
            let last = to.at(end.0, end.1);
            if last > BANK_TO_CAVE { continue; }
            let score = (first + last + n, last, first, n);
            if best.is_none_or(|(was, _, _)| score < was) { best = Some((score, start, end)); }
        }
    }
    best.map(|((_, _, _, n), a, b)| (a, b, n))
}

fn reach(a: &Thing, b: &Thing, at: Point) -> Option<(Point, f32)> {
    let (dx, dy) = a.out();
    let (x, y) = (at.0 - a.x, at.1 - a.y);
    let along = x * dx + y * dy;
    let off = y * dx - x * dy;
    let length = (b.x - a.x).abs() + (b.y - a.y).abs();
    (along > 0. && along < length && off.abs() <= TOW_GRAB).then_some(((dx, dy), off))
}

impl World {
    /// Place the line once after the shore survey. Ruined stakes and cut cord stay where they were left.
    pub(crate) fn towline_lays(&mut self, from: &Field, toward: &Field) {
        if self.floor.things.iter().any(is_anchor) { return; }
        let Some((a, b, n)) = crossing(&self.floor, from, toward) else { return };
        let face = (b.1 - a.1).arctangent2(b.0 - a.0);
        let f = &mut self.floor;
        let z = f.ground_at(a.0, a.1).smaller(f.ground_at(b.0, b.1)) + TOW_HIGH;
        for (at, id, aim) in [(a, START, face), (b, END, face + std::f32::consts::PI)] {
            let room = f.room_of(at.0, at.1) as usize;
            let post = f.add_thing(ThingKind::Lever, at.0, at.1, room);
            (post.n, post.face) = (id, aim);
        }
        for k in 0..n {
            let g = (k as f32 + 0.5) / n as f32;
            let (x, y) = (a.0 + g * (b.0 - a.0), a.1 + g * (b.1 - a.1));
            let (room, height) = (f.room_of(x, y) as usize, z - f.ground_at(x, y));
            let rope = f.add_thing(ThingKind::Rope, x, y, room);
            // It bears no suspended device. Its two anchored ends are checked by the swimmer.
            (rope.n, rope.on, rope.t, rope.face) = (LINE, true, height, face);
        }
    }

    fn tied_towline(&self) -> Option<[&Thing; 2]> {
        if !self.floor.is_country() { return None; }
        let anchor = |n| self.floor.things.iter().find(|t| is_anchor(t) && t.n == n && !t.gone && self.has_arm(t.id));
        Some([anchor(START)?, anchor(END)?])
    }

    fn towline_holds(&self, [a, b]: [&Thing; 2]) -> bool {
        let out = a.out();
        landing(&self.floor, (a.x, a.y), out)
            && landing(&self.floor, (b.x, b.y), (-out.0, -out.1))
            && self.floor.things.iter().filter(|t| is_line(t)).all(|t| {
                !t.gone && self.prop(t.id).is_none_or(|p| crate::ropes::whole(crate::ropes::figure(t), &p.body))
            })
    }

    pub fn shore_towline(&self) -> Option<[Point; 2]> {
        let [a, b] = self.tied_towline()?;
        self.towline_holds([a, b]).then_some([(a.x, a.y), (b.x, b.y)])
    }

    pub(crate) fn cave_tow_stake(&self) -> Option<Point> {
        self.floor.things.iter().find(|t| is_anchor(t) && t.n == END && !t.gone && self.has_arm(t.id))
            .map(|t| (t.x, t.y))
    }

    pub(crate) fn towline_label(&self, t: &Thing) -> (&'static str, bool) {
        if self.has_arm(t.id) && let Some(text) = self.tow_survey_label(t.n == END) {
            (text, true)
        } else if self.shore_towline().is_none() {
            ("The towline is cut loose. Take the dry path.", false)
        } else if t.n == START {
            ("Read how to swim to the cave bank", true)
        } else {
            ("Read how to swim to the old shore", true)
        }
    }

    pub(crate) fn read_towline(&mut self, t: &Thing) {
        if t.gone || !is_anchor(t) || !self.towline_label(t).1 { return; }
        if self.tow_survey_read(t.n == END) { return; }
        let bank = if t.n == START { "the cave bank" } else { "the old shore" };
        self.say(format!("Wade to the edge of the shallows. Jump forward beside the cord and swim along it to {bank}."));
    }

    pub(crate) fn reaches_towline(&self, p: &crate::state::Player) -> bool {
        let Some([a, b]) = self.tied_towline() else { return false };
        let Some(((dx, dy), _)) = reach(a, b, (p.px, p.py)) else { return false };
        let (s, c) = p.face.sine_cosine();
        (c * dx + s * dy).abs() >= 0.5 && reach(a, b, (p.x, p.y)).is_some()
            && self.towline_holds([a, b])
    }

    /// The swimmer steers each stroke. The live rope helps only within reach and in the direction of their stroke.
    pub(crate) fn towline_pull(&self, input: &crate::Input, handling: f32) -> Point {
        let Some([a, b]) = self.tied_towline() else { return (0., 0.) };
        let p = &self.player;
        let Some(((dx, dy), off)) = reach(a, b, (p.x, p.y)) else { return (0., 0.) };
        let asked = (input.mx * dx + input.my * dy).clamp(-1., 1.);
        if asked.abs() < 0.5 || input.pitch < -crate::tuning::traversal::DIVE_FROM || !self.towline_holds([a, b]) {
            return (0., 0.);
        }
        let pace = TOW_GAIN * asked * handling;
        let draw = off * TOW_STEER * asked.abs();
        (dx * pace + dy * draw, dy * pace - dx * draw)
    }
}
