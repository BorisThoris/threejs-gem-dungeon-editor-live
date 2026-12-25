//! A window can refuse a frame without refusing the game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Frame { Window, Suboptimal, Offscreen, Timeout, Occluded, Outdated, Lost, DeviceLost, ZeroExtent }

impl Frame {
    pub fn window(self) -> bool { matches!(self, Self::Window | Self::Suboptimal) }
    pub fn submitted(self) -> bool { self.window() || self == Self::Offscreen }
}

/// Each device owns its own mailbox. A callback from a discarded generation
/// cannot take down its replacement. Never wait for the GPU in the frame loop.
#[derive(Default)]
pub(crate) struct Faults {
    lost: std::sync::atomic::AtomicBool,
    error: std::sync::OnceLock<String>,
}

impl Faults {
    pub fn watch(device: &wgpu::Device) -> std::sync::Arc<Self> {
        let faults = std::sync::Arc::new(Self::default());
        let lost = faults.clone();
        device.set_device_lost_callback(move |reason, message| {
            if reason != wgpu::DeviceLostReason::Destroyed {
                eprintln!("Graphics device lost: {message}");
                lost.lost.store(true, std::sync::atomic::Ordering::Release);
            }
        });
        let errors = faults.clone();
        device.on_uncaptured_error(std::sync::Arc::new(move |e: wgpu::Error| {
            let _ = errors.error.set(e.to_string());
        }));
        faults
    }

    pub fn lost(&self) -> Result<bool, String> {
        if let Some(e) = self.error.get() { return Err(e.clone()); }
        Ok(self.lost.load(std::sync::atomic::Ordering::Acquire))
    }
}

#[test]
fn only_a_window_can_uncover_the_game() {
    use Frame::*;
    for f in [Timeout, Occluded, Outdated, Lost, DeviceLost, ZeroExtent] {
        assert!(!f.submitted() && !f.window());
    }
    assert!(Offscreen.submitted() && !Offscreen.window());
    assert!(Window.window() && Suboptimal.window());
}
