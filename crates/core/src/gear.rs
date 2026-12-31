//! What the player carries, as matter. A blade loses its edge on whatever is as hard as itself; plates taken off the dead
//! stand between a blow and a heart until they are chipped away; and the lantern is glass. All of it can be put right with
//! what the dungeon has: coals and a little ether, or the man with the counter.

use gem_matter::same::Same;
use gem_matter::same::Alike;
#[path = "ironwork.rs"] pub(crate) mod ironwork;
use ironwork::Fitting;
use crate::data::Weapon;
use crate::arms_slots::WeaponSlots;
use crate::arsenal::outfit::{QUIET_NAME, QUIET_WATCH, ROOT, ROOT_NAME, ROOT_STUFF, SUITS, uniform};
use crate::coat_finish::{self, Work};
use crate::ether::{Blow, Body, Grain, Skin};
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::gear::*;
use gem_matter::{Act, Figure, GRAIN, Part, Plan, Slot, Stuff, V, Zone, plan, pose, span, yaw};
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub struct Gear {
    /// How much of each weapon's edge is gone, in the order of `Weapon`: 0 as it was forged, 1 as blunt as it gets.
    pub dull: WeaponSlots<f32>,
    /// What was taken off somebody dead: his blueprint, and a body that holds only what he wore.
    pub plates: Option<(Figure, Body)>,
    /// The lantern's glass is cracked, and what is in it comes out. How much of that is on its way to the floor.
    pub cracked: bool, drip: f32,
    /// What is in it, or was last.
    pub fuel: Stuff,
    /// What has become of each weapon besides its edge: see `snaps`.
    pub blades: WeaponSlots<crate::snaps::Blade>,
    pub(crate) fittings: WeaponSlots<Fitting>,
    /// What is on the left arm, and how far it has been brought up since the lantern went down. See `shields`.
    pub shield: Option<Body>, pub raise: f32,
    pub shield_right: Option<Body>, pub raise_right: f32,
    pub(crate) torches: [Option<crate::torches::Torch>; 2],
    /// World time until which both hands are at a gun, loading it.
    pub loads_until: f32,
    /// What was taken up off the floor: `Weapon::Found`. See `takes`.
    pub piece: Option<crate::takes::Piece>,
    /// What is bound to each weapon's edge, over the iron, and what it is wet with.
    pub bound: crate::craft::Bound,
    /// The fire on the blade in hand.
    pub blaze: crate::blaze::Blaze,
    /// How hot the iron of each is, and what the last bath made of it.
    pub irons: crate::temper::Irons,
}
crate::pack::pack!(Gear { dull, plates, cracked, drip, fuel, blades, fittings, shield, raise, shield_right, raise_right, torches, loads_until, bound, blaze, piece, irons });
/// As it was made: whole, and with oil in the lantern.
impl Default for Gear {
    fn default() -> Gear { Gear { dull: Default::default(), plates: None, cracked: false, drip: 0., fuel: Stuff::Oil, blades: Default::default(), fittings: Default::default(), shield: None, raise: 0., shield_right: None, raise_right: 0., torches: Default::default(), loads_until: 0., piece: None, bound: Default::default(), blaze: Default::default(), irons: Default::default() } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmourWeight { Light, Medium, Heavy }

impl ArmourWeight {
    pub fn name(self) -> &'static str { match self { Self::Light => "Light", Self::Medium => "Medium", Self::Heavy => "Heavy" } }
    pub fn gait(self, running: bool) -> f32 {
        let (walk, run) = LOAD_GAIT[self as usize];
        if running { run } else { walk }
    }
}

impl Gear {
    /// The material still hanging from the delver, in units of a full coat of iron.
    pub fn armour_weight(&self) -> ArmourWeight {
        let burden = self.plate_mass() / IRON_SUIT_KG;
        if burden >= HEAVY_LOAD { ArmourWeight::Heavy }
        else if burden >= MEDIUM_LOAD { ArmourWeight::Medium }
        else { ArmourWeight::Light }
    }
    pub fn plate_mass(&self) -> f32 { self.cover(|s| s.stuff.heft() / Stuff::Iron.heft()) * IRON_SUIT_KG }

    /// What a delver comes down with.
    pub(crate) fn brought(k: &crate::data::Kit) -> Gear { Gear { cracked: k.cracked, bound: crate::craft::Bound::brought(k), ..Default::default() } }
    /// For the lab and for pictures: every edge as far gone as `dull`, a whole suit or none.
    pub(crate) fn worn_to(dull: f32, plates: bool, cracked: bool) -> Gear {
        let whole = format!("{:?}:{}", Figure::Ironhand, u32::MAX);
        Gear { dull: [dull; Weapon::ALL.len()].into(), ..Gear::from_text(None, plates.then_some(&*whole), cracked.then_some("1")) }
    }
    /// How much of a suit is on the player, 0 to 1.
    pub fn armour(&self) -> f32 { self.plates.as_ref().map_or(0., |(_, b)| b.armour()) }
    /// How well a weapon still bites armour, `KEEN_LEAST` to 1.
    pub fn keen(&self, w: Weapon) -> f32 { 1. - (1. - KEEN_LEAST) * self.dull[w as usize] }
    /// How many notches there are in an edge.
    pub fn nicks(&self, w: Weapon) -> u32 { (self.dull[w as usize] * NICKS as f32).ceil() as u32 }
    /// How far gone an edge is, in steps too small to see: for whoever would rather not draw it again.
    pub fn nicked(&self, w: Weapon) -> u32 { (self.dull[w as usize] * 64.).ceil() as u32 | self.bound.look(w) << 7 | (self.temper(w).word() as u32) << 25 }
    /// How much further the player's steps are heard.
    pub fn loud(&self) -> f32 { 1. + PLATES_LOUD * self.cover(|s| s.stuff.heft() / Stuff::Iron.heft()) * self.reed_hush() }
    /// How much mail is heard with each step, in hundredths of an iron suit.
    pub(crate) fn clink(&self, coat: u8) -> u64 {
        let mail = if coat == QUIET_WATCH { self.plate_mass() / IRON_SUIT_KG } else { self.armour() };
        (mail * 100. * self.reed_hush()) as u64
    }
    fn reed_hush(&self) -> f32 { 1. - REED_HUSH * self.worked(Work::Reed) }
    pub(crate) fn worked(&self, work: Work) -> f32 {
        self.plates.as_ref().map_or(0., |(_, b)| coat_finish::coverage(b, work))
    }
    pub fn armour_name(&self) -> Option<&'static str> {
        let (f, body) = self.plates.as_ref()?;
        coat_name(*f, body)
    }
    /// Only the grains still covering the wearer count. Missing plates contribute nothing.
    fn cover(&self, by: impl Fn(&Skin) -> f32) -> f32 {
        let Some((f, b)) = &self.plates else { return 0. };
        b.skin.iter().zip(&plan(*f).slots).filter(|(k, s)| k.held && s.plate()).map(|(k, _)| by(k)).sum::<f32>() / b.plates.max(1) as f32
    }
    /// A blow compresses a coat. Cloth also cushions it, even where it bears little weight.
    fn stops(&self) -> f32 {
        let face = self.plates.as_ref().map_or(0., |(_, b)| coat_finish::face(b));
        self.cover(|s| {
            let pressing = s.stuff.holds(s.heat, s.frail).0 / Stuff::Iron.bears().pressed;
            pressing.sqrt().sqrt() + 0.25 * gem_matter::bank::soaks(s.stuff)
        }) + face
    }
    /// Ether's worth of what is worn, and of what was taken up.
    pub fn worth(&self) -> f32 { self.plates.iter().map(|(_, b)| b).chain(self.piece.iter().map(|p| &p.body)).chain(self.torches.iter().flatten().map(|t| &t.piece.body)).flat_map(|b| &b.skin).filter(|s| s.held).map(|s| s.worth).sum() }
    pub(crate) fn audit(&self) -> Result<(), String> {
        if !self.fittings_sane() { return Err("a fitting without a blade to hold it".into()); }
        if let Some(d) = self.dull.iter().find(|d| !(0. ..=1.).contains(*d)) { return Err(format!("an edge {d} gone")); }
        let Some((f, b)) = &self.plates else { return Ok(()) };
        let held = b.skin.iter().zip(&plan(*f).slots).filter(|(s, _)| s.held);
        let (all, worn) = held.fold((0, 0), |n, (_, k)| (n.0 + 1, n.1 + k.worn as u32));
        if (all, worn) != (b.worn, b.worn) || worn == 0 { return Err(format!("wears {worn} plates' grains of {all}, says {}", b.worn)); }
        let plated = b.skin.iter().zip(&plan(*f).slots).filter(|(s, k)| s.held && k.plate()).count() as u32;
        if plated != b.plated { return Err(format!("{plated} grains of armour on, says {}", b.plated)); }
        if !b.finish.fits(*f, b) { return Err("a coat names work it cannot hold".into()); }
        Ok(())
    }

    /// A line for the checkpoint, and back. A plain suit records the number of grains. A fitted or worked coat may record the places.
    /// The padding is not in the old number: a suit from before there was any is as whole as it was.
    pub(crate) fn to_text(&self) -> String {
        let plates = self.plates.as_ref().map_or("none".into(), |(f, b)| crate::coat_finish::checkpoint(*f, b));
        let n = if self.dull[Weapon::Crossbow as usize] == 0. { crate::arms_slots::LEGACY } else { Weapon::ALL.len() };
        let dull = self.dull[..n].iter().map(f32::to_string).collect::<Vec<_>>().join(",");
        format!("dull={dull} plates={plates} cracked={}", self.cracked as u8)
    }
    /// Whatever is missing or makes no sense is as it was made.
    pub(crate) fn from_text(dull: Option<&str>, plates: Option<&str>, cracked: Option<&str>) -> Gear {
        let mut g = Gear { cracked: cracked == Some("1"), ..Default::default() };
        for (d, s) in g.dull.iter_mut().zip(dull.unwrap_or("").split(',')) { *d = s.parse().ok().filter(|n: &f32| n.is_finite()).unwrap_or(0.).clamp(0., 1.); }
        g.plates = plates.and_then(|s| s.split_once(':')).and_then(|(name, plated)| {
            let (count, work) = plated.split_once('~').map_or((plated, None), |(n, work)| (n, Some(work)));
            let (f, n) = (Figure::ALL.iter().copied().find(|f| format!("{f:?}") == name)?, count.parse::<u32>().ok()?);
            if let Some(work) = work { return Some((f, crate::coat_finish::from_checkpoint(f, n, work)?)); }
            let b = suit_with(f, n);
            (b.plated > 0).then_some((f, b))
        });
        g
    }
}
/// All that somebody has on, and nothing of themselves.
pub(crate) fn suit(f: Figure) -> Body { let mut b = Body::of(f, true, 0); only(&mut b, plan(f), |s| s.worn); b }

/// A plain coat with a specified amount of coverage, using the same grain order as the short save.
pub(crate) fn suit_with(f: Figure, n: u32) -> Body {
    let mut b = suit(f);
    let (p, gone) = (plan(f), b.plated.saturating_sub(n));
    for i in chips(f, &b, gone) { b.drop(&p.slots[i], i); }
    b
}

impl Player {
    /// Everything still in the hands, on straps or packed weighs something. A heavy frame counts even while it rests in a loop.
    pub fn carried_kg(&self, grounded: Option<Weapon>) -> f32 {
        use crate::data::Family::*;
        let things = self.items.iter().map(|i| match i.info().family { Scroll => 0.09, Potion => 0.42, Device => 0.65, Bomb => 0.95, Throw => 0.17 }).sum::<f32>();
        let arms = self.weapons.iter().copied().filter(|w| Some(*w) != grounded).map(|w| {
            if w == Weapon::Found { self.gear.piece.as_ref().map_or(0., |p| (p.body.left as f32 * 0.0007).clamp(0.65, 8.)) }
            else { w.carry_kg() * self.loot.get(w).map_or(1., |m| m.stats(w).mass) }
        }).sum::<f32>();
        let finds = self.loot.finds().map(|(w,m)| w.carry_kg() * m.stats(w).mass).sum::<f32>();
        let hands = crate::wield::Hand::ALL;
        let shields = hands.into_iter().filter(|&h| self.gear.shield_in(h).is_some()).count() as f32 * 3.2;
        let torches = hands.into_iter().filter(|&h| self.gear.torch_in(h).is_some()).count() as f32 * 0.6;
        self.gear.plate_mass() + arms + things + finds + shields + torches
    }

