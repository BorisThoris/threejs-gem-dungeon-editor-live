//! Ilse’s survey posts follow the generated country. The ice is read as it lies today.

use crate::World;
use crate::land::{Spot, cave_mouth};
use crate::map::{Floor, MobKind, SOLID, Thing, ThingKind, Tile};
use crate::nav::{FAR, Field};
use crate::tuning::{east::*, lake::{SINGS, SKIN}};
use gem_matter::same::Same;

pub(crate) mod orders;
mod lightstone;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Post { Shore, Pass }

impl Post {
    fn number(self) -> i32 { match self { Self::Shore => -742, Self::Pass => -743 } }
}

pub fn post(t: &Thing) -> Option<Post> {
    if t.kind != ThingKind::Lever { return None; }
    [Post::Shore, Post::Pass].into_iter().find(|p| t.n == p.number())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AditMark { Foothills, Cave }

impl AditMark {
    pub(crate) fn number(self) -> i32 { match self { Self::Foothills => -761, Self::Cave => -762 } }
}

pub fn adit_mark(t: &Thing) -> Option<AditMark> {
    if t.kind != ThingKind::Lever { return None; }
    [AditMark::Foothills, AditMark::Cave].into_iter().find(|mark| t.n == mark.number())
}

pub(crate) fn is_survey_mark(t: &Thing) -> bool { post(t).is_some() || adit_mark(t).is_some() || lightstone::mark(t) }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// Steps from the shore to the mouth on dry ground, passing the foothill post.
    pub dry: Option<u16>,
    /// Steps via a shorter route if all ice along it bears this load.
    pub ice: Option<u16>,
}

pub(crate) fn tile(f: &Floor, i: usize) -> (f32, f32) { ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5) }
fn dry(f: &Floor, i: usize) -> bool { f.tiles[i].open() && f.tiles[i] != Tile::Water && f.flags[i] & SOLID == 0 }
fn lake(f: &Floor, i: usize) -> bool { f.tiles[i] == Tile::Water && f.room_at[i] == Spot::Lake as i16 }

fn survey(f: &Floor, from: (f32, f32), ice: impl Fn(usize) -> bool) -> Field {
    let blocked: Vec<_> = (0..f.tiles.len()).map(|i| !dry(f, i) && !(lake(f, i) && ice(i))).collect();
    let mut field = Field::plain(f);
    if !blocked[f.idx(from.0, from.1)] { field.flood(from.0, from.1, &blocked, FAR - 1); }
    field
}

fn land(f: &Floor, from: (f32, f32)) -> Field { survey(f, from, |_| false) }

fn bearing(f: &Floor, i: usize, toward: &Field) -> Option<f32> {
    let at = tile(f, i);
    let next = toward.step(at.0, at.1, false)?;
    let (a, b) = (next.0 - at.0, next.1 - at.1);
    Some(if a.abs() >= b.abs() { 0f32.arctangent2(a) } else { b.arctangent2(0.) })
}

impl World {
    pub(crate) fn east_surveyed(&self) -> bool {
        self.ways.above && self.seats() == 1 && self.home.road
            && (self.jobs.circuit.known() || crate::folk::which(MobKind::Watcher).is_some_and(|who| self.home.folk[who].dealt))
    }

    fn east_here(&self) -> bool { self.floor.is_country() && self.east_surveyed() }

    pub(crate) fn east_lays(&mut self) {
        if !self.east_here() { return; }
        self.moor_cave_stone();
        if self.floor.things.iter().any(crate::towline::is_anchor) { return; }
        let f = &self.floor;
        let mouth = cave_mouth(f.seed);
        let back = land(f, mouth);
        if let Some(t) = f.things.iter().find(|t| post(t) == Some(Post::Shore)) {
            if !t.gone {
                let from = land(f, (t.x, t.y));
                self.towline_lays(&from, &back);
            }
            return;
        }
        let isle = crate::country::ISLE;
        let fits = |i| {
            let at = tile(f, i);
            dry(f, i) && f.room_at[i] >= 0 && f.door_at[i] < 0 && back.at_place(i) != FAR
                && f.things.iter().all(|t| t.gone || (at.0 - t.x).hypotenuse(at.1 - t.y) >= CLEAR)
        };
        let Some(shore) = (0..f.tiles.len()).filter(|&i| f.room_at[i] == Spot::Lake as i16 && tile(f, i).0 < isle.0
                && fits(i) && f.beside(i).any(|j| lake(f, j)))
            .min_by(|&a, &b| {
                let score = |i| { let at = tile(f, i); (at.0 - isle.0 + BANK_WEST).hypotenuse(at.1 - isle.1 - BANK_SOUTH) };
                score(a).against(&score(b))
            })
            else { return };
        let from = land(f, tile(f, shore));
        let Some(pass) = (0..f.tiles.len()).filter(|&i| f.room_at[i] == Spot::Foothills as i16 && fits(i)
                && from.at_place(i) != FAR && (PASS_GAP..=PASS_RANGE).contains(&back.at_place(i)))
            .min_by_key(|&i| (from.at_place(i) as u32 + back.at_place(i) as u32, back.at_place(i), i))
            else { return };
        let (Some(a), Some(b)) = (bearing(f, shore, &back), bearing(f, pass, &from)) else { return };
        for (i, face, label) in [(shore, a, Post::Shore), (pass, b, Post::Pass)] {
            let (x, y) = tile(&self.floor, i);
            let room = self.floor.room_at[i] as usize;
            let sign = self.floor.add_thing(ThingKind::Lever, x, y, room);
            (sign.n, sign.face) = (label.number(), face);
        }
        self.towline_lays(&from, &back);
    }

