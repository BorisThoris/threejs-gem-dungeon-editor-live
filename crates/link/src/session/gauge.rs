//! How many steps of the others lie ready whenever one is to be taken: nought is just in time, less is too late.

/// Turns that are looked at together.
const SPAN: u32 = 30;

#[derive(Default)]
pub struct Gauge { now: Option<i32>, before: Option<i32>, n: u32, /// Turns in a row that nothing was there.
    late: i32, usual: Option<f32> }
impl Gauge {
    pub fn take(&mut self, spare: Option<i32>) {
        let Some(s) = spare else { *self = Gauge::default(); return };
        self.late = if s < 0 { self.late + 1 } else { 0 };
        let worst = s.max(-1) - (self.late - 1).max(0);
        self.now = Some(self.now.map_or(worst, |n| n.min(worst)));
        self.usual = Some(self.usual.map_or(s as f32, |u| u + (s as f32 - u) * 0.05));
        self.n += 1;
        if self.n >= SPAN { (self.before, self.now, self.n) = (self.now, None, 0); }
    }
    /// The fewest there were lately.
    pub fn least(&self) -> Option<i32> { self.now.into_iter().chain(self.before).min() }
    pub fn usual(&self) -> Option<f32> { self.usual }
    /// What was, is over.
    pub fn anew(&mut self) { (self.now, self.before, self.n) = (None, None, 0); }
}
/// Sixteenths from one below nought, in a byte; and the last of them for not known.
pub fn pack(u: Option<f32>) -> u8 { u.map_or(255, |u| ((u + 1.) * 16.).max(0.).min(254.) as u8) }
pub fn unpack(b: u8) -> Option<f32> { (b != 255).then_some(b as f32 / 16. - 1.) }