    pub fn carry_class(&self, grounded: Option<Weapon>) -> ArmourWeight {
        let kg = self.carried_kg(grounded);
        if kg >= HEAVY_KG { ArmourWeight::Heavy }
        else if kg >= MEDIUM_KG { ArmourWeight::Medium }
        else { ArmourWeight::Light }
    }
}

impl Weapon {
    pub fn carry_kg(self) -> f32 {
        use Weapon::*;
        match self {
            Knife | Pistol => 0.9,
            Sword | Bow => 1.5,
            Axe | Spear | Staff | Flail | Found | Crossbow => 2.4,
            Pick | Bill | Blunderbuss | Bailiff => 3.2,
            Greatsword | Caster => 4.1,
            Maul | Surveyor => 5.3,
            Ram => 6.4,
        }
    }
}
fn only(b: &mut Body, p: &Plan, keep: impl Fn(&gem_matter::Slot) -> bool) { for (i, s) in p.slots.iter().enumerate() { if !keep(s) { b.drop(s, i); } } }
fn mix(a: u32, b: u32) -> u32 { let h = (a ^ b.wrapping_mul(0x9e37_79b1)).wrapping_mul(0x85eb_ca6b); h ^ h >> 13 }
fn unit(h: u32) -> f32 { (h >> 8) as f32 / (1 << 24) as f32 }
/// The worn places of a figure, those that hold out longest first: plates go in flakes a few grains across. Always the same ones, so they
/// are put in order once.
pub(crate) fn flakes(f: Figure) -> &'static [usize] {
    static ALL: [OnceLock<Vec<usize>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| in_flakes(plan(f)))
}
fn in_flakes(p: &Plan) -> Vec<usize> {
    let k = 1. / (p.grain * 4.);
    let of = |i: usize| { let s = &p.slots[i]; let c = |v: f32| (v * k).floor() as i32 as u32; unit(mix(mix(mix(s.part as u32, c(s.at.0)), c(s.at.1)), c(s.at.2))) + 0.15 * unit(mix(i as u32, 7)) };
    let mut all: Vec<(f32, usize)> = (0..p.slots.len()).filter(|i| p.slots[*i].worn).map(|i| (of(i), i)).collect();
    all.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
    all.into_iter().map(|a| a.1).collect()
}
/// What goes with the next `n` grains of iron off a suit: those, and the padding that flakes off among them.
fn chips(f: Figure, b: &Body, n: u32) -> Vec<usize> {
    let (p, mut iron) = (plan(f), 0);
    flakes(f).iter().copied().rev().filter(|i| b.skin[*i].held).take_while(|i| { let go = iron < n; iron += p.slots[*i].plate() as u32; go }).collect()
}
/// How much of a figure would take the edge off a blade.
fn hard(f: Figure) -> f32 { let s = &plan(f).slots; s.iter().filter(|s| turns(s.stuff)).count() as f32 / s.len().max(1) as f32 }
/// Whether a stuff is as hard as what blades are made of.
pub(crate) fn turns(s: Stuff) -> bool { s.row().edge >= Stuff::Iron.row().edge }

