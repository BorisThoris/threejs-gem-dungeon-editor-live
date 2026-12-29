//! What is held back, what it does when it is let go, and that nobody is ever shut in by it.

use gem_core::flow::Why;
use gem_core::made::Made;
use gem_core::map::*;
use gem_core::*;
use gem_matter::Stuff;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { (w.player.lives, w.player.safe_until) = (9, f32::MAX); w.step(&Input { aim: Some(0.), ..Default::default() }); } w.audit().unwrap(); }
/// The one in a room somebody has seen, if there are more.
fn gate(w: &World) -> usize { let seen = |t: &Thing| w.floor.rooms[t.room].visited; w.floor.things.iter().filter(|t| t.kind == ThingKind::Sluice).max_by_key(|t| (seen(t), std::cmp::Reverse(t.id))).expect("a gate").id }
fn quiet(what: Made) -> (World, usize) { let mut w = World::lab_room(5, what); w.mobs.clear(); let g = gate(&w); (w, g) }
/// In front of the wheel, looking at it.
fn at_wheel(w: &mut World, g: usize) { let t = w.floor.things[g].clone(); let o = t.out(); (w.player.x, w.player.y, w.player.face) = (t.x + o.0 * 0.8, t.y + o.1 * 0.8, (-o.1).atan2(-o.0)); (w.player.px, w.player.py) = (w.player.x, w.player.y); }
/// So much of a stuff lies on the floor, and so much of that lower than `sill`.
fn lies(w: &World, s: Stuff, sill: f32) -> (f32, f32) {
    let (mut all, mut low) = (0., 0.);
    for c in &w.pools.cells {
        // Where it met a tub's water there is a crust, and more of it runs under that.
        let deep = if c.stuff == s { c.deep } else { 0. } + c.under.filter(|u| u.0 == s).map_or(0., |u| u.1);
        let p = w.pools.spot(c.at);
        all += deep;
        if w.floor.ground_at(p.0, p.1) < sill { low += deep; }
    }
    (all, low)
}
fn balanced(w: &World) { for s in Stuff::ALL { let (is, owed) = (w.pools.all_of(s), w.pools.owed(s)); assert!((is - owed).abs() < 0.05 + owed.abs() * 0.002, "{s:?}: {is} there, {owed} in the books"); } }

#[test]
fn the_wheel_floods_the_hollow_and_it_drains() {
    let (mut w, g) = quiet(Made::Sluice);
    at_wheel(&mut w, g);
    let face = w.player.face;
    w.step(&Input { aim: Some(face), ..Default::default() });
    assert!(w.prompt.as_ref().is_some_and(|p| p.text.contains("wheel")), "{:?}", w.prompt.as_ref().map(|p| p.text.clone()));
    w.step(&Input { aim: Some(face), use_: true, ..Default::default() });
    assert!(saw(&w, Ev::Flood) && w.floor.things[g].on);
    let before = w.pools.all_of(Stuff::Water);
    // The same floor with the gate shut: what lies in other rooms is no part of the flood.
    let (mut dry, _) = quiet(Made::Sluice);
    let without = dry.pools.all_of(Stuff::Water);
    wait(&mut dry, 1.);
    wait(&mut w, 1.);
    let (more, without) = (w.pools.all_of(Stuff::Water) - before, dry.pools.all_of(Stuff::Water) - without);
    assert!(more <= without + 0.1, "it says so first: {more} came, and {without} with the gate shut");
    wait(&mut w, 24.);
    wait(&mut dry, 24.);
    let ((all, low), other) = (lies(&w, Stuff::Water, -0.2), lies(&dry, Stuff::Water, -0.2));
    let (all, low) = (all - other.0, low - other.1);
    assert!(all > 80. && low > all * 0.4, "{low} of {all} lies low");
    let left = w.stores.iter().find(|s| s.gate == g).unwrap().left;
    assert!(left < 1., "{left} still behind it");
    balanced(&w);
    wait(&mut w, 70.);
    wait(&mut dry, 70.);
    let left = w.pools.all_of(Stuff::Water) - dry.pools.all_of(Stuff::Water);
    assert!(left < all * 0.2, "{left} of {all} is left");
    assert_eq!(w.pools.gone(Stuff::Water, Why::Lost), 0.);
    // Once is all there is.
    at_wheel(&mut w, g);
    w.step(&Input { aim: Some(face), use_: true, ..Default::default() });
    wait(&mut w, 4.);
    assert!(w.stores.iter().find(|s| s.gate == g).unwrap().left < 1.);
}

