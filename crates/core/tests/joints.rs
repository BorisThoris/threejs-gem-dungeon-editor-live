//! A joint of a wall is open by some share of itself: by its years, and by whatever is done to it. It carries less by as much.

use gem_core::building::SIDES;
use gem_core::data::Delver;
use gem_core::map::*;
use gem_core::pieces::*;
use gem_core::scene::Place;
use gem_core::*;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) ^ 11 }
fn go(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); } }
fn about(f: &Floor, x: i32, y: i32) -> Stands { f.stands_in([x as f32 - 1., y as f32 - 1., -4.], [x as f32 + 2., y as f32 + 2., 12.], false) }
/// How far open the joints of a place are, its years counted.
fn open(f: &Floor, s: &Stands) -> Vec<f32> { f.aged(s).into_iter().zip(&s.joints).map(|(a, j)| a.map_or(j.open, |a| a.open)).collect() }
fn at(w: &World, p: [f32; 3]) -> (Piece, Vec<Joint>) { w.floor.stands_at(p).unwrap() }
fn out(w: &World) -> usize { w.floor.walls.of.iter().map(|t| t.blocks.iter().filter(|b| !b.there).count()).sum() }
/// A place in the face of the lab's wall, where somebody stands before it.
const FACE: [f32; 3] = [7.05, 8.5, 1.2];

/// The first blow finds a wall as its years have left it, and so does whoever looks at it afterwards.
#[test]
fn a_touched_wall_is_as_old_as_it_was() {
    let (mut some, mut wide, mut worst) = (0, 0, 0f32);
    let (mut took, mut tiles) = (std::time::Duration::ZERO, 0);
    for n in gem_asked::seeds(6) {
        let mut w = World::new(seed(n), Delver::ALL[0]);
        let f = &w.floor;
        let may: Vec<(i32, i32)> = (0..f.tiles.len()).map(|i| (i as i32 % f.w, i as i32 / f.w)).filter(|p| w.wall_gives(p.0, p.1) && SIDES.iter().any(|s| f.tile((p.0 + s.0) as f32 + 0.5, (p.1 + s.1) as f32 + 0.5).open())).step_by(23).collect();
        for (x, y) in may {
            let was = about(&w.floor, x, y);
            let had = open(&w.floor, &was);
            let Some(j) = was.joints.iter().find(|j| j.to.is_some_and(|t| was.piece(t).is_some_and(|p| p.edge > 0.)) && was.piece(j.of).is_some_and(|p| p.mid()[0].floor() as i32 == x && p.mid()[1].floor() as i32 == y)) else { continue };
            let (of, to, kept) = (j.of, j.to, w.floor.walls.of.len());
            let now = std::time::Instant::now();
            assert!(w.joint_opens(j, 0.125) > 0.1, "{j:?}");
            (took, tiles) = (took + now.elapsed(), tiles + w.floor.walls.of.len() - kept);
            let is = about(&w.floor, x, y);
            assert_eq!(is.joints.len(), was.joints.len());
            for ((a, b), (j, now)) in had.iter().zip(open(&w.floor, &is)).zip(is.joints.iter().map(|j| (j, j.kept))) {
                if (j.of, j.to) == (of, to) || (Some(j.of), j.to) == (to, Some(of)) { assert!((b - a - 0.125).abs() < 1e-3); continue; }
                worst = worst.max((a - b).abs());
                some += now as u32;
                wide += (now && b > 0.15) as u32;
            }
        }
    }
    println!("{some} joints kept, {wide} of them open; {:.0} us to keep a tile", took.as_secs_f64() * 1e6 / tiles as f64);
    assert!(worst < 1e-3, "{worst}");
    if gem_asked::all("how many there are of all the seeds") { assert!(some > 2000 && wide > 50, "{some} {wide}"); }
}

/// Where the joints are open a stone comes out sooner than where they are not, and it is that stone.
#[test]
fn a_stone_in_open_joints_comes_out_first() {
    let blows = |by: f32| {
        let mut w = World::lab_walls(5, Biome::Stone, 2);
        let (q, joints) = at(&w, FACE);
        for j in joints.iter().filter(|j| j.to.is_some()) { w.joint_opens(j, by); }
        let mut n = 0;
        while out(&w) == 0 && n < 60 {
            n += 1;
            (w.player.x, w.player.y) = (6.3, 8.5);
            w.step(&Input { aim: Some(0.), attack: true, ..Default::default() });
            go(&mut w, 0.6);
        }
        (n, w.floor.stands_at(q.mid()).is_none())
    };
    let (sound, cracked) = (blows(-1.), blows(0.9));
    println!("{sound:?} blows in sound joints, {cracked:?} in open ones");
    assert!(cracked.1 && cracked.0 * 3 <= sound.0 * 2, "{cracked:?} {sound:?}");
}

/// Open all round, nothing holds it: it is heard, and then it falls. Shut again in time, it stays.
#[test]
fn a_stone_that_nothing_holds_falls_and_is_heard_first() {
    for mends in [false, true] {
        let mut w = World::lab_walls(5, Biome::Stone, 2);
        go(&mut w, 0.5);
        let (q, joints) = at(&w, FACE);
        for j in joints.iter().filter(|j| j.to.is_some()) { w.joint_opens(j, 1.); }
        let (mut said, mut fell) = (None, None);
        for t in 0..240 {
            w.events.clear();
            w.player.lives = 9;
            w.step(&Input::default());
            if mends && t == 20 { for j in &joints { w.joint_opens(j, -1.); } }
            if said.is_none() && w.events.iter().any(|e| e.kind == Ev::Groan) { said = Some(t); }
            if fell.is_none() && w.floor.stands_at(q.mid()).is_none() { fell = Some(t); }
        }
        println!("mended {mends}: said at {said:?}, fell at {fell:?}");
        assert!(said.is_some() && if mends { fell.is_none() } else { fell.unwrap() >= said.unwrap() + 48 });
    }
}

/// What has been done to a joint is written down with the rest, and what its years did is not.
#[test]
fn an_opened_joint_is_in_the_save() {
    // The lab writes only what a line of text can say; a real save holds all of it.
    let (at, mut w, (x, y)) = Place::ALL.into_iter().find_map(|at| {
        let w = World::lab_at(5, at);
        let f = &w.floor;
        let p = (0..f.tiles.len()).map(|i| (i as i32 % f.w, i as i32 / f.w)).find(|p| w.wall_gives(p.0, p.1))?;
        Some((at, w, p))
    }).unwrap();
    let was = about(&w.floor, x, y);
    let j = *was.joints.iter().find(|j| j.to.is_some_and(|t| was.piece(t).is_some_and(|p| p.edge > 0.)) && was.piece(j.of).is_some_and(|p| p.mid()[0].floor() as i32 == x && p.mid()[1].floor() as i32 == y)).unwrap();
    w.joint_opens(&j, 0.25);
    let s = w.lab_text(5, at);
    assert_eq!(s.matches(" joint=").count(), 1, "{s}");
    let v = World::lab_read(&s).unwrap().0;
    let (a, b) = (about(&w.floor, x, y), about(&v.floor, x, y));
    assert_eq!((&a, open(&w.floor, &a)), (&b, open(&v.floor, &b)));
}
