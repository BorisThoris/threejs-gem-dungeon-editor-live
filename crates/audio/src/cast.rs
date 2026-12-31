//! Who has which voice. Everybody who speaks or cries has pieces of their own, cut out of recordings that nobody else down here
//! has: short ones to talk with, long ones to cry with, and what their body rattles or drips with. `cast/cast.tsv` says whose is
//! what, `scripts/cut-cast.py` cuts it, and `cast/SOURCES.md` says who recorded it. How they are used is `mouth`'s.

use crate::clips::Clip;
use crate::throat::Throat;
use gem_core::rng::hash;
use gem_matter::Figure;
use std::sync::OnceLock;

const BANK: &[u8] = include_bytes!("../cast/cast.bank");
const RATE: f32 = 24000.;
const ROW: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role { Talk, Cry, Cough, Body }
/// One piece: how hard it was cried, 0 to 1 among its like, and how high, in Hz, or 0 if it has no tone.
#[derive(Clone, Copy, Debug)]
pub struct Piece { pub clip: Clip, pub force: f32, pub pitch: f32 }
/// All that somebody has.
#[derive(Default, Debug)]
pub struct Pool { pub talk: Vec<Piece>, pub cry: Vec<Piece>, pub cough: Vec<Piece>, pub body: Vec<Piece>, /// The middle of what they talk with, in Hz.
    pub pitch: f32 }
impl Pool {
    pub fn of(&self, role: Role) -> &[Piece] {
        let list = match role { Role::Talk => &self.talk, Role::Cough if !self.cough.is_empty() => &self.cough, Role::Cry | Role::Cough => &self.cry, Role::Body => return &self.body };
        // Who only cries mutters with bits of it, and who only talks cries out in words.
        if list.is_empty() { if role == Role::Talk { &self.cry } else { &self.talk } } else { list }
    }
}
struct Cast { named: Vec<(u32, Pool)>, /// For each figure whose pool is its own or the nearest there is.
    figures: Vec<usize> }

