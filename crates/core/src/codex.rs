//! What there is to find out about a stuff and about a creature, one thing at a time, and when somebody has found it out.
//! What is so is asked of the bank, the blueprints, the anatomy and the appetites; this only says which part of it has been
//! seen. The world marks what it does in front of the player (`Seen`), `Learnt` keeps it, and no rule asks either of them.
//! What is known pays in what is shown: `codex_here` says what would work on the thing under the crosshair, here and now.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::land::Spot;
use crate::appetite::{APPETITES, Food};
use crate::ether::{Body, Cut, Mind, dressed, figure, parts, takes_fire};
use crate::learn::{Learnt, word};
use crate::inspect::What;
use crate::made::Made;
use crate::map::*;
use crate::nature::Bent;
use crate::state::*;
use crate::tries::MOBS;
use crate::tuning::codex::*;
use crate::tuning::learn::LOOKS;
use gem_matter::bank::{self, ALIGHT, SEARING};
use gem_matter::{Can, Figure, Meet, Stuff, V, anatomy, meet, plan};

/// One thing a row of the bank says, that can be seen by itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trait { /// What it does to an edge, and whether a ball does better.
    Blade, Ball, /// What fire does to it, if that is anything or nothing.
    Fire, Sears, Carries, Slick, /// It turns into something else, one way and the other.
    Melts, Freezes, /// What it does where it grows: to a step, to the dark, and to what lies in it.
    Hushes, Shines, Stills, /// It gives way at once to a blow that is heavy enough, and makes an edge of its own.
    Cracks, Hones, /// It lies in pools, and that is all there is to say of it.
    Runs, /// What it is when it hangs in the air.
    Airs, /// It lies in heaps, and slides where one is too steep.
    Heaps, /// Fire makes something else of it, for good.
    Bakes }