/// The iron stays about the chest. The rest of the same cut is quilted.
fn quiet_materials() -> &'static [Stuff] {
    static MATERIALS: OnceLock<Vec<Stuff>> = OnceLock::new();
    MATERIALS.get_or_init(|| {
        let f = Figure::Ironhand;
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        plan(f).slots.iter().map(|s| {
            let at = parts[s.part as usize].put(s.at);
            if s.plate() && (WATCH_CHEST_LOW..=WATCH_CHEST_HIGH).contains(&at.2) && at.1.abs() <= WATCH_CHEST_SIDE {
                Stuff::Iron
            } else {
                Stuff::Cloth
            }
        }).collect()
    })
}

/// A made coat has a cut to it. A suit taken off a creature can have valuable grains.
pub(crate) fn lining(f: Figure, b: &Body) -> u8 {
    // Even a lost flake leaves its place in the coat. Read those places as well so
    // a worn shoulder or an empty breast does not change what can be patched into it.
    if f == Figure::Ironhand && b.worn > 0 && b.skin.iter().zip(&plan(f).slots).zip(quiet_materials()).all(|((k, s), &stuff)| {
        !s.worn || k.stuff == stuff && k.worth == 0.
    }) { return QUIET_WATCH; }
    let mut held = b.skin.iter().filter(|s| s.held);
    let Some(first) = held.next() else { return 0 };
    if first.worth != 0. || held.any(|s| s.stuff != first.stuff || s.worth != 0.) { return 0; }
    if first.stuff == ROOT_STUFF { return ROOT; }
    SUITS.iter().position(|q| q.1 == first.stuff).map_or(0, |i| i as u8 + 1)
}
fn coat_name(f: Figure, b: &Body) -> Option<&'static str> {
    b.finish.name().or_else(|| match lining(f, b) { QUIET_WATCH => Some(QUIET_NAME), ROOT => Some(ROOT_NAME), _ => None })
}

fn weave(k: &mut Skin, s: Stuff) {
    let tint = match s { Stuff::Leaf => [107, 136, 65], Stuff::Cloth => [181, 115, 64], _ => s.rgb().unwrap_or(k.rgb) };
    k.rgb = std::array::from_fn(|i| ((k.rgb[i] as u16 + 3 * tint[i] as u16) / 4) as u8);
    k.stuff = s;
    k.glow = s.row().glow;
}
pub(crate) fn coat_material(cut: u8, i: usize) -> Option<Stuff> {
    if cut == QUIET_WATCH { quiet_materials().get(i).copied() }
    else { uniform(cut).map(|(_, stuff)| stuff) }
}

/// A new grain for a missing place, raw even when the rest of the coat has been worked.
pub(crate) fn coat_grain(slot: &gem_matter::Slot, was: Skin, stuff: Stuff) -> Skin {
    let mut grain = crate::powers::fresh(slot, 0.);
    if was.stuff == stuff {
        grain = Skin { rgb: was.rgb, stuff, glow: was.glow, ..grain };
    } else {
        weave(&mut grain, stuff);
    }
    grain
}
/// Only at the counter or on rebuilding a coat from a checkpoint. No ether comes with it.
pub(crate) fn clothe(b: &mut Body, stuff: Stuff) {
    if b.finish.matches(stuff) { return; }
    if b.skin.iter().filter(|s| s.held).all(|s| s.stuff == stuff && s.worth == 0.) { return; }
    b.finish = Default::default();
    for i in 0..b.skin.len() {
        if !b.skin[i].held { continue; }
        weave(&mut b.skin[i], stuff);
        b.skin[i].worth = 0.;
        b.touch(i);
    }
}
/// Orra keeps the cuttings, leaving the same suit with its gaps and the cloth she fitted.
pub(crate) fn quiet_cut(f: Figure, b: &mut Body) {
    if f != Figure::Ironhand { return; }
    for (i, _) in plan(f).slots.iter().enumerate().filter(|(_, s)| s.worn) {
        let stuff = quiet_materials()[i];
        if b.skin[i].stuff != stuff { b.finish = Default::default(); weave(&mut b.skin[i], stuff); b.touch(i); }
        b.skin[i].worth = 0.;
    }
}
/// What is visible in the gun, even when there is no powder left.
pub fn chamber(f: Figure, p: &Player) -> u8 {
    match f {
        Figure::ArmBailiff => p.arms.loaded,
        Figure::ArmRam => p.arms.stone as u8,
        Figure::ArmCaster => p.arms.bulb().map_or(0, |k| k as u8 + 1),
        _ => 0,
    }
}
/// Brass pins stand proud over charged chambers. The clerk has a glass bulb in its cage.
pub fn load(b: &mut Body, f: Figure, loaded: u8) {
    if !matches!(f, Figure::ArmBailiff | Figure::ArmRam | Figure::ArmCaster) { return; }
    for (i, s) in plan(f).slots.iter().enumerate() {
        if f == Figure::ArmBailiff {
            if (loaded as u16..2).contains(&s.part) { b.drop(s, i); }
        } else if s.part == 0 {
            if loaded == 0 { b.drop(s, i); }
            else if f == Figure::ArmCaster { weave(&mut b.skin[i], match loaded { 2 => Stuff::Bile, 3 => Stuff::Balm, _ => Stuff::Water }); }
        }
    }
}

