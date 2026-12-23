//! Whatever is in a World as bytes, and back: to the last bit, or not at all. A type is written by naming every field it has,
//! next to where it is declared:
//!
//!     pack!(Fire { x, y, heat, fuel });
//!     pack!(Pools { w, h, cells, rev, next } anew { of: vec![] });
//!
//! What follows `anew` is not written, and is made again: say there how, and in a comment why that loses nothing. A field in
//! neither list does not compile, so nobody can add one to the world and forget the save. `pack_enum!` does the same for the
//! names of an enum, with what they carry. `shape` is a number for all those names together: two builds with the same one can
//! read each other's bytes, and any others cannot.

pub(crate) struct Out(pub Vec<u8>);
impl Out {
    pub fn byte(&mut self, b: u8) { self.0.push(b); }
    /// Seven bits at a time, the low ones first.
    pub fn count(&mut self, mut n: u64) { while n > 127 { self.byte(n as u8 | 128); n >>= 7; } self.byte(n as u8); }
}
/// What is still to be read.
pub(crate) struct In<'a>(pub &'a [u8]);
impl In<'_> {
    pub fn some<const N: usize>(&mut self) -> Option<[u8; N]> { let (a, rest) = self.0.split_first_chunk::<N>()?; self.0 = rest; Some(*a) }
    pub fn byte(&mut self) -> Option<u8> { self.some::<1>().map(|b| b[0]) }
    pub fn count(&mut self) -> Option<u64> {
        let mut n = 0;
        for k in 0..10 { let b = self.byte()?; n |= ((b & 127) as u64) << (k * 7); if b < 128 { return Some(n); } }
        None
    }
    /// How many of something follow. Nothing takes less than a byte unless it takes none, so more than that is a lie.
    pub fn many(&mut self) -> Option<usize> { self.count().map(|n| n as usize).filter(|n| *n <= self.0.len()) }
}