/// Whoever has no voice of their own has that of whoever is most like them: of the same stuff, and as big. It is written down here, for
/// it takes everybody's body to work it out, and no page may stand still for that at the first key somebody presses.
/// `whoever_has_no_voice_has_that_of_the_one_most_like_them` works it out, and says what belongs here when somebody new has come.
const NEAR: &[(Figure, &[Figure])] = {
    use Figure::*;
    &[
        (Warden, &[DoorEmber]),
        (Bonehand, &[Sluice, Skull, WGreatsword, WBill]),
        (Cutpurse, &[Sac]),
        (Harrier, &[Stand, ArmMaul]),
        (Keeper, &[DoorStone, Grate]),
        (Reaper, &[DoorCistern, DoorBone]),
        (Crown, &[DoorVault, Frame, Bell, Oak, Pine, Birch, ElderBroad, Oak1, Oak2, Pine1, Birch1]),
        (Husk, &[Forge, CageIron, Well, Boulder, StairArch]),
        (Rat, &[Web, ArmLantern, ArmPistol, ArmBlunderbuss, LegKick, Cabbage, Vine, Rope, RopeUp, RopeShort, ArmKnife, ArmPick, ArmStaff,
            ArmFlail, ArmBow, ArmBailiff, ArmSurveyor, ArmCaster, ArmCrossbow]),
        (Moth, &[Nest, Chest, Bones0, Bones1, Bones2, Bones3, Rubble0, Rubble1, Rubble2, Rubble3, Mushroom0, Mushroom1, Mushroom3, Potion0,
            Potion1, Potion2, Potion3, DartPlate, Plate, Snare, Key, Charges, Scroll, RChit, RHook, RFlint, RCant, DartBolt, Torch, TorchStub,
            Boards, Slab, Pan, Coffer, Stump, Log, JarVenom, JarBalm, JarVoid, JarQuicksilver, Fallen, RootGreat, Root, Rootlet, Hook, HookLamp,
            Line, LineBend, LineTee, CleatBare, WKnife, WStaff, Clapper, IronShoe, Shears, Rail, HollowShoe, BellFoot, CoalCup, RuleBrace,
            EmptyCup, ThrowingStar, WCrossbow, Hatch, PlateFace, RepairBoards, TimberSaw, ShelterPost, Brushwood, Creel]),
        (Bat, &[Mushroom2, Rattle, RGlove, RCut, ArmSword, ArmSpear, ArmAxe, Sporecap, Bed, Herbs, Sunflower, SunflowerLow, Satchel, ArmBill,
            WornSatchel]),
        (Wisp, &[Bomb, Ward, Gem, Oil, OreCrystal, Stars, Mooring, Lever, CrystalSight, PuzzlePlate, Wrought]),
        (Sentry, &[Pillar, Urn, Statue, Plinth, Spikes, WSword, WSpear, WAxe, WPistol, WBlunderbuss, ArenaArm, Vein, Anvil, Shield, OreIron,
            OreGold, Glim, Chain, Strongbox, Tomb, Lodestone, Bench, Block, OreLight, WPick, Wallbow, Sinker, Basket, Chime, Pendulum, Pipe,
            Roundstone, WMaul, WSurveyor, WRam, Lode, RoofTile]),
        (Shopkeeper, &[Banner, Tub, Cleat, OilTub, ArmGreatsword, WBow]),
        (Ironhand, &[Barrel, Crate, Table, Lectern, Brazier, Font, Cask, Cauldron, Lamp, Rib, Bush, Lamppost, Ledge, Beans, Trellis, Wicket,
            Scuttle, WFlail, WBailiff, WCaster, Cart, CartWorn, CartBraced, ShelterScreen]),
        (Robber, &[Rind]),
        (Pilgrim, &[DoorMoss, DoorFlesh]),
        (Louse, &[ArmShield, ArmRam, Arrow, Bodkin, Blunt, WaterArrow, TowArrow, RattleArrow, LineArrow, BileArrow, BalmArrow, ArmSatchelLeft,
            ArmSatchelRight, CrossbowBolt, Vent, Shard, Sunk]),
        (Golem, &[Bulge]),
        (Gob, &[Snowball]),
        (Smith, &[Gland]),
        (Cinder, &[CageIce, Icefast]),
        (Briar, &[Post, DoorTimber, Bars, CageWood]),
        (Mimic, &[Shelf]),
        (Outfitter, &[OwnLimbs]),
    ]
};

/// Each sample is told by how far it is from the last, in steps that grow while it moves much and shrink while it does not.
fn unpack(b: &[u8], long: usize) -> Vec<i16> {
    let steps: [i32; 89] = std::array::from_fn(|i| (7. * 1.1f64.powi(i as i32)) as i32);
    let (mut at, mut k) = (0i32, 20i32);
    b.iter().flat_map(|b| [b & 15, b >> 4]).take(long).map(|c| {
        let code = i32::from(c & 7);
        let far = steps[k as usize] * (2 * code + 1) / 8;
        at = (if c & 8 != 0 { at - far } else { at + far }).clamp(-32768, 32767);
        k = (k + [-1, -1, -1, -1, 2, 4, 6, 8][code as usize]).clamp(0, 88);
        at as i16
    }).collect()
}