/// What lay in other rooms before is no news, and does not talk over the warning.
#[test]
fn the_warning_is_heard_out() {
    for what in [Made::Sluice, Made::Slagvault] { for n in gem_asked::seeds(20) {
        let mut w = World::lab_room(n * 100 + 5, what);
        w.mobs.clear();
        let g = gate(&w);
        w.lab_open(g);
        let said = w.notice.clone();
        for _ in 0..60 { (w.player.lives, w.player.safe_until) = (9, f32::MAX); w.step(&Input::default()); assert!(!w.notice.contains("has got as far as"), "{} instead of {said}, seed {n}", w.notice); }
    } }
}

#[test]
fn it_opens_to_a_blade_a_bomb_and_a_fire() {
    let (mut w, g) = quiet(Made::Sluice);
    at_wheel(&mut w, g);
    let face = w.player.face;
    w.equip(Weapon::Axe);
    for k in 0..900 { w.player.lives = 9; w.player.gear = Default::default(); w.step(&Input { aim: Some(face), attack: k % 30 == 0, ..Default::default() }); if saw(&w, Ev::Flood) { break; } }
    assert!(w.floor.things[g].on, "a blade");
    let (mut w, g) = quiet(Made::Sluice);
    let (x, y) = (w.floor.things[g].x, w.floor.things[g].y);
    w.lab_bomb(x, y);
    wait(&mut w, 5.);
    assert!(w.floor.things[g].on, "a bomb");
    let (mut w, g) = quiet(Made::Sluice);
    let (x, y) = (w.floor.things[g].x, w.floor.things[g].y);
    w.pools.cells.clear();
    let (mut w2, _) = quiet(Made::Sluice);
    std::mem::swap(&mut w.pools, &mut w2.pools);
    for _ in 0..40 { w.lab_light(x, y); wait(&mut w, 1.); if w.floor.things[g].on { break; } }
    assert!(w.floor.things[g].on, "a fire");
}

#[test]
fn a_flood_puts_out_what_burns_in_the_hollow() {
    let (mut w, g) = quiet(Made::Sluice);
    let low: Vec<(f32, f32)> = (0..w.floor.tiles.len()).filter(|&i| w.floor.room_at[i] == w.floor.things[g].room as i16 && w.floor.tiles[i] == Tile::Floor && w.floor.ground[i] < -0.4 && w.floor.flags[i] & SOLID == 0).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).collect();
    assert!(!low.is_empty(), "there is a hollow");
    at_wheel(&mut w, g);
    let face = w.player.face;
    w.step(&Input { aim: Some(face), use_: true, ..Default::default() });
    // Tallow burns long enough for the water to have to do it.
    let dry = { let mut d = World::lab(5); d.mobs.clear(); d.lab_pour(Stuff::Tallow, 9.5, 7.5); d.lab_light(9.5, 7.5); wait(&mut d, 1.); d.fires.len() };
    assert!(dry > 0);
    let (x, y) = low[low.len() / 2];
    for _ in 0..3 { w.lab_pour(Stuff::Tallow, x, y); }
    w.lab_light(x, y);
    wait(&mut w, 14.);
    assert!(saw(&w, Ev::Quench) || w.fires.is_empty(), "{} still burn", w.fires.len());
}