/// What the player's own hands look like: `f` is one of the arms, and holds `w` if it holds a weapon. For whoever draws them;
/// `rev` as for any body.
pub fn hand(f: Figure, w: Option<Weapon>, g: &Gear, rev: u32) -> Body {
    let p = plan(f);
    let mut b = Body::of(f, true, rev);
    let worn = flakes(f);
    for &i in &worn[(worn.len() as f32 * g.armour()).ceil() as usize..] { b.drop(&p.slots[i], i); }
    if !worn.is_empty() && let Some((f, coat)) = &g.plates {
        let cut = lining(*f, coat);
        let stuff = if cut == QUIET_WATCH { Some(Stuff::Cloth) } else { uniform(cut).map(|(_, s)| s) };
        if let Some(stuff) = stuff {
            for &i in worn { if b.skin[i].held { weave(&mut b.skin[i], stuff); } }
        }
    }
    // The fist is there for something else.
    if w == Some(Weapon::Found) { for (i, s) in p.slots.iter().enumerate().filter(|(_, s)| s.zone == Zone::Held) { b.drop(s, i); } return b; }
    if let Some(w) = w { shows_use(&mut b, f, w, g); }
    if let Some(w) = w { crate::snaps::mar(&mut b, f, w, g); }
    if g.cracked && let Some((flame, _)) = p.flame {
        // Three cracks from where it was struck, and a chip out of the glass there.
        let glass: Vec<usize> = (0..p.slots.len()).filter(|i| p.slots[*i].part == flame && p.slots[*i].stuff == Stuff::Ember).collect();
        for i in glass {
            let s = p.slots[i].at;
            let (y, z) = (s.1 - 0.03, s.2 - 0.09);
            let r = y.hypotenuse(z);
            let jag = ((r * 34.).fract() - 0.5).abs() * 0.34;
            let run = [(0.5, 0.17), (2.3, 0.15), (4.1, 0.24)].iter().any(|(a, long)| r < *long && r * (angle_gap(z.arctangent2(y), a + jag)) < p.grain * 0.75);
            if s.0 < 0. && (run || r < p.grain * 2.) { b.drop(&p.slots[i], i); }
        }
    }
    b
}
/// Skin and sleeve with this many eighths of them wet with what runs in the player: in runs along the arm, not a speckle.
pub fn bloody(b: &mut Body, eighths: u32, of: Stuff) {
    if eighths == 0 { return; }
    let rgb = of.row().flow.map_or([92, 14, 20], |f| f.rgb);
    for (i, s) in b.skin.iter_mut().enumerate().filter(|(_, s)| matches!(s.stuff, Stuff::Flesh | Stuff::Cloth)) {
        let h = |n: usize| (n as u32).wrapping_mul(0x9e37_79b1) >> 24;
        if (h(i / 9) * 3 + h(i)) / 4 < eighths * 18 { s.rgb = [0, 1, 2].map(|k| ((rgb[k] as u32 * 4 + s.rgb[k] as u32) / 5) as u8); }
    }
}
/// Some of a figure's places by squares as wide as `within`, on the flat of what they are on: what is as near as that to a place is in one of
/// the nine about it.
struct Close { wide: f32, all: Vec<((u16, i32, i32), usize)> }
impl Close {
    fn of(p: &Plan, within: f32, of: impl Iterator<Item = usize>) -> Close {
        // A little wider, so that no rounding puts a neighbour two squares off.
        let mut c = Close { wide: within * 1.01, all: vec![] };
        c.all = of.map(|i| (c.square(&p.slots[i]), i)).collect();
        c.all.sort_unstable();
        c
    }
    fn square(&self, s: &Slot) -> (u16, i32, i32) { (s.part, (s.at.0 / self.wide).floor() as i32, (s.at.2 / self.wide).floor() as i32) }
    /// Whether one of those about a place, on the same part, `is` it.
    fn any(&self, s: &Slot, is: impl Fn(usize) -> bool) -> bool {
        let (part, x, z) = self.square(s);
        (x - 1..=x + 1).any(|x| { let from = self.all.partition_point(|e| e.0 < (part, x, z - 1)); self.all[from..].iter().take_while(|e| e.0 <= (part, x, z + 1)).any(|e| is(e.1)) })
    }
}

