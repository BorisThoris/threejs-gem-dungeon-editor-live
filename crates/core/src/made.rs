//! Rooms made of something: ordinary rooms whose stuff is both what is wrong with them and the way to deal with it. Where
//! they are and what stands in them is drawn with the floor (`delve::dress::stock`); this lays out what runs in them and
//! keeps it running for as long as what it runs out of stands.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Cut;
use crate::map::*;
use crate::state::*;
use crate::tuning::made::*;
use gem_matter::Stuff;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Made { /// Sleepers lying in black water, and a dry way round them.
    Cistern, /// Casks, one of them weeping, and an open fire.
    Oilstore, /// A forge that runs slag, a tub to quench in, and somebody in what was made there.
    Smithy, /// Sacs of what eats iron, and somebody in iron among them.
    Nest, /// A cauldron of tallow on the coals, and blood on the floor.
    Kitchen, /// Creeper over everything, sleepers under it, and one open fire.
    Overgrown, /// Somebody died here, and all that lives on that has come.
    Rot,
    /// Where somebody made poison, and what is good against it.
    Still,
    /// A low place where bad air has gathered, and a flame not far off.
    Sump,
    /// Where the rare things are kept: a stone that draws, a jar that must not be opened.
    Reliquary, /// A gate with water behind it, over a hollow where they sleep, and a cask of oil to go on top.
    Sluice, /// The same with slag behind it, and a tub to make a way over that.
    Slagvault,
    /// Sheets, beginning with the lab's draft: see `crate::plans`.
    Draft,
    Washhouse,
    Limepit,
    /// A seam of slag relieved by vents through the floor.
    Caldera,
    /// A frozen tarn beside sleepers sealed in ice.
    Icehouse,
    /// A living door held by a beating heart.
    Gullet,
    /// A standing stone under which weight goes sideways.
    Adrift,
    /// A broken iron strip under crystal ice leads to an extra gem.
    Cellar,
    /// A hand generator and a finite water valve at the missing joint.
    Machine,
}
crate::pack::pack_enum!(Made { Cistern, Oilstore, Smithy, Nest, Kitchen, Overgrown, Rot, Still, Sump, Reliquary, Sluice, Slagvault, Draft, Washhouse, Limepit, Caldera, Icehouse, Gullet, Adrift, Cellar, Machine });
impl Made {
    pub const ALL: [Made; 19] = [Made::Cistern, Made::Oilstore, Made::Smithy, Made::Nest, Made::Kitchen, Made::Overgrown, Made::Rot,
        Made::Sluice, Made::Slagvault,
        Made::Still,
        Made::Sump, Made::Caldera, Made::Icehouse,
        // `Reliquary` is not built yet: whoever builds it puts it here, and in `Place::ALL`.
        Made::Washhouse,
        Made::Limepit, Made::Gullet, Made::Adrift, Made::Cellar, Made::Machine,
    ];
    pub fn name(self) -> &'static str { match self { Made::Cistern => "cistern", Made::Oilstore => "oilstore", Made::Smithy => "smithy", Made::Nest => "nest", Made::Kitchen => "kitchen", Made::Overgrown => "overgrown", Made::Rot => "rot",
        Made::Sluice => "sluice", Made::Slagvault => "slagvault",
        Made::Still => "still",
        Made::Sump => "sump", Made::Caldera => "caldera", Made::Icehouse => "icehouse", Made::Gullet => "gullet", Made::Adrift => "adrift", Made::Cellar => "cellar", Made::Machine => "machine",
        Made::Reliquary => "reliquary",
        m => crate::plans::name(m).expect("whatever is not named here is a sheet"),
    } }
    pub fn named(s: &str) -> Option<Made> { Made::ALL.into_iter().find(|m| m.name() == s) }
    /// Said once, on the way in: what it is, and a little of what that means.
    pub fn line(self) -> &'static str {
        match self {
            Made::Cistern => "Black water, and somebody lying in it. An ether shot into it reaches all who stand there.",
            Made::Oilstore => "Lamp oil, by the smell. One of the casks is weeping.",
            Made::Smithy => "The forge is lit, and what runs out of it is not cooling.",
            Made::Nest => "Green light. Whatever is in those sacs has been at the ironwork.",
            Made::Kitchen => "Something is rendering in the pot. It is not food, and it would burn.",
            Made::Overgrown => "Creeper, wall to wall. It swallows your steps, and it is dry as tinder.",
            Made::Rot => "Something died in here, and everything that eats has come. Mind the red caps.",
            Made::Still => "Jars on every side, violet and rose. One kind was made to put the other right.",
            Made::Adrift => "The dust in here is falling sideways.",
            Made::Machine => "An old engine. Open the valve to bridge the iron, then pull the lever.",
            Made::Cellar => "Ice cuts the iron in two. Thaw it, then tread on the crystal plate.",
            Made::Gullet => "The walls are wet, and warm, and they moved when you did.",
            Made::Icehouse => "Your breath smokes. They are standing in the ice, and the floor you are on is water.",
            Made::Caldera => "The rock over there is swelling, and the floor breathes for it.",
            Made::Sump => "The air lies thick down here, and it smells of eggs. Keep fire out of it.",
            Made::Reliquary => "Dust and nails are creeping over the floor to that stone. And something here is stoppered very tight.",
            Made::Sluice => "A gate in the wall, and it weeps. Whatever is behind it would find them where they lie.",
            Made::Slagvault => "An iron tap, too hot to touch, and a crust under it where it has run before.",
            m => crate::plans::of(m).map_or("", |p| p.line),
        }
    }
    /// Where it is most at home. Elsewhere it turns up less often.
    pub fn suits(self, b: Biome) -> bool {
        use Biome::*;
        match self { Made::Cistern => matches!(b, Cistern | Moss), Made::Oilstore => matches!(b, Timber | Stone), Made::Smithy => matches!(b, Ember | Stone), Made::Nest => matches!(b, Moss | Bone), Made::Kitchen => matches!(b, Bone | Timber | Ember), Made::Overgrown => matches!(b, Moss | Timber), Made::Rot => matches!(b, Moss | Cistern | Bone),
            Made::Sluice => matches!(b, Cistern | Moss | Stone), Made::Slagvault => matches!(b, Ember | Bone),
            Made::Still => matches!(b, Timber | Bone),
            Made::Caldera => matches!(b, Ember | Stone),
            Made::Adrift => matches!(b, Stone | Bone | Timber),
            Made::Cellar | Made::Machine => b == Stone,
            Made::Gullet => matches!(b, Bone | Moss),
            Made::Sump | Made::Icehouse => matches!(b, Cistern | Stone),
            Made::Reliquary => matches!(b, Stone | Ember),
            m => crate::plans::of(m).is_some_and(|p| p.suits.contains(&b)),
        }
    }
    /// Some need more of a room than others, and are asked for sooner.
    pub(crate) fn rare(self) -> f32 { match self { Made::Smithy => 0.6, Made::Cistern | Made::Machine => 0.3, m => crate::plans::of(m).map_or(0., |p| p.rare) } }
    /// Whether the floor goes down round the first thing that lies in it, wherever that is, and is level everywhere else.
    pub fn hollows(self) -> bool { matches!(self, Made::Sump) }
    /// How many steps down that is, so far from there.
    pub fn hollow(self, dx: i32, dy: i32) -> i32 { if self.hollows() { (4 - dx.abs().larger(dy.abs())).clamp(0, 2) } else { 0 } }
    /// Its floor goes down in the middle, for what is let into it.
    pub fn sinks(self) -> bool { matches!(self, Made::Sluice | Made::Slagvault) }
}

