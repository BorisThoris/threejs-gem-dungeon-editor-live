//! The few who live above. Each is a row here: a name, a day, and what they take for what they can do; a blueprint and an
//! anatomy in `gem_matter`; and what they think of you in `home`. Nobody is asked by name what they do: the row says it.
//!
//! They are matter like anybody else, and can be hurt. The Ether Plane returns the dead to the yard after a time. They remember
//! it for a while after they stand again. Nothing that a run needs is theirs to refuse.
//!
//! They take matter for repairs and gems to sign a coat. Iron worn off a blade is put back as iron, by the grain.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::arsenal::outfit::{QUIET_WATCH, WATCH};
use crate::home::Fate;
use crate::house::HEARTH;
use crate::map::*;
use crate::nights::Night;
use crate::nav::{FAR, Field, clear};
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::folk::*;
use crate::tuning::{DT, OIL_MAX, OIL_MEASURE, gear::{MENDS_AT, WATCH_IRON}};
use gem_matter::Stuff;

pub mod voice;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does { Works, Stands, Sleeps }
/// From this hour until the next one's: where, what they turn to there, and what they do.
pub struct Turn { pub from: f32, pub at: (f32, f32), pub faces: (f32, f32), pub does: Does }
/// What somebody can put right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trade { Edge, Oil, Glass, Outfit }
impl Trade {
    /// What somebody with it is known for.
    fn does(self) -> &'static str { match self { Trade::Edge => "mends blades", Trade::Oil => "makes lamp oil", Trade::Glass => "grinds glass", Trade::Outfit => "fits delvers" } }
}

pub struct Person {
    pub kind: MobKind, /// What saves call them. Never to be changed.
    pub key: &'static str, pub name: &'static str, /// Until they have spoken.
    pub looks: &'static str,
    pub day: &'static [Turn], pub trade: Trade, /// What they can use, by what the bank says of it, and in a word.
    pub takes: fn(Stuff) -> bool, pub word: &'static str,
    /// The first thing they say, and what they say when there is nothing else.
    pub hello: &'static str, pub idle: &'static [&'static str], /// What else they say once so many have gone down whom they know of.
    pub later: &'static [(usize, &'static str)],
}
const fn turn(from: f32, at: (f32, f32), faces: (f32, f32), does: Does) -> Turn { Turn { from, at, faces, does } }

pub static PEOPLE: [Person; 3] = [
    Person {
        kind: MobKind::Smith, key: "smith", name: "Orra", looks: "the smith", trade: Trade::Edge, takes: |s| s == Stuff::Iron, word: "iron",
        day: &[turn(6., (61.5, 48.5), (61.5, 47.5), Does::Works), turn(18.5, (53.5, 46.5), (52.5, 45.5), Does::Stands), turn(22., (62.5, 45.5), (61.5, 46.5), Does::Sleeps)],
        hello: "\u{201c}Orra. An edge goes one grain at a time. Bring me the grains and I put them back.\u{201d}",
        idle: &["\u{201c}Bone does not hurt an edge. Iron does.\u{201d}", "\u{201c}Quench it too soon and it breaks like a plate.\u{201d}", "\u{201c}The gate was here before the anvil. The anvil was here before me.\u{201d}"],
        later: &[(1, "\u{201c}Keep your gems. That is not metal. It is not anything yet.\u{201d}"), (9, "\u{201c}All iron comes back to me, worn. All of it goes on to the Host.\u{201d}")],
    },
    Person {
        kind: MobKind::Lamplighter, key: "lamplighter", name: "Bram", looks: "the lamplighter", trade: Trade::Oil, takes: |s| s.row().tinder > 0. && s.row().flow.is_none() && s.row().grows.is_none(), word: "anything that burns",
        day: &[turn(5.5, (29.5, 49.5), (28.5, 48.5), Does::Works), turn(12., (43.5, 51.5), (47., 50.), Does::Stands), turn(16., (70.5, 48.5), (76., 46.), Does::Works), turn(19.5, (81.7, 73.7), HEARTH, Does::Stands), turn(0.5, (82.6, 73.2), HEARTH, Does::Sleeps)],
        hello: "\u{201c}You are a long way from the gate. Bram. I burn wood down for oil, if you have some.\u{201d}",
        idle: &["\u{201c}Dry wood, then damp, then green. Never the other way about.\u{201d}", "\u{201c}People lived here once. They took their roofs with them.\u{201d}", "\u{201c}I light nothing by day. Who would see it?\u{201d}"],
        later: &[(1, "\u{201c}Shut the door and see to the fire. Then you are in her house, and he stays out of it.\u{201d}"), (2, "\u{201c}They say the Host. Nobody down there says his name, and I will not either.\u{201d}")],
    },
    Person {
        kind: MobKind::Watcher, key: "watcher", name: "Ilse", looks: "the woman with the glass", trade: Trade::Glass, takes: |s| s.hone().is_some_and(|h| h.shatters), word: "something that breaks clean",
        day: &[turn(9., (56.5, 19.5), (56., 30.), Does::Works), turn(17., (55.5, 28.5), (56., 40.), Does::Stands), turn(20., (55.5, 16.5), (56., 0.), Does::Works), turn(3., (57.5, 15.5), (56.5, 16.5), Does::Sleeps)],
        hello: "\u{201c}I wondered which of you would walk up here first. Ilse. I grind glass.\u{201d}",
        idle: &["\u{201c}From here you can see who goes in at the gate. It is a shorter list, coming out.\u{201d}", "\u{201c}The tower had a roof. Somebody wanted the sky more.\u{201d}", "\u{201c}It is all one hill. We are only on the outside of it.\u{201d}"],
        later: &[(2, "\u{201c}Nobody carries a gem in at that gate. I have watched. They only carry them out.\u{201d}"), (9, "\u{201c}I count who comes out. Somebody under there counts as well, and he began before me.\u{201d}")],
    },
];