/// The names of everything that has been written, in the order it is.
pub(crate) struct Shape { hash: u64, seen: Vec<&'static str> }
impl Shape {
    pub fn of<T: Pack>() -> u64 { let mut s = Shape { hash: 0xcbf2_9ce4_8422_2325, seen: vec![] }; T::shape(&mut s); s.hash }
    pub fn say(&mut self, text: &str) { for b in text.bytes().chain([0]) { self.hash = (self.hash ^ b as u64).wrapping_mul(0x100_0000_01b3); } }
    /// A type with a name. Its insides are only gone through once.
    pub fn named(&mut self, name: &'static str, inside: impl FnOnce(&mut Shape)) { self.say(name); if !self.seen.contains(&name) { self.seen.push(name); inside(self); } }
    /// The shape of a field, found by looking at it.
    pub fn field<T, F: Pack>(&mut self, _: impl Fn(&T) -> &F) { F::shape(self); }
}

pub(crate) trait Pack: Sized {
    fn put(&self, o: &mut Out);
    /// None when the bytes are not what `put` wrote.
    fn get(i: &mut In) -> Option<Self>;
    fn shape(s: &mut Shape);
}

/// A struct, field by field. See the top of this file.
macro_rules! pack {
    ($t:ident { $($f:ident),* $(,)? } $(anew { $($g:ident: $e:expr),* $(,)? })?) => {
        impl $crate::pack::Pack for $t {
            #[allow(unused_variables)]
            fn put(&self, o: &mut $crate::pack::Out) { let $t { $($f,)* $($($g: _,)*)? } = self; $($crate::pack::Pack::put($f, o);)* }
            #[allow(unused_variables)]
            fn get(i: &mut $crate::pack::In) -> Option<$t> { Some($t { $($f: $crate::pack::Pack::get(i)?,)* $($($g: $e,)*)? }) }
            fn shape(s: &mut $crate::pack::Shape) { s.named(concat!(module_path!(), "::", stringify!($t $($f)*)), |_s| { $(_s.field(|t: &$t| &t.$f);)* }); }
        }
    };
}
/// An enum, name by name. What a name carries is given any names of its own: `pack_enum!(What { Gem, Slip(n) });`
macro_rules! pack_enum {
    ($t:ident { $($v:ident $(($($a:ident),+))?),+ $(,)? }) => {
        const _: () = {
            enum Nth { $($v),+ }
            impl $crate::pack::Pack for $t {
                fn put(&self, o: &mut $crate::pack::Out) { match self { $($t::$v $(($($a),+))? => { o.byte(Nth::$v as u8); $($($crate::pack::Pack::put($a, o);)+)? })+ } }
                fn get(i: &mut $crate::pack::In) -> Option<$t> { let n = i.byte()?; $(if n == Nth::$v as u8 { return Some($t::$v $(($({ let $a = $crate::pack::Pack::get(i)?; $a }),+))?); })+ None }
                fn shape(s: &mut $crate::pack::Shape) { s.named(concat!(module_path!(), "::", stringify!($t $($v $(($($a)+))?)+)), |_| {}); }
            }
        };
    };
}
/// An enum with a list of its own names in their order, `ALL`: a new one needs nothing here.
macro_rules! pack_all {
    ($($t:ident)+) => { $(impl $crate::pack::Pack for $t {
        fn put(&self, o: &mut $crate::pack::Out) { o.count(*self as u64); }
        fn get(i: &mut $crate::pack::In) -> Option<$t> { let n = i.count()?; $t::ALL.get(n as usize).copied() }
        fn shape(s: &mut $crate::pack::Shape) { s.named(concat!(module_path!(), "::", stringify!($t)), |s| for v in $t::ALL.iter() { s.say(&format!("{v:?}")); }); }
    })+ };
}
#[allow(unused_imports)]
pub(crate) use {pack, pack_all, pack_enum};

macro_rules! numbers { ($($t:ident)+) => { $(impl Pack for $t {
    fn put(&self, o: &mut Out) { o.0.extend(self.to_le_bytes()); }
    fn get(i: &mut In) -> Option<$t> { i.some().map($t::from_le_bytes) }
    fn shape(s: &mut Shape) { s.say(stringify!($t)); }
})+ } }
numbers!(u8 i8 u16 i16 u32 i32 u64 f32);
impl Pack for usize {
    fn put(&self, o: &mut Out) { o.count(*self as u64); }
    fn get(i: &mut In) -> Option<usize> { i.count()?.try_into().ok() }
    fn shape(s: &mut Shape) { s.say("usize"); }
}
impl Pack for bool {
    fn put(&self, o: &mut Out) { o.byte(*self as u8); }
    fn get(i: &mut In) -> Option<bool> { match i.byte()? { 0 => Some(false), 1 => Some(true), _ => None } }
    fn shape(s: &mut Shape) { s.say("bool"); }
}
impl Pack for String {
    fn put(&self, o: &mut Out) { o.count(self.len() as u64); o.0.extend(self.as_bytes()); }
    fn get(i: &mut In) -> Option<String> { let n = i.many()?; let (a, rest) = i.0.split_at(n); i.0 = rest; String::from_utf8(a.to_vec()).ok() }
    fn shape(s: &mut Shape) { s.say("text"); }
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
    fn put(&self, o: &mut Out) { o.count(self.len() as u64); for t in self { t.put(o); } }
    fn get(i: &mut In) -> Option<Vec<T>> { (0..i.many()?).map(|_| T::get(i)).collect() }
    fn shape(s: &mut Shape) { s.say("list"); T::shape(s); }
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
several!(A 0, B 1);
several!(A 0, B 1, C 2);
several!(A 0, B 1, C 2, D 3);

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
    #[test]
    fn what_goes_in_comes_out_and_half_of_it_does_not() {
        let mut o = Out(vec![]);
        tree().put(&mut o);
        let mut i = In(&o.0);
        let back = Tree::get(&mut i).unwrap();
        assert!(i.0.is_empty());
        assert_eq!(back, tree());
        assert!(back.leaves[0].at.0.is_sign_negative());
        for n in 0..o.0.len() { assert!(Tree::get(&mut In(&o.0[..n])).is_none(), "cut at {n}"); }
    }
    /// Lengths nobody wrote must not ask for all the memory there is.
    #[test]
    fn noise_is_refused_quietly() {
        for k in 0..2000u32 { let mut r = crate::rng::Rng::new(k); let b: Vec<u8> = (0..64).map(|_| r.next() as u8).collect(); let _ = Tree::get(&mut In(&b)); }
        assert!(Vec::<u8>::get(&mut In(&[255, 255, 255, 255, 255, 255, 255, 255, 255, 1])).is_none());
    }
    #[test]
    fn a_shape_goes_by_what_is_inside_and_where_it_is_from() {
        assert_eq!(Shape::of::<Tree>(), Shape::of::<Tree>());
        let all = [Shape::of::<Tree>(), Shape::of::<Leaf>(), Shape::of::<other::Leaf>(), Shape::of::<Kind>(), Shape::of::<Vec<Leaf>>()];
        for (i, a) in all.iter().enumerate() { assert!(!all[..i].contains(a), "{i}"); }
    }
}