#[test]
fn slag_goes_hard_where_it_is_met_and_bears_a_foot() {
    let (mut w, g) = quiet(Made::Slagvault);
    let tub = w.floor.things.iter().find(|t| t.kind == ThingKind::Tub && t.room == w.floor.things[g].room).cloned().expect("a tub");
    let _ = tub;
    w.lab_open(g);
    wait(&mut w, 7.);
    let hot: Vec<(f32, f32)> = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Slag && c.deep > 0.4).map(|c| w.pools.spot(c.at)).collect();
    assert!(hot.len() > 10, "{} cells of slag", hot.len());
    let (x, y) = hot[hot.len() / 2];
    for _ in 0..6 { w.lab_pour(Stuff::Water, x, y); }
    let crust = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Clinker).map(|c| w.pools.spot(c.at)).filter(|p| (p.0 - x).hypot(p.1 - y) < 1.).count();
    assert!(crust >= 6, "{crust} cells of crust");
    balanced(&w);
    // The frame is stone. It is there when all of it has come and gone, whatever burnt in front of it.
    for _ in 0..4 { wait(&mut w, 10.); let t = &w.floor.things[g]; let p = (t.x, t.y); w.lab_light(p.0, p.1); }
    assert!(w.stores.iter().find(|s| s.gate == g).unwrap().left <= 0. && !w.floor.things[g].gone);
}

/// On every floor that has a gate, open: the way on, the shop, the key and everything else is where it could be walked to before,
/// through nothing that sears, within a minute; no lock has been passed; and no gem has come or gone.
#[test]
fn the_way_on_is_never_shut_and_no_lock_is_passed() {
    let (mut floors, mut gates, mut longest, mut spilt) = (0, 0, 0f32, 0f32);
    for n in gem_asked::seeds(160) { for depth in 1..=tuning::FLOORS {
        let f = Floor::generate(seed(n), depth, Options::default());
        let Some(m) = f.made.iter().find(|m| m.what.sinks()).cloned() else { continue };
        floors += 1;
        let mut w = World::lab_on(f);
        w.mobs.clear();
        let at = format!("seed {} depth {depth} {:?}", seed(n), m.what);
        let was = w.floor.reachable(false);
        let floor: Vec<bool> = w.floor.tiles.iter().map(|t| t.open()).collect();
        let solid: Vec<bool> = w.floor.flags.iter().map(|f| f & SOLID != 0).collect();
        let gems: Vec<usize> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem && !t.gone).map(|t| t.id).collect();
        let doors: Vec<(bool, bool)> = w.floor.doors.iter().map(|d| (d.locked, d.kind != DoorKind::Door && d.open > 0.)).collect();
        // Every one there is, with somebody to see it, and all at once.
        for g in w.floor.things.iter().filter(|t| t.kind == ThingKind::Sluice).map(|t| t.id).collect::<Vec<_>>() { let r = w.floor.things[g].room; w.floor.rooms[r].visited = true; w.lab_open(g); gates += 1; }
        let mut shut_for = 0.;
        for s in 0..60 {
            wait(&mut w, 1.);
            let now = w.floor.reachable(false);
            assert!((0..was.len()).all(|i| !was[i] || now[i]), "less can be walked to; {at}");
            // Furniture burns, and then there is floor where it stood, and no more than that.
            assert!((0..was.len()).all(|i| was[i] || !now[i] || solid[i]), "more can be; {at}");
            // Boards burn and there is a hole; no wall has come down.
            assert!(w.floor.opened.iter().all(|i| floor[*i]) && doors == w.floor.doors.iter().map(|d| (d.locked, d.kind != DoorKind::Door && d.open > 0.)).collect::<Vec<_>>(), "{at}");
            for d in w.floor.doors.iter().filter(|d| d.kind != DoorKind::Door && d.open == 0.) { for (x, y) in d.tiles() { assert_eq!(w.pools.on(x, y, |_| true), 0., "through a {:?}; {at}", d.kind); } }
            // With what sears for a wall.
            let sears: Vec<bool> = (0..was.len() as i32).map(|i| { let (x, y) = (i % w.floor.w, i / w.floor.w); w.pools.on(x, y, gem_matter::bank::sears) > 0.35 || w.fires.iter().any(|f| (f.x, f.y) == (x, y)) }).collect();
            let mut seen = vec![false; was.len()];
            let mut q = vec![w.floor.idx(w.floor.start.0, w.floor.start.1)];
            seen[q[0]] = true;
            while let Some(i) = q.pop() { for d in [1, -1, w.floor.w, -w.floor.w] { let j = (i as i32 + d) as usize; if !seen[j] && was[j] && !sears[j] { seen[j] = true; q.push(j); } } }
            if !seen[w.floor.idx(w.floor.exit.0, w.floor.exit.1)] { shut_for = s as f32 + 1.; }
        }
        assert!(shut_for < 45., "the stair is behind it for {shut_for} s; {at}");
        longest = longest.max(shut_for);
        spilt = spilt.max(w.pools.gone(if m.what == Made::Sluice { Stuff::Water } else { Stuff::Slag }, Why::Lost));
        // None is lost. There may be more: a crate that burns gives up what was in it.
        assert!(gems.iter().all(|i| w.floor.things[*i].kind == ThingKind::Gem && !w.floor.things[*i].gone), "{at}");
        balanced(&w);
    } }
    println!("{floors} floors, {gates} gates; the stair was behind something hot for {longest} s at the most");
    assert!(spilt < 1., "{floors} floors, {spilt} lost");
    if gem_asked::all("how many there are of all the seeds") { assert!(floors > 20, "{floors}"); }
}