/// Marek's yard booth faces the way in, with room in front to lay out an outfit.
pub static OUTFITTER: Person = Person {
    kind: MobKind::Outfitter, key: "outfitter", name: "Marek", looks: "Marek", trade: Trade::Outfit,
    takes: |_| false, word: "",
    day: &[turn(0., crate::land::FITTER, (55., 53.5), Does::Stands)],
    hello: "I am Marek. Choose what you will carry below. I can draw one outfit for your descent.",
    idle: &["You already have your outfit. Let it see you safely back."], later: &[],
};

/// What one of them says to a stranger, and what they say when there is nothing to say. `who` counts along `PEOPLE`.
fn folk_idle(w: &World, who: usize) -> &'static str {
    let p = &PEOPLE[who];
    let all: Vec<&str> = p.idle.iter().copied().chain(p.later.iter().filter(|l| w.home.gone.len() >= l.0).map(|l| l.1)).collect();
    all[(w.time as usize / 7 + w.ways.dives as usize) % all.len()]
}

pub fn person(kind: MobKind) -> Option<&'static Person> {
    if kind == OUTFITTER.kind { Some(&OUTFITTER) } else { which(kind).map(|i| &PEOPLE[i]) }
}
/// Whether it is one of these.
pub fn is(kind: MobKind) -> bool { person(kind).is_some() }
/// Whether a lantern by the road ought to burn.
fn burns_at(hour: f32) -> bool { hour >= LANTERNS_FROM || hour < LANTERNS_TO }
pub(crate) fn which(kind: MobKind) -> Option<usize> { PEOPLE.iter().position(|p| p.kind == kind) }
impl Person {
    /// What they do at an hour of the day. Whoever has not begun yet is still at what they did last night.
    pub fn at(&self, hour: f32) -> &'static Turn {
        let latest = |t: &&Turn| t.from;
        let by = |a: &&Turn, b: &&Turn| latest(a).against(&latest(b));
        self.day.iter().filter(|t| t.from <= hour).max_by(by).or_else(|| self.day.iter().max_by(by)).expect("everybody has a day")
    }
    /// How much the player has that is money to them: grains of what they can use, and nothing else.
    fn has(&self, by: &Player) -> u32 { by.craft.store.all().filter(|(s, _)| (self.takes)(*s)).map(|s| s.1 as u32).sum() }
    fn pay(&self, by: &mut Player, n: u16) {
        let mut left = n;
        for s in Stuff::ALL.into_iter().filter(|s| (self.takes)(*s)) { let k = left.smaller(by.craft.store.of(s)); by.craft.store.spend(s, k); left -= k; }
    }
}

