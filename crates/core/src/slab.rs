//! Three on the slab. At a rest three stuffs lie open on a bench of stone. One of them may be taken, and it goes where the
//! player looks; the others crumble. What can lie there is whatever the bank says could live in a body, and at least one of the
//! three is something that what the player already carries would meet.

use gem_matter::same::Same;
use crate::limbs::{Limb, Place, tint};
use crate::map::*;
use crate::nav;
use crate::props::Prop;
use crate::state::*;
use crate::tuning::limbs::*;
use crate::rng::Rng;
use gem_matter::bank::{runs, sears};
use gem_matter::{Meet, Stuff, meet, plan};

/// What lies there: of what, and how many grains.
pub type Heap = (Stuff, u16);
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slab { /// Its place in `floor.things`, once it is laid.
    pub thing: Option<usize>, pub heaps: [Option<Heap>; 3], said: bool,
    /// What was taken at the last rest, and where it went. The floor after it has a place that asks for it: see `asks`.
    pub took: Option<(Place, Stuff)> }
crate::pack::pack!(Slab { thing, heaps, said, took });

/// Where in a body a stuff could live, by what it is: what runs is blood, what grows is a skin, and what takes an edge is as good
/// as bone. Nowhere for what burns by itself, or would not last there: flesh sickens of poison and uses up balm.
pub fn lives(s: Stuff) -> &'static [Place] {
    let r = s.row();
    if s == Stuff::Flesh || s == Stuff::Blood || sears(s) || crate::poison::sickens(s) || crate::poison::mends(s) || r.warmth.melts.is_some() { &[] }
    else if runs(s) > 0. { &[Place::Blood] }
    else if r.grows.is_some() { &[Place::Skin] }
    else if s.hone().is_some() { &[Place::Hands, Place::Legs, Place::Skin] }
    else { &[] }
}

impl Slab {
    /// As it is on a floor where nobody has laid one yet: only what was taken at the last is known.
    pub(crate) fn cleared(&self) -> Slab { Slab { took: self.took, ..Default::default() } }
}

impl World {
    /// Lays three stuffs open on a bench there. For whoever furnishes a rest: a tile against a wall with a tile and a half free in front.
    /// The offer goes by the seed, the cycle and the floor below, and by what is carried, so it is the same after loading.
    pub fn slab_lays(&mut self, x: f32, y: f32) {
        let room = self.floor.room_at[self.floor.idx(x, y)].max(0) as usize;
        // It stands with its back to a wall, if there is one to be had, and then looks where there is most room.
        let stands = |a: f32| (!self.floor.tiles[self.floor.idx(x - a.cosine(), y - a.sine())].open(), nav::ray(&self.floor, x, y, a, 3.));
        let face = [0f32, 0.25, 0.5, 0.75].into_iter().map(|k| k * std::f32::consts::TAU).max_by(|a, b| { let (a, b) = (stands(*a), stands(*b)); a.0.cmp(&b.0).then(a.1.against(&b.1)) }).unwrap_or(0.);
        let t = self.floor.add_thing(ThingKind::Bench, x, y, room);
        t.face = face;
        let id = t.id;
        self.slab = Slab { thing: Some(id), heaps: self.slab_offers(), said: false, took: None };
        self.sim.dirty = true;
        self.slab_shows();
    }
    /// Whether anything still lies there to be taken.
    pub fn slab_open(&self) -> bool { self.slab.heaps.iter().any(|h| h.is_some()) }