/// Whether anything there is has some of it in its blueprint.
fn built(s: Stuff) -> bool {
    static OF: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    OF.get_or_init(|| { let mut v = vec![false; Stuff::ALL.len()]; for &f in gem_matter::Figure::ALL { for p in &plan(f).slots { v[p.stuff as usize] = true; } } v })[s as usize]
}
/// Whether it stands anywhere that a blow can meet it. A shard of fireglass is picked up whole before anybody strikes it.
fn struck(s: Stuff) -> bool {
    static OF: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    OF.get_or_init(|| { let mut v = vec![false; Stuff::ALL.len()]; for &f in gem_matter::Figure::ALL { if f != Figure::Shard { for p in &plan(f).slots { v[p.stuff as usize] = true; } } } v })[s as usize]
}
/// Whether walls anywhere show it: see `Floor::shows_at`.
fn walls(s: Stuff) -> bool {
    use gem_matter::lay::{Deep, LOOKS, page};
    static OF: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    OF.get_or_init(|| {
        let mut v = vec![false; Stuff::ALL.len()];
        for b in { use Biome::*; [Timber, Stone, Moss, Cistern, Ember, Bone] } { v[crate::tread::faced(b) as usize] = true; }
        // Of the ground only what a cave can stand in: the rest gives.
        for s in crate::layers::Bed::ALL.into_iter().map(|b| b.stuff()).filter(|s| s.bears().breaks != gem_matter::breaks::Breaks::Gives) { v[s as usize] = true; }
        for look in 0..LOOKS { for g in page(look, Deep::Face).all() { v[g.stuff() as usize] = true; } }
        v
    })[s as usize]
}
/// Whether a creature has a page. People have none: nobody takes notes on whom they talk to. Nor has whom only the lab has.
pub fn has_page(k: MobKind) -> bool { !crate::folk::is(k) && crate::changes::about(k) && crate::kept::abroad(k) }
/// Whether there is any of it to be found. The bank may have a row before anything is made of it, and that has no page yet.
pub fn there(s: Stuff) -> bool { built(s) || walls(s) || s.row().flow.is_some() || s.row().grows.is_some() || bank::MEETINGS.iter().any(|m| concerns(s, m)) }
/// The rows of `MEETINGS` a page has something to say about: what the stuff is in, and what leaves it behind.
pub fn concerns(s: Stuff, row: &(Stuff, Stuff, Meet)) -> bool { row.0 == s || row.1 == s || matches!(row.2, Meet::Set(_)) && s == crate::tuning::flow::CRUST }
impl Trait {
    pub const ALL: [Trait; 17] = { use Trait::*; [Blade, Ball, Fire, Sears, Carries, Slick, Melts, Freezes, Hushes, Shines, Stills, Cracks, Hones, Runs, Airs, Heaps, Bakes] };
    /// Whether there is anything of the kind to say of a stuff.
    pub fn of(self, s: Stuff) -> bool {
        let k = s.row();
        match self {
            Trait::Blade => k.edge > 1., Trait::Ball => k.edge >= 2. && k.ball < k.edge * 0.75,
            Trait::Fire => (k.tinder > 0. || k.flow.is_none() && !bank::sears(s)) && (k.flow.is_some() || k.grows.is_some() || k.airs.is_none_or(|a| a.fuel == 0.)), Trait::Sears => bank::sears(s), Trait::Carries => bank::carries(s), Trait::Slick => bank::slick(s),
            Trait::Melts => k.warmth.melts.is_some(), Trait::Freezes => k.warmth.freezes.is_some(),
            Trait::Hushes => k.grows.is_some_and(|g| g.hush > 0.), Trait::Shines => k.grows.is_some_and(|g| g.light > 0), Trait::Stills => k.grows.is_some_and(|g| g.holds),
            Trait::Cracks => k.cracks > 0, Trait::Hones => s.hone().is_some(),
            Trait::Runs => k.flow.is_some() && !Trait::ALL.into_iter().any(|t| !matches!(t, Trait::Runs | Trait::Airs) && t.of(s)),
            Trait::Airs => k.airs.is_some() || bank::fumes(s).is_some(),
            Trait::Heaps => bank::rests(s).is_some(),
            Trait::Bakes => k.warmth.bakes.is_some(),
        }
    }
    /// Whether anybody could ever find it out. Only a body cracks, and none is made of some that would; and what runs cannot be
    /// struck, unless it is what shatters. A page does not hold out for what nobody can see.
    pub fn shows(self, s: Stuff) -> bool {
        static BODIES: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
        let made = || { let mut v = vec![false; Stuff::ALL.len()]; for k in MOBS.into_iter().filter(|k| parts(*k)) { for p in &plan(figure(k)).slots { v[p.stuff as usize] = true; } } v };
        self.of(s) && match self {
            Trait::Cracks => BODIES.get_or_init(made)[s as usize],
            // Only what lies on the floor is ever in a fire: in heaps, or left where something slaked.
            Trait::Bakes => bank::rests(s).is_some() || bank::MEETINGS.iter().any(|m| m.2 == gem_matter::Meet::Slake(s)),
            Trait::Blade | Trait::Ball if walls(s) => true,
            Trait::Blade | Trait::Ball => s.row().flow.is_none() && struck(s) || s.row().warmth.melts.is_some(),
            _ => true,
        }
    }
}
/// What somebody may have to do with a creature.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Done { Seen, /// In the armour it died in.
    Clad, Struck, /// Some of it came off.
    Cut, Killed }
impl Done { pub const ALL: [Done; 5] = [Done::Seen, Done::Clad, Done::Struck, Done::Cut, Done::Killed]; }
/// A kind of place, as somebody would say where they found a thing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place { Made(Made), Bent(Bent), Biome(Biome), /// Out in the country over the dungeon, where a room is a place with a name.
    Above(Spot) }