impl World {
    /// Everybody where the hour has them.
    pub(crate) fn folk_settle(&mut self) {
        let hour = self.hour();
        // They draw nothing from the run's own dice.
        let dice = self.sim.rng.clone();
        for p in &PEOPLE {
            let t = p.at(hour);
            self.folk_place(p.kind, t.at, t.faces);
        }
        self.sim.rng = dice;
        self.fitting_lays();
        self.east_lays();
        // What he did before anybody came.
        let lit = burns_at(hour);
        for t in &mut self.floor.things { if t.kind == ThingKind::Lamppost && !t.gone { t.on = lit; } }
    }
    /// An old yard has its original people and everything that happened there. Marek opens in the empty arcade.
    pub(crate) fn fitting_lays(&mut self) {
        if self.depth != 0 || !self.floor.is_land() || self.floor.w != crate::land::W || self.floor.h != crate::land::H
            || self.mobs.iter().any(|m| m.kind == OUTFITTER.kind) { return; }
        let before = self.floor.things.len();
        if !self.floor.fitting_bay() { return; }
        if self.floor.things.len() > before {
            self.building.rests.extend(crate::support::rests(&self.floor).into_iter()
                .filter(|r| matches!(r.on, crate::support::On::Thing(i) if i >= before)));
            self.building.frames.clear();
        }
        let dice = self.sim.rng.clone();
        let (x, y) = self.floor.fitting_stand();
        self.folk_place(OUTFITTER.kind, (x, y), (x + 1., y));
        self.sim.rng = dice;
        self.sim.dirty = true;
    }

