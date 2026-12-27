//! An adit from the existing cave into the dry foothills, laid with the rest of a surveyed yard.

use super::{CAVE_COVER, SKY, Soil, Spot, cave_mouth};
use crate::building::SIDES;
use crate::east::AditMark;
use crate::heights::Go;
use crate::map::{Floor, SOLID, ThingKind, Tile};
use crate::tuning::east_exit::*;
use gem_matter::same::{Alike, Same};

type Point = (i32, i32);

fn center((x, y): Point) -> (f32, f32) { (x as f32 + 0.5, y as f32 + 0.5) }
fn shift((x, y): Point, (dx, dy): Point) -> Point { (x + dx, y + dy) }
fn distance(a: Point, b: Point) -> i32 { (a.0 - b.0).abs() + (a.1 - b.1).abs() }

struct Adit {
    path: Vec<Point>,
    ends: (f32, f32),
    narrow: usize,
}

impl Adit {
    fn ground(&self, k: usize) -> f32 {
        let n = self.path.len() - 1;
        LOW.larger(self.ends.0 - GRADE * k as f32).larger(self.ends.1 - GRADE * (n - k) as f32)
    }

    fn lay(&self, f: &mut Floor) {
        for (k, &(x, y)) in self.path.iter().enumerate().skip(1).take(self.path.len() - 2) {
            let g = self.ground(k);
            f.plot(x, y, Spot::Cave, g, g + HEADROOM);
            let i = (y * f.w + x) as usize;
            f.soil[i] = Soil::Rock;
        }
    }

    /// Readable stakes go to the shoulder. The floor between the two tile centers stays free.
    fn signs(&self, f: &mut Floor) {
        let n = self.path.len() - 1;
        for (end, next, mark) in [(self.path[0], self.path[1], AditMark::Cave),
            (self.path[n], self.path[n - 1], AditMark::Foothills)]
        {
            let out = (next.0 - end.0, next.1 - end.1);
            let from = (end.1 * f.w + end.0) as usize;
            let sky = f.ceil[from] >= SKY;
            // Where a turn already makes a narrow mouth, look also on either side of the approach.
            let back = shift(end, (-out.0, -out.1));
            let shoulder = [end, back].into_iter().find_map(|base| {
                let from = (base.1 * f.w + base.0) as usize;
                if f.tiles[from] != Tile::Floor || f.flags[from] & SOLID != 0 { return None; }
                [(-out.1, out.0), (out.1, -out.0)].into_iter().map(|side| shift(base, side)).find(|&at| {
                    let i = (at.1 * f.w + at.0) as usize;
                    let (x, y) = center(at);
                    !self.path.contains(&at) && f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0
                        && f.room_at[i] >= 0 && (f.ceil[i] >= SKY) == sky && f.door_at[i] < 0
                        && f.feet(from, i) == Go::Walk && f.feet(i, from) == Go::Walk
                        && f.things.iter().all(|t| t.gone || (t.x - x).hypotenuse(t.y - y) >= LAND_CLEAR)
                })
            });
            let Some(at) = shoulder else { continue };
            let (x, y) = center(at);
            let room = f.room_of(x, y) as usize;
            let sign = f.add_thing(ThingKind::Lever, x, y, room);
            (sign.n, sign.face) = (mark.number(), (out.1 as f32).arctangent2(out.0 as f32));
        }
    }

    fn walks(&self, f: &Floor) -> bool {
        self.path.windows(2).all(|p| {
            let [a, b] = [p[0], p[1]].map(|(x, y)| (y * f.w + x) as usize);
            f.feet(a, b) == Go::Walk && f.feet(b, a) == Go::Walk
        })
    }
}

struct Survey<'a> {
    floor: &'a Floor,
    yard: Vec<u16>,
    stair: Vec<u16>,
    mouth: Point,
    lines: Vec<Adit>,
}

