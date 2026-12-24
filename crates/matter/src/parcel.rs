//! A blueprint as bytes, so that one copy of the program can build it and hand it to another: a page has one thread, but may
//! have helpers that share no memory with it.

use crate::grain::Blueprint;
use crate::*;

/// Bytes in a slot.
const SLOT: usize = 40;
/// And in a section of what has limbs.
const SECTION: usize = 16;

/// Builds a figure and wraps it up.
pub fn pack(f: Figure) -> Vec<u8> {
    let b = made(f);
    let p = &b.plan;
    let mut out = Vec::with_capacity(64 + p.slots.len() * SLOT + p.slots.len() * 14 + b.rest.len() * 12);
    for n in [f as u32, p.slots.len() as u32, p.parts as u32, b.rest.len() as u32, p.flame.map_or(u32::MAX, |f| f.0 as u32)] { out.extend(n.to_le_bytes()); }
    let flame = p.flame.map_or(V::default(), |f| f.1);
    for v in [p.size.0, p.size.1, p.grain, flame.0, flame.1, flame.2] { out.extend(v.to_le_bytes()); }
    for v in &b.rest { for v in [v.0, v.1, v.2] { out.extend(v.to_le_bytes()); } }
    for s in &p.slots {
        for v in [s.at.0, s.at.1, s.at.2, s.normal.0, s.normal.1, s.normal.2] { out.extend(v.to_le_bytes()); }
        out.extend(s.part.to_le_bytes());
        out.extend([s.rgb[0], s.rgb[1], s.rgb[2], s.glow, s.stuff as u8, s.zone as u8, s.worn as u8, s.over as u8, s.core as u8, s.thin as u8]);
        out.extend(s.big.to_le_bytes());
    }
    for near in &p.near { for n in near { out.extend(n.to_le_bytes()); } }
    for n in [p.of.len() as u32, p.sections.len() as u32] { out.extend(n.to_le_bytes()); }
    for n in &p.of { out.extend(n.to_le_bytes()); }
    for s in &p.sections { for n in [s.towards, s.part] { out.extend(n.to_le_bytes()); } for v in [s.axis.0, s.axis.1, s.axis.2] { out.extend(v.to_le_bytes()); } }
    out.extend((p.thin.few as u32).to_le_bytes());
    for n in &p.thin.order { out.extend(n.to_le_bytes()); }
    out
}

struct Bytes<'a>(&'a [u8]);
impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> { let (a, rest) = self.0.split_first_chunk::<N>()?; self.0 = rest; Some(*a) }
    fn whole(&mut self) -> Option<usize> { self.take().map(|b| u32::from_le_bytes(b) as usize) }
    fn half(&mut self) -> Option<u16> { self.take().map(u16::from_le_bytes) }
    fn real(&mut self) -> Option<f32> { self.take().map(f32::from_le_bytes) }
    fn place(&mut self) -> Option<V> { Some(V(self.real()?, self.real()?, self.real()?)) }
    /// How many of `size` bytes there can still be, at most: a wrong count asks for no memory.
    fn room(&self, n: usize, size: usize) -> Option<usize> { (n <= self.0.len() / size).then_some(n) }
}
/// Takes in what `pack` wrapped up, and says what it was. Nothing, if it is not that; one that is built already stays as it is.
pub fn unpack(bytes: &[u8]) -> Option<Figure> { let (f, b) = read(bytes)?; let _ = PLANS[f as usize].set(b); Some(f) }
fn read(bytes: &[u8]) -> Option<(Figure, Blueprint)> {
    let mut b = Bytes(bytes);
    let f = *Figure::ALL.get(b.whole()?)?;
    let (slots, parts, rest, flame) = (b.whole()?, b.whole()?, b.whole()?, b.whole()?);
    let (size, grain, at) = ((b.real()?, b.real()?), b.real()?, b.place()?);
    let rest = (0..b.room(rest, 12)?).map(|_| b.place()).collect::<Option<Vec<V>>>()?;
    let mut all = Vec::with_capacity(b.room(slots, SLOT + 14)?);
    for _ in 0..slots {
        let (at, normal, part) = (b.place()?, b.place()?, b.half()?);
        let [r, g, l, glow, stuff, zone, worn, over, core, thin] = b.take()?;
        let big = b.real()?;
        all.push(Slot { part, at, normal, rgb: [r, g, l], stuff: *Stuff::ALL.get(stuff as usize)?, glow, zone: *Zone::ALL.get(zone as usize)?, worn: worn > 0, over: *Zone::ALL.get(over as usize)?, core: core > 0, thin: thin > 0, big });
    }
    let mut near = Vec::with_capacity(slots);
    for _ in 0..slots { let n = b.take::<12>()?; near.push(std::array::from_fn(|k| u16::from_le_bytes([n[k * 2], n[k * 2 + 1]]))); }
    let (of, sections) = (b.whole()?, b.whole()?);
    let of = (0..b.room(of, 2)?).map(|_| b.half()).collect::<Option<Vec<u16>>>()?;
    let sections = (0..b.room(sections, SECTION)?).map(|_| Some(Section { towards: b.half()?, part: b.half()?, axis: b.place()? })).collect::<Option<Vec<_>>>()?;
    let few = b.whole().filter(|n| *n <= slots)?;
    let order = (0..slots).map(|_| b.half().filter(|i| (*i as usize) < slots)).collect::<Option<Vec<u16>>>()?;
    if !b.0.is_empty() { return None; }
    Some((f, Blueprint { plan: Plan { slots: all, parts, size, grain, flame: (flame != u32::MAX as usize).then_some((flame as u16, at)), near, of, sections, thin: thin::Thin { order, few } }, rest }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_arrives_as_it_was_sent() {
        for &f in Figure::ALL {
            let (sent, b) = (pack(f), made(f));
            let (g, got) = read(&sent).unwrap();
            assert_eq!(g, f);
            assert!(got.plan.slots == b.plan.slots && got.plan.near == b.plan.near && got.plan.thin == b.plan.thin && got.plan.of == b.plan.of && got.plan.sections == b.plan.sections && got.rest == b.rest && got.plan.flame == b.plan.flame, "{f:?} came out different");
            assert_eq!((got.plan.parts, got.plan.size, got.plan.grain), (b.plan.parts, b.plan.size, b.plan.grain));
            assert!(read(&sent[..sent.len() - 1]).is_none() && read(&[&sent[..], &[0]].concat()).is_none(), "{f:?}: a torn parcel was taken in");
        }
        assert!(read(&[255; 64]).is_none() && read(&[]).is_none());
    }
}