    /// What the lamplighter does before anything else while he is up: the next lantern that burns by day or is dark by night.
    fn folk_lamp(&self, m: &Mob, now: &Turn) -> Option<(Turn, usize)> {
        if m.kind != MobKind::Lamplighter || now.does == Does::Sleeps { return None; }
        let lit = burns_at(self.hour());
        let far = |t: &Thing| (t.x - m.x).hypotenuse(t.y - m.y);
        let next = self.floor.things.iter().filter(|t| t.kind == ThingKind::Lamppost && !t.gone && t.on != lit && (!lit || self.road_wick(t))).min_by(|a, b| far(a).against(&far(b)))?;
        // From under it, on the road.
        let o = next.out();
        Some((Turn { from: 0., at: (next.x + o.0, next.y + o.1), faces: (next.x, next.y), does: Does::Works }, next.id))
    }
    /// One step of somebody's day.
    pub(crate) fn folk_step(&mut self, m: &mut Mob) {
        if m.kind == OUTFITTER.kind {
            if matches!(m.mode, Mode::Stagger | Mode::Flee | Mode::Kneel) && m.t >= m.timer { m.set(Mode::Idle); }
            let (d, dir) = self.to_player(m);
            if m.mode == Mode::Idle && d < LOOKS && self.sees_player(m, false) { m.face = eased(m.face, if m.v > self.time { dir + std::f32::consts::PI } else { dir }); }
            return;
        }
        let Some(who) = which(m.kind) else { return };
        let (d, dir) = self.to_player(m);
        match m.mode {
            Mode::Down => return,
            Mode::Stagger => { if m.t > m.timer { m.set(Mode::Flee); } return; }
            Mode::Flee => { if m.t > RUNS_FOR || d > RUNS_TO { m.set(Mode::Idle); } else { self.runs_from_player(m, RUNS * m.legs()); } return; }
            _ => {}
        }
        let day = PEOPLE[who].at(self.hour());
        let lamp = self.folk_lamp(m, day);
        let sore = m.v > self.time || self.home.folk[who].sore > 0;
        let lantern_night = m.kind == MobKind::Lamplighter && day.does != Does::Sleeps && self.sky.night() && self.sky.night_is() == Night::Lanterns;
        let walk = if lamp.is_none() && lantern_night && !sore { self.procession_turn(m) } else { None };
        let looking_up = Turn { from: 0., at: (86.5, 75.5), faces: (86.5, 84.), does: Does::Stands };
        let t = lamp.as_ref().map(|l| &l.0).or_else(|| walk.as_ref().map(|w| &w.0)).unwrap_or(if lantern_night { &looking_up } else { day });
        let sees = d < LOOKS && self.sees_player(m, false);
        // Somebody who stands and looks at them is looked at, by whoever is up.
        if sees && !sore && t.does != Does::Sleeps && !walk.as_ref().is_some_and(|(_, moving)| *moving)
            && angle_gap(dir + std::f32::consts::PI, self.player.face) < 0.5 && !self.player.moving {
            m.set(Mode::Idle);
            m.face = eased(m.face, dir);
            return;
        }
        let off = (t.at.0 - m.x).hypotenuse(t.at.1 - m.y);
        if off > THERE && !(m.mode != Mode::Idle && off < THERE * 2.) {
            m.set(Mode::Idle);
            // Nobody walks through anybody. After a while they mind less.
            if d < 0.75 && angle_gap(dir, m.face) < 1. && m.timer < WAITS { m.timer += DT; return; }
            if d > 1.5 { m.timer = 0.; }
            if !self.folk_walks(m, who, t.at) { m.face = eased(m.face, (t.faces.1 - m.y).arctangent2(t.faces.0 - m.x)); }
            return;
        }
        if m.can(gem_matter::Can::Grip) == 0. {
            m.set(Mode::Idle);
            return;
        }
        if let Some((_, i)) = lamp && m.mode == Mode::Kneel && m.t > LIGHTS_IN {
            let to = &mut self.floor.things[i];
            to.on = !to.on;
            let (x, y, up) = (to.x, to.y, to.on);
            m.set(Mode::Idle);
            return if up { self.emit(Ev::LampUp, x, y, 1.) } else { self.goes_out(x, y, 1.) };
        }
        self.folk_hearth(m, t);
        m.set(match t.does { Does::Works => Mode::Kneel, Does::Stands => Mode::Idle, Does::Sleeps => Mode::Sleep });
        if t.does == Does::Works && lamp.is_none() { self.village_job_step(who, m); }
        // Who has been hurt turns their back.
        m.face = eased(m.face, if sore && sees { dir + std::f32::consts::PI } else { (t.faces.1 - m.y).arctangent2(t.faces.0 - m.x) });
        // Iron on iron, whenever the hammer comes down.
        if t.does == Does::Works && PEOPLE[who].trade == Trade::Edge {
            let (long, _) = gem_matter::span(m.figure(), gem_matter::Act::Kneel);
            let beats = |t: f32| (t / long - STRIKES).floor();
            if m.t > long && beats(m.t) != beats(m.t - DT) { self.events.push(Event { kind: Ev::Clang, x: t.faces.0, y: t.faces.1, h: 0.75, n: 0.2, ..Default::default() }); }
        }
    }
    /// Who comes home for the evening lights the fire there, and who lies down puts it out. If it goes out before that they see to it.
    fn folk_hearth(&mut self, m: &Mob, t: &Turn) {
        if m.kind != MobKind::Lamplighter || t.does == Does::Works || (t.at.0 - HEARTH.0).hypotenuse(t.at.1 - HEARTH.1) > 3. { return; }
        let up = t.does == Does::Stands;
        if m.t % SEES_TO < SEES_TO - DT { return; }
        let Some(i) = self.floor.things.iter().position(|t| t.kind == ThingKind::Brazier && !t.gone && (t.x, t.y) == HEARTH) else { return };
        if self.floor.things[i].on == up { return; }
        self.floor.things[i].on = up;
        if up { self.emit(Ev::Ignite, HEARTH.0, HEARTH.1, 1.) } else { self.goes_out(HEARTH.0, HEARTH.1, 1.) }
    }
    /// Along the way to where they are going, each with a field of their own: it is worked out once, and again only when a wall goes.
    fn folk_walks(&mut self, m: &mut Mob, who: usize, to: (f32, f32)) -> bool {
        let key = (self.floor.idx(to.0, to.1), self.sim.rev);
        let s = &mut self.sim;
        if s.rounds.len() <= who { s.rounds.resize_with(who + 1, || ((usize::MAX, 0), Field::new(&self.floor))); }
        let (had, field) = &mut s.rounds[who];
        if *had != key { *had = key; field.flood(to.0, to.1, &s.walk, FAR - 1); }
        let pace = PACE * m.legs();
        if (to.0 - m.x).hypotenuse(to.1 - m.y) < 1.5 && crate::mobs::open_line(&self.floor, m.feet_at(), to, 0.25, &self.sim.walk) { self.go(m, to, pace, 0.25); return true; }
        let field = &self.sim.rounds[who].1;
        let Some(a) = field.step(m.x, m.y, false) else { return false };
        let b = field.step(a.0, a.1, false).filter(|b| crate::mobs::open_line(&self.floor, m.feet_at(), *b, 0.25, &self.sim.walk));
        self.go(m, b.unwrap_or(a), pace, 0.25);
        true
    }

