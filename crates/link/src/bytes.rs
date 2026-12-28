//! Numbers as bytes, and back out of bytes that anybody may have sent: every reading can fail, and none can do more than that.

// The input flags include the three loadout bits. The longest word still takes six bytes.
const BITS: u32 = 41;

#[derive(Default)]
pub struct Out(pub Vec<u8>);
impl Out {
    pub fn n8(&mut self, v: u8) { self.0.push(v); }
    pub fn n16(&mut self, v: u16) { self.0.extend(v.to_le_bytes()); }
    pub fn n32(&mut self, v: u32) { self.0.extend(v.to_le_bytes()); }
    pub fn n64(&mut self, v: u64) { self.0.extend(v.to_le_bytes()); }
    pub fn n128(&mut self, v: u128) { self.0.extend(v.to_le_bytes()); }
    /// Seven bits at a time, the low ones first: small numbers are short.
    pub fn count(&mut self, v: u32) { self.bits(v.into()); }
    pub(crate) fn bits(&mut self, mut v: u64) {
        debug_assert!(v < 1 << BITS);
        while v > 127 { self.n8(v as u8 | 128); v >>= 7; }
        self.n8(v as u8);
    }
    /// How far `v` is from `from`, either way.
    pub fn off(&mut self, v: u32, from: u32) { let d = v.wrapping_sub(from) as i32; self.count((d << 1 ^ d >> 31) as u32); }
    /// At most 255 bytes of it.
    pub fn text(&mut self, s: &str) { let s = &s[..s.floor_char_boundary(255)]; self.n8(s.len() as u8); self.0.extend(s.as_bytes()); }
}

pub struct In<'a>(pub &'a [u8]);
impl<'a> In<'a> {
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> { let (a, b) = self.0.split_at_checked(n)?; self.0 = b; Some(a) }
    fn some<const N: usize>(&mut self) -> Option<[u8; N]> { let (a, b) = self.0.split_first_chunk::<N>()?; self.0 = b; Some(*a) }
    pub fn n8(&mut self) -> Option<u8> { self.some::<1>().map(|b| b[0]) }
    pub fn n16(&mut self) -> Option<u16> { self.some().map(u16::from_le_bytes) }
    pub fn n32(&mut self) -> Option<u32> { self.some().map(u32::from_le_bytes) }
    pub fn n64(&mut self) -> Option<u64> { self.some().map(u64::from_le_bytes) }
    pub fn n128(&mut self) -> Option<u128> { self.some().map(u128::from_le_bytes) }
    pub fn count(&mut self) -> Option<u32> { u32::try_from(self.bits()?).ok() }
    pub(crate) fn bits(&mut self) -> Option<u64> {
        let mut v = 0u64;
        for k in 0..BITS.div_ceil(7) {
            let b = self.n8()?;
            if k == BITS / 7 && b >= 1 << (BITS % 7) { return None; }
            v |= ((b & 127) as u64) << (7 * k);
            if b < 128 { return Some(v); }
        }
        None
    }
    pub fn off(&mut self, from: u32) -> Option<u32> { let z = self.count()?; Some(from.wrapping_add((z >> 1) ^ (z & 1).wrapping_neg())) }
    pub fn text(&mut self) -> Option<&'a str> { let n = self.n8()? as usize; std::str::from_utf8(self.take(n)?).ok() }
    /// Nothing may be left over: what is longer than it says is not one of ours.
    pub fn done(self) -> Option<()> { self.0.is_empty().then_some(()) }
}

pub fn sum(from: u64, b: &[u8]) -> u64 { b.iter().fold(from ^ 0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)) }
