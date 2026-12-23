//! Seeded randomness. Everything the simulation decides goes through one of these, so a seed is a dungeon.

#[derive(Clone, Debug)]
pub struct Rng(u32);
crate::pack::pack_tuple!(Rng 0 a);

pub fn hash(text: &str) -> u32 {
    text.bytes().fold(2166136261, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

impl Rng {
    pub fn new(seed: u32) -> Self { Rng(seed) }
    /// An independent stream for one purpose, so adding a roll in one place never moves another.
    pub fn named(seed: u32, name: &str) -> Self { Rng(hash(name) ^ seed.wrapping_mul(0x9e3779b9)) }

    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }
    /// 0..1, never 1.
    pub fn unit(&mut self) -> f32 { (self.next() >> 8) as f32 / 16777216. }
    pub fn chance(&mut self, p: f32) -> bool { self.unit() < p }
    pub fn between(&mut self, lo: f32, hi: f32) -> f32 { lo + self.unit() * (hi - lo) }
    /// Inclusive at both ends.
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 { lo + ((self.next() as u64 * (hi - lo + 1).max(1) as u64) >> 32) as i32 }
    pub fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T { &list[self.int(0, list.len() as i32 - 1) as usize] }
    pub fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() { list.swap(i, self.int(0, i as i32) as usize); }
    }
}
