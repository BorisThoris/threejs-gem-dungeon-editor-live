//! What is asked of the weapons and of what they strike, measured in the real rules: one table for each part, for `scripts/weapon-rig.mjs` to judge.
//!     cargo run -p gem_core --release --example rig -- hold|meet|cut
//! `hold`: what every weapon comes to by its own grains, beside the numbers it was given. `meet`: an edge of every stuff against what stands in
//! spilt oil. `cut`: a strong blow at a slime, through the middle and beside it, and who is alive after it.

use gem_core::map::*;
use gem_core::*;
use gem_matter::{Act, Figure, Part, Stuff, plan, pose};

const UP: f32 = -std::f32::consts::FRAC_PI_2;

fn bare(x: f32, y: f32) -> World {
    let mut w = World::lab(7);
    w.mobs.clear();
    w.lost.clear();
    for t in &mut w.floor.things { if t.kind != ThingKind::Brazier { t.gone = true; } }
    w.lab_relaid();
    w.lab_stand(x, y);
    (w.player.face, w.player.safe_until) = (UP, f32::MAX);
    w
}
fn wield(w: &mut World, a: Weapon) {
    if !w.player.weapons.contains(&a) { w.player.weapons.push(a); }
    w.player.weapon = a;
}
/// One blow, and the steps after it until all of it is over. Whoever `on` is stays where it is.
fn blow(w: &mut World, charged: bool, pitch: f32, steps: usize, on: Option<(u32, f32, f32)>, mut each: impl FnMut(&World)) {
    let hold = (w.player.charge_time() * 60.).ceil() as usize + 2;
    for k in 0..steps {
        if let Some((id, x, y)) = on && let Some(m) = w.mobs.iter_mut().find(|m| m.id == id) { (m.x, m.y, m.px, m.py) = (x, y, x, y); if m.mode != Mode::Idle { m.set(Mode::Idle); } }
        w.step(&Input { attack: if charged { k < hold } else { k == 0 }, combat: charged && k < hold, aim: Some(UP), pitch, ..Input::default() });
        each(w);
    }
}

fn hold() {
    println!("weapon\tweight\tbalance\tswing weight\treach by grains\treach given\twindup by grains\twindup given\tharm by grains\tharm given\tcalled");
    let all = [(Weapon::Sword, Figure::WSword), (Weapon::Spear, Figure::WSpear), (Weapon::Axe, Figure::WAxe), (Weapon::Maul, Figure::WMaul), (Weapon::Greatsword, Figure::WGreatsword),
        (Weapon::Bill, Figure::WBill), (Weapon::Knife, Figure::WKnife), (Weapon::Pick, Figure::WPick), (Weapon::Staff, Figure::WStaff), (Weapon::Flail, Figure::WFlail)];
    let mut sword = None;
    for (a, f) in all {
        let mut w = bare(9.5, 7.2);
        w.lab_found(f, (0., 1.), 9.5, 6.5);
        for _ in 0..60 { w.step(&Input { aim: Some(UP), ..Input::default() }); }
        w.step(&Input { use_: true, aim: Some(UP), ..Input::default() });
        let Some(p) = &w.player.gear.piece else { println!("{a:?}\tcannot be taken up: {}", w.prompt.as_ref().map_or("", |p| &p.text)); continue };
        let pl = plan(p.figure);
        let mut parts: Vec<Part> = vec![];
        pose(p.figure, Act::Idle, 0., &mut parts);
        let (mut m, mut along, mut turns) = (0f32, 0f32, 0f32);
        for (s, k) in pl.slots.iter().zip(&p.body.skin).filter(|(_, k)| k.held) {
            let at = p.grip.1.back(parts[s.part as usize].put(s.at) - p.grip.0);
            let much = k.stuff.weighs().abs() * if s.core { gem_core::tuning::shards::CORE_WEIGHS } else { 1. };
            m += much; along += much * at.2; turns += much * (at.0 * at.0 + at.2 * at.2);
        }
        let one = *sword.get_or_insert((m, turns));
        let (i, is) = (a.info(), &p.is);
        println!("{a:?}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.3}\t{:.3}\t{}\t{}\t{}", m / one.0, along / m, turns / one.1, is.reach, i.reach, is.windup, i.windup, is.damage, i.damage, is.name);
    }
}

