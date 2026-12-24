//! Creatures that are sheets (`gem_matter::sheet`): their names among the rules, and the rules' own lines of a sheet, read
//! into the same `Nature` as those written in Rust. How they hunt is `beings` and `minds`, like everybody else. The first is
//! the lab's draft: the World carries what it is just now, and no floor ever has one.

use crate::beings::Nature;
use crate::map::{Biome, MobKind};
use crate::state::*;
use crate::tries::MOBS;
use gem_matter::Figure;
use gem_matter::sheet::{self, Sheet};

/// Which figure each is. New ones go at the end, on a line of their own.
pub const KEPT: &[(MobKind, Figure)] = &[
    (MobKind::Draft, Figure::Draft),
    (MobKind::Wick, Figure::Wick),
];
pub struct Kept { pub nature: Nature, /// Ether in a whole one.
    pub worth: f32, /// Its footprint.
    pub wide: f32 }

pub fn figure(k: MobKind) -> Option<Figure> { KEPT.iter().find(|p| p.0 == k).map(|p| p.1) }
fn sheet_of(f: Figure) -> Option<&'static Kept> { sheet::of(f).map(|s| s.keep(0, || read(s).unwrap_or_else(|e| panic!("{f:?}: {e}")))) }
pub fn kept(k: MobKind) -> Option<&'static Kept> { figure(k).and_then(sheet_of) }
pub(crate) fn worth(f: Figure) -> f32 { sheet_of(f).map_or(0., |k| k.worth) }
/// Whether anybody can ever meet it: the draft is the lab's.
pub(crate) fn abroad(k: MobKind) -> bool { k != MobKind::Draft }
/// Whoever a floor may have.
pub(crate) fn homely() -> impl Iterator<Item = MobKind> { KEPT.iter().map(|k| k.0).filter(|k| abroad(*k)) }

pub const BIOMES: [Biome; 6] = [Biome::Timber, Biome::Stone, Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone];
/// What it sounds like: the voices that say all five things a being says.
pub const VOICES: [(&str, Ev); 3] = [("Grind", Ev::Grind), ("Ratchet", Ev::Ratchet), ("Slosh", Ev::Slosh)];

/// The rules' lines of a sheet; what it does not say is as for a plain one.
pub fn read(s: &Sheet) -> Result<Kept, String> {
    let mut k = Kept { nature: Nature { hp: 5, speed: 3., slow: 1., reach: 1., flinch: 1., stride: 0.6, who: "something", voice: Ev::Grind, sleeps: false, splits: None, homes: &[], most: [0; 3] }, worth: 8., wide: 0.45 };
    for (line, word, said) in &s.rules {
        let n = |low: f32, high: f32| said.parse::<f32>().ok().filter(|n| (low..=high).contains(n)).ok_or(format!("a number from {low} to {high}"));
        let v = &mut k.nature;
        let mut one = || -> Result<(), String> {
            match word.as_str() {
                "name" => {}
                "who" => if said.is_empty() { return Err("what it is put down to, as `a stone golem`".into()) } else { v.who = said.clone().leak() },
                "hp" => v.hp = n(1., 60.)? as i32,
                "speed" => v.speed = n(0.2, 8.)?, "slow" => v.slow = n(0.5, 3.)?, "reach" => v.reach = n(0.5, 2.)?, "flinch" => v.flinch = n(0., 3.)?, "stride" => v.stride = n(0.1, 3.)?,
                "voice" => v.voice = VOICES.iter().find(|x| x.0 == said).map(|x| x.1).ok_or(format!("one of {}", VOICES.map(|x| x.0).join(", ")))?,
                "sleeps" => v.sleeps = match said.as_str() { "yes" => true, "no" => false, _ => return Err("yes or no".into()) },
                "splits" => v.splits = if said == "nothing" { None } else { Some(MOBS.into_iter().find(|m| format!("{m:?}") == *said && *m != MobKind::Draft && crate::beings::made(*m)).ok_or("another being, as `Gob`")?) },
                "homes" => v.homes = said.split(',').filter(|h| !h.is_empty()).map(|h| BIOMES.into_iter().find(|b| format!("{b:?}") == h).ok_or(format!("biomes, of {BIOMES:?}"))).collect::<Result<Vec<_>, _>>()?.leak(),
                "most" => { let m: Vec<usize> = said.split(',').filter_map(|m| m.parse().ok()).filter(|m| *m <= 4).collect(); v.most = m.try_into().map_err(|_| "how many on the first, second and third floor, as `0,1,1`, and no more than 4")?; }
                "worth" => k.worth = n(0., 40.)?, "wide" => k.wide = n(0.1, 1.5)?,
                w => return Err(format!("nobody reads {w}")),
            }
            Ok(())
        };
        one().map_err(|e| format!("line {line}: {e}"))?;
    }
    Ok(k)
}

impl World {
    /// Whoever asks about the draft from here on hears of this world's. Before its rules run, and before it is drawn.
    pub fn shown(&self) { sheet::show(self.sim.draft); crate::plans::show(self.sim.room); }
    /// The lab is somewhere else now, and what was being made there goes along.
    pub fn lab_drafts(&mut self, old: &World) { (self.sim.draft, self.sim.room) = (old.sim.draft, old.sim.room); self.shown(); }
    pub fn draft_text(&self) -> &str { self.sim.draft.map_or(sheet::DRAFT, |s| &s.text) }
    /// The draft is this from now on. Those that are about are put down again as it says, for they have other grains than they had.
    pub fn lab_draft(&mut self, text: &str) -> Result<(), String> {
        let s = Sheet::read(text)?;
        read(&s)?;
        self.sim.draft = Some(Box::leak(Box::new(s)));
        self.shown();
        self.lost.retain(|l| l.figure != Figure::Draft);
        let of: Vec<Mob> = self.mobs.extract_if(.., |m| m.kind == MobKind::Draft).filter(|m| !m.gone && m.mode != Mode::Dead).collect();
        for m in of { let new = self.spawn(MobKind::Draft, m.x, m.y); (new.face, new.mode, new.timer, new.room) = (m.face, if m.mode == Mode::Sleep { Mode::Sleep } else { Mode::Idle }, m.timer, m.room); }
        Ok(())
    }
}