impl Place {
    pub fn all() -> impl Iterator<Item = Place> {
        use Biome::*;
        Made::ALL.into_iter().map(Place::Made).chain(Bent::ALL.into_iter().map(Place::Bent)).chain([Timber, Stone, Moss, Cistern, Ember, Bone].into_iter().map(Place::Biome)).chain(Spot::ALL.into_iter().map(Place::Above))
    }
    /// All that can be said of a room.
    pub fn of(f: &Floor, room: usize) -> Vec<Place> {
        if f.is_land() { return Spot::ALL.get(room).map(|s| Place::Above(*s)).into_iter().collect(); }
        f.made_of(room).map(Place::Made).into_iter().chain(f.room_bent(room).map(Place::Bent)).chain([Place::Biome(f.rooms[room].biome)]).collect()
    }
}

// Their names in the records: names stay when a list is put in another order.
fn low(s: String) -> String { s.to_lowercase() }
pub(crate) fn beast_word(k: MobKind) -> String { low(format!("{k:?}")) }
pub(crate) fn beast(w: &str) -> Option<MobKind> { MOBS.into_iter().find(|k| beast_word(*k) == w) }
pub(crate) fn trait_word(t: Trait) -> String { low(format!("{t:?}")) }
pub(crate) fn done_word(d: Done) -> String { low(format!("{d:?}")) }
pub(crate) fn place_word(p: Place) -> String { match p { Place::Made(m) => format!("made_{}", m.name()), Place::Bent(b) => format!("bent_{}", b.name()), Place::Biome(b) => low(format!("in_{b:?}")), Place::Above(s) => low(format!("above_{s:?}")) } }
pub(crate) fn food_word(f: Food) -> String { match f { Food::Lying(s) | Food::Growing(s) | Food::Pooled(s) => word(s), Food::Beast(k) => beast_word(k) } }

/// What has come about in front of the player this run, by number: a stuff and what it did (`Trait`), a creature and what
/// was done to it (`Done`), and rows of `APPETITES`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen { did: Vec<(u8, u8)>, deeds: Vec<(u8, u8)>, ate: Vec<u8> }
crate::pack::pack!(Seen { did, deeds, ate });
impl Seen {
    /// Every number stands for something there is: `Learnt::codex_watch` does not ask.
    pub(crate) fn sane(&self) -> bool {
        let both = |v: &[(u8, u8)], a: usize, b: usize| v.iter().all(|p| (p.0 as usize) < a && (p.1 as usize) < b);
        both(&self.did, Stuff::ALL.len(), Trait::ALL.len()) && both(&self.deeds, MOBS.len(), Done::ALL.len()) && self.ate.iter().all(|i| (*i as usize) < APPETITES.len())
    }
}

/// What a creature is made of, off its blueprint.
#[derive(Clone, Debug, Default)]
pub struct Makeup { /// Of itself, the most first, and what share of it each is.
    pub of: Vec<(Stuff, f32)>, pub wears: Vec<Stuff>, pub holds: Vec<Stuff>, /// The ether in it.
    pub worth: f32 }
/// `clad`: with what it has on when it died in its armour. It goes over all of a blueprint, so ask once.
pub fn makeup(k: MobKind, clad: bool) -> Makeup {
    let f = figure(k);
    let mut m = Makeup { worth: Body::of(f, true, 0).skin.iter().map(|s| s.worth).sum(), ..Default::default() };
    let mut n = [0u32; Stuff::ALL.len()];
    let add = |v: &mut Vec<Stuff>, s: Stuff| if !v.contains(&s) { v.push(s); };
    for s in &plan(f).slots { if s.worn { add(&mut m.wears, s.stuff); } else if s.zone == gem_matter::Zone::Held { add(&mut m.holds, s.stuff); } else { n[s.stuff as usize] += 1; } }
    if clad { for s in plan(dressed(k, true)).slots.iter().filter(|s| s.worn) { add(&mut m.wears, s.stuff); } }
    let all = n.iter().sum::<u32>().max(1) as f32;
    m.of = Stuff::ALL.into_iter().map(|s| (s, n[s as usize] as f32 / all)).filter(|s| s.1 > 0.).collect();
    m.of.sort_by(|a, b| b.1.against(&a.1));
    m
}