/// Something that lies on the floor from the start.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lie { pub stuff: Stuff, pub x: f32, pub y: f32, /// In full cells.
    pub much: f32, /// The thing it runs out of, which keeps it so.
    pub from: Option<usize> }
crate::pack::pack!(Lie { stuff, x, y, much, from });
#[derive(Clone, Debug)]
pub struct Making { pub what: Made, pub room: usize, pub lies: Vec<Lie>, /// Which of the floor's spawns wears its armour.
    pub smith: Option<usize> }
crate::pack::pack!(Making { what, room, lies, smith });

impl Floor {
    pub fn made_of(&self, room: usize) -> Option<Made> { self.made.iter().find(|m| m.room == room).map(|m| m.what) }

    /// Stockpiles go by the work that uses them. Reserve the middle of the yard for traffic,
    /// and keep the piles away from furniture, walls and each other.
    pub fn yard_heaps(&self) -> Vec<Lie> {
        use crate::land::{H, Spot, W, YARD, dice};
        if !self.is_land() || (self.w, self.h) != (W, H) { return vec![]; }
        let Some(anvil) = self.things.iter().find(|t| t.kind == ThingKind::Anvil && self.room_of(t.x, t.y) == Spot::Yard as i32) else {
            return vec![];
        };
        let (left, top, wide, high) = YARD;
        let sources = [
            (Stuff::Sand, (anvil.x, anvil.y), 14.),
            (Stuff::Gravel, (left as f32, top as f32 + high as f32 * 0.4), 11.),
            (Stuff::Earth, (left as f32 + wide as f32 * 0.25, (top + high) as f32), 16.),
        ];
        let center = left as f32 + wide as f32 * 0.5;
        let mut heaps: Vec<Lie> = Vec::with_capacity(sources.len());
        for (n, (stuff, (ax, ay), typical)) in sources.into_iter().enumerate() {
            let mut best = None::<(f32, f32, f32)>;
            for y in top + 1..top + high {
                for x in left + 1..left + wide {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let distance = (px - ax).hypotenuse(py - ay);
                    if distance > 4. || (px - center).abs() < 2. || self.room_of(px, py) != Spot::Yard as i32 || !self.under_sky(px, py) { continue; }
                    if self.things.iter().any(|t| !t.gone && (px - t.x).hypotenuse(py - t.y) < 1.15)
                        || heaps.iter().any(|pile| (px - pile.x).hypotenuse(py - pile.y) < 2.5) { continue; }
                    let score = distance + 2.4 * dice(self.seed ^ (n as u32 + 101), x, y);
                    if best.is_none_or(|(last, _, _)| score < last) { best = Some((score, px, py)); }
                }
            }
            if let Some((_, x, y)) = best {
                let much = typical * (0.85 + 0.30 * dice(self.seed, -104, n as i32));
                heaps.push(Lie { stuff, x, y, much, from: None });
            }
        }
        heaps
    }
}