impl Survey<'_> {
    fn index(&self, (x, y): Point) -> usize { (y * self.floor.w + x) as usize }
    fn rock(&self, p: Point) -> bool {
        let i = self.index(p);
        self.floor.tiles[i] == Tile::Wall && self.floor.soil[i] == Soil::Rock
    }
    fn dry(&self, (x, y): Point) -> bool {
        (y - 1..=y + 1).all(|b| (x - 1..=x + 1).all(|a| self.floor.tiles[self.index((a, b))] != Tile::Water))
    }

    fn looks_from(&mut self, a: Point) {
        let i = self.index(a);
        let f = self.floor;
        if f.room_at[i] != Spot::Cave as i16 || f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0
            || f.ceil[i] >= SKY || self.stair[i] < STAIR_CLEAR || self.stair[i] == u16::MAX || !self.dry(a)
        { return; }
        let mut path = vec![a];
        for out in SIDES { self.search(&mut path, a, out, TURNS); }
    }

    fn search(&mut self, path: &mut Vec<Point>, from: Point, out: Point, turns: u8) {
        let p = shift(from, out);
        let f = self.floor;
        if !(2..f.w - 2).contains(&p.0) || !(2..f.h - 2).contains(&p.1)
            || path.len() > LIMIT || path.contains(&p) || !self.dry(p)
        { return; }
        path.push(p);
        if self.rock(p) {
            self.search(path, p, out, turns);
            if turns > 0 {
                for side in [(-out.1, out.0), (out.1, -out.0)] { self.search(path, p, side, turns - 1); }
            }
        } else {
            self.offer(path);
        }
        path.pop();
    }

    fn offer(&mut self, path: &[Point]) {
        let f = self.floor;
        let n = path.len() - 1;
        let end = path[n];
        let to = self.index(end);
        if n < 2 || f.tiles[to] != Tile::Floor || f.flags[to] & SOLID != 0 || f.ceil[to] < SKY
            || self.yard[to] == u16::MAX || distance(end, self.mouth) < MOUTH_CLEAR
        { return; }
        let (ax, ay) = center(path[0]);
        let (bx, by) = center(end);
        let ends = (f.ground_at(ax, ay), f.ground_at(bx, by));
        if (ends.0 - ends.1).abs() > GRADE * n as f32 || f.things.iter().any(|t| {
            !t.gone && (t.x - bx).hypotenuse(t.y - by) < LAND_CLEAR
        }) { return; }
        let mut line = Adit { path: path.to_vec(), ends, narrow: 0 };
        for (k, &p) in path.iter().enumerate().skip(1).take(n - 1) {
            let top = line.ground(k) + HEADROOM + CAVE_COVER;
            if f.ceil[self.index(p)] < top { return; }
            let shoulders = SIDES.into_iter().map(|d| shift(p, d)).filter(|q| !path.contains(q)).filter(|&q| {
                let i = self.index(q);
                self.rock(q) && f.ceil[i] >= top || f.room_at[i] == Spot::Cave as i16 && f.ceil[i] < SKY && f.over[i] >= top
            }).count();
            if shoulders == 0 { return; }
            line.narrow += (shoulders < 2) as usize;
        }
        self.lines.push(line);
    }
}

impl Floor {
    /// The original portal and stair remain where the country put them. The adit is built only through dry native rock.
    pub(crate) fn lay_cave_return(&mut self) {
        let Some(stair) = self.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 1) else { return };
        let mouth = cave_mouth(self.seed);
        let mut search = Survey {
            floor: self, yard: self.steps(self.start), stair: self.steps((stair.x, stair.y)),
            mouth: (mouth.0 as i32, mouth.1 as i32), lines: vec![],
        };
        for y in 2..self.h - 2 { for x in 2..self.w - 2 { search.looks_from((x, y)); } }
        let mut lines = search.lines;
        lines.sort_by_key(|r| (r.narrow, r.path.len()));
        // Try the real footing on the proposed floor. A dry line on the plan can meet a high lip at one end.
        for line in lines {
            let mut candidate = self.clone();
            line.lay(&mut candidate);
            if !line.walks(&candidate) { continue; }
            line.signs(&mut candidate);
            candidate.measure();
            *self = candidate;
            break;
        }
    }
}