fn meet() {
    println!("edge\tpommel\ton\tlit\tgrains lost there\tedge left");
    let edges = [Stuff::Iron, Stuff::Gold, Stuff::Bone, Stuff::Wood, Stuff::Stone, Stuff::Flint, Stuff::Gem, Stuff::Fireglass, Stuff::Ice];
    // The pommel makes sparks today. Where it lights nothing either, the staging is at fault and not the rule.
    for (e, pommel) in edges.into_iter().map(|e| (e, false)).chain([(Stuff::Iron, true)]) { for on in ["bone", "iron", "stone", "wood"] {
        if e.hone().is_none() { println!("{e:?}\t0\t{on}\t-\t-\tno edge"); continue; }
        let mut w = bare(9.5, 7.1);
        wield(&mut w, Weapon::Sword);
        if e != Stuff::Iron { w.lab_edge(e); }
        if pommel { w.player.relics.push(Relic::Flint); }
        let (x, y) = (9.5, 5.95);
        let id = match on {
            "bone" | "iron" => Some(w.lab_guard(x, y, on == "iron")),
            "stone" => { w.lab_pillar(x, y); None }
            _ => { w.lab_rest(ThingKind::Crate, x, y); None }
        };
        if let Some(id) = id { let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); (m.hp, m.max_hp) = (40, 40); }
        for _ in 0..110 { let at = id.map(|id| (id, x, y)); blow(&mut w, false, 0., 1, at, |_| {}); if w.player.ready_at <= w.time { break; } }
        w.lab_pour(Stuff::Oil, x, y + 0.1);
        w.lab_pour(Stuff::Oil, x, y + 0.5);
        let held = |w: &World| id.and_then(|id| w.mobs.iter().find(|m| m.id == id)).map_or(0, |m| m.body.left) as i32;
        let had = held(&w);
        let mut lit = false;
        for _ in 0..3 { blow(&mut w, false, -0.12, 60, id.map(|id| (id, x, y)), |w| lit |= !w.fires.is_empty()); }
        let left = w.player.gear.bound.edges[Weapon::Sword as usize].as_ref().map_or("-".into(), |e| e.left.to_string());
        let gone = if id.is_some() { (had - held(&w)).to_string() } else { "-".into() };
        println!("{e:?}\t{}\t{on}\t{}\t{gone}\t{left}", pommel as u8, lit as u8);
    } }
}

/// One strong blow at a creature, straight through the middle or so far beside it, and who is alive after it with how much of what it was made of.
fn cut() {
    println!("creature\tblow\taside\tstruck\talive after\tshare of each\tshare gone");
    let grains = |m: &Mob| if m.body.skin.is_empty() { plan(m.figure()).slots.len() } else { m.body.left as usize } as f32;
    for kind in [MobKind::Slime, MobKind::Gob] { for a in [Weapon::Sword, Weapon::Axe, Weapon::Maul] { for aside in [0., 0.25] {
        let (x, y) = (9.5, 5.9);
        let mut w = bare(x + aside, 7.1);
        wield(&mut w, a);
        for _ in 0..40 { w.step(&Input { aim: Some(UP), ..Input::default() }); }
        let id = w.lab_beast(kind, x, y);
        let whole = w.mobs.iter().find(|m| m.id == id).map(grains).unwrap();
        // Life enough for any blow here: what is asked is what the edge does to it, and not whether it is the last.
        for m in &mut w.mobs { (m.hp, m.max_hp) = (40, 40); }
        blow(&mut w, true, -0.55, 170, Some((id, x, y)), |_| {});
        let struck = w.mobs.iter().find(|m| m.id == id).is_none_or(|m| !m.body.skin.is_empty() || m.hp <= 0);
        let mut left: Vec<f32> = w.mobs.iter().filter(|m| m.hp > 0).map(|m| grains(m) / whole).collect();
        left.sort_by(|a, b| b.total_cmp(a));
        let each = if left.is_empty() { "-".into() } else { left.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" ") };
        println!("{kind:?}\t{a:?}\t{aside}\t{}\t{}\t{each}\t{:.2}", struck as u8, left.len(), 1. - left.iter().sum::<f32>());
    } } }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("hold") => hold(),
        Some("meet") => meet(),
        Some("cut") => cut(),
        _ => { eprintln!("rig hold|meet|cut"); std::process::exit(2); }
    }
}