/// There is lower ground in the room than the gate's, and what is behind it goes there: most of the water, and as much of the
/// slag as is not cold on the way.
#[test]
fn what_is_let_out_finds_the_low_ground() {
    for what in [Made::Sluice, Made::Slagvault] {
        let mut shares = vec![];
        for n in 0..24 {
            let mut w = World::lab_room(n * 100 + 5, what);
            w.mobs.clear();
            let g = gate(&w);
            let (t, s) = (w.floor.things[g].clone(), w.stores.iter().find(|s| s.gate == g).unwrap().stuff);
            // In a cave the hollow is where the gate is: there it is the level of the doorways that nothing is to come up to.
            let sill = { let o = t.out(); w.floor.ground_at(t.x + o.0 * 0.5, t.y + o.1 * 0.5) }.max(0.);
            let deepest = (0..w.floor.tiles.len()).filter(|&i| w.floor.room_at[i] == t.room as i16 && w.floor.tiles[i] == Tile::Floor).map(|i| w.floor.ground[i]).fold(9., f32::min);
            // The same floor with the gate shut: what lies in other rooms did not come out of it.
            let mut shut = w.clone();
            w.lab_open(g);
            // Slag is cold soon after.
            wait(&mut w, 10.);
            wait(&mut shut, 10.);
            let ((all, low), other) = (lies(&w, s, sill - 0.01), lies(&shut, s, sill - 0.01));
            let (all, low) = (all - other.0, low - other.1);
            // What has gone into standing water has gone as low as there is.
            let sunk = w.pools.gone(s, Why::Sunk) - shut.pools.gone(s, Why::Sunk);
            let left = w.stores.iter().find(|s| s.gate == g).unwrap().left;
            assert!(left < 100. && all + sunk > 20., "{left} never came, {all} and {sunk} of it are there; seed {n}");
            // It sets fire to barrels and tubs, and what was in them stops it where they stood.
            if w.pools.gone(s, Why::Set) - shut.pools.gone(s, Why::Set) > 1. { continue; }
            shares.push(((low + sunk) / (all + sunk), all, sill - deepest));
        }
        println!("{what:?} {shares:.2?}");
        assert!(shares.len() >= 14, "{what:?}: only {} that met no water", shares.len());
        assert!(shares.iter().all(|s| s.2 > 0.2), "{what:?}: {shares:.2?}");
        let most = if what == Made::Sluice { 0.5 } else { 0.25 };
        assert!(shares.iter().filter(|s| s.0 > most).count() * 10 >= shares.len() * 8, "{what:?}: {shares:.2?}");
    }
}

// ------------------------------------------------------------ by its wheel, and from a lever