    // ------------------------------------------------------------ being hurt
    pub(crate) fn folk_died(&mut self, m: &mut Mob, p: &Person) {
        if self.depth == 0 && self.floor.is_land() {
            m.v = self.time + RETURNS_IN;
            self.say(format!("{} has died. The Ether Plane will bring them back.", p.name));
        } else { self.say(format!("{} has died.", p.name)); }
    }

    /// The one who died steps back into the yard at the place their day has them.
    pub(crate) fn folk_returns(&mut self, m: &mut Mob) {
        if self.depth != 0 || !self.floor.is_land() { return; }
        let Some(p) = person(m.kind) else { return };
        // A save from before the yard kept time for the dead begins the wait here.
        if m.v == 0. { m.v = self.time + RETURNS_IN; }
        if self.time < m.v { return; }
        let t = p.at(self.hour());
        let (x, y) = self.free_near(t.at.0, t.at.1);
        let face = (t.faces.1 - y).arctangent2(t.faces.0 - x);
        let mut back = self.mob_at(m.id, m.kind, x, y, face);
        back.body = crate::ether::Body::of(back.figure(), true, m.body.rev);
        back.v = m.v + ANGRY_FOR;
        *m = back;
        if let Some(i) = which(m.kind) { self.home.folk[i].sore = 0; }
        self.events.push(Event { kind: Ev::Knit, x, y, h: 0.9, n: m.id as f32, cells: m.body.left as u64, mob: Some(m.kind) });
        self.say(format!("The Ether Plane has brought {} back.{}", p.name,
            if m.v > self.time { " They want to be left alone." } else { "" }));
        self.sim.dirty = true;
    }

    /// The clock outlasts the yard when its floors are drawn afresh. A living one's clock says when its anger ends.
    pub(crate) fn folk_clocks(&mut self) {
        if self.depth != 0 || !self.floor.is_land() { return; }
        let mut clocks = [None; PEOPLE.len() + 1];
        for m in &self.mobs {
            if let Some(i) = which(m.kind).or_else(|| (m.kind == OUTFITTER.kind).then_some(PEOPLE.len())) {
                if m.v == 0. { continue; }
                let at = if m.mode == Mode::Dead { m.v } else { m.v - ANGRY_FOR };
                if at + ANGRY_FOR > self.time { clocks[i] = Some(at.to_bits()); }
            }
        }
        self.home.return_at = clocks;
    }

    fn folk_place(&mut self, kind: MobKind, at: (f32, f32), faces: (f32, f32)) {
        let (x, y) = self.free_near(at.0, at.1);
        let i = which(kind).unwrap_or(PEOPLE.len());
        let returns = self.home.return_at[i].map(f32::from_bits);
        let time = self.time;
        let m = self.spawn(kind, x, y);
        m.face = (faces.1 - y).arctangent2(faces.0 - x);
        if let Some(returns) = returns {
            if returns > time {
                (m.mode, m.hp, m.v) = (Mode::Dead, 0, returns);
                m.body = crate::ether::Body::of(m.figure(), false, m.body.rev);
            } else {
                if returns + ANGRY_FOR > time { m.v = returns + ANGRY_FOR; }
                if let Some(who) = which(kind) { self.home.folk[who].sore = 0; }
                self.home.return_at[i] = None;
            }
        }
    }

    /// A blow has landed, and they are still up.
    pub(crate) fn folk_struck(&mut self, m: &mut Mob) { m.reel(0.4); }
    /// The player did this. It is remembered by whoever it was done to, and by whoever saw it.
    pub(crate) fn folk_minds(&mut self, m: &Mob) {
        for (i, p) in PEOPLE.iter().enumerate() {
            let saw = self.sim.folk.iter().any(|f| f.kind == p.kind && f.id != m.id && (f.x - m.x).hypotenuse(f.y - m.y) < SEES_IT && clear(&self.floor, f.x, f.y, m.x, m.y, false));
            let r = &mut self.home.folk[i].sore;
            if p.kind == m.kind { *r = SORE_MOST; } else if saw { *r = (*r).max(1); }
        }
    }

