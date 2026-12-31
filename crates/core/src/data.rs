//! What there is: weapons, items, relics, delvers, deeds. Tables, not behaviour.

use gem_matter::same::Alike;
use crate::powers::Power;
use crate::rng::Rng;
use crate::state::Lore;
use gem_matter::Stuff;

/// Declares a fieldless enum with `ALL` and `from_index`, so tables and saves can use plain numbers.
macro_rules! ids {
    ($old:expr; $(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident),+ $(,)? }) => {
        $(#[$m])* #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        pub enum $name { $($(#[$vm])* $v),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),+];
            pub fn from_index(i: usize) -> Option<$name> { Self::ALL.get(i).copied() }
        }
        crate::pack::pack_all!($name, $old);
    };
    ($($all:tt)*) => { ids!(usize::MAX; $($all)*); };
}

// ---------------------------------------------------------------- weapons
ids!(Weapon::Caster as usize + 1; #[derive(Default)] Weapon { #[default] Sword, Spear, Axe, Pistol, Blunderbuss,
    /// Whatever was taken up off the floor. What it is good for comes out of its grains: see `crate::takes`.
    Found,
    Maul, Greatsword, Bill, Knife, Pick, Staff, Flail, Bow, Bailiff, Surveyor, Ram, Caster, Crossbow });
#[derive(Clone, Copy, Debug)]
pub struct WeaponInfo { pub name: &'static str, pub damage: i32, pub reach: f32, /// Half-angle in degrees.
    pub arc: f32, pub windup: f32, pub recovery: f32, pub price: i32, pub blurb: &'static str,
    /// 0 for a blade. Otherwise lead balls per pull, `damage` each, spread over `arc`, out to `reach`; each pull burns one charge.
    pub balls: u32, /// How far the use of it is heard.
    pub noise: f32 }
