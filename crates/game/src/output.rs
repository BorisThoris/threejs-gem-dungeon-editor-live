//! Count attempts separately from usable window frames. The first handoff
//! belongs to the window, even if a measurement wrote an offscreen picture.
use gem_render::Frame;

#[derive(Default)]
pub(crate) struct Output {
    pub attempts: u64,
    pub submitted: u64,
    pub windows: u64,
    pub generation: u32,
    pub rebuild: bool,
    retries: u8,
    consecutive: u8,
}

impl Output {
    pub fn note(&mut self, frame: Frame) -> Result<bool, &'static str> {
        self.attempts += 1;
        if frame.submitted() { self.submitted += 1; }
        let first = frame.window() && self.windows == 0;
        if frame.window() { self.windows += 1; }
        if frame == Frame::DeviceLost { return Err("graphics device lost, restart the game"); }
        if frame == Frame::Lost {
            self.consecutive = 0;
            if self.retries >= 2 { return Err("could not restore the graphics surface"); }
            self.retries += 1;
            self.rebuild = true;
        } else if frame.window() {
            self.consecutive = self.consecutive.saturating_add(1);
            if self.consecutive >= 30 { self.retries = 0; }
        }
        Ok(first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Frame::*;

    #[test]
    fn one_handoff_after_skipped_and_offscreen_attempts() {
        let mut o = Output::default();
        for f in [ZeroExtent, Timeout, Occluded, Outdated, Offscreen] { assert_eq!(o.note(f), Ok(false)); }
        assert_eq!(o.note(Suboptimal), Ok(true));
        assert_eq!(o.note(Window), Ok(false));
        assert_eq!((o.attempts, o.submitted, o.windows), (7, 3, 2));
    }

    #[test]
    fn a_dead_device_and_a_repeated_loss_are_terminal() {
        let mut o = Output::default();
        for _ in 0..2 {
            assert_eq!(o.note(Lost), Ok(false));
            assert!(std::mem::take(&mut o.rebuild));
            o.note(Window).unwrap();
        }
        assert!(o.note(Lost).is_err());
        assert!(Output::default().note(DeviceLost).is_err());
    }
}