/// What use has done to the iron of a weapon, and what is bound to it, on `b`, which holds it as it was made.
pub(crate) fn shows_use(b: &mut Body, f: Figure, w: Weapon, g: &Gear) {
    if g.blaze.lit != 0 && g.blaze.on == w { shows_wear(b, f, w, g); return crate::blaze::shows(b, g, f, w); }
    shows_wear(b, f, w, g);
}
fn shows_wear(b: &mut Body, f: Figure, w: Weapon, g: &Gear) {
    if g.dull[w as usize] <= 0. && g.bound.look(w) == 0 && !g.temper(w).any() { return; }
    let p = plan(f);
    let mut parts = vec![];
    pose(f, Act::Idle, 0., &mut parts);
    let at = |i: usize| parts[p.slots[i].part as usize].put(p.slots[i].at);
    // A weapon by itself is all of it held.
    let alone = !p.slots.iter().any(|s| s.zone == Zone::Held);
    let iron: Vec<usize> = (0..p.slots.len()).filter(|i| p.slots[*i].zone == Zone::Held || w == Weapon::Found || alone).filter(|i| b.skin[*i].held && b.skin[*i].stuff == Stuff::Iron).collect();
    // An edge is where iron is thin, and does not face the way its flat does.
    let thick = Close::of(p, p.grain * 2., iron.iter().copied().filter(|i| p.slots[*i].at.1.abs() >= p.grain * 1.4));
    let thin = |i: usize| { let o = &p.slots[i]; !thick.any(o, |k| { let s = &p.slots[k]; (s.at.0 - o.at.0).hypotenuse(s.at.2 - o.at.2) < p.grain * 2. }) };
    let mut edge: Vec<(u32, usize)> = iron.iter().copied().filter(|i| p.slots[*i].normal.1.abs() < 0.6 && thin(*i)).map(|i| (mix(i as u32, 91), i)).collect();
    edge.sort_unstable();
    if let Some((rgb, k)) = g.temper(w).tint() {
        // The colour runs along the edge, and fades into the flat.
        let mut on = vec![false; p.slots.len()];
        for e in &edge { on[e.1] = true; }
        for &i in &iron { let u = if on[i] { k * 1.4 } else { k * 0.6 }; let was = b.skin[i].rgb; b.skin[i].rgb = std::array::from_fn(|c| (was[c] as f32 + (rgb[c] as f32 - was[c] as f32) * u) as u8); }
    }
    if g.bound.look(w) > 0 {
        // Bound on, it is wider than the edge it covers; the flat is the rest of the same iron.
        let edges = Close::of(p, p.grain * 3.5, edge.iter().map(|e| e.1));
        let near = |i: usize| edges.any(&p.slots[i], |e| (p.slots[e].at - p.slots[i].at).len() < p.grain * 3.5);
        let blade = |i: usize| edge.iter().any(|e| p.slots[e.1].part == p.slots[i].part);
        let (mut rim, flat): (Vec<usize>, Vec<usize>) = iron.iter().copied().filter(|i| blade(*i)).partition(|i| near(*i));
        rim.sort_by_key(|i| (mix(*i as u32, 91), *i));
        crate::craft::dress(b, g, w, &rim, &flat, &g.along(f, w));
    }
    // Notches one after another, no two in the same place, each wider as the next ones come.
    let mut nicks: Vec<V> = vec![];
    for (_, i) in edge { if nicks.len() < NICKS as usize && nicks.iter().all(|n| (*n - at(i)).len() > p.grain * 5.) { nicks.push(at(i)); } }
    let gone = if g.bound.edges[w as usize].is_some() { 0. } else { g.dull[w as usize] * NICKS as f32 };
    // A small blade takes small ones.
    let size = p.grain * (iron.len() as f32 / 1200.).sqrt().smaller(1.);
    for (k, n) in nicks.iter().enumerate().take_while(|(k, _)| (*k as f32) < gone) {
        let r = size * (1.6 + 2.6 * ((gone - k as f32) / NICKS as f32).smaller(1.));
        for &i in &iron { if (at(i) - *n).len() < r { b.drop(&p.slots[i], i); } }
    }
}

impl World {
    // ------------------------------------------------------------ the edge
    /// A blade is about to land. Until `wear`, `carve` cuts with the edge it has and says what it met.
    pub(crate) fn bare(&mut self) { self.sim.edge = Some((self.bites(), 0.)); self.sim.force = Some(self.wields()); }
    /// It has met something that does not come apart.
    pub(crate) fn rang(&mut self, f: Figure) {
        if let Some(e) = &mut self.sim.edge { e.1 = e.1.larger(hard(f)); }
        self.codex_rang(f);
    }
    /// The blow is over. `any`: it met something; if it did not, a wall may have been in the way.
    pub(crate) fn wear(&mut self, any: bool) {
        self.sim.force = None;
        let Some((_, met)) = self.sim.edge.take() else { return };
        let (x, y, a, w) = (self.player.x, self.player.y, self.player.face, self.player.weapon);
        if !any { return; }
        let far = (crate::nav::ray(&self.floor, x, y, a, 1.) - 0.08).clamp(0.1, 0.9);
        self.flint(met);
        if self.edge_wears(met, far) || met <= 0. { return; }
        // Wood has no edge to lose.
        if !self.player.edged() { return; }
        let had = self.player.gear.nicks(w);
        let dull = (self.player.gear.dull[w as usize] + WEAR * self.player.gear.temper(w).chips() * met * self.player.handling().wear).smaller(1.);
        self.player.gear.dull[w as usize] = dull;
        if self.blade_gives(w, had, met, far) { return; }
        let now = self.player.gear.nicks(w);
        if now == had { return; }
        // What came out of it is iron like any other, and worth nothing.
        let (x, y) = self.home(x + a.cosine() * far, y + a.sine() * far, 1.1, (x, y));
        for k in 0..4 { let u = unit(mix(k, now)) - 0.5; self.free(Grain::dust(x, y, 1.1, (u * 2. - a.cosine(), k as f32 * 0.5 - 0.75 - a.sine(), 1.2 + u), Stuff::Iron, [150, 156, 166])); }
        self.events.push(Event { kind: Ev::Nick, x, y, h: 1.1, n: dull, cells: now as u64, mob: None });
        if dull >= MENDS_AT && !self.sim.told_dull { self.sim.told_dull = true; self.say("Your blade is going blunt. A lit brazier and a little ether will mend it."); }
    }

