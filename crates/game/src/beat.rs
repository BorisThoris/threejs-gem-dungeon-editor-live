//! How many pictures a second a window of our own asks for, and when the next one is due. In a browser the page says when.
//!
//! The rules go at sixty steps a second whatever comes out here: what is drawn lies between two of them.

/// What the player asks for, by its place in `gem_ui::RATE`: whether to wait for the screen, and how many pictures a second at the most,
/// 0 for as many as will go. `screen`: how many it shows, 0 where nobody knows. `idle`: nothing moves but a menu, and nobody gains by more
/// of it than can be seen.
pub fn wants(rate: u32, screen: f32, idle: bool) -> (bool, f32) {
    let shown = if screen > 0. { screen } else { 60. };
    match gem_ui::RATE.get(rate as usize).map(|r| r.parse::<f32>()) {
        // Below what the screen shows it waits for the screen as well, or the picture would be torn; at the screen's own rate that is all it does.
        Some(Ok(most)) if most > shown + 1. => (false, if idle { shown } else { most }),
        Some(Ok(most)) => (true, if most < shown - 1. { most } else { 0. }),
        Some(Err(_)) if rate > 0 => (false, if idle { shown } else { 0. }),
        _ => (true, 0.),
    }
}

/// When the next picture is due, in seconds of a clock that only goes on.
#[derive(Default)]
pub struct Beat { next: f64 }
/// So close before it is due it is not worth while to sleep again.
const NEAR: f64 = 0.0003;
impl Beat {
    /// At `now` with at most `most` a second: nothing if a picture may be drawn at once, or how long to wait for it.
    pub fn due(&mut self, now: f64, most: f32) -> Option<f64> {
        if most <= 0. { self.next = now; return None; }
        let long = 1. / most as f64;
        // The clock was set to another rate, or stood.
        if self.next > now + long { self.next = now; }
        if self.next - now > NEAR { return Some(self.next - now); }
        // One that comes late does not put off those after it, unless it is so late that they would come in a heap.
        self.next = if now - self.next < long { self.next + long } else { now + long };
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_limit_is_kept_to_and_kept_even() {
        for most in [60f32, 120., 144., 240.] {
            // A sleep that ends up to 0.4 ms late, and a mouse that wakes the window in between a thousand times a second.
            let (mut b, mut now, mut drawn, mut seed) = (Beat::default(), 5f64, vec![], 7u32);
            while now < 15. {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let late = 0.0004 * (seed >> 8) as f64 / 16_777_216.;
                match b.due(now, most) { None => { drawn.push(now); now += 0.0011; } Some(wait) => now += wait.min(0.001) + if wait < 0.001 { late } else { 0. } }
            }
            let rate = drawn.len() as f64 / 10.;
            assert!((rate / most as f64 - 1.).abs() < 0.01, "{rate} for {most}");
            let odd = drawn.windows(2).map(|w| (w[1] - w[0] - 1. / most as f64).abs()).fold(0., f64::max);
            assert!(odd < 0.0011, "{odd} s off the beat at {most}");
        }
    }
    #[test]
    fn after_a_stop_they_do_not_come_in_a_heap() {
        let mut b = Beat::default();
        assert_eq!(b.due(1., 100.), None);
        assert!(b.due(1.001, 100.).is_some());
        assert_eq!(b.due(3., 100.), None);
        assert!(b.due(3.001, 100.).is_some_and(|w| w > 0.008));
        // From a slow limit to a fast one, and to none.
        assert_eq!((b.due(3.02, 10.), b.due(3.021, 240.), b.due(3.0211, 0.)), (None, None, None));
    }
    #[test]
    fn what_is_asked_for_goes_by_the_screen() {
        let at = |name: &str| gem_ui::RATE.iter().position(|r| *r == name).expect(name) as u32;
        assert_eq!(wants(0, 144., false), (true, 0.));
        assert_eq!(wants(at("144"), 143.9, false), (true, 0.), "the screen's own rate needs no other clock");
        assert_eq!(wants(at("60"), 144., false), (true, 60.));
        assert_eq!(wants(at("240"), 60., false), (false, 240.));
        assert_eq!(wants(at("240"), 60., true), (false, 60.));
        assert_eq!(wants(at("Unlimited"), 60., false), (false, 0.));
        assert_eq!(wants(at("Unlimited"), 0., true), (false, 60.), "a menu never runs free");
        assert_eq!(wants(99, 60., false), (true, 0.));
    }
}