    /// Everything the player has about them that a stuff could meet.
    fn slab_answers(&self) -> Vec<Stuff> {
        let p = &self.player;
        let w = p.weapon as usize;
        let mut all: Vec<Stuff> = p.limbs.all().map(|l| l.1.stuff).collect();
        all.extend(p.gear.bound.edges[w].map(|e| e.stuff));
        all.extend(p.gear.bound.coats[w].map(|c| c.stuff));
        all.extend(Stuff::ALL.into_iter().filter(|s| p.craft.store.of(*s) >= HANDFUL));
        all
    }
    fn slab_offers(&self) -> [Option<Heap>; 3] {
        let mut rng = Rng::named(self.seed, &format!("slab{}:{}", self.depth + 1, self.cycle));
        let limbs = &self.player.limbs;
        let mut all: Vec<Stuff> = Stuff::ALL.into_iter().filter(|s| lives(*s).iter().any(|p| limbs.of(*p).is_none_or(|l| l.stuff != *s))).collect();
        for i in (1..all.len()).rev() { all.swap(i, rng.int(0, i as i32) as usize); }
        let had = self.slab_answers();
        if let Some(k) = all.iter().position(|s| had.iter().any(|h| meet(*s, *h).is_some())) { let s = all.remove(k); all.insert(0, s); }
        all.truncate(3);
        // Not always the same place for the one that answers.
        if !all.is_empty() { let k = rng.int(0, all.len() as i32 - 1) as usize; all.rotate_left(k); }
        let mut out = [None; 3];
        for (o, s) in out.iter_mut().zip(all) { *o = Some((s, TAKES)); }
        out
    }
    /// Where the three lie: side by side along the bench.
    pub fn slab_spot(&self, k: usize) -> Option<(f32, f32)> {
        let t = self.floor.things.get(self.slab.thing?)?;
        let d = (k as f32 - 1.) * HEAPS_APART;
        Some((t.x - t.face.sine() * d, t.y + t.face.cosine() * d))
    }
    /// Which one is looked at, of those that are left.
    pub fn slab_looked(&self) -> Option<usize> {
        let p = &self.player;
        let off = |k: usize| self.slab_spot(k).map_or(9., |s| { let a = (s.1 - p.y).arctangent2(s.0 - p.x) - p.face; a.sine().arctangent2(a.cosine()).abs() });
        (0..3).filter(|k| self.slab.heaps[*k].is_some()).min_by(|a, b| off(*a).against(&off(*b)))
    }
    /// The place it would go to: down for the legs, ahead for the arm, up for the skin, if the stuff leaves a choice.
    fn slab_place(&self, s: Stuff) -> Option<Place> {
        let pitch = self.sim.pitch;
        let wants = if pitch < LOOKS_DOWN { Place::Legs } else if pitch > LOOKS_UP { Place::Skin } else { Place::Hands };
        let all = lives(s);
        all.iter().copied().find(|p| *p == wants).or(all.first().copied())
    }
    pub(crate) fn slab_says(&self) -> Option<(String, bool)> {
        let (s, _) = self.slab.heaps[self.slab_looked()?]?;
        let place = self.slab_place(s)?;
        let instead = self.player.limbs.of(place).map_or(String::new(), |l| format!(", for the {} there", l.stuff.row().name));
        Some((format!("Take the {} into your {}{instead}", s.row().name, place.name()), true))
    }
    pub(crate) fn slab_takes(&mut self) {
        let Some(k) = self.slab_looked() else { return };
        let Some((s, n)) = self.slab.heaps[k] else { return };
        let Some(place) = self.slab_place(s) else { return };
        let had = self.slab.heaps;
        self.slab.heaps = [None; 3];
        self.limb_set(place, Limb::new(s, n));
        self.slab.took = Some((place, s));
        for (i, h) in had.iter().enumerate() { if let (true, Some(h)) = (i != k, h) { self.slab_dust(i, h.0); } }
        self.slab_shows();
        self.say(format!("The {} goes into your {} as if it had been waiting. What else lay there is dust.{}", s.row().name, place.name(), if self.player.limbs.hides() > 0. { " With your lamp down and your feet still, you are a wall with something growing on it." } else { "" }));
    }
    /// A little dust, to see that it went. It was never the player's, and comes to nothing for them.
    fn slab_dust(&mut self, k: usize, s: Stuff) {
        let Some((x, y)) = self.slab_spot(k) else { return };
        self.sim.owing[s as usize] += CRUMBS as u32;
        let a = self.player.face;
        self.edge_dust(s, CRUMBS, x, y, a);
    }