impl Learnt {
    /// Whether this much of a stuff's row has been seen. Two stuffs that met have shown what it takes for them to.
    pub fn knows(&self, s: Stuff, t: Trait) -> bool {
        let by_fire = |how: Meet| self.met.iter().any(|m| *m == (s, Stuff::Ember) && meet(m.0, m.1) == Some((how, true)));
        self.did.contains(&(s, t)) || match t { Trait::Fire => by_fire(Meet::Light), Trait::Melts => by_fire(Meet::Melt), _ => false }
    }
    /// All there is to know, for tools and tests. In armour that is no part of them go those whom it fits: who are built as it is.
    pub fn everything() -> Learnt {
        let mut l = Learnt { patterns: u16::MAX, stuffs: Stuff::ALL.to_vec(), met: bank::MEETINGS.iter().map(|m| (m.0, m.1)).collect(), ate: APPETITES.iter().map(|a| (a.who, a.food)).collect(), gods: crate::gods::God::ALL.to_vec(), ..Default::default() };
        for s in Stuff::ALL { l.did.extend(Trait::ALL.into_iter().filter(|t| t.of(s)).map(|t| (s, t))); l.found.extend(Place::all().map(|p| (s, p))); }
        for k in MOBS.into_iter().filter(|k| has_page(*k)) { l.beasts.extend(Done::ALL.into_iter().filter(|d| *d != Done::Clad || std::ptr::eq(anatomy(dressed(k, true)), anatomy(figure(k)))).map(|d| (k, d))); l.lost.extend(anatomy(figure(k)).organs.iter().map(|o| (k, o.can))); }
        l
    }
    pub fn did(&self, k: MobKind, d: Done) -> bool { self.beasts.contains(&(k, d)) }

    /// The codex's part of a look about.
    pub(crate) fn codex_watch(&mut self, w: &World) {
        for (s, t) in &w.codex.did { let d = (Stuff::ALL[*s as usize], Trait::ALL[*t as usize]); if !self.did.contains(&d) { self.did.push(d); } }
        for (k, d) in &w.codex.deeds { self.codex_done(MOBS[*k as usize], Done::ALL[*d as usize]); }
        for i in &w.codex.ate { let a = (APPETITES[*i as usize].who, APPETITES[*i as usize].food); if !self.ate.contains(&a) { self.ate.push(a); } }
        for m in w.mobs.iter().filter(|m| !m.gone && m.mode != Mode::Away && has_page(m.kind)) {
            let new = !self.did(m.kind, Done::Seen) || m.clad && !self.did(m.kind, Done::Clad);
            let hurt = m.mode != Mode::Dead && !m.whole();
            if !new && !hurt { continue; }
            let lost: Vec<Can> = if hurt { anatomy(m.figure()).organs.iter().map(|o| o.can).filter(|c| !self.lost.contains(&(m.kind, *c)) && m.can(*c) < LAME).collect() } else { vec![] };
            if !new && lost.is_empty() || !w.beside(m.x, m.y) { continue; }
            self.codex_done(m.kind, Done::Seen);
            if m.clad { self.codex_done(m.kind, Done::Clad); }
            self.lost.extend(lost.into_iter().map(|c| (m.kind, c)));
        }
        self.codex_stuffs(w);
    }
    fn codex_done(&mut self, k: MobKind, d: Done) { if has_page(k) && !self.did(k, d) { self.beasts.push((k, d)); } }

