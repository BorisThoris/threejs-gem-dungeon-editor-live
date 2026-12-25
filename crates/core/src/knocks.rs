//! The Warden never says a word. It knocks on its own iron, once for each gem the player carries, and the whole floor hears.
//!
//! It counts when it has come to a stand and has nothing better to do, and again shortly after there is one more to count.
//! Whatever else comes up, it stops where it was. This is for ears and eyes only: nobody goes by it, it is no noise to the
//! creatures and it throws no dice, so a run is the same as if it kept its hands still.
//!
//! It counts for somebody. On the last floor over the Crown a full count is answered: one knock, from down the stair.

use gem_matter::same::Same;
use crate::state::*;
use crate::tuning::knocks::*;
use gem_matter::Can;

/// How far it has got with counting. Times are of the world.
#[derive(Clone, Copy, Debug, Default)]
pub struct Knocks {
    /// The number it last gave out, or set out to.
    told: i32, /// Of the count it is at: how many there are, how many it has knocked, and when the next one is due.
    of: i32, done: i32, next: f32,
    /// Since when there have been more gems, or fewer, than it told; and until when it does not count merely because it stands still.
    news: Option<f32>, rests: f32, /// When it is answered, if it is going to be; and whether it ever was.
    answer: Option<f32>, pub answered: bool,
}
crate::pack::pack!(Knocks { told, of, done, next, news, rests, answer, answered });

/// Seconds from the `n`th knock to the one after it.
fn gap(n: i32) -> f32 { if n % 5 == 0 { FIVES } else { APART } }