    /// A handful out of the store, thrown on what one looks at: if the two have something to say to each other that is what lies there
    /// afterwards, and otherwise it is what was thrown. True if there was something to throw and somewhere to throw it.
    pub(crate) fn slab_thrown(&mut self) -> bool {
        let Some(t) = self.slab.thing.and_then(|i| self.floor.things.get(i)) else { return false };
        let p = &self.player;
        let a = (t.y - p.y).arctangent2(t.x - p.x) - p.face;
        if (t.x - p.x).hypotenuse(t.y - p.y) > crate::tuning::SHOVE_REACH + 0.4 || a.cosine() < 0.8 { return false; }
        let Some(k) = self.slab_looked() else { return false };
        let Some((lies, n)) = self.slab.heaps[k] else { return false };
        // What there is most of.
        let Some(s) = Stuff::ALL.into_iter().filter(|s| *s != lies && self.player.craft.store.of(*s) >= HANDFUL).max_by_key(|s| self.player.craft.store.of(*s)) else { return false };
        self.player.craft.store.spend(s, HANDFUL);
        let now = match meet(s, lies) {
            Some((Meet::Set(is), _)) => Some((is, n)),
            // One of them is eaten.
            Some((Meet::Eat, mine)) => Some(if mine { (s, HANDFUL) } else { (lies, n) }),
            Some((Meet::Feed, _)) => Some(if s.row().grows.is_some() { (s, n) } else { (lies, n) }),
            _ => Some((s, HANDFUL)),
        }.filter(|h| !lives(h.0).is_empty());
        self.slab.heaps[k] = now;
        self.slab_dust(k, lies);
        let (x, y) = self.slab_spot(k).unwrap_or((self.player.x, self.player.y));
        self.came(s, lies, x, y);
        self.slab_shows();
        let what = now.map_or("nothing at all".into(), |h| format!("{}{}", if h.1 < TAKES { "a little " } else { "" }, h.0.row().name));
        self.say(format!("You throw a handful of {} on it. What lies there now is {what}.", s.row().name));
        true
    }

    /// Makes the bench look like what lies on it.
    fn slab_shows(&mut self) {
        let Some(i) = self.slab.thing else { return };
        let mut p: Prop = self.unprop(i);
        let f = gem_matter::Figure::Bench;
        let bp = plan(f);
        let mut b = crate::ether::Body::of(f, false, p.body.rev);
        for (j, s) in bp.slots.iter().enumerate() {
            let mut skin = crate::ether::Skin { rgb: s.rgb, stuff: s.stuff, held: true, heat: 0, glow: s.glow, frail: 0, worth: 0. };
            // The heaps are built of ash, each with a zone of its own.
            if let Some(k) = heap(s) {
                let Some((of, n)) = self.slab.heaps[k] else { continue };
                let l = Limb::new(of, n);
                if crate::limbs::whim(j, 3) > l.share() { continue; }
                (skin.rgb, skin.glow) = tint(&l, s.rgb, j);
                skin.stuff = of;
            }
            b.put(bp, j, skin);
        }
        p.body = b;
        self.props.push(p);
    }
    /// Said once, to whoever comes near.
    pub(crate) fn slab_step(&mut self) {
        if self.slab.said || !self.slab_open() { return; }
        let Some(t) = self.slab.thing.and_then(|i| self.floor.things.get(i)) else { return };
        if (t.x - self.player.x).hypotenuse(t.y - self.player.y) > 2. { return; }
        self.slab.said = true;
        self.say("Three stuffs lie open on the stone, and one is for whoever comes. It goes where you look: down for the legs, ahead for the arm, up for the skin. Somebody has thrown a handful of dust across it.");
    }
    /// For the lab: a bench in the middle of the room, with these on it, or whatever the seed says.
    pub fn lab_slab(&mut self, x: f32, y: f32, what: &[Stuff]) {
        self.slab_lays(x, y);
        if what.is_empty() { return; }
        self.slab.heaps = [0, 1, 2].map(|k| what.get(k).map(|s| (*s, TAKES)));
        self.slab_shows();
    }
}
/// Which of the three heaps a grain of the bench is in.
fn heap(s: &gem_matter::Slot) -> Option<usize> { if s.stuff != Stuff::Ash { return None; } Some(match s.zone { gem_matter::Zone::ArmL => 0, gem_matter::Zone::ArmR => 2, _ => 1 }) }