impl World {
    /// Before anybody has set foot on the floor.
    pub(crate) fn lay_out(&mut self, crumbs: crate::crumbs::Crumbs) {
        self.crumbs_lie(crumbs);
        if self.floor.is_land() { for pile in self.floor.yard_heaps() { self.pour(pile.stuff, pile.x, pile.y, pile.much); }
            if let Some(s) = crate::hill::Hill::of(self.seed).shows() { let (x, y) = crate::tuning::hill::HEAP; self.pour(s, x, y, crate::tuning::hill::HEAPED); }
            self.mounds_lie(); }
        else { self.earth_came(); }
        for m in self.floor.made.clone() {
            for l in &m.lies { if crate::smoke::only_air(l.stuff) { self.gas_pour(l.stuff, l.x, l.y, l.much, crate::tuning::gas::SUMP_EACH); } else { self.pour(l.stuff, l.x, l.y, l.much); } }
            if let Some(m) = m.smith.and_then(|i| self.mobs.get_mut(i)) { m.clad = true; }
        }
        // What one tile adds may lie on the next.
        for _ in 0..8 { self.crumbs_covered(true); }
    }
    /// Nothing dries where nobody has been: it is as it was left until somebody sees it, or until its roof comes in.
    pub(crate) fn kept(&self, x: f32, y: f32) -> bool {
        let r = self.floor.room_of(x, y);
        (r >= 0 && !self.floor.rooms[r as usize].visited && self.floor.made_of(r as usize).is_some() || self.untold(x, y)) && !self.building.fallen.iter().any(|i| self.floor.room_at[*i] as i32 == r)
    }

    pub(crate) fn made_step(&mut self) {
        if self.floor.made.is_empty() { return; }
        let turn = self.sim.beat.is_multiple_of(TOPS_EVERY);
        for k in 0..self.floor.made.len() { for j in 0..self.floor.made[k].lies.len() {
            let l = self.floor.made[k].lies[j];
            let Some(i) = l.from else { continue };
            let t = &self.floor.things[i];
            let (kind, tx, ty) = (t.kind, t.x, t.y);
            if t.gone {
                self.floor.made[k].lies[j].from = None;
                if kind == ThingKind::Sac { self.sac_bursts(tx, ty); }
                continue;
            }
            if !turn || !self.floor.rooms[self.floor.made[k].room].visited { continue; }
            if kind == ThingKind::Forge {
                if !t.on { continue; }
                // Enough water against it, and it is only a heap of iron. The clinker there is what water has already spent itself on.
                if self.lies_about(tx, ty, |s| s == Stuff::Clinker || crate::wet::douses(s)) > DROWNS { self.floor.things[i].on = false; self.steam(tx, ty); if self.news(tx, ty) { self.say("The forge goes out, and takes its time about it."); } continue; }
            }
            let short = l.much - self.lies_about(l.x, l.y, |s| s == l.stuff);
            if short > 0.5 { self.pour(l.stuff, l.x, l.y, short.smaller(TOPS_UP)); }
        } }
    }
    /// How much of something lies on a tile and on those round it.
    fn lies_about(&self, x: f32, y: f32, is: impl Fn(Stuff) -> bool + Copy) -> f32 { (0..9).map(|k| self.pools.on(x as i32 + k % 3 - 1, y as i32 + k / 3 - 1, is)).sum() }

    /// A sac does not break, it goes off, over whoever is near enough to have done it.
    pub(crate) fn sac_bursts(&mut self, x: f32, y: f32) {
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.fightable() && m.h < 1. && (m.x - x).hypotenuse(m.y - y) < BURSTS) {
            if !crate::nav::clear(&self.floor, x, y, m.x, m.y, true) { continue; }
            self.wound(m, 1, (m.y - y).arctangent2(m.x - x), 0.3, Cut::None);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        self.each(|w| { if (w.player.x - x).hypotenuse(w.player.y - y) < BURSTS && crate::nav::clear(&w.floor, x, y, w.player.x, w.player.y, true) { w.struck_and("a sac that burst too near", x, y, crate::wounds::Strike::SPLASH, crate::wounds::Ail::Burn, crate::tuning::wounds::BILE_BURNS); } });
    }
}
