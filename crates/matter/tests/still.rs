//! That a step asks for no memory. Alone in its file, since it counts for the whole program.
#[path = "arms/game.rs"] mod game;
use game::*;
use gem_matter::Figure;
use gem_matter::sinew::{Arms, measure::STEPS};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counts;
static ASKED: AtomicUsize = AtomicUsize::new(0);
// SAFETY: everything goes on to the system's own as it came.
unsafe impl GlobalAlloc for Counts {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ASKED.fetch_add(1, Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
}
#[global_allocator] static ALL: Counts = Counts;

#[test]
fn a_step_asks_for_no_memory() {
    let w = weapon(Figure::ArmMaul);
    let c = clips(w.f)[1];
    let plan = plan_of(&w, c.act, [true; 2]);
    let asks: Vec<_> = (0..240).map(|i| { let (act, u) = c.at(i as f32 / STEPS); ask(&w, &plan, act, u) }).collect();
    let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
    let before = ASKED.load(Relaxed);
    for k in &asks { a.step(&w.tool, k); }
    a.meets(&w.tool, &gem_matter::sinew::meets::Met { along: 0.75, on: gem_matter::Stuff::Stone, by: gem_matter::Stuff::Iron, ends: true, gives: false });
    a.shoved(&w.tool, 0.5, gem_matter::V(-6., 0., 0.), 0.012, gem_matter::Stuff::Iron);
    for k in &asks { a.step(&w.tool, k); }
    a.hurt(1, 0.5);
    assert_eq!(ASKED.load(Relaxed) - before, 0, "480 steps and a blow against stone asked for memory");
}