impl World {
    pub(crate) fn knock_step(&mut self, m: &Mob) {
        let (time, gems) = (self.time, self.player.gems);
        let mut k = self.sim.warden.knocks;
        if k.answer.is_some_and(|at| time >= at) {
            (k.answer, k.answered) = (None, true);
            let (x, y) = self.floor.exit;
            self.emit(Ev::Answers, x, y, 0.);
        }
        // Hunting, reeling or running it has other things in mind, and without the arm it has nothing to knock with.
        let free = matches!(m.mode, Mode::Wander | Mode::Seek) && m.can(Can::Grip) > 0.1;
        k.news = if gems == k.told { None } else { k.news.or(Some(time)) };
        if k.done < k.of && !free { (k.done, k.of, k.rests) = (0, 0, time + BROKEN_OFF); }
        if k.done < k.of {
            if time >= k.next {
                k.done += 1;
                k.next = time + gap(k.done);
                // On its breast, which is in front of it.
                let (x, y) = (m.x + m.face.cosine() * 0.4, m.y + m.face.sine() * 0.4);
                self.events.push(Event { kind: Ev::Knock, x, y, h: m.h + 1.5, n: k.done as f32, cells: k.of as u64, mob: Some(m.kind) });
                if k.done == k.of { k.rests = time + RESTS; if self.depth == crate::tuning::FLOORS { k.answer = Some(time + ANSWERS); } }
            }
        } else if free && k.news.map_or(gems > 0 && !m.moving && time >= k.rests, |at| time - at >= HEARS_OF_IT) {
            (k.told, k.of, k.done, k.next, k.news) = (gems, gems, 0, time, None);
        }
        self.sim.warden.knocks = k;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MobKind;
    use gem_matter::Zone;

    /// The Warden by itself, a room away from somebody it does not see.
    fn alone(gems: i32) -> World {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_beast(MobKind::Warden, 3.5, 7.);
        w.player.gems = gems;
        w
    }
    /// The knocks in so many seconds, each with its time, while it does `mode` and nothing else.
    fn knocks(w: &mut World, mode: Mode, s: f32) -> Vec<(f32, i32, u64)> {
        let mut out = vec![];
        for _ in 0..(s / crate::tuning::DT) as usize {
            w.time += crate::tuning::DT;
            w.events.clear();
            let mut m = w.mobs[0].clone();
            (m.mode, m.moving) = (mode, false);
            w.knock_step(&m);
            out.extend(w.events.iter().filter(|e| e.kind == Ev::Knock).map(|e| (w.time, e.n as i32, e.cells)));
        }
        out
    }

    #[test]
    fn it_knocks_once_for_each_gem() {
        for gems in [1, 4, 7, 23] {
            let all = knocks(&mut alone(gems), Mode::Wander, RESTS);
            assert_eq!(all.iter().map(|k| k.1).collect::<Vec<_>>(), (1..=gems).collect::<Vec<_>>());
            assert!(all.iter().all(|k| k.2 == gems as u64));
            // After each fifth there is a breath.
            for p in all.windows(2) { assert_eq!(p[1].0 - p[0].0 > (APART + FIVES) / 2., p[0].1 % 5 == 0, "{p:?}"); }
        }
        assert!(knocks(&mut alone(0), Mode::Wander, 60.).is_empty(), "nothing to count, and it does not say so");
    }

    #[test]
    fn one_more_gem_is_one_more_knock_and_soon() {
        let mut w = alone(2);
        assert_eq!(knocks(&mut w, Mode::Wander, 5.).len(), 2);
        assert!(knocks(&mut w, Mode::Wander, 5.).is_empty(), "it does not go on about it");
        w.player.gems = 3;
        assert_eq!(knocks(&mut w, Mode::Seek, 5.).len(), 3);
        // Spent, and that is known as well.
        w.player.gems = 1;
        assert_eq!(knocks(&mut w, Mode::Wander, 5.).len(), 1);
    }

    #[test]
    fn it_leaves_off_when_there_is_somebody_to_go_for() {
        let mut w = alone(9);
        let some = knocks(&mut w, Mode::Wander, HEARS_OF_IT + 1.5);
        assert!((2..6).contains(&some.len()), "{some:?}");
        assert!(knocks(&mut w, Mode::Chase, 20.).is_empty());
        assert_eq!(knocks(&mut w, Mode::Seek, RESTS / 2.).len(), 9, "and then it begins again at one");
    }

    /// Deep down somebody has heard it: one knock, after the last of them, and only there.
    #[test]
    fn on_the_last_floor_a_full_count_is_answered_once() {
        let answers = |w: &mut World, mode: Mode, s: f32| {
            let (mut out, mut last) = (vec![], 0.);
            for _ in 0..(s / crate::tuning::DT) as usize {
                w.time += crate::tuning::DT;
                w.events.clear();
                let mut m = w.mobs[0].clone();
                (m.mode, m.moving) = (mode, false);
                w.knock_step(&m);
                for e in &w.events { match e.kind { Ev::Knock => last = w.time, Ev::Answers => out.push(w.time - last), _ => {} } }
            }
            out
        };
        let mut w = alone(3);
        w.depth = crate::tuning::FLOORS;
        let heard = answers(&mut w, Mode::Wander, RESTS * 0.8);
        assert!(heard.len() == 1 && (heard[0] - ANSWERS).abs() < 0.1 && w.sim.warden.knocks.answered, "{heard:?}");
        // What is broken off is no count.
        let mut w = alone(9);
        w.depth = crate::tuning::FLOORS;
        assert!(answers(&mut w, Mode::Wander, HEARS_OF_IT + 1.5).is_empty() && answers(&mut w, Mode::Chase, 20.).is_empty());
        let mut w = alone(3);
        w.depth = crate::tuning::FLOORS - 1;
        assert!(answers(&mut w, Mode::Wander, 60.).is_empty() && !w.sim.warden.knocks.answered);
    }

    #[test]
    fn without_an_arm_it_cannot() {
        let mut w = alone(4);
        w.mobs[0].strip(&[Zone::ArmR]);
        assert!(knocks(&mut w, Mode::Wander, 60.).is_empty());
    }

    /// In a run as it is played: it is heard before it is met, and it never tells a wrong number.
    #[test]
    fn in_a_run_the_count_is_right() {
        let mut heard = 0;
        for seed in 1..=4 {
            let mut w = World::new(seed, crate::data::Delver::ALL[0]);
            w.player.gems = 3;
            for _ in 0..60 * 90 {
                w.events.clear();
                w.step(&Input::default());
                let gems = w.player.gems;
                for e in w.events.iter().filter(|e| e.kind == Ev::Knock) { assert!(e.n as u64 <= e.cells && (e.cells == 3 || gems != 3)); heard += 1; }
            }
        }
        assert!(heard >= 12, "{heard}");
    }

    /// Two runs by the same hands, and in one of them it keeps still: nothing else is ever different.
    #[test]
    fn it_changes_nothing_but_what_is_heard() {
        let mut heard = 0;
        for seed in [3, 8, 21] {
            let start = || (World::new(seed, crate::data::Delver::ALL[0]), crate::bot::Bot::new(true));
            let ((mut a, mut one), (mut b, mut two)) = (start(), start());
            for step in 0..60 * 150 {
                let (i, j) = (one.play(&a), two.play(&b));
                a.step(&i);
                b.sim.warden.knocks = Knocks { told: b.player.gems, rests: f32::MAX, ..Knocks::default() };
                b.step(&j);
                let n = a.events.iter().filter(|e| matches!(e.kind, Ev::Knock | Ev::Answers)).count();
                heard += n;
                // What only flies goes with the knock: filings off whatever it struck.
                let said = |w: &World| w.events.iter().filter(|e| e.kind != Ev::Off).count();
                assert_eq!(said(&a), said(&b) + n, "{seed} at {step}");
                if step % 60 == 0 { assert_eq!(crate::tape::sums(&a), crate::tape::sums(&b), "{seed} at {step}"); }
                a.events.clear();
                b.events.clear();
                if a.phase != Phase::Play && a.phase != Phase::Descend { break; }
            }
        }
        assert!(heard > 20, "{heard}");
    }
}
