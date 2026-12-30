//! Two smiths can start with the same pattern. The stock, the cut and how it sits in the hand all tell in the blow.
//! The seed stays with it. The smith can hone it or write a different stroke on it.
use gem_matter::same::Same;
use crate::{Player, Weapon, powers::Verb, rng::Rng, tuning::{ether::ETHER_SHOT, make::*, uniques::*}};
use gem_matter::{Stuff, bank::{hungers, slops}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Make {
    seed: u32, depth: u8, kind: Weapon, tier: u8, quality: u8, stuff: Stuff, cut: u8, grip: u8, sign: u8, rune: u8, stock: u8, passes: u8, /// One more than the drops a blade that runs is seen with. Nothing for any make that is kept: see `Player::shown`.
    drops: u8,
}
crate::pack::pack!(Make { seed, depth, kind, tier, quality, stuff, cut, grip, sign, rune, stock, passes } anew { drops: 0 });

/// The colour of a power: of its mark in the metal, and of what is seen of it where it works.
pub fn inlaid(v: Verb) -> [u8; 3] {
    match v {
        Verb::Set => [255, 202, 117], Verb::Draw => [103, 207, 247], Verb::Mend => [129, 240, 158],
        Verb::Stoke => [255, 103, 54], Verb::Thrust => [245, 242, 207], Verb::Loose => [202, 157, 255],
    }
}

/// Shares of the plain weapon. Damage alone is in whole blows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub windup: f32, pub recovery: f32, pub reach: f32, pub arc: f32, pub spread: f32, pub recoil: f32,
    pub speed: f32, pub noise: f32, pub wear: f32, pub mass: f32, pub damage: i32,
}
impl Default for Stats {
    fn default() -> Self {
        Self { windup: 1., recovery: 1., reach: 1., arc: 1., spread: 1., recoil: 1., speed: 1., noise: 1., wear: 1., mass: 1., damage: 0 }
    }
}

fn shoots(w: Weapon) -> bool { w.info().balls > 0 || w.uses_shafts() }
/// How long and wide a weapon is in the hand, relative to its pattern.
pub fn proportions(w: Weapon, made: Option<Make>) -> (f32, f32) {
    let (length, width) = made.map_or((1., 1.), |m| {
        let stats = m.stats(w);
        let length = (if shoots(w) { stats.speed } else { stats.reach }).clamp(0.84, 1.18);
        (length * m.grown(), (stats.mass / length).sqrt().clamp(0.83, 1.19))
    });
    match w {
        Weapon::Greatsword => (length * 1.24, width * 1.34),
        Weapon::Maul => (length * 1.22, width * 1.28),
        _ => (length, width),
    }
}
pub const STOCK: [Stuff; 7] = [Stuff::Iron, Stuff::Wood, Stuff::Stone, Stuff::Bone, Stuff::Brick, Stuff::Gem, Stuff::Lightstone];
/// How rare a make is, for whoever shows it. Each has a colour and a word: nobody has to tell them apart by the colour alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade { /// Of a smith's work, 1 to 5.
    Tier(u8), Unique, /// The same, and it wants something for it.
    Cursed }