    // ------------------------------------------------------------ putting it right
    /// What there is to mend, and the ether it takes over lit coals.
    pub fn mending(&self) -> Option<(&'static str, i32)> {
        let g = &self.player.gear;
        let carried = &self.player.weapons;
        let broken = g.breaks_cost(carried);
        let dull = carried.iter().map(|w| g.dull[*w as usize]);
        let edge = dull.clone().any(|d| d >= MENDS_AT) || broken > 0.;
        let what = match (edge, g.cracked) { (true, true) => "your blade and the lantern", (true, false) => "your blade", (false, true) => "the lantern's glass", _ => return None };
        Some((what, (dull.sum::<f32>() * EDGE_ETHER + broken + if g.cracked { GLASS_ETHER } else { 0. }).ceil() as i32))
    }
    /// What the man with the counter asks for it: more if there is a blade to be drawn out again.
    pub fn mend_price(&self) -> i32 { MEND_PRICE + self.player.weapons.iter().any(|w| self.player.gear.blades[*w as usize].broke != crate::snaps::Broke::No) as i32 }
    /// The same, if the purse holds that much.
    pub(crate) fn forge(&self) -> Option<(&'static str, i32)> { self.mending().filter(|m| self.player.ether >= m.1 as f32) }
    /// Over the coals, for so much ether.
    pub(crate) fn mend_at(&mut self, takes: i32) {
        self.player.ether -= takes as f32;
        self.mend_gear();
        self.sees_to_fire();
        self.say("The ether runs into it and sets. As good as new.");
    }
    pub(crate) fn mend_gear(&mut self) {
        let g = &mut self.player.gear;
        g.dull = Default::default();
        g.cracked = false;
        g.blades = Default::default();
        self.emit(Ev::Whet, self.player.x, self.player.y, 0.);
    }

    // ------------------------------------------------------------ plates
    /// A creature comes down, and what it wore comes down as what it was, if there is enough of it: `off` keeps the rest.
    /// `all`: whatever was struck too, for nothing in particular struck it.
    pub(crate) fn leave_suit(&mut self, f: Figure, b: &Body, off: &mut Vec<(usize, bool)>, blow: &Blow, all: bool) {
        let p = plan(f);
        let kept = |i: usize, hit: bool| p.slots[i].worn && (all || !hit);
        if blow.iron || blow.who.is_none() || b.plates == 0 || (off.iter().filter(|(i, a)| kept(*i, *a) && p.slots[*i].plate()).count() as f32) < b.plates as f32 * SUIT_LEAST { return; }
        let mut body = Body::of(f, false, 0);
        off.retain(|(i, a)| { let mine = kept(*i, *a); if mine { body.put(p, *i, b.skin[*i]); body.inherits(b, *i); } !mine });
        let face = if blow.push == (0., 0.) { 0. } else { (-blow.push.1).arctangent2(-blow.push.0) };
        self.lay_suit(f, body, (blow.at.0, blow.at.1), face, 0.);
    }
    /// Plates on the floor, or `t` seconds into coming down on it.
    pub(crate) fn lay_suit(&mut self, figure: Figure, body: Body, at: (f32, f32), face: f32, t: f32) {
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        let mut l = crate::lost::Lost { id, figure, body, parts: vec![], at: V(at.0, at.1, 0.2), v: V::default(), spin: V::default(), rests: false, t, owner: u32::MAX, suit: Some(face), shard: None, wear: None, limp: None };
        slump(&mut l);
        self.lost.push(l);
    }
    /// For the lab: that share of a figure's plates lies there. False if it wears none.
    pub fn lab_suit(&mut self, f: Figure, share: f32, x: f32, y: f32) -> bool {
        let n = (plan(f).slots.iter().filter(|s| s.worn).count() as f32 * share) as u32;
        let Some((f, b)) = Gear::from_text(None, Some(&format!("{f:?}:{n}")), None).plates else { return false };
        self.lay_suit(f, b, (x, y), 0., 9.);
        true
    }
    /// They come down as whoever was in them does.
    pub(crate) fn suit_falls(&mut self, l: &mut crate::lost::Lost) {
        slump(l);
        if l.rests { self.events.push(Event { kind: Ev::Clang, x: l.at.0, y: l.at.1, h: 0.05, n: 0.3, ..Default::default() }); }
    }
    /// What Use says of plates on the floor, if they are any use.
    pub(crate) fn offers_suit(&self, l: &crate::lost::Lost) -> Option<&'static str> {
        if l.figure == Figure::Shield { return self.offers_shield(l); }
        if l.suit.is_none() || !l.rests { return None; }
        Some(match &self.player.gear.plates {
            None if l.body.finish.any() => "Put on the worked coat",
            None if lining(l.figure, &l.body) == QUIET_WATCH => "Put on the Quiet Watch coat",
            None if lining(l.figure, &l.body) == ROOT => "Put on the Root Coat",
            None => "Put on these plates",
            Some(_) if self.patches_with(l) => "Patch your plates with these",
            _ if l.body.finish.any() => "Wear the worked coat and leave yours here",
            _ if lining(l.figure, &l.body) == QUIET_WATCH => "Wear the Quiet Watch coat and leave yours here",
            _ if lining(l.figure, &l.body) == ROOT => "Wear the Root Coat and leave yours here",
            _ => "Change plates and leave yours here",
        })
    }

    fn patches_with(&self, l: &crate::lost::Lost) -> bool {
        self.player.gear.armour() <= SUIT_FULL && self.player.arms.lining == lining(l.figure, &l.body)
            && self.player.gear.plates.as_ref().is_some_and(|p| p.0 == l.figure)
    }
    pub(crate) fn put_on(&mut self, id: u32) {
        if self.lost.iter().any(|l| l.id == id && l.figure == Figure::Shield) { return self.take_shield(id); }
        if self.lost.iter().any(|l| l.id == id && l.figure == Figure::DartBolt) { return self.take_dart(id); }
        let Some(k) = self.lost.iter().position(|l| l.id == id) else { return };
        let coat = lining(self.lost[k].figure, &self.lost[k].body);
        if self.lost[k].suit.is_none() || !self.lost[k].rests { return; }
        if self.player.gear.plates.is_some() && !self.patches_with(&self.lost[k]) { self.lay_down(); }
        self.player.arms.lining = coat;
        let mut l = self.lost.swap_remove(k);
        if l.limp.is_some() { self.sheds_body(&mut l); }
        let (p, x, y) = (plan(l.figure), self.player.x, self.player.y);
        let n = l.body.worn;
        match &mut self.player.gear.plates {
            None => self.player.gear.plates = Some((l.figure, l.body)),
            Some((_, mine)) => {
                // Only the gaps are filled. What is over falls as grains.
                mine.regain(p, &mut l.body);
                let over: Vec<usize> = (0..p.slots.len()).filter(|i| l.body.skin[*i].held).collect();
                let to = self.within(l.at.0, l.at.1);
                for i in over { let at = l.parts[p.slots[i].part as usize].put(p.slots[i].at); self.spill_grain(&Skin { rgb: l.body.seen(&p.slots[i], i), ..l.body.skin[i] }, at, (0., 0., 0.), to); }
            }
        }
        self.events.push(Event { kind: Ev::Rearm, x, y, h: 1., n: 1., cells: n as u64, mob: None });
        self.noise(x, y, crate::tuning::noise::HIT, true);
        if let Some(name) = self.player.gear.plates.as_ref().and_then(|(_, b)| b.finish.name()) { self.say(name); }
        else if coat == QUIET_WATCH { self.say("Quiet Watch coat. The iron still turns blows. Your steps carry less far."); }
        else if coat == ROOT { self.say("Root Coat. Water mends it. Stand still, and it takes root."); }
        else { self.say(format!("{} armour. Plates turn blows, and everything hears you coming.", self.player.gear.armour_weight().name())); }
    }
    /// Out of them again. They lie where they are put.
    pub(crate) fn lay_down(&mut self) {
        let Some((f, b)) = self.player.gear.plates.take() else { return };
        self.player.arms.lining = 0;
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        let at = self.within(x + a.cosine() * 0.6, y + a.sine() * 0.6);
        self.lay_suit(f, b, at, a + std::f32::consts::PI, 9.);
        self.emit(Ev::Clang, at.0, at.1, 0.3);
        self.noise(x, y, crate::tuning::noise::HIT, true);
    }
    fn spill_grain(&mut self, s: &Skin, at: V, v: (f32, f32, f32), to: (f32, f32)) {
        let (x, y) = self.home(at.0, at.1, at.2, to);
        let g = s.loose(x, y, at.2.larger(GRAIN * 0.5), v, false);
        self.free(if g.stuff == Stuff::Cloth && g.worth == 0. { g.splinter() } else { g });
    }