    /// What can be told by looking at how things are, and not only at what happens to them.
    fn codex_stuffs(&mut self, w: &World) {
        let turn = (w.time * 60.) as usize % LOOKS;
        let (p, room) = (&w.player, w.floor.room_of(w.player.x, w.player.y));
        let here = if room >= 0 { Place::of(&w.floor, room as usize) } else { vec![] };
        let mut did: Vec<(Stuff, Trait)> = vec![];
        let mut found: Vec<(Stuff, Place)> = vec![];
        {
            let unseen = |s: Stuff, t: Trait| t.of(s) && !self.knows(s, t);
            let mut lies = |s: Stuff, x: f32, y: f32| {
                let new = |p: &&Place| !self.found.contains(&(s, **p)) && !found.contains(&(s, **p));
                if here.iter().any(|p| new(&p)) && w.floor.room_of(x, y) == room && w.beside(x, y) { let new: Vec<Place> = here.iter().filter(new).copied().collect(); found.extend(new.into_iter().map(|p| (s, p))); }
            };
            let mut mark = |s: Stuff, t: Trait, x: f32, y: f32| if unseen(s, t) && !did.contains(&(s, t)) && w.beside(x, y) { did.push((s, t)); };
            let burns = |x: f32, y: f32| w.fires.iter().any(|f| f.heat > 0.35 && (f.x, f.y) == (x.floor() as i32, y.floor() as i32));
            for g in w.grains.iter().skip(turn).step_by(LOOKS).filter(|g| g.mind != Mind::Reel) {
                lies(g.stuff, g.x, g.y);
                let warms = g.stuff.row().tinder == 0.;
                if g.heat * 255. > if warms { SEARING } else { ALIGHT } as f32 || warms && g.h < 0.1 && unseen(g.stuff, Trait::Fire) && burns(g.x, g.y) { mark(g.stuff, Trait::Fire, g.x, g.y); }
                if g.mind == Mind::Lie && g.t > 1. && let Some((s, _)) = w.growth.at(g.x, g.y) && unseen(s, Trait::Stills) && w.growth_holds(g.x, g.y) { mark(s, Trait::Stills, g.x, g.y); }
            }
            for (wet, c) in w.pools.cells.iter().skip(turn).step_by(LOOKS).map(|c| (true, c)).chain(w.growth.cells.iter().skip(turn).step_by(LOOKS).map(|c| (false, c))) {
                let (x, y) = if wet { w.pools.spot(c.at) } else { w.growth.spot(c.at) };
                lies(c.stuff, x, y);
                if c.stuff.row().tinder > 0. && unseen(c.stuff, Trait::Fire) && burns(x, y) { mark(c.stuff, Trait::Fire, x, y); }
                if unseen(c.stuff, Trait::Sears) && burns(x, y) { mark(c.stuff, Trait::Sears, x, y); }
                if !wet && c.deep > 0.4 { mark(c.stuff, Trait::Shines, x, y); }
                if wet && bank::fumes(c.stuff).is_some_and(|v| v != c.stuff && w.air_of(v, x, y) > 0.05) { mark(c.stuff, Trait::Airs, x, y); }
                if wet { mark(c.stuff, Trait::Runs, x, y); mark(c.stuff, Trait::Heaps, x, y); }
            }
            for i in w.smoke.tiles().iter().skip(turn).step_by(LOOKS).map(|i| *i as usize) { for (k, s) in crate::smoke::HANGS.into_iter().enumerate() {
                if w.smoke.of_kind(k, i) > 0.05 { mark(s, Trait::Airs, (i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5); }
            } }
            for f in &w.fires { mark(Stuff::Ember, Trait::Sears, f.x as f32 + 0.5, f.y as f32 + 0.5); }
            if turn == 0 {
                // Whoever burns, and whatever is hot enough to.
                let bodies = w.mobs.iter().map(|m| (m.x, m.y, &m.body)).chain(w.props.iter().map(|p| { let t = &w.floor.things[p.thing]; (t.x, t.y, &p.body) })).chain(w.lost.iter().map(|l| (l.at.0, l.at.1, &l.body))).chain(w.roots.runs.iter().filter(|r| !r.gone).map(|r| { let p = r.mid(); (p.0, p.1, &r.body) }));
                for (x, y, b) in bodies.filter(|b| b.2.hot > 0 || b.2.warm > 0) {
                    let mut hot = [false; Stuff::ALL.len()];
                    for s in b.skin.iter().filter(|s| s.held && s.heat >= SEARING) { hot[s.stuff as usize] |= s.stuff.row().tinder == 0. || s.heat > ALIGHT; }
                    for s in Stuff::ALL { if hot[s as usize] { mark(s, Trait::Fire, x, y); } }
                    // It stands in what set light to it.
                    if b.hot > 0 && let Some((s, _)) = w.pools.at(x, y) { mark(s, Trait::Sears, x, y); }
                }
            }
            if (p.x - p.px).hypotenuse(p.y - p.py) > 0.005 {
                if let Some((s, _)) = w.pools.at(p.x, p.y) { mark(s, Trait::Slick, p.x, p.y); }
                if let Some((s, _)) = w.growth.at(p.x, p.y) { mark(s, Trait::Hushes, p.x, p.y); }
            }
        }
        self.did.extend(did);
        self.found.extend(found);
    }
}

// ------------------------------------------------------------ what the world marks as it does it
impl World {
    /// A stuff has done what its row says, here. Whoever makes it do so says so.
    pub(crate) fn codex_saw(&mut self, s: Stuff, t: Trait, x: f32, y: f32) {
        let k = (s as u8, t as u8);
        if t.of(s) && !self.codex.did.contains(&k) && self.beside(x, y) { self.codex.did.push(k); }
    }
    fn codex_done(&mut self, k: MobKind, d: Done) { let k = (crate::tries::listed(k) as u8, d as u8); if !self.codex.deeds.contains(&k) { self.codex.deeds.push(k); } }
    /// The player's own blow has landed on somebody. How far off does not matter: they aimed it.
    pub(crate) fn codex_struck(&mut self, m: &Mob) {
        self.codex_done(m.kind, Done::Struck);
        if !m.whole() { self.codex_done(m.kind, Done::Cut); }
        if m.mode == Mode::Dead { self.codex_done(m.kind, Done::Killed); }
    }
    /// Somebody has come to an end, whoever's doing it was.
    pub(crate) fn codex_died(&mut self, m: &Mob) { if self.beside(m.x, m.y) { self.codex_done(m.kind, Done::Killed); } }
    /// It has had some of what it wanted: a row of `APPETITES`.
    pub(crate) fn codex_fed(&mut self, m: &Mob, row: usize) { if !self.codex.ate.contains(&(row as u8)) && self.beside(m.x, m.y) { self.codex.ate.push(row as u8); } }
    /// A blow has gone through these.
    pub(crate) fn codex_cut(&mut self, cut: Cut, weight: i32, at: V, through: impl Iterator<Item = Stuff>) {
        let t = match cut { Cut::None => None, Cut::Blade { .. } => Some(Trait::Blade), Cut::Ball { .. } => Some(Trait::Ball) };
        let mut met = [false; Stuff::ALL.len()];
        for s in through { met[s as usize] = true; }
        for s in Stuff::ALL.into_iter().filter(|s| met[*s as usize]) {
            if let Some(t) = t { self.codex_saw(s, t, at.0, at.1); }
            if weight >= s.row().cracks { self.codex_saw(s, Trait::Cracks, at.0, at.1); }
        }
    }
    /// A blade has rung on somebody who does not come apart.
    pub(crate) fn codex_rang(&mut self, f: Figure) { let (x, y) = (self.player.x, self.player.y); if let Some(s) = plan(f).slots.iter().map(|s| s.stuff).max_by(|a, b| a.row().edge.against(&b.row().edge)) { self.codex_saw(s, Trait::Blade, x, y); } }
    /// A charge has run through these cells.
    pub(crate) fn codex_ran(&mut self, lit: &std::collections::BTreeSet<u32>) { for c in lit { let ((x, y), s) = (self.pools.spot(*c), self.codex_lies(*c)); self.codex_saw(s, Trait::Carries, x, y); } }
    /// What would carry a charge in a wet cell, on top or under it. Water that nobody poured is water.
    fn codex_lies(&self, c: u32) -> Stuff { self.pools.place(c).map_or(Stuff::Water, |i| { let c = &self.pools.cells[i]; c.under.map(|u| u.0).filter(|u| !bank::carries(c.stuff) && bank::carries(*u)).unwrap_or(c.stuff) }) }
}

// ------------------------------------------------------------ what it is good for
/// Something that would work on what is under the crosshair. It is so whether or not anybody knows: whoever shows it asks
/// `Learnt` first, or it would give the game away.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Would { /// The next shot is a charge, and comes down in this. Who it would find there, and whether that is you as well.
    Runs { through: Stuff, hits: usize, you: bool }, /// There is some of this about, and it eats that.
    Eats { by: Stuff, what: Stuff }, /// It would take fire from the blade.
    Takes(Stuff), /// What is in it.
    Holds(Stuff), /// It does this with what you are looking at.
    Does(MobKind, Can) }