    // ------------------------------------------------------------ talk, and trade
    /// What they could do for you now, what it takes, and whether you have that.
    fn folk_deal(&self, p: &Person) -> Option<(&'static str, u16, bool)> {
        let g = &self.player.gear;
        let (what, n) = match p.trade {
            Trade::Edge if g.dull.iter().any(|d| *d >= MENDS_AT) => ("put the iron back", (g.dull.iter().sum::<f32>() * EDGE_IRON).ceil() as u16),
            Trade::Oil if self.player.oil < OIL_MAX - OIL_MEASURE * 0.5 => ("fill your lantern", OIL_WOOD),
            Trade::Glass if g.cracked => ("grind a new glass", GLASS_TAKES),
            _ => return None,
        };
        Some((what, n, p.has(&self.player) >= n as u32))
    }
    fn offers_quiet_watch(&self, m: &Mob, smith: &Person) -> bool {
        let p = &self.player;
        self.ways.above && self.depth == 0 && smith.trade == Trade::Edge
            && p.arms.lining == WATCH && p.gear.plates.as_ref().is_some_and(|(f, _)| *f == gem_matter::Figure::Ironhand)
            && !self.folk_deal(smith).is_some_and(|(_, _, paid)| paid)
            && self.level_with(m.x, m.y) && clear(&self.floor, p.x, p.y, m.x, m.y, false)
    }

    fn coat_job(&self, m: &Mob, smith: &Person) -> Option<crate::coat_finish::Job> {
        let p = &self.player;
        if !self.ways.above || self.depth != 0 || !self.home.road || self.seats() != 1 || smith.trade != Trade::Edge
            || self.folk_deal(smith).is_some_and(|(_, _, paid)| paid)
            || !self.level_with(m.x, m.y) || !clear(&self.floor, p.x, p.y, m.x, m.y, false) { return None; }
        crate::coat_finish::Job::offer(p)
    }

    fn patches_coats_here(&self, m: &Mob, smith: &Person) -> bool {
        let p = &self.player;
        smith.trade == Trade::Edge && self.village_jobs_here()
            && self.level_with(m.x, m.y) && clear(&self.floor, p.x, p.y, m.x, m.y, false)
    }

    fn fit_quiet_watch(&mut self, smith: usize) {
        if !self.stock_used(Stuff::Iron, WATCH_IRON) {
            let iron = self.player.craft.store.of(Stuff::Iron);
            return self.say(format!("Orra: It takes {WATCH_IRON} iron for new fastenings. You have {iron}."));
        }
        self.player.arms.lining = QUIET_WATCH;
        self.player.clothe();
        self.home.folk[smith].dealt = true;
        self.write_checkpoint();
        self.emit(Ev::Whet, self.player.x, self.player.y, 0.);
        self.say("Orra fits the Quiet Watch coat. Iron at the chest. Cloth at the shoulders and shins.");
    }