    /// A blow lands, worth `n` lives. Says how many of them get past the plates.
    pub(crate) fn turned_aside(&mut self, n: i32, fx: f32, fy: f32) -> i32 {
        self.knock_lamp(fx, fy);
        let share = self.player.gear.stops();
        let Some((f, mut b)) = self.player.gear.plates.take() else { return n };
        let stops = ((share / BLOW_CHIPS).ceil() as i32).clamp(0, n);
        let p = plan(f);
        let mut lose = (b.plated as f32 * BLOW_CHIPS * stops as f32 / share.larger(f32::EPSILON) * crate::coat_finish::wear(&b)) as u32;
        // A few rivets will not hold it on.
        let all = (b.plated.saturating_sub(lose) as f32) < b.plates as f32 * SUIT_HANGS;
        if all { lose = b.plated; }
        let (x, y) = (self.player.x, self.player.y);
        let (dx, dy) = { let d = (fx - x).hypotenuse(fy - y).larger(0.01); ((fx - x) / d, (fy - y) / d) };
        for i in chips(f, &b, if all { u32::MAX } else { lose }) {
            let s = b.drop(&p.slots[i], i);
            let (u, w, k) = (unit(mix(i as u32, 1)) - 0.5, unit(mix(i as u32, 2)) - 0.5, unit(mix(i as u32, 3)));
            let at = V(x + dx * 0.4 - dy * u * 0.6, y + dy * 0.4 + dx * u * 0.6, 0.55 + 0.6 * k);
            self.spill_grain(&s, at, (dx * 1.4 - dy * u * 4. + w, dy * 1.4 + dx * u * 4. - w, 1. + 2.5 * k), (x, y));
        }
        let left = if b.worn > 0 { self.player.gear.plates = Some((f, b)); self.player.gear.armour() } else { self.player.arms.lining = 0; self.say("The last of the plates comes off you."); 0. };
        if stops > 0 { self.sim.rung = 1.; }
        self.events.push(Event { kind: Ev::Plated, x: fx, y: fy, h: 1., n: left, cells: lose as u64, mob: None });
        n - stops
    }

    // ------------------------------------------------------------ the lantern
    /// It hangs from the left hand. What comes from that side while it is up finds it first.
    fn knock_lamp(&mut self, fx: f32, fy: f32) {
        let p = &self.player;
        let side = ((fy - p.y).arctangent2(fx - p.x) - p.face).sine();
        if !p.lamp_up || p.raise < 0.5 || p.gear.cracked || (fx, fy) == (p.x, p.y) || side >= 0. { return; }
        self.player.gear.cracked = true;
        let spilt = LAMP_GULP.smaller(self.player.oil);
        self.player.oil -= spilt;
        let (x, y) = self.close_by();
        self.emit(Ev::Crack, x, y, 0.);
        let s = self.player.gear.fuel;
        self.pour(s, x, y, spilt * OIL_POURS);
        self.say(format!("The lantern's glass is cracked. It is losing {}.", if s == Stuff::Oil { "oil" } else { s.row().name }));
    }
    /// Where what drips from the lantern lands: behind whoever walks, and at the left hand of whoever stands.
    pub(crate) fn close_by(&self) -> (f32, f32) {
        let p = &self.player;
        let v = p.vx.hypotenuse(p.vy);
        let (dx, dy) = if v > 1. { (-p.vx / v, -p.vy / v) } else { (p.face.sine(), -p.face.cosine()) };
        self.home(p.x + dx * 0.75, p.y + dy * 0.75, 0., (p.x, p.y))
    }
    /// The crack sits above the last of the oil: below it nothing comes out, and lowered it loses none.
    pub fn leaking(&self) -> bool { let p = &self.player; p.gear.cracked && p.lamp_up && p.oil > LEAKS_TO }
    pub(crate) fn gear_step(&mut self) {
        if !self.leaking() { return; }
        let n = (LEAKS * DT).smaller(self.player.oil - LEAKS_TO);
        self.player.oil -= n;
        self.player.gear.drip += n;
        if self.player.gear.drip < LAMP_DRIP { return; }
        let n = std::mem::take(&mut self.player.gear.drip);
        let (x, y) = self.close_by();
        self.pour(self.player.gear.fuel, x, y, n * OIL_POURS);
    }
}

