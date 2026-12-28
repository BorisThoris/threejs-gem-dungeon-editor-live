//! Whether a blow lands on what it is seen to go over. The weapon is put where the renderer draws it (`Fit` and the ready offset in
//! `render/src/hands.rs`, at 90 degrees across a 16:9 picture), four times in each step, and compared with what the rules struck.
//!     cargo run -p gem_core --release --example swings -- [--weapon Sword,Axe] [--blow light,charged,special] [--on guard,gob] [--moves stands,turns,strafes] [--fov 90] [--map] [--out cases.tsv]
//! `over`: places of the body the drawn weapon goes over on the screen. `into`: those of them it is drawn as deep as, or deeper.
use gem_core::map::*;
use gem_core::*;
use gem_core::tuning::DT;
use gem_matter::{Act as Do, Figure, Part, R, V, Zone, hands, plan, pose};
use std::collections::{BTreeMap, HashMap};

const CELL: f32 = 0.02;
/// So many places have to be crossed before anybody would say that it went through them.
const SEEN: usize = 25;

struct Fit { scale: f32, by: (f32, f32) }
fn seen_at(f: Figure, act: Do, t: f32) -> Vec<V> { let mut at = vec![]; pose(f, act, t, &mut at); plan(f).slots.iter().map(|s| at[s.part as usize].put(s.at)).collect() }
fn fit(f: Figure, tan: (f32, f32)) -> Fit {
    let (x, y) = (tan.0 * 430. / 320., tan.1 * 430. / 180.);
    let scale = (x * y).sqrt();
    let (mut sum, mut n) = (0f32, 0f32);
    for (act, t) in [(Do::Idle, 0.), (Do::Attack, 0.45)] { for v in seen_at(f, act, t) {
        let (x, y) = (v.1 / v.0, v.2 / v.0);
        if v.0 > 0.05 && x.abs() < 320. / 430. && y.abs() < 180. / 430. { sum += x; n += 1.; }
    } }
    Fit { scale, by: (sum / n.max(1.) * (x - scale), scale * 180. / 430. - tan.1) }
}
fn smooth(k: f32) -> f32 { let k = k.clamp(0., 1.); k * k * (3. - 2. * k) }
fn away(age: f32, wind: f32, back: f32) -> f32 { smooth(age / (wind * 0.67).max(0.05)) * (1. - smooth((age - wind - back * 0.65) / (back * 0.35).max(0.05))) }
fn goes(age: f32, wind: f32, back: f32) -> f32 { if age >= wind + back { 0. } else if age < wind { smooth(age / wind) } else { 1. - smooth((age - wind) / back * 7. / 4. - 1.) } }

/// Where every place of the weapon is in the eye's own space, ahead, right and up, and the turn of the view it is drawn in.
fn drawn(w: &World, f: Figure, fit: &Fit, since: f32) -> Option<(Vec<V>, (f32, f32), f32)> {
    let p = &w.player;
    if p.act != Act::Attack { return None; }
    let (wind, back) = p.swing_times();
    let t = p.swing_view_age(since);
    if t >= wind + back { return None; }
    let u = if t < wind { t / wind * hands::BLOW_LANDS } else { hands::BLOW_LANDS + (t - wind) / back * 4. / 7. };
    let u = p.swing.rebound(t, wind, back, hands::BLOW_LANDS).unwrap_or(u);
    let act = p.blow_motion(p.weapon);
    let (mut at, (grip, turn)) = (vec![], hands::grip(f, act, u));
    pose(f, act, u, &mut at);
    let (long, wide) = gem_core::make::proportions(p.weapon, None);
    let rest = 1. - away(t, wind, back);
    let (near, lift) = if matches!(p.weapon, Weapon::Greatsword | Weapon::Maul) { (0.32, 0.36) } else { (0.24, 0.20) };
    let shift = V(-near * rest, 0., lift * rest);
    let to = |s: &gem_matter::Slot| {
        let v = turn.back(at[s.part as usize].put(s.at) - grip);
        let v = grip + turn.go(V(v.0 * wide, v.1 * wide, v.2 * long)) + shift;
        V(v.0, v.1 * fit.scale + v.0 * fit.by.0, v.2 * fit.scale + v.0 * fit.by.1)
    };
    let k = if p.thrust_shape().is_some() { 0. } else { goes(t, wind, back) };
    Some((plan(f).slots.iter().filter(|s| s.zone == Zone::Held).map(to).collect(), (p.swing.lean.0 * k - p.swing_heading(t), p.swing.lean.1 * k), u))
}

#[derive(Default, Clone, Copy)]
struct Case { over: usize, into: usize, early: usize, late: usize, hit: bool, said: bool }

