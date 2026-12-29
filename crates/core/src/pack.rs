//! Whatever is in a World as bytes, and back: to the last bit, or not at all. A type is written by naming every field it has,
//! next to where it is declared:
//!
//! ```text
//! pack!(Fire { x, y, heat, fuel });
//! pack!(Pools { w, h, cells, next } anew { rev: 0, of: vec![] });
//! pack!(Lost { id, figure, parts } body { body: Some(*figure) });
//! ```
//!
//! What follows `anew` is not written, and is made again: say there how, and in a comment why that loses nothing. A field in
//! neither list does not compile, so nobody can add one to the world and forget the save. `pack_enum!` does the same for the
//! names of an enum, with what they carry. `shape` is a number for all those names together: two builds with the same one can
//! read each other's bytes, and any others cannot.
//!
//! # Bringing something new into the world
//!
//! The compiler asks: "pattern does not mention field `soul`" at a `pack!` line, or "`Pack` is not implemented for `Hoard`". It may
//! only say "pattern requires `..` due to inaccessible fields", at a list of names under a struct: one is missing from that
//! list. Never put the `..` there that it proposes, or the field is lost with every save. Then:
//!
//! 1. *A field.* Put its name in the `pack!` line under the struct, in the first braces. Only what can be worked out exactly
//!    again goes after `anew`: scratch, a map of something else that is written, the `rev` that whoever draws goes by. If it needs
//!    the rest of the world for that, begin it empty there and fill it in `World::save_again` (`whole.rs`).
//! 2. *A plain type.* One line under it, in its own file:
//!    ```text
//!    pub struct Store { pub gate: usize, pub stuff: Stuff, pub left: f32, pub from: Option<f32> }
//!    crate::pack::pack!(Store { gate, stuff, left, from });
//!    ```
//! 3. *A type with private fields.* The same line, private fields and all. It has to stand in the module of the type, which is
//!    why it does not stand here:
//!    ```text
//!    pub struct Rife { burns: Vec<usize>, wet: Option<Vec<usize>>, doors: Vec<usize>, lit: usize, said: f32 }
//!    crate::pack::pack!(Rife { burns, wet, doors, lit, said });
//!    ```
//!    One without names for its fields gets them there: `pack_tuple!(Blend 0 a);`, or `0 a 1 b` for two.
//! 4. *An enum.* Every name, and a letter for each thing it carries. One that carries nothing and has a list `ALL` of its names
//!    in their order needs only `pack_all!(Power);`. One that leaves any out, or has them in another order, is written out:
//!    ```text
//!    pub enum What { Gem, Key, Item(i32), Slip(usize), Bones }
//!    crate::pack::pack_enum!(What { Gem, Key, Item(n), Slip(n), Bones });
//!    ```
//! 5. *A body in a new place.* Of a body only what is not as it was made is written, so whoever reads it has to know whose it is.
//!    Say so out of the other fields, which are there as references. If that takes the floor, it is `pack_on!`, and whoever holds
//!    it lists it after `on floor` (the world) or `with` (see `Building`). If the figure is beside it, `(Figure, Body)` will do.
//!    ```text
//!    crate::pack::pack!(Lost { id, figure, parts, at } body { body: Some(*figure) });
//!    crate::pack::pack_on!(Prop on floor { thing, holds, left } body { body: stood(floor, thing) });
//!    ```
//! 6. *A number of something.* The compiler does not know that `gate` is one of the floor's things. If it does not have to be, a
//!    save somebody has made up falls over on it: add its range to `World::save_sane` (`whole.rs`), with those of its kind. Lists
//!    that have one entry for each tile, door or room have their length looked at there too. Allow all that can happen in play:
//!    a save that is refused is a run that is gone.
//!    ```text
//!    yes(self.stores.iter().all(|s| s.gate < things))?;
//!    ```
//! 7. In `tests/save.rs`, a set-up in `nothing_is_forgotten` with the new thing in the middle of what it does.
//!
//! Nothing else: the shape goes by the names, so a save of the build before gives the start of its floor by itself. It does not
//! go by meaning. If a field keeps its name and type and means something else now, change the name.

use crate::map::Floor;