fn slump(l: &mut crate::lost::Lost) {
    let long = span(l.figure, Act::Dead).0;
    pose(l.figure, Act::Dead, (l.t / long).smaller(1.), &mut l.parts);
    let turn = yaw(l.suit.unwrap_or(0.));
    for q in &mut l.parts { *q = Part { at: turn.go(q.at) + V(l.at.0, l.at.1, 0.), turn: turn.then(q.turn) }; }
    l.rests = l.t >= long;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the squares about a place are gone through, and it comes to the same as asking all of them.
    #[test]
    fn what_is_close_on_a_blade_is_found_by_its_squares() {
        let (mut found, mut asked) = (0, 0);
        for &f in Figure::ALL {
            let p = plan(f);
            let held: Vec<usize> = (0..p.slots.len()).filter(|i| p.slots[*i].zone == Zone::Held && p.slots[*i].stuff == Stuff::Iron).collect();
            for far in [2., 3.5] {
                let some = |i: &usize| p.slots[*i].at.1.abs() >= p.grain * 1.4 || *i % 7 == 0;
                let close = Close::of(p, p.grain * far, held.iter().copied().filter(some));
                for i in &held {
                    let o = &p.slots[*i];
                    let near = |k: usize| { let s = &p.slots[k]; (s.at.0 - o.at.0).hypotenuse(s.at.2 - o.at.2) < p.grain * far };
                    let all = held.iter().copied().filter(some).filter(|k| p.slots[*k].part == o.part).any(near);
                    assert_eq!(close.any(o, near), all, "{f:?}, place {i}, {far} grains");
                    (found, asked) = (found + all as usize, asked + 1);
                }
            }
        }
        assert!(found > asked / 10 && found < asked, "{found} of {asked} have one near");
    }

    #[test]
    fn coats_keep_their_grains_from_the_counter_to_the_floor_and_back() {
        let mut w = World::lab(5);
        let mut heard = vec![];
        let mut stopped = vec![];
        for (i, &(_, stuff)) in SUITS.iter().enumerate() {
            w.player.gear = Gear::worn_to(0., true, false);
            let coat = (i + 1) as u8;
            w.player.arms.lining = coat;
            w.player.clothe();
            let g = &w.player.gear;
            assert_eq!(g.worth(), 0.);
            let full = (g.loud(), g.stops());
            heard.push(full.0);
            stopped.push(full.1);
            let sleeve = hand(Figure::ArmSword, None, g, 0);
            assert!(sleeve.worn > 0);
            assert!(sleeve.skin.iter().zip(&plan(Figure::ArmSword).slots).all(|(k, s)| !s.worn || !k.held || k.stuff == stuff));
            w.lay_down();
            assert_eq!(w.player.arms.lining, 0);
            let l = w.lost.last().unwrap();
            assert_eq!(lining(l.figure, &l.body), coat);
            w.put_on(l.id);
            assert_eq!(w.player.arms.lining, coat);
            assert_eq!((w.player.gear.loud(), w.player.gear.stops()), full);
            assert_eq!(w.turned_aside(1, w.player.x, w.player.y), 0);
            assert!(w.player.gear.loud() < full.0 && w.player.gear.stops() < full.1);
            assert_eq!(w.player.gear.worth(), 0.);
            w.turned_aside(8, w.player.x, w.player.y);
            assert_eq!(w.player.arms.lining, 0);
            assert!(w.player.gear.plates.is_none());
            w.player.gear.audit().unwrap();
        }
        assert!(heard[2] < heard[0] && heard[0] < heard[3] && heard[3] < heard[1]);
        assert!(stopped[2] < stopped[0] && stopped[0] < stopped[4] && stopped[4] < stopped[3] && stopped[3] < stopped[1]);
    }

    #[test]
    fn a_quiet_watch_coat_still_turns_a_blow_and_patches_only_its_own_cut() {
        let mut w = World::lab(5);
        let mut plain = Gear::worn_to(0., true, false);
        clothe(&mut plain.plates.as_mut().unwrap().1, Stuff::Iron);
        w.player.gear = plain.clone();
        w.player.arms.lining = QUIET_WATCH;
        w.player.clothe();
        let made = w.player.gear.clone();
        let (f, body) = made.plates.as_ref().unwrap();
        let iron_held = |b: &Body| b.skin.iter().filter(|s| s.held && s.stuff == Stuff::Iron).count();
        let iron = iron_held(body);
        assert!(iron > 0 && iron < iron_held(&plain.plates.as_ref().unwrap().1));
        assert!(made.plate_mass() < plain.plate_mass() && made.loud() < plain.loud());
        assert!(made.stops() < plain.stops() && made.stops() > 0.);
        assert!(made.clink(QUIET_WATCH) < plain.clink(crate::arsenal::outfit::WATCH));
        println!("iron coverage {iron} of {} grains, mass {:.2} vs {:.2} kg, noise {:.2} vs {:.2}, protection {:.2} vs {:.2}",
            iron_held(&plain.plates.as_ref().unwrap().1), made.plate_mass(), plain.plate_mass(), made.loud(), plain.loud(), made.stops(), plain.stops());
        assert_eq!(w.turned_aside(1, w.player.x, w.player.y), 0);
        let worn = w.player.gear.armour();
        assert!(worn < made.armour() && w.player.gear.armour_name() == Some(QUIET_NAME));

        let (x, y, face) = (w.player.x, w.player.y, w.player.face);
        w.lay_suit(*f, plain.plates.take().unwrap().1, (x, y + 0.6), face, 9.);
        assert!(!w.patches_with(w.lost.last().unwrap()));
        w.lay_suit(*f, body.clone(), (x, y - 0.6), face, 9.);
        let other = w.lost.last().unwrap();
        assert!(w.patches_with(other));
        w.put_on(other.id);
        assert_eq!(w.player.gear.armour(), made.armour());
        assert_eq!(w.player.gear.armour_name(), Some(QUIET_NAME));

        w.lay_down();
        assert!(w.player.gear.plates.is_none());
        let lost = w.lost.last().unwrap();
        assert_eq!(lining(lost.figure, &lost.body), QUIET_WATCH);
        w.put_on(lost.id);
        assert_eq!(w.player.gear.armour_name(), Some(QUIET_NAME));
        assert_eq!(w.player.gear.worth(), 0.);
        w.audit().unwrap();
    }

    #[test]
    fn mend_keeps_iron_and_cloth_where_orra_put_them() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.player.gear = Gear::worn_to(0., true, false);
        w.player.arms.lining = QUIET_WATCH;
        w.player.clothe();
        let (f, body) = w.player.gear.plates.as_mut().unwrap();
        let p = plan(*f);
        let covered = body.worn;
        let cuts = [Stuff::Iron, Stuff::Cloth].map(|s| body.skin.iter().position(|k| k.held && k.stuff == s).unwrap());
        for i in cuts { body.drop(&p.slots[i], i); }
        w.lab_store(Stuff::Iron, crate::tuning::craft::MEND_TAKES);
        w.player.ether = 50.;
        w.player.craft.power = crate::powers::Power::Mend;
        w.sim.pitch = 1.2;
        assert!(w.lab_work(), "{}", w.notice);
        let repaired = &w.player.gear.plates.as_ref().unwrap().1;
        assert_eq!(repaired.worn, covered);
        assert!(cuts.into_iter().zip([Stuff::Iron, Stuff::Cloth]).all(|(i, stuff)| repaired.skin[i].held && repaired.skin[i].stuff == stuff));
        assert_eq!(w.player.gear.armour_name(), Some(QUIET_NAME));
        assert_eq!(w.player.craft.store.of(Stuff::Iron), 0);
        assert_eq!(w.sim.owing[Stuff::Iron as usize], 0);
        assert_eq!(w.sim.owing[Stuff::Cloth as usize], 1);
    }

    #[test]
    fn the_glass_clerk_shows_the_bulb_paid_for() {
        let f = Figure::ArmCaster;
        let mut p = Player::default();
        p.arms.bulbs = [1; 3];
        for (head, stuff) in [(3, Stuff::Water), (7, Stuff::Bile), (8, Stuff::Balm)] {
            p.arms.head = head;
            let mut b = Body::whole(f);
            load(&mut b, f, chamber(f, &p));
            assert!(b.skin.iter().any(|k| k.held && k.stuff == stuff));
        }
        p.arms.bulbs = [0; 3];
        let mut b = Body::whole(f);
        load(&mut b, f, chamber(f, &p));
        assert!(!b.skin.iter().any(|k| k.held && k.stuff == Stuff::Water));
    }

    #[test]
    fn only_a_loaded_chamber_shows_its_pin() {
        let f = Figure::ArmBailiff;
        let left = [0, 1, 2].map(|n| { let mut b = Body::whole(f); load(&mut b, f, n); b.left });
        assert!(left[0] < left[1] && left[1] < left[2], "{left:?}");
    }
}