impl World {
    /// All that would work here, the most pressing first.
    pub fn codex_here(&self) -> Vec<Would> {
        let p = &self.player;
        let mut out = vec![];
        if self.shows_ether() {
            let (x, y) = self.comes_down(p.x, p.y, p.face);
            if let Some((first, lit)) = self.charged(x, y) {
                let stands = |x: f32, y: f32| lit.contains(&self.pools.cell(x, y));
                let (hits, you) = (self.mobs.iter().filter(|m| m.h < 0.4 && !m.gone && m.fightable() && stands(m.x, m.y) && self.beside(m.x, m.y)).count(), stands(p.x, p.y));
                if hits > 0 || you { out.push(Would::Runs { through: self.codex_lies(first), hits, you }); }
            }
        }
        let l = self.look_from(self.sim.pitch);
        let hot = self.blade_sears();
        // A blow asks less of an eye than a look does: who stands in its way is meant, though the line may go by an elbow.
        let far = l.as_ref().map_or(f32::MAX, |l| l.far);
        let on = l.as_ref().and_then(|l| if let What::Mob(id) = l.what { self.mobs.iter().find(|m| m.id == id && self.beside(m.x, m.y)) } else { None }).or_else(|| self.codex_aimed(far));
        if let Some(m) = on.filter(|m| m.mode != Mode::Dead && parts(m.kind)) {
            let (slots, held) = (&plan(m.figure()).slots, |i: usize| m.body.skin.is_empty() || m.body.skin[i].held);
            // What it is made of now, which need not be what it was made of.
            let some = |is: &dyn Fn(&gem_matter::Slot, Stuff) -> bool| slots.iter().enumerate().map(|(i, s)| (i, s, m.body.skin.get(i).map_or(s.stuff, |k| k.stuff))).find(|(i, s, of)| is(s, *of) && held(*i)).map(|k| k.2);
            let eats = Stuff::ALL.into_iter().filter(|what| bank::MEETINGS.iter().any(|m| m.1 == *what && m.2 == Meet::Eat)).find_map(|what| { some(&|s, of| s.worn && of == what)?; Some(Would::Eats { by: self.codex_eats(what, m.x, m.y)?, what }) });
            out.extend(eats);
            if hot && (m.x - p.x).hypotenuse(m.y - p.y) < LIGHTS && crate::ether::burnable(m.kind) && !m.burning() && !self.doused_at(m.x, m.y) { out.extend(some(&|_, of| of.row().tinder > 0.).map(Would::Takes)); }
            if let Some(z) = l.as_ref().filter(|l| l.what == What::Mob(m.id)).and_then(|l| l.zone) { out.extend(anatomy(m.figure()).organs.iter().filter(|o| o.of.contains(&z)).map(|o| Would::Does(m.kind, o.can))); }
            return out;
        }
        let Some(l) = l else { return out };
        let lit = hot && l.far < LIGHTS;
        match l.what {
            What::Prop(i) => {
                let t = &self.floor.things[i];
                if lit && l.stuff.row().tinder > 0. && takes_fire(t) && !self.doused_at(t.x, t.y) { out.push(Would::Takes(l.stuff)); }
                // What keeps its secret keeps it until something runs out of it.
                if (plain(t) || self.prop(i).is_some_and(|p| p.hole != (0., 0.))) && l.deep > 0. && let Some(s) = crate::props::holds(t) { out.push(Would::Holds(s)); }
            }
            What::Pool if lit && !self.hot(l.at.0, l.at.1) && gem_matter::laws::lights(l.stuff) => out.push(Would::Takes(l.stuff)),
            _ => {}
        }
        out
    }
    /// Who a ball would hit now, if that is nearer than `most`.
    fn codex_aimed(&self, most: f32) -> Option<&Mob> {
        let (p, (s, c)) = (&self.player, self.player.face.sine_cosine());
        let most = most.smaller(crate::nav::ray(&self.floor, p.x, p.y, p.face, 12.));
        let along = |m: &Mob| { let (x, y) = (m.x - p.x, m.y - p.y); let d = x * c + y * s; (d > 0. && d < most && (x * s - y * c).abs() < m.girth().larger(WIDE)).then_some(d) };
        self.mobs.iter().filter(|m| m.fightable() && self.beside(m.x, m.y)).filter_map(|m| Some((along(m)?, m))).min_by(|a, b| a.0.against(&b.0)).map(|m| m.1)
    }
    /// What there is near a point that eats a stuff: on the floor, or in something that stands there.
    fn codex_eats(&self, what: Stuff, x: f32, y: f32) -> Option<Stuff> {
        let near = |a: f32, b: f32| (a - x).hypotenuse(b - y) < AT_HAND && crate::nav::clear(&self.floor, x, y, a, b, false);
        let eats = |s: Stuff| meet(s, what) == Some((Meet::Eat, true));
        let lies = self.pools.cells.iter().filter(|c| eats(c.stuff)).find(|c| { let (a, b) = self.pools.spot(c.at); near(a, b) }).map(|c| c.stuff);
        lies.or_else(|| self.floor.things.iter().filter(|t| !t.gone && plain(t) && near(t.x, t.y)).find_map(|t| crate::props::holds(t).filter(|s| eats(*s))))
    }
}
/// Whether what is in a thing can be told by the look of it: every one of its kind holds the same.
fn plain(t: &Thing) -> bool { let is = crate::props::holds(t); (1..=3).all(|n| crate::props::holds(&Thing { n, ..t.clone() }) == is) }