fn read() -> Cast {
    let word = |at: usize| BANK.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let n = word(0) as usize;
    let sound = BANK.get(4 + n * ROW..).unwrap_or(&[]);
    // Two names may share a piece; it is unpacked once, and for as long as the game runs.
    let mut unpacked: Vec<(usize, &'static [i16])> = vec![];
    let mut named: Vec<(u32, Pool)> = vec![];
    for i in 0..n {
        let at = 4 + i * ROW;
        let (who, from, long) = (word(at), word(at + 8) as usize, word(at + 12) as usize);
        let of = match unpacked.last() {
            Some(last) if last.0 == from => last.1,
            _ => { let Some(b) = sound.get(from..from + long.div_ceil(2)) else { continue }; let of: &'static [i16] = Vec::leak(unpack(b, long)); unpacked.push((from, of)); of }
        };
        let piece = Piece { clip: Clip { of, rate: RATE }, force: f32::from(BANK[at + 5]) / 255., pitch: f32::from_bits(word(at + 16)) };
        let k = named.iter().position(|p| p.0 == who).unwrap_or_else(|| { named.push((who, Pool::default())); named.len() - 1 });
        match BANK[at + 4] { 0 => named[k].1.talk.push(piece), 1 => named[k].1.cry.push(piece), 3 => named[k].1.cough.push(piece), _ => named[k].1.body.push(piece) }
    }
    for (_, p) in &mut named {
        let mut tones: Vec<f32> = p.of(Role::Talk).iter().map(|x| x.pitch).filter(|x| *x > 0.).collect();
        tones.sort_by(f32::total_cmp);
        p.pitch = tones.get(tones.len() / 2).copied().unwrap_or(0.);
    }
    let own = |f: Figure| { let h = hash(&format!("{f:?}")); named.iter().position(|p| p.0 == h) };
    let near = |f: Figure| NEAR.iter().find(|n| n.1.contains(&f)).map(|n| n.0);
    let figures = Figure::ALL.iter().map(|&f| own(f).or_else(|| own(gem_matter::sheet::like(f))).or_else(|| near(f).and_then(own)).unwrap_or(0)).collect();
    if named.is_empty() { named.push((0, Pool::default())); }
    Cast { named, figures }
}
static CAST: OnceLock<Cast> = OnceLock::new();
/// Unpacks all of it, before anybody listens.
pub fn load() { CAST.get_or_init(read); }
/// The pieces of whoever it is: their own if they have a name and pieces to it, or those of their kind.
pub fn pool(t: &Throat) -> &'static Pool {
    let c = CAST.get_or_init(read);
    let i = c.named.iter().position(|p| p.0 == t.seed).or_else(|| Figure::ALL.iter().position(|f| *f == t.who).and_then(|i| c.figures.get(i).copied())).unwrap_or(0);
    &c.named[i].1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_has_no_voice_has_that_of_the_one_most_like_them() {
        let c = CAST.get_or_init(read);
        let own = |f: Figure| { let h = hash(&format!("{f:?}")); c.named.iter().position(|p| p.0 == h) };
        let bodies: Vec<(Figure, Throat)> = Figure::ALL.iter().filter(|f| own(**f).is_some()).map(|&f| (f, Throat::of(f, None, 0))).collect();
        assert!(!bodies.is_empty());
        let (mut rows, mut same) = (vec![], true);
        for (i, &f) in Figure::ALL.iter().enumerate() {
            if let Some(k) = own(f).or_else(|| own(gem_matter::sheet::like(f))) { assert_eq!(c.figures[i], k, "{f:?}"); continue; }
            let t = Throat::of(f, None, 0);
            let far = |b: &Throat| (b.size / t.size).ln().abs() + (b.knock - t.knock).abs() * 2. + (b.wet - t.wet).abs() * 2. + (b.ether - t.ether).abs();
            let to = bodies.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1))).unwrap().0;
            same &= Some(c.figures[i]) == own(to) && NEAR.iter().filter(|n| n.1.contains(&f)).count() == 1;
            match rows.iter_mut().find(|r: &&mut (Figure, Vec<Figure>)| r.0 == to) { Some(r) => r.1.push(f), None => rows.push((to, vec![f])) }
        }
        rows.sort_by_key(|r| r.0 as u16);
        assert!(same, "NEAR ought to say\n{}", rows.iter().map(|(to, all)| format!("        ({to:?}, &{all:?}),")).collect::<Vec<_>>().join("\n"));
    }
}