    /// What Use says of the one looked at.
    pub(crate) fn folk_offers(&self, m: &Mob) -> Option<(String, bool)> {
        if m.mode == Mode::Dead || m.can(gem_matter::Can::Talk) == 0. { return None; }
        if m.v > self.time { return Some((format!("{} is still angry and wants to be left alone", person(m.kind)?.name), false)); }
        if m.kind == OUTFITTER.kind {
            return match m.mode {
                Mode::Idle => Some((if self.outfitter() { "Speak to Marek about outfits" } else { "Speak to Marek" }.into(), true)),
                Mode::Down => Some(("Marek is hurt".into(), false)),
                _ => None,
            };
        }
        let who = which(m.kind)?;
        let (p, r) = (&PEOPLE[who], self.home.folk[who]);
        let name = if r.met { p.name } else { p.looks };
        let supplies = r.met && self.bram_takes_supplies(m);
        let patches = r.met && r.sore == 0 && !matches!(m.mode, Mode::Down | Mode::Sleep | Mode::Flee | Mode::Stagger)
            && self.patches_coats_here(m, p);
        if patches && self.player.motion.bend >= 0.5 && let Some(patch) = crate::coat_repair::Patch::offer(&self.player) {
            return Some(patch.words());
        }
        let mut offer = match m.mode {
            Mode::Down => (format!("{name} is hurt, and waves you off"), false),
            Mode::Sleep => (format!("{name} is asleep"), false),
            Mode::Flee | Mode::Stagger => return None,
            _ if r.sore > 0 => (format!("{name} does not look round"), false),
            _ if r.met && self.offers_quiet_watch(m, p) => {
                let iron = self.player.craft.store.of(Stuff::Iron);
                (format!("Fit a Quiet Watch coat\n{iron}/{WATCH_IRON} iron. Lighter, quieter and less protection."), true)
            }
            _ => {
                if r.met && let Some(survey) = self.ilse_survey_offer(m) { return Some(survey); }
                if supplies && self.player.motion.bend >= 0.5 { return Some(self.bram_supplies_offer()); }
                if patches && let Some(weave) = self.reed_weave_line() { return Some(weave); }
                if r.met && let Some(job) = self.coat_job(m, p) {
                    job.words(&self.player)
                } else {
                    match self.folk_deal(p).filter(|_| r.met) {
                        Some((what, n, true)) => (format!("Have {name} {what} ({n} grains of {})", p.word), true),
                        // What it takes is said before anybody asks for it.
                        Some((what, n, false)) => (format!("Speak to {name}, who could {what} for {n} grains of {}. You have {}", p.word, p.has(&self.player)), true),
                        None if r.met => (format!("Speak to {name}, who {}", p.trade.does()), true),
                        None => (format!("Speak to {name}"), true),
                    }
                }
            }
        };
        if patches && self.player.motion.bend < 0.5 && crate::coat_repair::Patch::damaged(&self.player) {
            offer.0.push_str("\nCrouch to ask about patches.");
        }
        if supplies && offer.1 { offer.0.push_str("\nCrouch to ask about road supplies."); }
        Some(offer)
    }
    /// Use, with them in front of you.
    pub(crate) fn folk_asked(&mut self, id: u32) {
        let Some(m) = self.mobs.iter().find(|m| m.id == id && self.folk_offers(m).is_some_and(|(_, ok)| ok)) else { return };
        if m.kind == OUTFITTER.kind {
            if m.mode != Mode::Idle { return; }
            let line = if self.outfitter() { OUTFITTER.hello } else if self.player.arms.kit != 0 { OUTFITTER.idle[0] } else { voice::LAST_FITTING };
            return self.folk_says(id, format!("Marek: {line}"), line);
        }
        let Some(who) = which(m.kind) else { return };
        let (p, r) = (&PEOPLE[who], self.home.folk[who]);
        if !r.met {
            self.home.folk[who].met = true;
            return self.folk_says(id, p.hello, p.hello);
        }
        if self.ilse_survey_offer(m).is_some() { return self.orders_from_ilse(who); }
        if self.player.motion.bend >= 0.5 && self.bram_takes_supplies(m) { return self.trade_road_supplies(); }
        if self.patches_coats_here(m, p) && self.reed_weave_line().is_some() { return self.weave_reed_mantle(who); }
        if self.player.motion.bend >= 0.5 && self.patches_coats_here(m, p)
            && let Some(patch) = crate::coat_repair::Patch::offer(&self.player) {
            self.home.folk[who].dealt = true;
            return patch.do_work(self);
        }
        if self.offers_quiet_watch(m, p) { return self.fit_quiet_watch(who); }
        if let Some(job) = self.coat_job(m, p) { return job.do_work(self); }
        match self.folk_deal(p) {
            Some((_, n, true)) => {
                p.pay(&mut self.player, n);
                match p.trade {
                    Trade::Edge => { self.player.gear.dull = Default::default(); self.emit(Ev::Whet, self.player.x, self.player.y, 0.); }
                    Trade::Oil => { self.lamp_takes(Stuff::Oil, OIL_MEASURE); self.emit(Ev::LampUp, self.player.x, self.player.y, 0.); }
                    Trade::Glass => { self.player.gear.cracked = false; self.emit(Ev::Whet, self.player.x, self.player.y, 0.); }
                    Trade::Outfit => return,
                }
                self.home.folk[who].dealt = true;
                if p.trade == Trade::Glass { self.east_lays(); }
                // Given and got are written down together.
                self.write_checkpoint();
                let words = if p.trade == Trade::Glass && self.east_marks().next().is_some() {
                    "Ilse hands you the new glass. Use the survey posts on your map to read the lake and the dry way to the cave.".into()
                } else if p.trade == Trade::Glass && self.ways.above && !self.home.road {
                    "Ilse hands you the new glass. Once Bram’s road is marked, it will help you read the lake from the survey posts.".into()
                } else { format!("{} weighs out what the work takes, and hands back the rest.", p.name) };
                self.folk_says(id, words, p.done_voice());
            }
            Some((what, n, false)) if r.told || self.home.last.is_none() => {
                self.folk_says(id, format!("“I could {what}. It takes {n} grains of {}.”", p.word), p.offer_voice());
            }
            _ if !r.told && self.home.last.is_some() => {
                self.home.folk[who].told = true;
                let (line, words) = self.folk_news(r.dealt);
                self.folk_says(id, line, words);
            }
            _ => { let line = folk_idle(self, who); self.folk_says(id, line, line); }
        }
    }