impl Grade {
    pub fn word(self) -> String { match self { Grade::Tier(n) => format!("Tier {n}"), Grade::Unique => "Unique".into(), Grade::Cursed => "Cursed".into() } }
    /// The same where there is little room.
    pub fn short(self) -> String { if let Grade::Tier(n) = self { format!("T{n}") } else { self.word() } }
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Grade::Tier(0 | 1) => [206, 200, 188], Grade::Tier(2) => [126, 214, 122], Grade::Tier(3) => [112, 176, 255], Grade::Tier(4) => [198, 142, 255], Grade::Tier(_) => [240, 188, 88],
            Grade::Unique => [255, 138, 48], Grade::Cursed => [244, 78, 104],
        }
    }
}
/// How long something that fills is, dry and full, of what the smith made it, and what that adds to a blow, by what it is of.
fn fills(s: Stuff) -> ((f32, f32), (f32, f32)) {
    if hungers(s) { (VOID_SPAN, VOID_HARM) } else if slops(s) { (SLOP_SPAN, SLOP_HARM) } else if s.row().warmth.melts.is_some() { (ICE_SPAN, ICE_HARM) } else { (LEECH_SPAN, LEECH_HARM) }
}
type Rare = (Stuff, Weapon, [u8; 3], &'static str, &'static str);
/// Stock no smith has. Its numbers go on from his, and what is made of it has a name and a look of its own.
const RARE: [Rare; 5] = [
    (Stuff::Blood, Weapon::Sword, [168, 22, 26], "Leech Blade", "It is blood. Every cut that bleeds makes it longer. It dries and shrinks, and water washes it away."),
    (Stuff::Gold, Weapon::Spear, [246, 186, 62], "Lightning Rod", "Any charge in the room goes to its point, in your hand or on the floor. In your hand it burns you too."),
    (Stuff::Ice, Weapon::Pick, [112, 190, 255], "Ice Pick", "It is what it says. Whoever it cuts is cold to the bone. It melts, sooner by a fire, and grows again in the cold and in standing water."),
    (Stuff::Void, Weapon::Knife, [60, 18, 106], "The Lodger", "It lives on what it touches. Fed, it is long, heavy and terrible. In your hand and unfed, it will make do with you. Put it away in time."),
    (Stuff::Quicksilver, Weapon::Greatsword, [204, 216, 236], "The Thermometer", "It goes up and down, and gives no reason. Nobody has swung the same length twice. Do not warm it."),
];
impl Make {
    pub(crate) fn rare(seed: u32, which: usize) -> Self { Self::roll(seed, 1, RARE[which].1).from_stock((STOCK.len() + 1 + which) as u8) }
    fn is_rare(self) -> Option<&'static Rare> { RARE.get((self.stock as usize).wrapping_sub(STOCK.len() + 1)) }
    /// The same as it is seen and swung with only so much of it there, 0 to 1.
    pub(crate) fn filled(self, k: f32) -> Self { Self { drops: 1 + (k * LEECH_HOLDS as f32) as u8, ..self } }
    fn fullness(self) -> Option<f32> { (self.drops > 0).then(|| (self.drops - 1) as f32 / LEECH_HOLDS as f32) }
    fn grown(self) -> f32 { let (dry, full) = fills(self.stuff).0; self.fullness().map_or(1., |k| dry + (full - dry) * k) }
    pub fn grade(self) -> Grade { if self.is_rare().is_none() { Grade::Tier(self.tier) } else if hungers(self.stuff) { Grade::Cursed } else { Grade::Unique } }
    pub(crate) fn from_stock(mut self, stock: u8) -> Self {
        if let Some(&s) = STOCK.get(stock.wrapping_sub(1) as usize) { self.stuff = s; self.stock = stock; }
        if let Some(&(s, w, ..)) = RARE.get((stock as usize).wrapping_sub(STOCK.len() + 1)) && w == self.kind { self.stuff = s; self.stock = stock; }
        self
    }
    pub fn finer(mut self) -> Option<Self> {
        if self.passes >= PASSES || self.quality >= 100 { return None; }
        self.passes += 1;
        self.quality = (self.quality + POLISH).min(100);
        Some(self)
    }
    pub fn roll(seed: u32, depth: usize, w: Weapon) -> Self {
        let depth = depth.clamp(1, ODDS.len()) as u8;
        let mut r = Rng::named(seed ^ w as u32, "smith");
        let roll = r.int(1, 1000);
        let i = ODDS[depth as usize - 1].iter().take_while(|&&n| roll <= n).count();
        let (lo, hi) = MARKS[i];
        let quality = r.int(lo, hi) as u8;
        use Stuff::*;
        let stuff = if r.chance(RARE_STOCK[i]) { *r.pick(&[Gem, Lightstone]) }
            else if matches!(w, Weapon::Bow | Weapon::Staff | Weapon::Crossbow) { *r.pick(&[Wood, Wood, Bone, Iron]) }
            else { *r.pick(&[Bone, Iron, Iron, Stone, Brick]) };
        let cut = r.int(0, CUT.len() as i32 - 1) as u8;
        let grip = r.int(0, GRIP.len() as i32 - 1) as u8;
        let sign = if r.chance(SIGNED[i]) { r.int(1, 4) as u8 } else { 0 };
        let rune = if r.chance(INSCRIBED[i]) { r.int(1, Verb::ALL.len() as i32) as u8 } else { 0 };
        Self { seed, depth, kind: w, tier: i as u8 + 1, quality, stuff, cut, grip, sign, rune, stock: 0, passes: 0, drops: 0 }
    }
    pub fn weapon(self) -> Weapon { self.kind }
    pub fn seed(self) -> u32 { self.seed }
    pub fn tier(self) -> u8 { self.tier }
    pub fn quality(self) -> u8 { self.quality }
    pub fn material(self) -> Stuff { self.stuff }
    pub fn enchant(self) -> u8 { self.rune }
    pub fn set_enchant(&mut self, n: u8) { if n as usize <= Verb::ALL.len() { self.rune = n; } }
    pub fn sane(self, w: Weapon) -> bool {
        if self.passes > PASSES { return false; }
        let mut made = Self::roll(self.seed, self.depth as usize, w).from_stock(self.stock);
        for _ in 0..self.passes { let Some(m) = made.finer() else { return false }; made = m; }
        made.set_enchant(self.rune);
        made == self
    }
    pub fn carried(self) -> String { format!("{:08x}{:02x}{:x}{:x}{:x}{:x}", self.seed, self.kind as u8, self.depth, self.rune, self.stock, self.passes) }
    pub fn read(text: &str) -> Option<Self> {
        if text.len() != 14 || !text.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
        let mark = u64::from_str_radix(text, 16).ok()?;
        let (bits, stock, passes) = (mark >> 8, (mark >> 4 & 15) as u8, (mark & 15) as u8);
        if stock as usize > STOCK.len() + RARE.len() || passes > PASSES { return None; }
        let kind = Weapon::from_index((bits >> 8 & 255) as usize)?;
        let depth = (bits >> 4 & 15) as usize;
        let rune = (bits & 15) as u8;
        if !(1..=ODDS.len()).contains(&depth) || rune as usize > Verb::ALL.len() { return None; }
        let mut made = Self::roll((bits >> 16) as u32, depth, kind).from_stock(stock);
        if made.stock != stock { return None; }
        for _ in 0..passes { made = made.finer()?; }
        made.set_enchant(rune);
        Some(made)
    }
    pub fn colour(self) -> [u8; 3] { self.is_rare().map_or_else(|| crate::flakes::colour(self.stuff), |r| r.2) }
    pub fn inlay(self) -> [u8; 3] { Verb::ALL.get(self.rune.wrapping_sub(1) as usize).map_or_else(|| self.colour(), |v| inlaid(*v)) }
    pub fn stats(self, w: Weapon) -> Stats {
        let shot = shoots(w);
        let [length, angle, start, end, size, cost] = (if shot { &SHOT } else { &CUT })[self.cut as usize];
        let [lift, turn, sound, kick, aim, strain] = GRIP[self.grip as usize];
        let finish = self.quality as f32 / 100. - 0.5;
        let iron = Stuff::Iron;
        let s = self.stuff;
        // A light stone lifts the pack. It still takes a push to start it moving.
        let load = |ratio: f32| size * (1. + SHARE * (ratio - 1.));
        let inertia = load(s.heft() / iron.heft());
        let row = s.row();
        let split = if row.cracks > 0 { SPLIT } else { 0. };
        let flex = (s.bears().pulled / iron.bears().pulled).sqrt();
        let wear = (1. + split + STRAIN * (1. - flex) - FINISH * finish) * strain;
        let mut a = Stats {
            mass: load(s.weighs() / iron.weighs()),
            windup: start * lift * (1. + SWING * (inertia - 1.) - FIT * finish),
            recovery: end * turn * (1. + RETURN * (inertia - 1.) - FIT * finish),
            noise: sound * (1. + RING * (inertia - 1.)),
            wear, ..Stats::default()
        };
        // The balance point trades starting time for the time it takes to bring the weapon back.
        let balance = (self.seed.rotate_left(13) as f32 / u32::MAX as f32 * 2. - 1.) * BALANCE;
        a.windup *= 1. + balance;
        a.recovery *= 1. - balance;
        if shot {
            a.spread = angle * aim * (1. - FIT * finish);
            a.speed = length * (1. + SPEED * finish);
            a.reach = a.speed;
            a.recoil = kick * a.speed / inertia;
            a.noise *= cost;
        } else {
            a.reach = length;
            a.arc = angle;
            a.wear *= cost;
        }
        // A charge of small shot must never earn an extra blow for every pellet.
        if w.info().balls <= 1 && (self.quality >= KEEN || !shot && self.cut == 2) { a.damage = 1; }
        a
    }
    pub fn awake(self, p: &Player) -> bool {
        match self.sign { 1 => p.ether < ETHER_SHOT, 2 => p.lamp_up, 3 => !p.moving, 4 => p.lives == 1, _ => false }
    }
    pub fn in_hand(self, w: Weapon, p: &Player) -> Stats {
        let mut a = self.stats(w);
        if let Some(k) = self.fullness() {
            a.reach *= self.grown();
            let (dry, full) = fills(self.stuff).1;
            a.damage += (dry + (full - dry) * k).floor() as i32;
            if hungers(self.stuff) { a.windup *= 1. + VOID_HEAVY * k; }
        }
        if self.awake(p) {
            match self.sign {
                1 => { a.noise *= HUSH; a.recovery *= HASTE; }
                2 => { a.reach *= STEP; a.noise *= BRIGHT; }
                3 => { a.spread *= AIM; a.arc *= STEP; a.recoil *= AIM; }
                4 => { a.windup *= LAST; a.recovery *= LAST; a.wear *= BRIGHT; }
                _ => {}
            }
        }
        a
    }
    pub fn perk(self) -> &'static str {
        match self.sign {
            1 => "Below a shot of ether it falls quiet and returns fast.",
            2 => "Raise the lamp for more reach and a louder blow.",
            3 if self.kind == Weapon::Bow => "Stand still to steady the shot.",
            3 if shoots(self.kind) => "Stand still to steady the shot and soften the kick.",
            3 => "Stand still to sweep wider.",
            4 => "On your last life it strikes faster and wears faster.",
            _ => "",
        }
    }
    fn pattern(self, w: Weapon) -> &'static str {
        use Weapon::*;
        let names = match w {
            Crossbow => ["long rail", "short stock", "weighted limbs", "bound limbs", "open stock"],
            Bow => ["long limbs", "short limbs", "horn tips", "bound tips", "split limbs"],
            Staff => ["tall crook", "cut haft", "loaded foot", "wide crook", "hollow haft"],
            Flail => ["long chain", "short chain", "loaded head", "forked chain", "open links"],
            Sword | Greatsword | Knife => ["long point", "cut point", "thick spine", "broad edge", "deep fuller"],
            _ if shoots(w) => ["long bore", "cut barrel", "heavy breech", "felt baffles", "fluted barrel"],
            _ => ["long haft", "short haft", "loaded head", "splayed head", "hollow haft"],
        };
        names[self.cut as usize]
    }
    pub fn parts(self, w: Weapon) -> String {
        let grip = ["counterweight", "bare grip", "felt wrap", "riveted grip", "ring grip"][self.grip as usize];
        format!("{} {}, {grip}", self.stuff.row().name, self.pattern(w))
    }
    pub fn name(self, w: Weapon) -> String {
        if let Some(r) = self.is_rare() { return r.3.into(); }
        use Weapon::*;
        let tool = match w {
            Sword => "sword", Spear => "spear", Axe => "axe", Pistol => "flintlock", Blunderbuss => "blunderbuss", Found => "shard",
            Maul => "maul", Greatsword => "greatsword", Bill => "bill", Knife => "knife", Pick => "pick", Staff => "crook",
            Flail => "flail", Bow => "bow", Bailiff => "Bailiff", Surveyor => "Surveyor", Ram => "Ram", Caster => "Glass Clerk", Crossbow => "crossbow",
        };
        let title = match self.sign {
            1 => "Pauper's", 2 => "Lamplighter's", 3 => "Sentry's", 4 => "Widow's",
            _ if shoots(w) => ["Long", "Stub", "Siege", "Hushed", "Swift"][self.cut as usize],
            _ => ["Long", "Short", "Heavy", "Sweeping", "Hollow"][self.cut as usize],
        };
        format!("{title} {} {tool}", self.stuff.row().name)
    }
    pub fn details(self, w: Weapon) -> String {
        let mark = match self.quality { 1..=24 => "Rough", 25..=49 => "Sound", 50..=74 => "Fine", 75..=89 => "Choice", _ => "Masterwork" };
        let a = self.stats(w);
        let shot = shoots(w);
        // Describe the finished piece. A short barrel and a heavy grip can cancel each other out.
        let mut traits = [
            (a.windup, "quick lift", "slow lift"), (a.recovery, "quick return", "slow return"),
            (a.noise, "quiet", "loud"), (a.wear, "lasts well", "wears fast"),
            (a.mass, "light", "heavy"),
            if shot { (a.spread, "tight grouping", "wide scatter") } else { (a.arc.recip(), "wide sweep", "narrow stroke") },
            if shot { (a.speed.recip(), "fast shot", "slow shot") } else { (a.reach.recip(), "long reach", "short reach") },
            if w.info().balls > 0 { (a.recoil, "soft kick", "hard kick") } else { (1., "", "") },
        ];
        traits.sort_by(|a, b| a.0.against(&b.0));
        let mut line = format!("{mark} {}/100.", self.quality);
        if a.damage > 0 { line.push_str(" Hits hard."); }
        let mut trade = Vec::new();
        if traits[0].0 < 1. { trade.push(traits[0].1); }
        if traits[7].0 > 1. { trade.push(traits[7].2); }
        if !trade.is_empty() {
            let mut words = trade.join(", ");
            words[..1].make_ascii_uppercase();
            line.push_str(&format!(" {words}."));
        }
        if let Some(verb) = Verb::ALL.get(self.rune.wrapping_sub(1) as usize) { line.push_str(&format!(" {verb:?} on impact.")); }
        if let Some(r) = self.is_rare() { line.push(' '); line.push_str(r.4); }
        if self.sign != 0 { line.push(' '); line.push_str(self.perk()); }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, World};

    #[test]
    fn the_bench_can_change_the_stroke_but_not_the_smiths_work() {
        for &w in Weapon::ALL {
            for seed in [0, 7, 17, u32::MAX] {
                let plain = Make::roll(seed, 1, w);
                let mut m = plain;
                for rune in 0..=Verb::ALL.len() as u8 {
                    m.set_enchant(rune);
                    assert!(m.sane(w));
                    assert_eq!(m.enchant(), rune);
                    assert_eq!(m.stats(w), plain.stats(w));
                    assert_eq!(Make::read(&m.carried()), Some(m));
                    assert_eq!(m.seed(), seed);
                }
                m.quality = 0;
                assert!(!m.sane(w));
            }
        }
        for bad in ["", "busted", "00000000ff1100", "00000000000100", "00000000004f00", "00000000001700", "00000000001004", "000000000010d0", "00000000001090", "0000000000██"] {
            assert_eq!(Make::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_deeper_shop_has_better_odds_but_a_master_can_turn_up_at_the_gate() {
        let mut totals = [0; 3];
        let mut grades = [[0; 5]; 3];
        for seed in 0..4096 {
            for i in 0..3 {
                let m = Make::roll(seed, i + 1, Weapon::Knife);
                totals[i] += m.quality() as u32;
                grades[i][m.tier() as usize - 1] += 1;
                if m.tier() < 4 { assert!(m.perk().is_empty()); }
                if m.tier() == 5 { assert!(!m.perk().is_empty() && m.enchant() > 0); }
            }
        }
        assert!(grades.iter().flatten().all(|n| *n > 0), "{grades:?}");
        assert!(totals[0] < totals[1] && totals[1] < totals[2], "{totals:?}");
    }

    #[test]
    fn even_the_lightest_arm_has_weight_and_every_piece_can_be_salvaged() {
        for &w in Weapon::ALL {
            for seed in 0..512 {
                let m = Make::roll(seed, 3, w);
                let a = m.stats(w);
                assert!(m.material().hone().is_some() && m.sane(w), "{m:?}");
                assert!(m.name(w).contains(m.material().row().name));
                assert!([a.windup, a.recovery, a.mass, a.wear, a.noise, a.speed, a.recoil, a.spread, a.reach, a.arc]
                    .iter().all(|v| *v > 0. && v.is_finite()), "{m:?} {a:?}");
                assert!(a.speed <= 1.37 && a.reach * STEP <= 1.63 && (0..=1).contains(&a.damage), "{m:?} {a:?}");
                if w.info().balls > 1 { assert_eq!(a.damage, 0); }
            }
        }
    }

    #[test]
    fn the_same_bow_can_fall_quiet_when_the_last_charge_of_ether_is_gone() {
        let w = Weapon::Bow;
        let m = (0..4096).map(|seed| Make::roll(seed, 3, w)).find(|m| m.sign == 1).unwrap();
        let mut world = World::new(11, Delver::ALL[0]);
        let p = &mut world.player;
        p.ether = ETHER_SHOT;
        let full = m.in_hand(w, p);
        assert_eq!(full, m.stats(w));
        p.ether = 0.;
        let empty = m.in_hand(w, p);
        assert!(empty.noise < full.noise && empty.recovery < full.recovery && empty.mass == full.mass);
    }
}