fn at(w: &World, i: usize) -> &Thing { &w.floor.things[i] }
fn behind(w: &World, g: usize) -> f32 { w.stores.iter().find(|s| s.gate == g).unwrap().left }
fn uses(w: &mut World) { let face = w.player.face; w.step(&Input { aim: Some(face), use_: true, ..Default::default() }); w.step(&Input { aim: Some(face), ..Default::default() }); }
fn offer(w: &mut World) -> String { let face = w.player.face; w.step(&Input { aim: Some(face), ..Default::default() }); w.prompt.as_ref().map(|p| p.text.clone()).unwrap_or_default() }
/// A room with a gate that has a lever, and which that is.
fn levered(what: Made) -> (World, usize, usize) {
    (0..40).find_map(|n| {
        let mut w = World::lab_room(n * 100 + 5, what);
        w.mobs.clear();
        let g = gate(&w);
        let l = w.floor.things.iter().find(|t| t.kind == ThingKind::Lever && w.pull_ends(t.id) == Some(g)).map(|t| t.id)?;
        Some((w, g, l))
    }).expect("a gate with a lever")
}
/// One step from it, looking at it.
fn at_lever(w: &mut World, l: usize) { at_wheel(w, l) }

#[test]
fn a_gate_goes_up_while_its_wheel_is_turned_and_stays_where_that_is_left() {
    let (mut w, g) = quiet(Made::Sluice);
    at_wheel(&mut w, g);
    uses(&mut w);
    wait(&mut w, 1.);
    let part = at(&w, g).t;
    assert!((0.2..0.7).contains(&part), "{part}");
    // Whoever walks off leaves it to its catch.
    let o = at(&w, g).out();
    (w.player.x, w.player.y) = (w.player.x + o.0 * 2., w.player.y + o.1 * 2.);
    wait(&mut w, 1.);
    let left = at(&w, g).t;
    assert!(left > part - 0.06 && left <= part + 0.02, "{part}, and then {left}");
    wait(&mut w, 1.);
    assert_eq!(at(&w, g).t, left);
    at_wheel(&mut w, g);
    assert!(offer(&mut w).contains("fall shut"));
    uses(&mut w);
    wait(&mut w, 1.);
    assert!(at(&w, g).t == 0. && !at(&w, g).on);
    let kept = behind(&w, g);
    wait(&mut w, 3.);
    assert!(kept > 100. && behind(&w, g) == kept, "{kept} of it is kept, and then {}", behind(&w, g));
    balanced(&w);
}
#[test]
fn a_lever_holds_the_gate_up_for_as_long_as_it_is_down() {
    let (mut w, g, l) = levered(Made::Sluice);
    at_lever(&mut w, l);
    assert_eq!(offer(&mut w), "Pull the lever");
    uses(&mut w);
    wait(&mut w, 4.);
    assert_eq!((at(&w, l).t, at(&w, g).t), (1., 1.));
    let some = behind(&w, g);
    assert!(some < tuning::store::HOLDS - 10., "{some}");
    at_lever(&mut w, l);
    assert_eq!(offer(&mut w), "Push the lever back");
    uses(&mut w);
    wait(&mut w, 1.);
    let kept = behind(&w, g);
    assert!(at(&w, g).t == 0. && kept > 50., "{kept}");
    wait(&mut w, 3.);
    assert_eq!(behind(&w, g), kept);
    at_lever(&mut w, l);
    uses(&mut w);
    wait(&mut w, 25.);
    assert!(behind(&w, g) < 1., "{} never came", behind(&w, g));
    balanced(&w);
}
#[test]
fn a_gate_falls_when_the_chain_that_holds_it_up_is_cut() {
    let (mut w, g, l) = levered(Made::Sluice);
    at_lever(&mut w, l);
    uses(&mut w);
    wait(&mut w, 3.);
    assert_eq!(at(&w, g).t, 1.);
    let k = at(&w, l).n as usize - 2;
    w.floor.things[k].state = gem_core::traps::DEAD;
    wait(&mut w, 1.);
    assert_eq!((at(&w, g).t, at(&w, l).state), (0., 1), "the lever is still down, and pulls at nothing");
    assert!(behind(&w, g) > 50.);
}
#[test]
fn a_lever_without_its_arm_is_no_use_to_anybody() {
    let (mut w, g, l) = levered(Made::Sluice);
    at_lever(&mut w, l);
    w.equip(Weapon::Axe);
    let face = w.player.face;
    for k in 0..1800 { w.player.lives = 9; w.player.gear = Default::default(); w.step(&Input { aim: Some(face), attack: k % 30 == 0, ..Default::default() }); if at(&w, l).gone || !offer(&mut w).contains("lever") { break; } }
    assert!(at(&w, l).gone || !offer(&mut w).contains("lever"));
    wait(&mut w, 2.);
    assert_eq!(at(&w, g).t, 0.);
}
/// Half wound, and with a lever down.
#[test]
fn a_gate_goes_on_after_it_was_saved() {
    let (mut w, g, l) = levered(Made::Sluice);
    at_wheel(&mut w, g);
    uses(&mut w);
    wait(&mut w, 0.8);
    let same = |w: &World| { let o = World::save_unpack(&w.save_pack()).0.expect("a save"); assert!(o.save_differs(w).is_none()); o };
    let mut o = same(&w);
    wait(&mut w, 3.);
    wait(&mut o, 3.);
    assert_eq!((at(&w, g).t, behind(&w, g)), (at(&o, g).t, behind(&o, g)));
    at_lever(&mut w, l);
    uses(&mut w);
    wait(&mut w, 0.1);
    let o = same(&w);
    let all = |w: &World| w.floor.things.iter().filter(|t| t.kind == ThingKind::Lever).count();
    assert_eq!((all(&o), at(&o, l).state), (all(&w), 1));
}
/// Every chain on real floors: no two on one tile, and each goes from one that it touches to the next. Most gates have a lever.
#[test]
fn every_chain_is_whole_and_no_two_lie_on_one_tile() {
    let (mut with, mut without, mut tees, mut tiles) = (0, 0, 0, 0);
    for n in gem_asked::seeds(60) { for depth in 1..=tuning::FLOORS {
        let w = World::lab_on(Floor::generate(seed(n), depth, Options::default()));
        let say = format!("seed {} depth {depth}", seed(n));
        let mut lies = std::collections::HashSet::new();
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Line && !t.gone) {
            tiles += 1;
            tees += (t.v == 2) as i32;
            assert!(lies.insert(w.floor.idx(t.x, t.y)), "two on one tile; {say}");
            assert!(w.pull_ends(t.id).is_some(), "it pulls at nothing; {say}");
            let to = at(&w, t.n as usize - 2);
            assert!((to.x - t.x).abs() + (to.y - t.y).abs() < 1.1, "a gap in it; {say}");
        }
        for g in w.floor.things.iter().filter(|t| t.kind == ThingKind::Sluice) {
            assert!(g.v == 0 && g.t == 0., "it is down until somebody turns the wheel; {say}");
            if w.floor.things.iter().any(|t| t.kind == ThingKind::Lever && w.pull_ends(t.id) == Some(g.id)) { with += 1; } else { without += 1; }
        }
    } }
    println!("{with} gates with a lever, {without} without; {tiles} tiles of chain, {tees} where two meet");
    if gem_asked::all("how many gates of 60 seeds have a lever") { assert!(with > without * 2 && tees > 0); }
}
/// What two pull by is cut once, and then neither pulls.
#[test]
fn where_two_chains_meet_one_blow_cuts_both() {
    let mut w = World::lab(5);
    w.mobs.clear();
    let a = w.floor.add_thing(ThingKind::Dart, 9.5, 7.5, 0).id;
    assert!(w.machine_for(a));
    let bow = w.pull_ends(a).expect("a bow");
    let l = w.floor.add_thing(ThingKind::Lever, 12.5, 9.5, 0).id;
    assert!(w.lever_for(l));
    assert_eq!(w.pull_ends(l), Some(bow));
    let k = w.floor.things.iter().find(|t| t.kind == ThingKind::Line && t.v == 2).expect("where they meet").id;
    w.floor.things[k].state = gem_core::traps::DEAD;
    assert_eq!((w.pull_ends(a), w.pull_ends(l)), (None, None));
}