#[cfg(test)]
mod tests {
    use super::*;

    /// A save can say anything, and `Learnt::codex_watch` looks these numbers up without asking.
    #[test]
    fn a_save_cannot_name_what_there_is_not() {
        let back = |codex: Seen| { let mut w = World::new(3, crate::data::Delver::ALL[0]); w.codex = codex; World::save_unpack(&w.save_pack()).0 };
        let (stuffs, traits, beasts, deeds, rows) = (Stuff::ALL.len() as u8, Trait::ALL.len() as u8, MOBS.len() as u8, Done::ALL.len() as u8, APPETITES.len() as u8);
        let last = Seen { did: vec![(stuffs - 1, traits - 1)], deeds: vec![(beasts - 1, deeds - 1)], ate: vec![rows - 1] };
        let w = back(last.clone()).expect("the last of each is one");
        assert_eq!(w.codex, last);
        Learnt::default().codex_watch(&w);
        for did in [(stuffs, 0), (0, traits)] { assert!(back(Seen { did: vec![did], ..Default::default() }).is_none(), "{did:?}"); }
        for deed in [(beasts, 0), (0, deeds)] { assert!(back(Seen { deeds: vec![deed], ..Default::default() }).is_none(), "{deed:?}"); }
        assert!(back(Seen { ate: vec![rows], ..Default::default() }).is_none());
    }
}