impl Weapon {
    /// The ordinary stock of the old shops, in the order the floors draw it.
    pub const MADE: &'static [Weapon] = &[Weapon::Sword, Weapon::Spear, Weapon::Axe, Weapon::Pistol, Weapon::Blunderbuss];
    /// Ranged arms that draw from the recoverable shaft pouch, rather than powder.
    pub fn uses_shafts(self) -> bool { matches!(self, Self::Bow | Self::Crossbow) }
    pub fn info(self) -> &'static WeaponInfo {
        const T: [WeaponInfo; Weapon::ALL.len()] = [
            WeaponInfo { name: "Iron sword", damage: 2, reach: 1.9, arc: 60., windup: 0.23, recovery: 0.41, price: 3, blurb: "A balanced blade.", balls: 0, noise: 5. },
            WeaponInfo { name: "Watchman's spear", damage: 2, reach: 2.9, arc: 26., windup: 0.2, recovery: 0.62, price: 4, blurb: "Long reach, narrow thrust.", balls: 0, noise: 5. },
            WeaponInfo { name: "Executioner's axe", damage: 4, reach: 1.8, arc: 80., windup: 0.32, recovery: 0.95, price: 5, blurb: "A broad swing, slow to recover.", balls: 0, noise: 6. },
            WeaponInfo { name: "Flintlock", damage: 4, reach: 16., arc: 0.6, windup: 0.05, recovery: 1.1, price: 3, blurb: "One ball, straight. Everything hears it.", balls: 1, noise: 26. },
            WeaponInfo { name: "Blunderbuss", damage: 2, reach: 8., arc: 9., windup: 0.07, recovery: 1.7, price: 5, blurb: "Seven balls and no manners.", balls: 7, noise: 34. },
            WeaponInfo { name: "Something found", damage: 1, reach: 1.3, arc: 60., windup: 0.14, recovery: 0.5, price: 0, blurb: "It lay about.", balls: 0, noise: 5. },
            WeaponInfo { name: "Quarry maul", damage: 2, reach: 1.55, arc: 48.0, windup: 0.34, recovery: 0.48, price: 4, blurb: "Drive a loose stone up on the return.", balls: 0, noise: 8.0 },
            WeaponInfo { name: "Greatsword", damage: 2, reach: 1.7, arc: 21.0, windup: 0.2, recovery: 0.55, price: 4, blurb: "Thrust in a doorway. Take a long cut in the open.", balls: 0, noise: 6.0 },
            WeaponInfo { name: "Hooked bill", damage: 2, reach: 2.4, arc: 32.0, windup: 0.23, recovery: 0.69, price: 3, blurb: "Catch a rim and haul it close.", balls: 0, noise: 5.0 },
            WeaponInfo { name: "Seam knife", damage: 1, reach: 1.05, arc: 19.0, windup: 0.08, recovery: 0.3, price: 2, blurb: "Slip a point under a loose plate.", balls: 0, noise: 2.0 },
            WeaponInfo { name: "War pick", damage: 2, reach: 1.55, arc: 28.0, windup: 0.26, recovery: 0.7, price: 3, blurb: "Open a small hole and prise it wider.", balls: 0, noise: 6.0 },
            WeaponInfo { name: "Ferryman's crook", damage: 1, reach: 2.2, arc: 28.0, windup: 0.2, recovery: 0.48, price: 3, blurb: "Work the fitted runes or turn the haft.", balls: 0, noise: 4.0 },
            WeaponInfo { name: "Chain flail", damage: 3, reach: 2.1, arc: 61.0, windup: 0.38, recovery: 0.77, price: 4, blurb: "Cast the head over a guard.", balls: 0, noise: 7.0 },
            WeaponInfo { name: "Short bow", damage: 1, reach: 12.0, arc: 1.0, windup: 0.08, recovery: 0.45, price: 3, blurb: "Draw and loose a shaft. Choose a head first.", balls: 0, noise: 3.0 },
            WeaponInfo { name: "The Bailiff", damage: 3, reach: 11.0, arc: 1.0, windup: 0.05, recovery: 0.3, price: 4, blurb: "Two chambers. Load each in its turn.", balls: 1, noise: 25.0 },
            WeaponInfo { name: "The Surveyor", damage: 5, reach: 20.0, arc: 0.25, windup: 0.65, recovery: 1.65, price: 5, blurb: "Set the long gun against a rest.", balls: 1, noise: 32.0 },
            WeaponInfo { name: "The Ram", damage: 1, reach: 10.0, arc: 2.0, windup: 0.25, recovery: 1.75, price: 4, blurb: "Send a stone rolling along the floor.", balls: 1, noise: 30.0 },
            WeaponInfo { name: "Glass Clerk", damage: 1, reach: 10.0, arc: 1.0, windup: 0.12, recovery: 1.45, price: 3, blurb: "Break a filled bulb where it strikes.", balls: 1, noise: 21.0 },
            WeaponInfo { name: "Guard crossbow", damage: 4, reach: 15., arc: 0.45, windup: 0.04, recovery: 0.29, price: 4, blurb: "Two hands. Press attack to load a bolt. Press again to fire.", balls: 0, noise: 5.0 },
        ];
        &T[self as usize]
    }
}