    fn folk_says(&mut self, id: u32, notice: impl Into<String>, text: &'static str) {
        self.say(notice);
        if let Some(m) = self.mobs.iter().find(|m| m.id == id) { self.events.push(voice::reply(m, text, self.seated())); }
    }

    /// What there is to say of the last dive. To whoever they have dealt with they say a little more.
    fn folk_news(&self, dealt: bool) -> (String, &'static str) {
        let l = self.home.last.expect("asked for");
        let who = l.who.info().name.trim_start_matches("The ").to_lowercase();
        let floor = l.floor();
        match l.fate {
            Fate::Lost => (format!("\u{201c}A {who} went down before you, as far as {floor}. {}{}\u{201d}", self.home.gone.last().and_then(|g| g.by).map_or(String::new(), |s| ended(s) + " "), if dealt { "I left a light on. I still do." } else { "Nobody came up." }), if dealt { voice::LOST_FRIEND } else { voice::LOST }),
            Fate::Out => (format!("\u{201c}A {who} walked out of there with full pockets. {}\u{201d}", if dealt { "I had stopped counting on it." } else { "It can be done, then." }), if dealt { voice::OUT_FRIEND } else { voice::OUT }),
            Fate::Back => (format!("\u{201c}Back already? {}\u{201d}", if dealt { "Good. Sit down a minute." } else { "Most who come back up do it sooner than they say." }), if dealt { voice::BACK_FRIEND } else { voice::BACK }),
        }
    }
}
/// A little of the way round from one bearing to another.
fn eased(from: f32, to: f32) -> f32 { let gap = (to - from + 3. * std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI; from + gap * 0.1 }
/// What they make of the board by the gate that has turned to the stuff that ended somebody, and what they would do about it. It is
/// read off the bank: what sears, what sickens, what eats, what cracks and what rings.
fn ended(s: Stuff) -> String {
    use gem_matter::{Meet, bank::MEETINGS};
    let of = |a: Stuff, how: fn(Meet) -> bool| MEETINGS.iter().find(|m| m.0 == a && how(m.2)).map(|m| m.1.row().name);
    let against = |b: Stuff, how: fn(Meet) -> bool| MEETINGS.iter().find(|m| m.1 == b && how(m.2)).map(|m| m.0.row().name);
    let name = s.row().name;
    if s == Stuff::Ash || gem_matter::bank::sears(s) { format!("The board has gone to ash, so it was fire. Know where the {} is before you light anything.", against(Stuff::Ember, |m| m == Meet::Quench).unwrap_or("way out")) }
    else if crate::poison::sickens(s) { format!("The board has gone to {name}. Find {} before you sit down.", against(s, |m| m == Meet::Cure).unwrap_or("a way round it")) }
    else if let Some(food) = of(s, |m| m == Meet::Eat) { format!("The board has gone to {name}. Keep your {food} out of it, and yourself.") }
    else { match s.breaks() {
        gem_matter::breaks::Breaks::Rings => format!("The board has gone to {name}. A blade, then. Let them swing first."),
        gem_matter::breaks::Breaks::Blocks if s == Stuff::Stone => "The board has gone to stone. It came down, or they did. Look up, and then look where you step.".into(),
        _ => format!("The board has gone to {name}. Whatever is made of that, I would not let it get behind me."),
    } }
}