    pub fn east_marks(&self) -> impl Iterator<Item = (Post, f32, f32)> + '_ {
        let known = self.east_here();
        self.floor.things.iter().filter_map(move |t| if known && !t.gone { Some((post(t)?, t.x, t.y)) } else { None })
    }

    pub fn east_reading(&self) -> Reading {
        if !self.east_here() || self.player.gear.cracked { return Reading::default(); }
        let find = |p| self.floor.things.iter().find(|t| post(t) == Some(p));
        let (Some(shore), Some(pass)) = (find(Post::Shore), find(Post::Pass)) else { return Reading::default() };
        let f = &self.floor;
        let mouth = cave_mouth(f.seed);
        let there = land(f, (shore.x, shore.y));
        let home = land(f, (pass.x, pass.y));
        let usable = |n: u16| (n != FAR).then_some(n);
        let via = usable(there.at(pass.x, pass.y)).zip(usable(home.at(mouth.0, mouth.1))).map(|(a, b)| a + b);
        let dry_short = there.at(mouth.0, mouth.1);
        let some_ice = self.lake.sheets.iter().any(|s| s.thick > SKIN && lake(f, s.tile as usize));
        let ice = some_ice.then(|| {
            let weight = self.walking_weight();
            let over = survey(f, (shore.x, shore.y), |i| {
                let Some(sheet) = self.lake.sheet(i) else { return false };
                if sheet.thick <= SKIN || sheet.cracked >= ICE_CRACK { return false; }
                let (x, y) = tile(f, i);
                // Consult the same material law as a footstep. Leave headroom for ice that would start to sing.
                weight + self.weight_on(x as i32, y as i32) <= crate::lake::carries(sheet.thick) * SINGS
            });
            over.at(mouth.0, mouth.1)
        }).filter(|n| *n < dry_short && *n != FAR);
        Reading { dry: via, ice }
    }

    pub(crate) fn east_line(&self, t: &Thing) -> Option<(String, bool)> {
        if lightstone::mark(t) { return Some(self.cave_stone_line(t)); }
        if let Some(mark) = adit_mark(t) {
            let text = match mark {
                AditMark::Foothills => "Read the mark into the cave",
                AditMark::Cave => "Read the foothill exit mark",
            };
            return Some((text.into(), true));
        }
        if !self.east_here() { return None; }
        let which = post(t)?;
        if !self.has_arm(t.id) { return Some(("The survey handle has broken".into(), false)); }
        if self.player.gear.cracked { return Some(("Cracked glass scatters the light\nIlse can grind a new lens".into(), false)); }
        let text = match which { Post::Shore => "Read the ice through Ilse’s glass", Post::Pass => "Read the way back along the shore" };
        Some((text.into(), true))
    }

    pub(crate) fn east_used(&mut self, t: &Thing) {
        if t.gone || !self.east_line(t).is_some_and(|(_, ok)| ok) { return; }
        if lightstone::mark(t) { return self.use_cave_stone(t); }
        if let Some(mark) = adit_mark(t) {
            let where_to = match mark {
                AditMark::Foothills => "Follow the bend in the low passage to the old cave stair.",
                AditMark::Cave => "Follow the bend in the low passage out to the foothills above the lake.",
            };
            self.say(where_to);
            return;
        }
        let Some(which) = post(t) else { return };
        let Reading { dry, ice } = self.east_reading();
        self.floor.things[t.id].state ^= 1;
        let line = match (dry, ice) {
            (Some(d), Some(i)) => format!("The dry trail is {d} steps. The ice bears your load today, with {i} steps from shore to cave."),
            (Some(d), None) => format!("There is no sound ice shortcut today. Follow the marked {d}-step trail between the shore and cave."),
            (None, Some(i)) => format!("The old footpath is cut. Ilse’s glass finds a crossing of {i} steps over the ice for your load."),
            (None, None) => "The footpath is cut and the lake offers no sound crossing for your load.".into(),
        };
        let note = if which == Post::Pass && self.floor.things.iter().any(|g| !g.gone && adit_mark(g) == Some(AditMark::Foothills)) {
            "\nLook for the low marked passage around the crag. It leads to the same cave stair."
        } else if self.shore_towline().is_some() {
            "\nA towline reaches the bank below the cave."
        } else { "" };
        let progress = self.survey_post_read(which);
        self.say(line + note + progress);
    }
}