/// What is written; and, for whoever looks for what differs between two of them, where each field began.
#[derive(Default)]
pub(crate) struct Out(pub Vec<u8>, pub Option<Vec<(usize, &'static str)>>);
impl Out {
    pub fn mark(&mut self, field: &'static str) { if let Some(m) = &mut self.1 { m.push((self.0.len(), field)); } }
    pub fn byte(&mut self, b: u8) { self.0.push(b); }
    /// Seven bits at a time, the low ones first.
    pub fn count(&mut self, mut n: u64) { while n > 127 { self.byte(n as u8 | 128); n >>= 7; } self.byte(n as u8); }
}
/// What is still to be read; how many bytes of memory it may yet ask for; and whether it is of a blueprint this build does
/// not have.
pub(crate) struct In<'a> { pub left: &'a [u8], room: usize, pub other: bool, pub before_item_use: bool, pub before_traversal: bool, pub before_ranged_arms: bool, pub before_linked_shafts: bool, pub before_mob_drive: bool, /// Two that meet were known by their place in the table.
    pub before_pairs: bool, pub before_mob_rejoin: bool, /// Nothing that breaks small hung in the air.
    pub before_dust: bool, /// No staff gathered for a stroke.
    pub before_gathers: bool, /// A slime was one stiff body, and no body knew the side it goes round by or how its limbs were seen.
    pub before_clump: bool, /// No run held one of a kind, and no blade was hungry.
    pub before_gifts: bool }
impl<'a> In<'a> {
    /// A world takes a few of these sixty-four million bytes. What asks for more is not one.
    pub fn new(left: &'a [u8]) -> In<'a> { In { left, room: 64 << 20, other: false, before_item_use: false, before_traversal: false, before_ranged_arms: false, before_linked_shafts: false, before_mob_drive: false, before_pairs: false, before_mob_rejoin: false, before_dust: false, before_gathers: false, before_clump: false, before_gifts: false } }
    fn spend(&mut self, n: usize) -> Option<()> { self.room = self.room.checked_sub(n)?; Some(()) }
}
impl In<'_> {
    pub fn some<const N: usize>(&mut self) -> Option<[u8; N]> { let (a, rest) = self.left.split_first_chunk::<N>()?; self.left = rest; Some(*a) }
    pub fn byte(&mut self) -> Option<u8> { self.some::<1>().map(|b| b[0]) }
    pub fn count(&mut self) -> Option<u64> {
        let mut n = 0;
        for k in 0..10 { let b = self.byte()?; n |= ((b & 127) as u64) << (k * 7); if b < 128 { return Some(n); } }
        None
    }
    /// How many of something follow.
    pub fn many<T>(&mut self) -> Option<usize> { let n = usize::try_from(self.count()?).ok()?; self.spend(n.checked_mul(size_of::<T>().max(1))?)?; Some(n) }
}

/// So few are written one after another.
const FEW: usize = 8;
/// The same field of many things, one after another. If each takes as many bytes, all their first bytes come first, then all
/// their second, and where those are all the same it is said once: that is what makes a floor of grains small.
pub(crate) fn column<'a, T: Pack + 'a>(all: impl Iterator<Item = &'a T>, o: &mut Out) {
    let (mut t, mut n, mut wide, mut even) = (Out::default(), 0, 0, true);
    for a in all { let from = t.0.len(); a.put(&mut t); let w = t.0.len() - from; if n == 0 { wide = w; } even &= w == wide; n += 1; }
    if n < FEW { return o.0.extend(t.0); }
    if !even || wide == 0 || wide > 255 { o.byte(0); return o.0.extend(t.0); }
    o.byte(wide as u8);
    for k in 0..wide {
        let same = t.0.iter().skip(k).step_by(wide).all(|b| *b == t.0[k]);
        o.byte(same as u8);
        if same { o.byte(t.0[k]); } else { o.0.extend(t.0.iter().skip(k).step_by(wide)); }
    }
}
/// `n` of them back.
pub(crate) fn columns<T: Pack>(n: usize, i: &mut In) -> Option<Vec<T>> {
    let wide = if n < FEW { 0 } else { i.byte()? as usize };
    if wide == 0 { return (0..n).map(|_| T::get(i)).collect(); }
    i.spend(n.checked_mul(wide)?)?;
    let mut t = vec![0; n * wide];
    for k in 0..wide {
        if bool::get(i)? { let b = i.byte()?; t.iter_mut().skip(k).step_by(wide).for_each(|a| *a = b); }
        else { let (a, rest) = i.left.split_at_checked(n)?; i.left = rest; t.iter_mut().skip(k).step_by(wide).zip(a).for_each(|(t, a)| *t = *a); }
    }
    let mut each = In { left: &t, room: i.room, other: false, before_item_use: i.before_item_use, before_traversal: i.before_traversal, before_ranged_arms: i.before_ranged_arms, before_linked_shafts: i.before_linked_shafts, before_mob_drive: i.before_mob_drive, before_pairs: i.before_pairs, before_mob_rejoin: i.before_mob_rejoin, before_dust: i.before_dust, before_gathers: i.before_gathers, before_clump: i.before_clump, before_gifts: i.before_gifts };
    let all = (0..n).map(|_| T::get(&mut each)).collect::<Option<Vec<T>>>()?;
    i.room = each.room;
    each.left.is_empty().then_some(all)
}

/// How many figures there were before weapons could be put together. Every older shape counts to here, and not to the end of the list.
const UNWROUGHT: usize = Figure::Creel as usize + 1;

/// The names of everything that has been written, in the order it is.
pub(crate) struct Shape { hash: u64, seen: Vec<&'static str>, before_item_use: bool, before_traversal: bool, before_ranged_arms: bool, figures: usize, linked_shafts: bool, before_mob_drive: bool, before_pairs: bool, before_mob_rejoin: bool, before_dust: bool, before_gathers: bool, before_clump: bool, before_gifts: bool }
impl Shape {
    pub fn of<T: Pack>() -> u64 { Self::layout::<T>(false, false, false, Figure::ALL.len(), true, false, false, false, false, false, false, false) }
    /// The shape before a run could hold one of a kind and a blade be hungry, with everything else as it is.
    pub fn ungifted<T: Pack>() -> u64 { Self::layout::<T>(false, false, false, Figure::ALL.len(), true, false, false, false, false, false, false, true) }
    /// The shape before a slime was made of lumps and a body knew the side it goes round by, with everything else as it is.
    pub fn unclumped<T: Pack>() -> u64 { Self::layout::<T>(false, false, false, Figure::ALL.len(), true, false, false, false, false, false, true, true) }
    /// The shape before a staff gathered for its strokes, with everything else as it is.
    pub fn ungathered<T: Pack>() -> u64 { Self::layout::<T>(false, false, false, Figure::ALL.len(), true, false, false, false, false, true, true, true) }
    /// The shape before dust hung in the air, with everything else as it is.
    pub fn dustless<T: Pack>() -> u64 { Self::layout::<T>(false, false, false, Figure::ALL.len(), true, false, false, false, true, true, true, true) }
    /// The shape before a piece of a creature knew which other it makes for, a door opened either way and a held blow had a side, with everything else as it is.
    pub fn unjoined<T: Pack>() -> u64 { Self::layout::<T>(false, false, false, Figure::ALL.len(), true, false, false, true, true, true, true, true) }
    /// The shape before weapons could be put together. What is written has not changed for that: there is a figure more.
    pub fn unwrought<T: Pack>() -> u64 { Self::layout::<T>(false, false, false, UNWROUGHT, true, false, false, true, true, true, true, true) }
    /// The shape while two that meet were known by their place in the table, with everything else as it is.
    pub fn placed<T: Pack>() -> u64 { Self::layout::<T>(false, false, false, UNWROUGHT, true, false, true, true, true, true, true, true) }
    /// The shape before what drives a creature was written, with everything else as it is.
    pub fn undriven<T: Pack>() -> u64 { Self::layout::<T>(false, false, false, UNWROUGHT, true, true, true, true, true, true, true, true) }
    pub fn version<T: Pack>(before_item_use: bool, before_traversal: bool, before_ranged_arms: bool) -> u64 {
        Self::version_with_figures::<T>(before_item_use, before_traversal, before_ranged_arms, UNWROUGHT)
    }
    /// An appended figure changes the shape, with the old addresses and payload still readable.
    pub fn version_with_figures<T: Pack>(before_item_use: bool, before_traversal: bool, before_ranged_arms: bool, figures: usize) -> u64 {
        Self::layout::<T>(before_item_use, before_traversal, before_ranged_arms, figures, false, true, true, true, true, true, true, true)
    }
    fn layout<T: Pack>(before_item_use: bool, before_traversal: bool, before_ranged_arms: bool, figures: usize, linked_shafts: bool, before_mob_drive: bool, before_pairs: bool, before_mob_rejoin: bool, before_dust: bool, before_gathers: bool, before_clump: bool, before_gifts: bool) -> u64 {
        let mut s = Shape { hash: 0xcbf2_9ce4_8422_2325, seen: vec![], before_item_use, before_traversal, before_ranged_arms, figures, linked_shafts, before_mob_drive, before_pairs, before_mob_rejoin, before_dust, before_gathers, before_clump, before_gifts };
        T::shape(&mut s);
        s.hash
    }
    pub fn has_linked_shafts(&self) -> bool { self.linked_shafts }
    pub fn has_ranged_arms(&self) -> bool { !self.before_ranged_arms }
    pub fn has_traversal(&self) -> bool { !self.before_traversal }
    pub fn has_item_use(&self) -> bool { !self.before_item_use }
    pub fn has_mob_drive(&self) -> bool { !self.before_mob_drive }
    pub fn has_pairs(&self) -> bool { !self.before_pairs }
    pub fn has_mob_rejoin(&self) -> bool { !self.before_mob_rejoin }
    pub fn has_dust(&self) -> bool { !self.before_dust }
    pub fn has_gathers(&self) -> bool { !self.before_gathers }
    pub fn has_clump(&self) -> bool { !self.before_clump }
    pub fn has_gifts(&self) -> bool { !self.before_gifts }
    pub fn say(&mut self, text: &str) { for b in text.bytes().chain([0]) { self.hash = (self.hash ^ b as u64).wrapping_mul(0x100_0000_01b3); } }
    /// A type with a name. Its insides are only gone through once.
    pub fn named(&mut self, name: &'static str, inside: impl FnOnce(&mut Shape)) { self.say(name); if !self.seen.contains(&name) { self.seen.push(name); inside(self); } }
    /// The shape of a field, found by looking at it.
    pub fn field<T, F: Pack>(&mut self, _: impl Fn(&T) -> &F) { F::shape(self); }
    /// The same of what an enum carries, found by making one.
    pub fn carries<A: Pack, T>(&mut self, _: impl Fn(A) -> T) { A::shape(self); }
    pub fn field_on<T, F: PackOn>(&mut self, _: impl Fn(&T) -> &F) { F::shape_on(self); }
}

pub(crate) trait Pack: Sized {
    fn put(&self, o: &mut Out);
    /// None when the bytes are not what `put` wrote.
    fn get(i: &mut In) -> Option<Self>;
    fn shape(s: &mut Shape);
    /// Many of them, whose number is known; and back.
    fn put_all(all: &[Self], o: &mut Out) { column(all.iter(), o); }
    fn get_all(n: usize, i: &mut In) -> Option<Vec<Self>> { columns(n, i) }
}
/// The same for what cannot be read without the floor it is on.
pub(crate) trait PackOn: Sized {
    fn put_on(&self, floor: &Floor, o: &mut Out);
    fn get_on(floor: &Floor, i: &mut In) -> Option<Self>;
    fn shape_on(s: &mut Shape);
}

/// What can be written a field at a time, and gives the same bytes as `put`.
pub(crate) trait Parts {
    fn names(&self) -> &'static [&'static str];
    fn part(&self, k: usize, o: &mut Out);
}
/// A struct, field by field. See the top of this file.
macro_rules! pack {
    ($t:ident { $($f:ident),* $(,)? } $(item_use { $new:ident })? $(traversal { $motion:ident })? $(linked_shafts { $flights:ident })? $(sided { $away:ident })? $(gathers { $gather:ident })? $(rounds { $($round:ident),+ })? $(gifts { $gift:ident })? $(anew { $($g:ident: $e:expr),* $(,)? })?) => {
        impl $crate::pack::Parts for $t {
            fn names(&self) -> &'static [&'static str] { &[$(stringify!($f),)* $(stringify!($new),)? $(stringify!($motion),)? $(stringify!($flights),)? $(stringify!($away),)? $(stringify!($gather),)? $($(stringify!($round),)+)? $(stringify!($gift),)?] }
            #[allow(unused)]
            fn part(&self, k: usize, o: &mut $crate::pack::Out) { let mut n = 0; $(if n == k { return $crate::pack::Pack::put(&self.$f, o); } n += 1;)* $(if n == k { return $crate::pack::Pack::put(&self.$new, o); } n += 1;)? $(if n == k { return $crate::pack::Pack::put(&self.$motion, o); } n += 1;)? $(if n == k { return $crate::pack::Pack::put(&self.$flights, o); } n += 1;)? $(if n == k { return $crate::pack::Pack::put(&self.$away, o); } n += 1;)? $(if n == k { return $crate::pack::Pack::put(&self.$gather, o); } n += 1;)? $($(if n == k { return $crate::pack::Pack::put(&self.$round, o); } n += 1;)+)? $(if n == k { $crate::pack::Pack::put(&self.$gift, o); })? }
        }
        #[allow(unused_variables)]
        impl $crate::pack::Pack for $t {
            fn put(&self, o: &mut $crate::pack::Out) {
                let $t { $($f,)* $($new,)? $($motion,)? $($flights,)? $($away,)? $($gather,)? $($($round,)+)? $($gift,)? $($($g: _,)*)? } = self;
                $(o.mark(stringify!($t.$f)); $crate::pack::Pack::put($f, o);)*
                $(o.mark(stringify!($t.$new)); $crate::pack::Pack::put($new, o);)?
                $(o.mark(stringify!($t.$motion)); $crate::pack::Pack::put($motion, o);)?
                $(o.mark(stringify!($t.$flights)); $crate::pack::Pack::put($flights, o);)?
                $(o.mark(stringify!($t.$away)); $crate::pack::Pack::put($away, o);)?
                $(o.mark(stringify!($t.$gather)); $crate::pack::Pack::put($gather, o);)?
                $($(o.mark(stringify!($t.$round)); $crate::pack::Pack::put($round, o);)+)?
                $(o.mark(stringify!($t.$gift)); $crate::pack::Pack::put($gift, o);)?
            }
            fn get(i: &mut $crate::pack::In) -> Option<$t> {
                Some($t { $($f: $crate::pack::Pack::get(i)?,)* $($new: if i.before_item_use { Default::default() } else { $crate::pack::Pack::get(i)? },)? $($motion: if i.before_traversal { Default::default() } else { $crate::pack::Pack::get(i)? },)? $($flights: if i.before_linked_shafts { Default::default() } else { $crate::pack::Pack::get(i)? },)? $($away: if i.before_mob_rejoin { Default::default() } else { $crate::pack::Pack::get(i)? },)? $($gather: if i.before_gathers { Default::default() } else { $crate::pack::Pack::get(i)? },)? $($($round: if i.before_clump { Default::default() } else { $crate::pack::Pack::get(i)? },)+)? $($gift: if i.before_gifts { Default::default() } else { $crate::pack::Pack::get(i)? },)? $($($g: $e,)*)? })
            }
            fn shape(s: &mut $crate::pack::Shape) {
                s.named(concat!(module_path!(), "::", stringify!($t $($f)*)), |s| {
                    $(s.field(|t: &$t| &t.$f);)*
                    $(if s.has_item_use() { s.say(stringify!($new)); s.field(|t: &$t| &t.$new); })?
                    $(if s.has_traversal() { s.say(stringify!($motion)); s.field(|t: &$t| &t.$motion); })?
                    $(if s.has_linked_shafts() { s.say(stringify!($flights)); s.field(|t: &$t| &t.$flights); })?
                    $(if s.has_mob_rejoin() { s.say(stringify!($away)); s.field(|t: &$t| &t.$away); })?
                    $(if s.has_gathers() { s.say(stringify!($gather)); s.field(|t: &$t| &t.$gather); })?
                    $(if s.has_clump() { $(s.say(stringify!($round)); s.field(|t: &$t| &t.$round);)+ })?
                    $(if s.has_gifts() { s.say(stringify!($gift)); s.field(|t: &$t| &t.$gift); })?
                });
            }
            // Each field of all of them, and then the next field.
            fn put_all(all: &[$t], o: &mut $crate::pack::Out) {
                $(o.mark(stringify!($t.$f)); $crate::pack::column(all.iter().map(|t| &t.$f), o);)*
                $(o.mark(stringify!($t.$new)); $crate::pack::column(all.iter().map(|t| &t.$new), o);)?
                $(o.mark(stringify!($t.$motion)); $crate::pack::column(all.iter().map(|t| &t.$motion), o);)?
                $(o.mark(stringify!($t.$flights)); $crate::pack::column(all.iter().map(|t| &t.$flights), o);)?
                $(o.mark(stringify!($t.$away)); $crate::pack::column(all.iter().map(|t| &t.$away), o);)?
                $(o.mark(stringify!($t.$gather)); $crate::pack::column(all.iter().map(|t| &t.$gather), o);)?
                $($(o.mark(stringify!($t.$round)); $crate::pack::column(all.iter().map(|t| &t.$round), o);)+)?
                $(o.mark(stringify!($t.$gift)); $crate::pack::column(all.iter().map(|t| &t.$gift), o);)?
            }
            fn get_all(n: usize, i: &mut $crate::pack::In) -> Option<Vec<$t>> {
                $(let mut $f = $crate::pack::columns(n, i)?.into_iter();)*
                $(let mut $new = if i.before_item_use { (0..n).map(|_| Default::default()).collect::<Vec<_>>() } else { $crate::pack::columns(n, i)? }.into_iter();)?
                $(let mut $motion = if i.before_traversal { (0..n).map(|_| Default::default()).collect::<Vec<_>>() } else { $crate::pack::columns(n, i)? }.into_iter();)?
                $(let mut $flights = if i.before_linked_shafts { (0..n).map(|_| Default::default()).collect::<Vec<_>>() } else { $crate::pack::columns(n, i)? }.into_iter();)?
                $(let mut $away = if i.before_mob_rejoin { (0..n).map(|_| Default::default()).collect::<Vec<_>>() } else { $crate::pack::columns(n, i)? }.into_iter();)?
                $(let mut $gather = if i.before_gathers { (0..n).map(|_| Default::default()).collect::<Vec<_>>() } else { $crate::pack::columns(n, i)? }.into_iter();)?
                $($(let mut $round = if i.before_clump { (0..n).map(|_| Default::default()).collect::<Vec<_>>() } else { $crate::pack::columns(n, i)? }.into_iter();)+)?
                $(let mut $gift = if i.before_gifts { (0..n).map(|_| Default::default()).collect::<Vec<_>>() } else { $crate::pack::columns(n, i)? }.into_iter();)?
                (0..n).map(|_| Some($t { $($f: $f.next()?,)* $($new: $new.next()?,)? $($motion: $motion.next()?,)? $($flights: $flights.next()?,)? $($away: $away.next()?,)? $($gather: $gather.next()?,)? $($($round: $round.next()?,)+)? $($gift: $gift.next()?,)? $($($g: $e,)*)? })).collect()
            }
        }
    };
    // With a body in it, and what says whose: an Option, for what was read may be nonsense. It sees the fields as references.
    ($t:ident { $($f:ident),* $(,)? } body { $b:ident: $of:expr } $(mob_drive { $drive:ident })? $(mob_rejoin { $rejoin:ident })? $(mob_clump { $clump:ident })? $(anew { $($g:ident: $e:expr),* $(,)? })?) => {
        impl $crate::pack::Pack for $t {
            fn put(&self, o: &mut $crate::pack::Out) {
                let $t { $($f,)* $b, $($drive,)? $($rejoin,)? $($clump,)? $($($g: _,)*)? } = self;
                $(o.mark(stringify!($t.$f)); $crate::pack::Pack::put($f, o);)*
                o.mark(stringify!($t.$b)); $b.save_put($of.expect("a body is somebody's"), o);
                $(o.mark(stringify!($t.$drive)); $crate::pack::Pack::put($drive, o);)?
                $(o.mark(stringify!($t.$rejoin)); $crate::pack::Pack::put($rejoin, o);)?
                $(o.mark(stringify!($t.$clump)); $crate::pack::Pack::put($clump, o);)?
            }
            #[allow(unused_variables)]
            fn get(i: &mut $crate::pack::In) -> Option<$t> {
                $(let $f = $crate::pack::Pack::get(i)?;)*
                let $b = { $(let $f = &$f;)* $crate::ether::Body::save_get($of?, i)? };
                Some($t { $($f,)* $b, $($drive: if i.before_mob_drive { Default::default() } else { $crate::pack::Pack::get(i)? },)? $($rejoin: if i.before_mob_rejoin { Default::default() } else { $crate::pack::Pack::get(i)? },)? $($clump: if i.before_clump { Default::default() } else { $crate::pack::Pack::get(i)? },)? $($($g: $e,)*)? })
            }
            fn shape(s: &mut $crate::pack::Shape) {
                s.named(concat!(module_path!(), "::", stringify!($t $($f)* $b)), |s| {
                    $(s.field(|t: &$t| &t.$f);)*
                    $crate::ether::Body::save_shape(s);
                    $(if s.has_mob_drive() { s.say(stringify!($drive)); s.field(|t: &$t| &t.$drive); })?
                    $(if s.has_mob_rejoin() { s.say(stringify!($rejoin)); s.field(|t: &$t| &t.$rejoin); })?
                    $(if s.has_clump() { s.say(stringify!($clump)); s.field(|t: &$t| &t.$clump); })?
                });
            }
        }
    };
    // With a floor in it that `h` cannot be read without.
    ($t:ident { $($f:ident),* $(,)? } on $floor:ident { $($h:ident),* $(,)? } $(anew { $($g:ident: $e:expr),* $(,)? })?) => {
        impl $crate::pack::Parts for $t {
            fn names(&self) -> &'static [&'static str] { &[$(stringify!($f),)* $(stringify!($h),)*] }
            #[allow(unused)]
            fn part(&self, k: usize, o: &mut $crate::pack::Out) { let mut n = 0; $(if n == k { return $crate::pack::Pack::put(&self.$f, o); } n += 1;)* $(if n == k { return $crate::pack::PackOn::put_on(&self.$h, &self.$floor, o); } n += 1;)* }
        }
        impl $crate::pack::Pack for $t {
            fn put(&self, o: &mut $crate::pack::Out) { let $t { $($f,)* $($h,)* $($($g: _,)*)? } = self; $(o.mark(stringify!($t.$f)); $crate::pack::Pack::put($f, o);)* $(o.mark(stringify!($t.$h)); $crate::pack::PackOn::put_on($h, $floor, o);)* }
            fn get(i: &mut $crate::pack::In) -> Option<$t> { $(let $f = $crate::pack::Pack::get(i)?;)* $(let $h = $crate::pack::PackOn::get_on(&$floor, i)?;)* Some($t { $($f,)* $($h,)* $($($g: $e,)*)? }) }
            fn shape(s: &mut $crate::pack::Shape) { s.named(concat!(module_path!(), "::", stringify!($t $($f)* $($h)*)), |s| { $(s.field(|t: &$t| &t.$f);)* $(s.field_on(|t: &$t| &t.$h);)* }); }
        }
    };
}
/// A struct that is on a floor, and needs it to be read: `h` in it does, or its body, which may be asked of the floor.
macro_rules! pack_on {
    ($t:ident on $floor:ident { $($f:ident),* $(,)? } body { $b:ident: $of:expr }) => {
        impl $crate::pack::PackOn for $t {
            fn put_on(&self, $floor: &$crate::map::Floor, o: &mut $crate::pack::Out) { let $t { $($f,)* $b } = self; $(o.mark(stringify!($t.$f)); $crate::pack::Pack::put($f, o);)* o.mark(stringify!($t.$b)); $b.save_put($of.expect("a body is somebody's"), o); }
            #[allow(unused_variables)]
            fn get_on($floor: &$crate::map::Floor, i: &mut $crate::pack::In) -> Option<$t> { $(let $f = $crate::pack::Pack::get(i)?;)* let $b = { $(let $f = &$f;)* $crate::ether::Body::save_get($of?, i)? }; Some($t { $($f,)* $b }) }
            fn shape_on(s: &mut $crate::pack::Shape) { s.named(concat!(module_path!(), "::", stringify!($t $($f)* $b)), |s| { $(s.field(|t: &$t| &t.$f);)* $crate::ether::Body::save_shape(s); }); }
        }
    };
    ($t:ident on $floor:ident { $($f:ident),* $(,)? } with { $($h:ident),* $(,)? } anew { $($g:ident: $e:expr),* $(,)? }) => {
        impl $crate::pack::PackOn for $t {
            fn put_on(&self, $floor: &$crate::map::Floor, o: &mut $crate::pack::Out) { let $t { $($f,)* $($h,)* $($g: _,)* } = self; $(o.mark(stringify!($t.$f)); $crate::pack::Pack::put($f, o);)* $(o.mark(stringify!($t.$h)); $crate::pack::PackOn::put_on($h, $floor, o);)* }
            fn get_on($floor: &$crate::map::Floor, i: &mut $crate::pack::In) -> Option<$t> { Some($t { $($f: $crate::pack::Pack::get(i)?,)* $($h: $crate::pack::PackOn::get_on($floor, i)?,)* $($g: $e,)* }) }
            fn shape_on(s: &mut $crate::pack::Shape) { s.named(concat!(module_path!(), "::", stringify!($t $($f)* $($h)*)), |s| { $(s.field(|t: &$t| &t.$f);)* $(s.field_on(|t: &$t| &t.$h);)* }); }
        }
    };
}
/// A struct whose fields have numbers for names, with a letter for each: `pack_tuple!(Rng 0 a);`
macro_rules! pack_tuple {
    ($t:ident $($n:tt $a:ident)+) => { impl $crate::pack::Pack for $t {
        fn put(&self, o: &mut $crate::pack::Out) { let $t($($a),+) = self; $($crate::pack::Pack::put($a, o);)+ }
        fn get(i: &mut $crate::pack::In) -> Option<$t> { $(let $a = $crate::pack::Pack::get(i)?;)+ Some($t($($a),+)) }
        fn shape(s: &mut $crate::pack::Shape) { s.named(concat!(module_path!(), "::", stringify!($t $($a)+)), |s| { $(s.field(|t: &$t| &t.$n);)+ }); }
    } };
}
/// An enum, name by name. What a name carries is given any names of its own: `pack_enum!(What { Gem, Slip(n) });`
macro_rules! pack_enum {
    ($t:ident { $($v:ident $(($($a:ident),+))?),+ $(,)? }) => {
        const _: () = {
            enum Nth { $($v),+ }
            impl $crate::pack::Pack for $t {
                fn put(&self, o: &mut $crate::pack::Out) { match self { $($t::$v $(($($a),+))? => { o.byte(Nth::$v as u8); $($($crate::pack::Pack::put($a, o);)+)? })+ } }
                fn get(i: &mut $crate::pack::In) -> Option<$t> { let n = i.byte()?; $(if n == Nth::$v as u8 { return Some($t::$v $(($({ let $a = $crate::pack::Pack::get(i)?; $a }),+))?); })+ None }
                fn shape(s: &mut $crate::pack::Shape) { s.named(concat!(module_path!(), "::", stringify!($t $($v $(($($a)+))?)+)), |_s| { $($(_s.carries(|($($a,)+)| $t::$v($($a),+));)?)+ }); }
            }
        };
    };
}
/// An enum with a list of its own names in their order, `ALL`: a new one needs nothing here.
macro_rules! pack_all {
    ($($t:ident)+) => { $( $crate::pack::pack_all!($t, usize::MAX); )+ };
    ($t:ident, $legacy:expr) => { $crate::pack::pack_all!($t, $legacy, |_: &$crate::pack::Shape| $t::ALL.len()); };
    ($t:ident, $legacy:expr, $current:expr) => {
    // What is written is its number, and what is read a place in `ALL`.
    const _: () = { let mut k = 0; while k < $t::ALL.len() { assert!($t::ALL[k] as usize == k, "`ALL` is in another order than the enum: give its names to `pack_enum!`"); k += 1; } };
    impl $crate::pack::Pack for $t {
        fn put(&self, o: &mut $crate::pack::Out) { o.count(*self as u64); }
        fn get(i: &mut $crate::pack::In) -> Option<$t> { let n = i.count()?; $t::ALL.get(n as usize).copied() }
        fn shape(s: &mut $crate::pack::Shape) { s.named(concat!(module_path!(), "::", stringify!($t)), |s| {
            let count = if s.has_ranged_arms() { ($current)(&*s) } else { $legacy };
            for v in $t::ALL.iter().take(count) { s.say(&format!("{v:?}")); }
        }); }
    }
    };
}
pub(crate) use {pack, pack_all, pack_enum, pack_on, pack_tuple};

macro_rules! numbers { ($($t:ident)+) => { $(impl Pack for $t {
    fn put(&self, o: &mut Out) { o.0.extend(self.to_le_bytes()); }
    fn get(i: &mut In) -> Option<$t> { i.some().map($t::from_le_bytes) }
    fn shape(s: &mut Shape) { s.say(stringify!($t)); }
})+ } }
numbers!(u8 i8 u16 i16 u32 i32 u64 i64 u128);
impl Pack for f64 {
    fn put(&self, o: &mut Out) { o.0.extend(self.to_le_bytes()); }
    fn get(i: &mut In) -> Option<f64> { i.some().map(f64::from_le_bytes).filter(|n| n.is_finite()) }
    fn shape(s: &mut Shape) { s.say("f64"); }
}
/// Nothing in a world is without end, or no number at all.
impl Pack for f32 {
    fn put(&self, o: &mut Out) { o.0.extend(self.to_le_bytes()); }
    fn get(i: &mut In) -> Option<f32> { i.some().map(f32::from_le_bytes).filter(|n| n.is_finite()) }
    fn shape(s: &mut Shape) { s.say("f32"); }
}
/// The biggest number there is stands for none of them, and it is not as big on a page as on a PC. A save goes from one to the other,
/// so it has its own: this turns the biggest of the one into the biggest of the other. None when it is too big to be there.
fn ends(n: u64, here: u64, there: u64) -> Option<u64> { if n == here { Some(there) } else { Some(n).filter(|n| *n < there) } }
impl Pack for usize {
    fn put(&self, o: &mut Out) { o.count(ends(*self as u64, usize::MAX as u64, u64::MAX).expect("nothing is above the biggest")); }
    fn get(i: &mut In) -> Option<usize> { ends(i.count()?, u64::MAX, usize::MAX as u64).map(|n| n as usize) }
    fn shape(s: &mut Shape) { s.say("usize"); }
}
impl Pack for bool {
    fn put(&self, o: &mut Out) { o.byte(*self as u8); }
    fn get(i: &mut In) -> Option<bool> { match i.byte()? { 0 => Some(false), 1 => Some(true), _ => None } }
    fn shape(s: &mut Shape) { s.say("bool"); }
}
impl Pack for String {
    fn put(&self, o: &mut Out) { o.count(self.len() as u64); o.0.extend(self.as_bytes()); }
    fn get(i: &mut In) -> Option<String> { let n = i.many::<u8>()?; let (a, rest) = i.left.split_at_checked(n)?; i.left = rest; String::from_utf8(a.to_vec()).ok() }
    fn shape(s: &mut Shape) { s.say("text"); }
}
/// Words from anywhere.
impl Pack for std::borrow::Cow<'static, str> {
    fn put(&self, o: &mut Out) { self.to_string().put(o); }
    fn get(i: &mut In) -> Option<Self> { String::get(i).map(Into::into) }
    fn shape(s: &mut Shape) { String::shape(s); }
}
/// Words of the program's own, and there are only so many of them: each is made to last once.
impl Pack for &'static str {
    fn put(&self, o: &mut Out) { self.to_string().put(o); }
    fn get(i: &mut In) -> Option<&'static str> {
        static ALL: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(vec![]);
        let (s, mut all) = (String::get(i)?, ALL.lock().ok()?);
        Some(all.iter().copied().find(|a| **a == *s).unwrap_or_else(|| { let a: &'static str = s.leak(); all.push(a); a }))
    }
    fn shape(s: &mut Shape) { s.say("word"); }
}
impl<T: Pack> Pack for Vec<T> {
    fn put(&self, o: &mut Out) { o.count(self.len() as u64); T::put_all(self, o); }
    fn get(i: &mut In) -> Option<Vec<T>> { let n = i.many::<T>()?; T::get_all(n, i) }
    fn shape(s: &mut Shape) { s.say("list"); T::shape(s); }
}
impl<T: Pack + Clone> Pack for std::collections::VecDeque<T> {
    fn put(&self, o: &mut Out) { self.iter().cloned().collect::<Vec<T>>().put(o); }
    fn get(i: &mut In) -> Option<Self> { Vec::get(i).map(Vec::into) }
    fn shape(s: &mut Shape) { Vec::<T>::shape(s); }
}
impl Pack for std::collections::BTreeSet<u32> {
    fn put(&self, o: &mut Out) { self.iter().copied().collect::<Vec<u32>>().put(o); }
    fn get(i: &mut In) -> Option<Self> { Some(Vec::get(i)?.into_iter().collect()) }
    fn shape(s: &mut Shape) { Vec::<u32>::shape(s); }
}
impl<T: Pack + Clone> Pack for std::collections::BTreeMap<u32, T> {
    fn put(&self, o: &mut Out) { self.iter().map(|(k, t)| (*k, t.clone())).collect::<Vec<_>>().put(o); }
    fn get(i: &mut In) -> Option<Self> { Some(Vec::<(u32, T)>::get(i)?.into_iter().collect()) }
    fn shape(s: &mut Shape) { Vec::<(u32, T)>::shape(s); }
}
impl<T: Pack> Pack for Box<[T]> {
    fn put(&self, o: &mut Out) { o.count(self.len() as u64); T::put_all(self, o); }
    fn get(i: &mut In) -> Option<Self> { Vec::<T>::get(i).map(Vec::into_boxed_slice) }
    fn shape(s: &mut Shape) { Vec::<T>::shape(s); }
}
impl<T: Pack> Pack for Box<T> {
    fn put(&self, o: &mut Out) { T::put(self, o); }
    fn get(i: &mut In) -> Option<Self> { T::get(i).map(Box::new) }
    fn shape(s: &mut Shape) { T::shape(s); }
}
impl<T: PackOn> PackOn for Vec<T> {
    fn put_on(&self, floor: &Floor, o: &mut Out) { o.count(self.len() as u64); for t in self { t.put_on(floor, o); } }
    fn get_on(floor: &Floor, i: &mut In) -> Option<Vec<T>> { (0..i.many::<T>()?).map(|_| T::get_on(floor, i)).collect() }
    fn shape_on(s: &mut Shape) { s.say("list"); T::shape_on(s); }
}
impl<T: Pack> Pack for Option<T> {
    fn put(&self, o: &mut Out) { self.is_some().put(o); if let Some(t) = self { t.put(o); } }
    fn get(i: &mut In) -> Option<Option<T>> { Some(if bool::get(i)? { Some(T::get(i)?) } else { None }) }
    fn shape(s: &mut Shape) { s.say("maybe"); T::shape(s); }
}
impl<T: Pack, const N: usize> Pack for [T; N] {
    fn put(&self, o: &mut Out) { for t in self { t.put(o); } }
    fn get(i: &mut In) -> Option<[T; N]> { (0..N).map(|_| T::get(i)).collect::<Option<Vec<T>>>()?.try_into().ok() }
    fn shape(s: &mut Shape) { s.say(&format!("{N} of")); T::shape(s); }
}
macro_rules! several { ($($t:ident $n:tt),+) => { impl<$($t: Pack),+> Pack for ($($t,)+) {
    fn put(&self, o: &mut Out) { $(self.$n.put(o);)+ }
    fn get(i: &mut In) -> Option<Self> { Some(($($t::get(i)?,)+)) }
    fn shape(s: &mut Shape) { s.say("("); $($t::shape(s);)+ s.say(")"); }
} } }
several!(A 0);
several!(A 0, B 1);
several!(A 0, B 1, C 2);
several!(A 0, B 1, C 2, D 3);

// What figures are made of is another crate's, which knows nothing of saves.
use gem_matter::{Act, Figure, Part, R, Stuff, V};
pack_tuple!(V 0 a 1 b 2 c);
pack_tuple!(R 0 a 1 b 2 c);
pack!(Part { at, turn });
use gem_matter::roots::Bead;
pack!(Bead { at, out, thick });
use gem_matter::looks::Stain;
pack!(Stain { char, eaten, rust, rime });
use gem_matter::{arms::Force, damp::Damp};
pack!(Force { edge, point, blunt, weight });
pack!(Damp { wet, cold, of, with, share });
pack_all!(Stuff);
use gem_matter::bank::{PLACED, Pair, Pairs};
/// Two that meet, by their own number. Before that it was the place of their row.
impl Pack for Pair {
    fn put(&self, o: &mut Out) { self.number().put(o); }
    fn get(i: &mut In) -> Option<Pair> { if i.before_pairs { Pair::placed(usize::get(i)?) } else { Pair::of(u16::get(i)?) } }
    fn shape(s: &mut Shape) { if s.has_pairs() { s.named(concat!(module_path!(), "::Pair"), u16::shape); } else { usize::shape(s); } }
}
/// A set of them. Before that it was a bit for each place. What the table has no row for any more is left out.
impl Pack for Pairs {
    fn put(&self, o: &mut Out) { o.count(self.len() as u64); Pair::put_all(self.list(), o); }
    fn get(i: &mut In) -> Option<Pairs> {
        if i.before_pairs { let bits = u128::get(i)?; return Some((0..PLACED).filter(|n| bits >> n & 1 == 1).filter_map(Pair::placed).collect()); }
        Some(Vec::<Pair>::get(i)?.into_iter().filter(|p| p.how().is_some()).collect())
    }
    fn shape(s: &mut Shape) { if s.has_pairs() { s.named(concat!(module_path!(), "::Pairs"), Vec::<Pair>::shape); } else { u128::shape(s); } }
}
pack_all!(Figure, Figure::OwnLimbs as usize + 1, |s: &Shape| s.figures);
impl Pack for Act {
    fn put(&self, out: &mut Out) { out.byte(*self as u8); }
    fn get(input: &mut In) -> Option<Self> {
        use Act::*;
        [Idle, Walk, Attack, Stagger, Dead, Sleep, Rise, Carry, Kneel, Cast, Dive, Down, Under, Stir, Fly, Open, Kick, Charge, Reap, Fell]
            .get(input.byte()? as usize).copied()
    }
    // Charge, Reap and Fell use new discriminants; earlier pose bytes and their save identity still have the same meaning.
    fn shape(s: &mut Shape) {
        s.named(concat!(module_path!(), "::Act Idle Walk Attack Stagger Dead Sleep Rise Carry Kneel Cast Dive Down Under Stir Fly Open Kick"), |_| {});
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Clone, PartialEq, Debug)]
    enum Kind { Plain, Of(u32), Two(f32, bool) }
    pack_enum!(Kind { Plain, Of(n), Two(a, b) });
    #[derive(Clone, PartialEq, Debug)]
    struct Leaf { at: (f32, f32), kinds: Vec<Kind>, name: &'static str, scratch: usize }
    pack!(Leaf { at, kinds, name } anew { scratch: 7 });
    #[derive(Clone, PartialEq, Debug)]
    struct Tree { leaves: Vec<Leaf>, top: Option<Leaf>, sides: [i16; 3], says: String }
    pack!(Tree { leaves, top, sides, says });
    mod other {
        pub struct Leaf { pub at: (f32, f32), pub kinds: Vec<super::Kind>, pub name: u32 }
        pack!(Leaf { at, kinds, name });
    }

    fn tree() -> Tree {
        let l = Leaf { at: (-0., f32::MIN_POSITIVE), kinds: vec![Kind::Two(1.5, true), Kind::Plain, Kind::Of(u32::MAX)], name: "oak", scratch: 7 };
        Tree { leaves: vec![l.clone(); 200], top: Some(l), sides: [-1, 0, 300], says: "ä leaf".into() }
    }
    /// None of them is none of them on a page as well, where a size has 32 bits, and what does not fit there is refused.
    #[test]
    fn the_biggest_size_goes_from_a_pc_to_a_page_and_back() {
        let (pc, page, save) = (u64::MAX, u32::MAX as u64, u64::MAX);
        for (from, to) in [(pc, page), (page, pc), (pc, pc), (page, page)] {
            let goes = |n| ends(n, from, save).and_then(|n| ends(n, save, to));
            assert_eq!((goes(from), goes(0), goes(77)), (Some(to), Some(0), Some(77)));
        }
        assert_eq!((ends(page, save, page), ends(page + 5, save, page)), (None, None));
        let mut o = Out(vec![], None);
        usize::MAX.put(&mut o);
        assert_eq!(In::new(&o.0).count(), Some(u64::MAX), "whatever wrote it");
        assert_eq!(usize::get(&mut In::new(&o.0)), Some(usize::MAX));
    }
    #[test]
    fn what_goes_in_comes_out_and_half_of_it_does_not() {
        let mut o = Out::default();
        tree().put(&mut o);
        let mut i = In::new(&o.0);
        let back = Tree::get(&mut i).unwrap();
        assert!(i.left.is_empty());
        assert_eq!(back, tree());
        assert!(back.leaves[0].at.0.is_sign_negative());
        for n in 0..o.0.len() { assert!(Tree::get(&mut In::new(&o.0[..n])).is_none(), "cut at {n}"); }
    }
    /// Lengths nobody wrote must not ask for all the memory there is.
    #[test]
    fn noise_is_refused_quietly() {
        for k in 0..2000u32 { let mut r = crate::rng::Rng::new(k); let b: Vec<u8> = (0..64).map(|_| r.next() as u8).collect(); let _ = Tree::get(&mut In::new(&b)); }
        assert!(Vec::<u8>::get(&mut In::new(&[255, 255, 255, 255, 255, 255, 255, 255, 255, 1])).is_none());
        // A lie about ten million things that are all the same takes no room to tell.
        assert!(Vec::<Tree>::get(&mut In::new(&[128, 218, 196, 9, 1, 1, 0])).is_none());
    }
    #[test]
    fn a_shape_goes_by_what_is_inside_and_where_it_is_from() {
        assert_eq!(Shape::of::<Tree>(), Shape::of::<Tree>());
        let all = [Shape::of::<Tree>(), Shape::of::<Leaf>(), Shape::of::<other::Leaf>(), Shape::of::<Kind>(), Shape::of::<Vec<Leaf>>()];
        for (i, a) in all.iter().enumerate() { assert!(!all[..i].contains(a), "{i}"); }
    }
}
