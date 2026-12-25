//! What a run needs that is there to be timed: hands that do the same every time, and four places to be in.
//!
//! `--autoplay SECONDS --paced RATE` keeps to so many pictures a second by the clock the player's own limit has, 0 for as many as will go,
//! and draws into a picture of its own, for a window nobody sees is only given back twice a second. `--hands` puts these hands in the
//! bot's place, `--in yard|floor|fire|fight` says where. `--measure SECONDS --trace FILE` is for somebody at their own screen: they play, it writes
//! down how the pictures came, and closes. Nothing of theirs is written but that file.

use crate::hands::Hands;
use gem_core::World;
use gem_core::map::MobKind;
use gem_matter::Stuff;
use web_time::{Duration, Instant};
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage { Yard, Floor, Fire, Fight }
impl Stage {
    pub fn named(s: &str) -> Option<Stage> { Some(match s { "yard" => Stage::Yard, "floor" => Stage::Floor, "fire" => Stage::Fire, "fight" => Stage::Fight, _ => return None }) }
    /// Whether it is set up in the lab's hall.
    pub fn staged(self) -> bool { matches!(self, Stage::Fire | Stage::Fight) }
    /// Keeps it as it should be, once a second: a fire that has something to burn, and somebody left to fight.
    pub fn tend(self, w: &mut World) {
        w.player.lives = 3;
        if !self.staged() { return; }
        let (x, y) = MIDDLE;
        for (i, (dx, dy)) in [(-1.6, 0.), (1.2, -0.8), (0., -2.2)].into_iter().enumerate() {
            if self == Stage::Fire || i == 0 { w.lab_pour(Stuff::Oil, x + dx, y + dy); w.lab_light(x + dx, y + dy); }
        }
        let alive = w.mobs.iter().filter(|m| !m.gone).count();
        for i in alive..if self == Stage::Fight { 7 } else { 0 } {
            let (dx, dy) = (i as f32 - 3., -1.5 - (i % 2) as f32);
            if i % 3 == 2 { w.lab_beast(MobKind::Cutpurse, x + dx, y + dy); } else { w.lab_guard(x + dx, y + dy, i % 3 == 1); }
        }
    }
}
/// The middle of the lab's hall.
const MIDDLE: (f32, f32) = (9.5, 5.);

/// Between two blows, and between two turns of the head: no multiple of a step or of a picture at any rate, so that they come at every
/// moment of both.
const BLOW: f64 = 0.4637;
const TURN: f64 = 0.0913;
/// Hands that walk to and fro, look about and strike, by the clock and not by the picture: what falls between two pictures is there for
/// the next one, with the moment it was done.
pub struct Script { from: Instant, blows: u32, turns: u32, down: bool }
impl Script {
    pub fn new(now: Instant) -> Script { Script { from: now, blows: 0, turns: 0, down: false } }
    /// All that was done until now. Returns when the first blow of it fell, and the first turn.
    pub fn until(&mut self, now: Instant, h: &mut Hands, s: &gem_ui::Settings) -> [Option<Instant>; 2] {
        let t = (now - self.from).as_secs_f64();
        let mut first = [None; 2];
        if std::mem::take(&mut self.down) { h.click(0, false); }
        while (self.blows + 1) as f64 * BLOW <= t {
            self.blows += 1;
            first[0].get_or_insert(self.from + Duration::from_secs_f64(self.blows as f64 * BLOW));
            h.click(0, true);
            self.down = true;
        }
        while (self.turns + 1) as f64 * TURN <= t {
            self.turns += 1;
            first[1].get_or_insert(self.from + Duration::from_secs_f64(self.turns as f64 * TURN));
            h.turn(if self.turns / 12 % 2 == 0 { 9. } else { -9. }, 0.);
        }
        // A second forward, a second back, by the keys that come with the game.
        let on = t as u32 % 2 == 0;
        for (k, is) in [(KeyCode::KeyW, on), (KeyCode::KeyS, !on)] { if h.holds(k) != is { h.key(k, is, false, s, false); } }
        first
    }
}

#[test]
fn the_same_is_done_at_every_rate() {
    let s = gem_ui::Settings::default();
    for hz in [30, 60, 144, 240, 1000] {
        let from = Instant::now();
        let (mut script, mut h, mut blows, mut late) = (Script::new(from), Hands::new(), 0, 0f64);
        for i in 0..=hz * 5 {
            let now = from + Duration::from_secs_f64(i as f64 / hz as f64);
            let [b, _] = script.until(now, &mut h, &s);
            if let Some(b) = b { blows += 1; late = late.max((now - b).as_secs_f64()); }
            assert_eq!(h.take(1. / hz as f32, &s).0.attack, b.is_some());
        }
        assert_eq!(blows, 10, "{hz}");
        assert!(late <= 1. / hz as f64, "{hz}: {late}");
    }
}
