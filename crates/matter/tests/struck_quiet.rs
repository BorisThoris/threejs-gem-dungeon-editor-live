//! Nothing is allocated while somebody shakes, however long and however many.
use gem_matter::struck::*;
use gem_matter::{Act, Figure, Stuff, pose, v};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counts;
static MANY: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counts {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { MANY.fetch_add(1, Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static ALL: Counts = Counts;

#[test]
fn nothing_is_allocated_when_somebody_is_struck_or_shakes() {
    let who = [Figure::Bonehand, Figure::Warden, Figure::Rat, Figure::Slime, Figure::Crown];
    let mut shaken = Shaken::new();
    let sent = Sent { heavy: 3., ..Default::default() };
    let parts: Vec<Vec<_>> = who.iter().map(|f| { let mut p = vec![]; pose(*f, Act::Idle, 0., &mut p); p }).collect();
    let c = |f: usize| Contact { at: parts[f][0].at, way: v(1., 0., 0.), push: 10., drags: 0.02, on: Stuff::Flesh, by: Stuff::Iron };
    for (i, f) in who.iter().enumerate() { shaken.meets(i as u32, *f, &parts[i], None, Some(0.), &c(i), &sent); }
    let mut out = Vec::with_capacity(256);
    let before = MANY.load(Relaxed);
    for (i, f) in who.iter().enumerate() { shaken.meets(i as u32, *f, &parts[i], None, Some(0.), &c(i), &sent); }
    // Nor when somebody is struck who has lost something.
    for (i, f) in who.iter().enumerate() { shaken.meets(i as u32, *f, &parts[i], Some(&|k| (k % 4 > 0).then_some(Stuff::Flesh)), Some(0.), &c(i), &sent); }
    for n in 0..60 { shaken.tick(|who, tick| { tick(&Beat { parts: &parts[who as usize], has: Has::Stands, held: n < 9, soon: 1., free: None }); true }); for i in 0..who.len() { shaken.drawn(i as u32, 0.5, &mut out); } }
    assert_eq!(MANY.load(Relaxed), before);
}