fn strike(base: &World, on: &str, weapon: Weapon, blow: &str, far: f32, side: f32, pitch: f32, tan: (f32, f32), moves: &str) -> Option<Case> {
    let mut w = base.clone();
    let face = -std::f32::consts::FRAC_PI_2;
    let a = face + side.to_radians();
    let (x, y) = (9.5 + far * a.cos(), 9. + far * a.sin());
    let id = match on { "guard" => w.lab_guard(x, y, false), "row" => { let id = w.lab_guard(x, y, false); w.lab_guard(x + 0.75, y, false); id } "clad" => w.lab_guard(x, y, true), "gob" => w.lab_beast(MobKind::Gob, x, y), "rat" => w.lab_beast(MobKind::Rat, x, y), _ => panic!("nobody called {on}") };
    w.lab_stand(9.5, 9.); w.player.face = face;
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    if w.player.weapon != weapon && !w.equip(weapon).is_empty() { return None; }
    let aim = Input { aim: Some(face), pitch, ..Input::default() };
    let still = |w: &mut World, t: f32| for m in &mut w.mobs { if m.mode != Mode::Dead {
        let (across, on) = match moves { "crosses" => (2., 0.), "backs" => (0., 1.5), "comes" => (0., -1.5), _ => (0., 0.) };
        let (x, y) = if m.id == id { (x, y) } else { (x + 0.75, y) };
        m.mode = Mode::Idle; m.timer = 1.; m.face = a + std::f32::consts::PI;
        (m.x, m.y) = (x - a.sin() * across * t + a.cos() * on * t, y + a.cos() * across * t + a.sin() * on * t);
    } };
    for _ in 0..90 { still(&mut w, 0.); w.player.lives = 9; w.step(&aim); }
    let hp = w.mobs.iter().find(|m| m.id == id)?.hp;
    let charge = (w.player.charge_time() / DT).ceil() as usize + 2;
    let f = w.player.gear.like(weapon).arm();
    let fit = fit(f, tan);
    let (mut c, mut spare, mut stood) = (Case::default(), [vec![], vec![]], Vec::<Part>::new());
    let mut crossed: HashMap<usize, (bool, f32)> = HashMap::new();
    for k in 0..130 {
        // What moves does so once the blow is let go.
        let t = (k as f32 - if blow == "charged" { charge as f32 } else { 0. }).max(0.) * DT;
        still(&mut w, t); w.player.lives = 9;
        let aim = Input { aim: Some(face + match moves { "turns" => 2.5 * t, "returns" => -2.5 * t, _ => 0. }), mx: if moves == "strafes" { 1. } else { 0. }, my: if moves == "advances" { -1. } else { 0. }, ..aim.clone() };
        w.step(&match blow { "light" => Input { attack: k == 0, ..aim.clone() }, "charged" => Input { combat: k < charge, attack: k < charge, ..aim.clone() }, _ => Input { heavy: k == 0, ..aim.clone() } });
        c.hit |= w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < hp || m.body.skin.iter().any(|g| !g.held)) || on != "row" && w.events.iter().any(|e| matches!(e.kind, Ev::Hit | Ev::Blocked));
        c.said |= w.events.iter().any(|e| matches!(e.kind, Ev::Clang));
        if c.hit { break; }
        let m = w.mobs.iter().find(|m| m.id == id)?;
        m.stand(1., &mut stood, &mut spare);
        for sub in 1..=4 {
            let Some((arm, turned, u)) = drawn(&w, f, &fit, sub as f32 * DT / 4.) else { continue };
            let mut cells: HashMap<(i32, i32), f32> = HashMap::new();
            for v in arm { if v.0 > 0.1 {
                let (h, z) = ((v.1 / v.0 / CELL).floor() as i32, (v.2 / v.0 / CELL).floor() as i32);
                if (v.1 / v.0).abs() < tan.0 && (v.2 / v.0).abs() < tan.1 { let e = cells.entry((h, z)).or_insert(v.0); *e = e.max(v.0); }
            } }
            // The weapon is drawn in a view that is turned to what it is meant for: a body is looked at in that same view.
            let ((s, co), (up, flat)) = ((w.player.face + turned.0).sin_cos(), (pitch + turned.1).sin_cos());
            let axes = R(V(co * flat, s * flat, up), V(-s, co, 0.), V(-co * up, -s * up, flat));
            let eye = V(w.player.x, w.player.y, w.player.eyes());
            for (i, slot) in plan(m.figure()).slots.iter().enumerate() {
                if matches!(slot.zone, Zone::Held | Zone::Loose) || m.body.skin.get(i).is_some_and(|g| !g.held) { continue; }
                let v = axes.back(stood[slot.part as usize].put(slot.at) - eye);
                if v.0 < 0.1 { continue; }
                if let Some(deep) = cells.get(&((v.1 / v.0 / CELL).floor() as i32, (v.2 / v.0 / CELL).floor() as i32)) {
                    let e = crossed.entry(i).or_insert((false, u)); e.0 |= *deep >= v.0 - 0.08;
                }
            }
        }
    }
    c.over = crossed.len();
    c.into = crossed.values().filter(|c| c.0).count();
    c.early = crossed.values().filter(|c| c.1 < 2. / 7.).count();
    c.late = crossed.values().filter(|c| c.1 > 4. / 7.).count();
    Some(c)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let of = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let some = |k: &str, d: &str| of(k).unwrap_or(d.into()).split(',').map(str::to_lowercase).collect::<Vec<_>>();
    let (arms, blows, ons) = (some("--weapon", "sword,knife,spear,axe,maul,greatsword,bill,pick,flail"), some("--blow", "light,charged,special"), some("--on", "guard"));
    let ways = some("--moves", "stands");
    let fov: f32 = of("--fov").map_or(90., |v| v.parse().unwrap());
    let tan = { let t = (fov.to_radians() / 2.).tan(); (t, t * 9. / 16.) };
    let mut base = World::lab(7);
    base.mobs.clear();
    for t in &mut base.floor.things { t.gone = true; }
    base.lab_relaid();
    let (fars, sides): (Vec<f32>, Vec<f32>) = ((0..14).map(|k| 0.7 + 0.2 * k as f32).collect(), (-5..=5).map(|k| k as f32 * 10.).collect());
    let mut jobs = vec![];
    for &w in Weapon::ALL { if arms.contains(&format!("{w:?}").to_lowercase()) { for b in &blows { for on in &ons { for way in &ways { for &pitch in &[-0.3f32, -0.1, 0.05] { for &far in &fars { for &side in &sides { jobs.push((w, b.as_str(), on.as_str(), pitch, far, side, way.as_str())); } } } } } } } }
    let (next, done) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(BTreeMap::new()));
    std::thread::scope(|s| for _ in 0..8 { s.spawn(|| loop {
        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(&(w, b, on, pitch, far, side, way)) = jobs.get(k) else { break };
        let c = strike(&base, on, w, b, far, side, pitch, tan, way);
        done.lock().unwrap().insert(k, c);
    }); });
    let done = done.into_inner().unwrap();
    let mut text = "weapon\tblow\ton\tmoves\tpitch\tfar\tside\tover\tinto\tearly\tlate\thit\n".to_string();
    let mut sum: BTreeMap<(String, String, String), [usize; 7]> = BTreeMap::new();
    for (k, c) in &done { let Some(c) = c else { continue };
        let (w, b, on, pitch, far, side, way) = jobs[*k];
        text += &format!("{w:?}\t{b}\t{on}\t{way}\t{pitch}\t{far:.1}\t{side}\t{}\t{}\t{}\t{}\t{}\n", c.over, c.into, c.early, c.late, c.hit as u8);
        let s = sum.entry((format!("{w:?}"), b.into(), format!("{on} {way}"))).or_default();
        s[0] += c.hit as usize;
        if !c.hit && c.over >= SEEN { s[1] += 1; }
        if !c.hit && c.into >= SEEN { s[2] += 1; if c.early + c.late > c.over / 2 { s[3] += 1; } }
        if !c.hit && c.over >= SEEN && far <= w.info().reach { s[4] += 1; }
        s[5] += 1;
    }
    println!("weapon\tblow\ton\tstruck\tmissed though seen over\tmissed though drawn into\tof those mostly outside the live beat\tmissed over, in reach\tcases");
    for ((w, b, on), s) in &sum { println!("{w}\t{b}\t{on}\t{}\t{}\t{}\t{}\t{}\t{}", s[0], s[1], s[2], s[3], s[4], s[5]); }
    if args.iter().any(|a| a == "--map") {
        for &w in Weapon::ALL { for b in &blows { for on in &ons {
            if !sum.contains_key(&(format!("{w:?}"), b.clone(), format!("{on} {}", ways[0]))) { continue; }
            println!("\n{w:?} {b} on {on}, looking 0.1 down. # struck, X drawn into and not struck, o only seen over, . clear");
            for &far in &fars { print!("{far:.1} "); for &side in &sides {
                let k = jobs.iter().position(|j| j.0 == w && j.1 == b && j.2 == on && j.3 == -0.1 && j.4 == far && j.5 == side && j.6 == ways[0]).unwrap();
                print!("{}", match done[&k] { None => '?', Some(c) if c.hit => '#', Some(c) if c.into >= SEEN => 'X', Some(c) if c.over >= SEEN => 'o', _ => '.' });
            } println!(); }
        } } }
    }
    if let Some(p) = of("--out") { std::fs::write(p, text).unwrap(); }
}