// ------------------------------------------------------------------ items
ids!(Item::Bomb as usize + 1; Item { Healing, Swiftness, Dread, Mire, Mapping, Banish, Avarice, Gloom, Echoes, Snare, Rattle, Wardstone, Bomb, ThrowingStar });
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family { Potion, Scroll, Device, Bomb, Throw }
pub struct ItemInfo { pub name: &'static str, pub family: Family, pub cruel: bool, pub blurb: &'static str }
impl Item {
    /// What runs out of a flask that is broken.
    pub fn holds(self) -> Option<gem_matter::Stuff> {
        use gem_matter::Stuff::*;
        match self { Item::Healing => Some(Balm), Item::Swiftness => Some(Quicksilver), Item::Dread => Some(Venom), Item::Mire => Some(Tallow), _ => None }
    }
    pub fn info(self) -> &'static ItemInfo {
        use Family::*;
        const fn i(name: &'static str, family: Family, cruel: bool, blurb: &'static str) -> ItemInfo { ItemInfo { name, family, cruel, blurb } }
        const T: [ItemInfo; Item::ALL.len()] = [
            i("Potion of Healing", Potion, false, "Restores life."),
            i("Potion of Swiftness", Potion, false, "Half again as fast, for a while."),
            i("Potion of Dread", Potion, true, "The floor stirs, but the Warden walks off after something else."),
            i("Potion of Mire", Potion, true, "Heavy legs. Quiet ones, too."),
            i("Scroll of Mapping", Scroll, false, "The whole floor appears on your map."),
            i("Scroll of Banishment", Scroll, false, "Throws the Warden to the far side of the floor, calmer."),
            i("Scroll of Avarice", Scroll, false, "Gems, and the floor notices."),
            i("Scroll of Gloom", Scroll, true, "Your map and lantern go dark. A brazier clears it."),
            i("Scroll of Echoes", Scroll, false, "Something clatters far away, and the Warden goes to find it."),
            i("Wire Snare", Device, false, "Set where you stand. It wounds and holds what walks into it, or opens a vault, once."),
            i("Knot of Loose Iron", Device, true, "Lands loudly, and tells the floor exactly where it is."),
            i("Ward Stone", Device, false, "Keeps the Warden out of a room for half a minute."),
            i("Black Powder Bomb", Bomb, false, "Three seconds. It opens cracked walls and vaults, and brings a Keeper to one knee."),
            i("Throwing Star", Throw, false, "Flick it toward the point you aim at. Pick it up where it lands."),
        ];
        &T[self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Charge { Blessed, #[default] Plain, Cursed }
crate::pack::pack_enum!(Charge { Blessed, Plain, Cursed });
impl Charge {
    pub fn word(self) -> &'static str { match self { Charge::Blessed => "blessed", Charge::Plain => "", Charge::Cursed => "cursed" } }
    pub fn lifted(self) -> Charge { if self == Charge::Cursed { Charge::Plain } else { Charge::Blessed } }
    pub fn scale(self) -> f32 { match self { Charge::Blessed => 1.5, Charge::Plain => 1., Charge::Cursed => 0.5 } }
}

/// Which look means which item, and which kinds are blessed or cursed, for one run.
pub fn lore_for(seed: u32) -> Lore {
    let mut rng = Rng::named(seed, "lore");
    let mut potions = [("a cloudy potion", 0u8), ("an amber potion", 1), ("an inky potion", 2), ("a green potion", 3)];
    let mut scrolls = ["KHOR VELUM", "ASHEN MARK", "TWO CROWS", "NINE NAILS", "HOLLOW BELL"];
    let mut devices = ["a coil of black wire", "a knotted leather pouch", "a chalk-marked stone"];
    rng.shuffle(&mut potions);
    rng.shuffle(&mut scrolls);
    rng.shuffle(&mut devices);
    let (mut p, mut s, mut d) = (0, 0, 0);
    let mut lore = Lore::default();
    for item in Item::ALL {
        let (look, tint) = match item.info().family {
            Family::Potion => { p += 1; (potions[p - 1].0.to_string(), potions[p - 1].1) }
            Family::Scroll => { s += 1; (format!("a scroll marked {}", scrolls[s - 1]), 0) }
            Family::Device => { d += 1; (devices[d - 1].to_string(), 0) }
            Family::Bomb => ("a bomb".to_string(), 0),
            Family::Throw => ("a throwing star".to_string(), 0),
        };
        lore.unknown.push(look);
        lore.tint.push(tint);
        let charge = if item.info().family == Family::Throw {
            Charge::Plain
        } else {
            let r = rng.unit();
            if r < 0.2 { Charge::Blessed } else if r < 0.4 { Charge::Cursed } else { Charge::Plain }
        };
        lore.charge.push(charge);
    }
    lore
}

/// A quarter of what is down there is a bad idea, and less of it the deeper you are.
pub fn roll_item(rng: &mut Rng, floor: u32) -> Item {
    let cruel = rng.unit() < (0.3 - floor as f32 * 0.05).larger(0.12);
    let pool: Vec<Item> = Item::ALL.iter().copied().filter(|i| i.info().family != Family::Throw && i.info().cruel == cruel).collect();
    *rng.pick(&pool)
}

// ----------------------------------------------------------------- relics
ids!(Relic { Chit, Hook, Glove, Flint, Cant, Cut });
pub struct RelicInfo { pub name: &'static str, pub price: i32, pub blurb: &'static str }
impl Relic {
    pub fn info(self) -> &'static RelicInfo {
        const T: [RelicInfo; 6] = [
            RelicInfo { name: "Assayer's Chit", price: 2, blurb: "Every chest gives up a second thing." },
            RelicInfo { name: "Gleaner's Hook", price: 2, blurb: "An edge or a dip lasts twice as long, and a mend takes half." },
            RelicInfo { name: "Drowned Man's Boot", price: 3, blurb: "Water freezes where you tread, and you slide on it. Your kick is cold: it douses fire and turns iron brittle." },
            RelicInfo { name: "Flint Pommel", price: 3, blurb: "Striking iron, or harder, throws a spark. Mind your own feet." },
            RelicInfo { name: "Cutter's Cant", price: 4, blurb: "The shop shows you the third thing it was hiding." },
            RelicInfo { name: "Company Seal", price: 4, blurb: "Your iron key survives the lock." },
        ];
        &T[self as usize]
    }
}
// Two relics make a pair, and a pair does a third thing nobody can buy.
ids!(Pair { ColdIron, FullCount, BooksBalance });
impl Pair {
    pub fn of(self) -> [Relic; 2] { match self { Pair::ColdIron => [Relic::Glove, Relic::Flint], Pair::FullCount => [Relic::Chit, Relic::Hook], Pair::BooksBalance => [Relic::Cant, Relic::Cut] } }
    pub fn name(self) -> &'static str { ["Cold Iron", "The Full Count", "The Books Balance"][self as usize] }
    pub fn blurb(self) -> &'static str {
        ["What is brittle with cold flies apart under your spark.", "Every chest also holds an edge of what you have least of.", "Once a run, the shop takes your iron key instead of gems."][self as usize]
    }
    pub fn held(self, relics: &[Relic]) -> bool { self.of().iter().all(|r| relics.contains(r)) }
}
/// Shuffled whole and filtered after, so buying one never rearranges the others.
pub fn shop_relics(seed: u32, floor: u32, held: &[Relic]) -> Vec<Relic> {
    let mut order = Relic::ALL.to_vec();
    Rng::named(seed, &format!("shop{floor}")).shuffle(&mut order);
    order.retain(|r| !held.contains(r));
    order.truncate(if held.contains(&Relic::Cant) { 3 } else { 2 });
    order
}

// ---------------------------------------------------------------- delvers
ids!(#[derive(Default)] Delver { #[default] Vagrant, Robber, Ratcatcher, Courier, Pilgrim });
pub struct DelverInfo {
    pub name: &'static str, pub blurb: &'static str, pub brings: &'static str, pub costs: &'static str,
    pub lives: i32, pub gems: i32, pub relics: &'static [Relic], pub items: &'static [Item], pub slots: usize,
    /// Added to every floor's starting alarm, and what each gem taken adds.
    pub alarm: f32, pub gem_alarm: f32, pub kit: Kit,
}
/// Matter somebody comes down with, or without.
pub struct Kit { /// Bound to the sword; and handfuls in the bag, in grains.
    pub edge: Option<Stuff>, pub store: &'static [(Stuff, u16)], pub power: Power, pub ether: f32, /// The lantern's glass.
    pub cracked: bool }
const PLAIN: Kit = Kit { edge: None, store: &[], power: Power::Set, ether: 0., cracked: false };
impl Delver {
    pub fn info(self) -> &'static DelverInfo {
        const T: [DelverInfo; 5] = [
            DelverInfo { name: "Vagrant", blurb: "An iron sword and room to carry what you find.", brings: "Three lives, sixteen slots, no debts", costs: "Nothing, and nothing extra", lives: 3, gems: 0, relics: &[], items: &[], slots: 16, alarm: 0., gem_alarm: 1., kit: PLAIN },
            DelverInfo { name: "Tomb Robber", blurb: "You have been down here before, and it remembers you.", brings: "A gemstone edge, and splinters for another", costs: "A cracked lantern, and floors already stirring", lives: 3, gems: 0, relics: &[], items: &[], slots: 16, alarm: 1., gem_alarm: 1., kit: Kit { edge: Some(Stuff::Gem), store: &[(Stuff::Gem, 200)], cracked: true, ..PLAIN } },
            DelverInfo { name: "Ratcatcher", blurb: "You know what the wire is for. You have never been good at being hit.", brings: "A snare, a ward stone, every device known", costs: "Two lives instead of three", lives: 2, gems: 0, relics: &[], items: &[Item::Snare, Item::Wardstone], slots: 16, alarm: 0., gem_alarm: 1., kit: PLAIN },
            DelverInfo { name: "Courier", blurb: "Fast hands, small satchel.", brings: "The Cutter’s Cant and a throwing star", costs: "Twelve slots instead of sixteen", lives: 3, gems: 0, relics: &[Relic::Cant], items: &[Item::ThrowingStar], slots: 12, alarm: 0., gem_alarm: 1., kit: PLAIN },
            DelverInfo { name: "Pilgrim", blurb: "You are owed one mistake more than most, and the doors know it.", brings: "Four lives, and Mend: iron and ether for two", costs: "Every gem rouses the floor twice over", lives: 4, gems: 0, relics: &[], items: &[], slots: 16, alarm: 0., gem_alarm: 2., kit: Kit { power: Power::Mend, store: &[(Stuff::Iron, 400)], ether: 40., ..PLAIN } },
        ];
        &T[self as usize]
    }
}

// ------------------------------------------------------------------ deeds
ids!(Deed { Escape, Haul, Routed, Wirework, NotToday, Reclaimed, ShutOut, DarkRunner, Unspent, EveryDelver, ThroughWall, Bombed, LastBreath, Spiked, Slipped, EveryDraught, Crowned,
    Unscathed, ThreeWays, Conductor, Doused, Assayer });
impl Deed {
    /// Whoever it cannot be told without. Until the player has met them it is not told.
    pub fn about(self) -> Option<crate::map::MobKind> {
        use crate::map::MobKind::*;
        match self {
            Deed::Routed | Deed::Wirework | Deed::ShutOut | Deed::Bombed => Some(Warden), Deed::NotToday | Deed::Reclaimed => Some(Cutpurse),
            Deed::Spiked => Some(Harrier), Deed::Slipped => Some(Keeper), Deed::Crowned => Some(Crown), _ => None,
        }
    }
    /// Name, what it is for, and the Steam achievement it reports as.
    pub fn info(self) -> (&'static str, &'static str, &'static str) {
        [
            ("Out", "Climb out of the dungeon with anything at all.", "ESCAPE"),
            ("Worth the Walk", "Get out with fifteen gems or more.", "HAUL_FIFTEEN"),
            ("It Bleeds", "Rout the Warden on the floor's own spikes.", "WARDEN_ROUTED"),
            ("Wire Work", "Catch the Warden in a snare you set yourself.", "SNARE_SPRUNG"),
            ("Not Today", "Catch the Cutpurse with your gem still on it.", "THIEF_CAUGHT"),
            ("Reclaimed", "Walk to the nest and take back what was stolen.", "NEST_EMPTIED"),
            ("Shut Out", "Leave the Warden beating on a door you barred.", "BAR_BROKEN"),
            ("Dark Runner", "Take a whole floor without ever raising the lantern.", "FLOOR_UNLIT"),
            ("Unspent", "Escape without losing a single life.", "NO_LIVES_LOST"),
            ("All Five", "Escape the dungeon as every delver.", "ALL_DELVERS"),
            ("Behind the Wall", "Open a room the map does not show.", "WALL_OPENED"),
            ("Fire and Iron", "Rout the Warden with a bomb.", "WARDEN_BOMBED"),
            ("Last Breath", "Leave a floor while it already knows where you are.", "FLOOR_LAST_BREATH"),
            ("Spiked", "Bring the Harrier down on the floor's own spikes.", "HARRIER_SPIKED"),
            ("Past the Keeper", "Take the last stairs while the Keeper kneels.", "KEEPER_SLIPPED"),
            ("All Draughts Known", "Name every potion and scroll in one run.", "ALL_DRAUGHTS_KNOWN"),
            ("Uncrowned", "Put down the Crown Warden.", "CROWN_BROKEN"),
            ("Not a Scratch", "Put down somebody in armour whom no blade or ball of yours has touched.", "ARMOUR_UNTOUCHED"),
            ("Three Ways", "Bring three different pairs of stuffs together in one fight.", "THREE_MEETINGS"),
            ("Good Conductor", "Strike two at once with one charge through the wet, and not yourself.", "CHARGE_TWO"),
            ("Doused", "Put a fire out with water you let loose.", "FIRE_DOUSED"),
            ("Assayer", "Try six different pairs of stuffs in one run.", "SIX_TRIED"),
        ][self as usize]
    }
}

// ----------------------------------------------------------- the old works
/// What the last shift wrote on the walls, floor by floor and in the order in which it is read: see `WRITTEN`.
pub const WRITINGS: [&str; 20] = [
    // What anybody was told who came to work here.
    "Lift a gem and he knocks once. Lift two and he knocks twice.", "Do not ring it twice.",
    "If the moth finds you, put it down and walk.", "Bar the door behind you. He learns the doors.",
    "Do not settle with the small one. He does not keep books.", "Whatever you find in the dark is still ours.",
    "Two lamps out this week and neither of them mine.",
    // What they counted.
    "I have paid this floor twice and it is still not paid.", "Lamps out: 14. Lamps returned: 3.",
    "Six keys cut. Six locks. One key.", "Owing: 3. Owing: 5. Owing: 7. Owing:",
    "Nine bells. Eight accounted for.", "The third shift will not go below.",
    // What was left of it.
    "Leave the lamp with him. He will not take it from you.", "He knocked seven times. I counted eight. The eighth was under my feet.",
    "Names on this wall: 61. Names off it: 0.", "Nobody told the foreman. Somebody should tell the foreman.",
    "On the books: every man below. Off the books: the man on the stair.", "There is no shift. There has not been a shift for a long time.",
    "We had dug this wall bare. In the morning there was a gem in it.",
];
/// Which of them is the first on each floor.
pub const WRITTEN: [usize; 3] = [0, 7, 13];
/// Each floor's name and the only warning you get, by depth - 1.
pub const FLOOR_LINES: [(&str, &str); 4] = [
    ("The Upper Galleries", "Small rooms, dry timber. It has not noticed you yet."),
    ("The Rootwater Works", "Sentries on posts. Something small that counts your gems."),
    ("The Ember Vault", "Dark, but for the braziers. The last stair has a Keeper."),
    ("The Crown Chamber", "Nothing here to steal but the way out."),
];
