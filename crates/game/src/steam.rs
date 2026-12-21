//! Steam: achievements, and the overlay that comes with being a Steam process. Optional in every sense.

use gem_core::Deed;

pub struct Steam { client: steamworks::Client }

impl Steam {
    /// None when Steam is not running; the game does not mind.
    pub fn start() -> Option<Steam> { steamworks::Client::init().ok().map(|client| Steam { client }) }
    pub fn run(&self) { self.client.run_callbacks(); }
    pub fn deed(&self, d: Deed) {
        let stats = self.client.user_stats();
        if stats.achievement(d.info().2).set().is_ok() { let _ = stats.store_stats(); }
    }
}
