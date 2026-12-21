//! Lays out every screen at every shape of window and holds it to: nothing cut short, nothing off the edge, no words on words.

#[path = "../examples/shared/stage.rs"]
mod stage;
use crate as ui_api;
use crate::draw::{Log, r};
use crate::*;
use gem_core::*;

const SIZES: [(f32, f32); 4] = [(480., 270.), (640., 360.), (854., 360.), (360., 640.)];

fn faults(name: &str, w: f32, h: f32, log: &Log, out: &UiFrame) -> Vec<String> {
    let mut bad: Vec<String> = log.faults.iter().map(|f| format!("{name} {w}x{h}: {f}")).collect();
    let screen = r(0., 0., w, h);
    for (b, _, s) in &log.lines { if b.and(screen) != *b { bad.push(format!("{name} {w}x{h}: \"{s}\" runs off the screen at {b:?}")); } }
    for (i, (a, la, s)) in log.lines.iter().enumerate() { for (b, lb, t) in &log.lines[..i] {
        let o = a.and(*b);
        if la == lb && o.w > 1. && o.h > 1. { bad.push(format!("{name} {w}x{h}: \"{s}\" is on top of \"{t}\"")); }
    } }
    if out.quads.iter().any(|q| [q.x, q.y, q.w, q.h].iter().any(|v| v.fract() != 0. || !v.is_finite())) { bad.push(format!("{name} {w}x{h}: a quad is off the pixel grid")); }
    bad
}

#[test]
fn every_screen_fits() {
    let (atlas, _) = stage::atlas();
    let mut bad = vec![];
    for (w, h) in SIZES { for mut sc in stage::scenes() { for pass in 0..3 {
        // As set up, then in high contrast on a pad, then under fingers.
        match pass { 0 => {} 1 => { sc.settings.high_contrast = true; sc.settings.captions = true; sc.device = Device::Pad; } _ => sc.device = Device::Touch }
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        // Only the last frame counts.
        ui.log = Log::default();
        let ctx_free = Settings { ..sc.settings.clone() };
        let mut st = ctx_free;
        ui.frame(&ctx(&sc, w, h), &mut st, &mut out);
        bad.extend(faults(&format!("{}/{pass}", sc.name), w, h, &ui.log, &out));
    } } }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} faults:\n{}", bad.len(), bad.join("\n"));
}
fn middle(_: f32, _: f32, _: f32) -> (f32, f32) { (180., 150.) }
fn ctx(sc: &stage::Scene, w: f32, h: f32) -> Ctx<'_> {
    Ctx { w, h, time: 3., dt: 0.001, press: Press::default(), device: sc.device, world: sc.world.as_ref(), paused: sc.paused, view: View::default(), records: &sc.records, can_resume: true, version: "2.0.0", key_name: &stage::key_name, to_screen: &middle, can_exit: true }
}

/// Everything the game can say in the notice line and the prompt, at the narrowest width.
#[test]
fn every_item_and_writing_fits() {
    let (atlas, _) = stage::atlas();
    let mut bad = vec![];
    let mut sc = scene("satchel_use");
    for (w, h) in SIZES { for (i, item) in Item::ALL.iter().enumerate() { for known in [true, false] { for c in [Charge::Blessed, Charge::Cursed] {
        let world = sc.world.as_mut().unwrap();
        world.player.items = vec![*item; 3];
        world.player.known = if known { Item::ALL.to_vec() } else { vec![] };
        world.lore.charge = vec![c; 13];
        world.notice = format!("Scratched in the wall: “{}”", WRITINGS[i]);
        world.notice_at = world.time;
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        ui.log = Log::default();
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        bad.extend(faults(item.info().name, w, h, &ui.log, &out));
    } } } }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn scene(name: &str) -> stage::Scene { stage::scenes().into_iter().find(|s| s.name == name).unwrap() }
fn drive(name: &str, script: Vec<Press>) -> (Ui, Vec<Action>) {
    let (atlas, _) = stage::atlas();
    let mut sc = scene(name);
    sc.script = script;
    let mut ui = Ui::new(&atlas);
    let acts = stage::play(&mut ui, &mut sc, 640., 360., &mut UiFrame::default(), |_, _| {});
    (ui, acts.into_iter().filter(|a| !matches!(a, Action::Sound(_))).collect())
}

#[test]
fn a_run_can_be_started_by_keys_with_a_seed() {
    use stage::*;
    let digit = |d| Press { digit: Some(d), ..Press::default() };
    let (_, acts) = drive("title", vec![down(), ok(), right(), digit(4), digit(2), ok()]);
    // The last delver was the Robber; one to the right is the Ratcatcher.
    assert_eq!(acts, vec![Action::Start { delver: Delver::Ratcatcher, seed: Some(42) }]);
}
#[test]
fn using_and_moving_from_the_satchel() {
    use stage::*;
    let (_, acts) = drive("pause", vec![down(), ok(), right(), ok(), ok()]);
    assert_eq!(acts, vec![Action::UseItem(1), Action::Pause(false)]);
    let (_, acts) = drive("pause", vec![down(), ok(), ok(), right(), ok(), right(), right(), ok()]);
    assert_eq!(acts, vec![Action::Swap(0, 2)]);
}
#[test]
fn abandoning_asks_first_and_the_crossroads_has_three_ways() {
    use stage::*;
    assert_eq!(drive("pause", vec![up(), ok(), ok()]).1, vec![]);
    assert_eq!(drive("pause", vec![up(), ok(), right(), ok()]).1, vec![Action::Quit]);
    for (n, want) in [Action::ClimbOut, Action::FaceCrown, Action::ContinueCycle].into_iter().enumerate() {
        let mut k = vec![right(); n];
        k.push(ok());
        assert_eq!(drive("crossroads", k).1, vec![want]);
    }
}
#[test]
fn a_bound_key_trades_places() {
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let mut sc = scene("options_keys");
    let mut out = UiFrame::default();
    stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
    assert!(ui.listening());
    let row = ui.listen.unwrap();
    let mut s = sc.settings.clone();
    let (mine, other) = (s.keys[row], s.keys[9]);
    let acts = ui.frame(&Ctx { press: Press { raw_key: Some(other), ..Press::default() }, ..ctx(&sc, 640., 360.) }, &mut s, &mut out);
    assert_eq!((s.keys[row], s.keys[9]), (other, mine));
    assert!(!ui.listening() && acts.contains(&Action::SettingsChanged));
}
/// Whoever pours one picture into the next needs to know which two, and where from.
#[test]
fn each_picture_says_what_it_is_and_what_was_chosen() {
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let mut out = UiFrame::default();
    assert_eq!(out.screen, Screen::Boot);
    let mut seen = vec![];
    for (name, want) in [("title", Screen::Title), ("choose", Screen::Choose), ("deeds", Screen::Deeds), ("records", Screen::Records), ("options", Screen::Options), ("hud", Screen::Play), ("satchel", Screen::Satchel), ("naming", Screen::Satchel), ("map", Screen::Map), ("pause", Screen::Pause), ("abandon", Screen::Pause), ("floor", Screen::Floor), ("crossroads", Screen::Crossroads), ("won", Screen::Won), ("lost", Screen::Lost)] {
        let mut ui = Ui::new(&atlas);
        stage::play(&mut ui, &mut scene(name), 640., 360., &mut out, |_, _| {});
        if out.screen != want { seen.push((name, out.screen)); }
        if name == "choose" { assert!(out.focus.0 < 320. && out.focus.1 > 100., "chosen on the title: {:?}", out.focus); }
        if name == "lost" { assert_eq!(out.focus, (320., 180.)); }
    }
    assert!(seen.is_empty(), "{seen:?}");
    for (w, h) in SIZES {
        stage::play(&mut ui, &mut scene("hud"), w, h, &mut out, |_, _| {});
        let a = out.anchors;
        for p in [a.lives, a.gems, a.ether, a.charges, a.weapon, a.lamp].into_iter().chain(a.belt) { assert!(p.1 > h - strip(w) && p.1 < h && p.0 > 0. && p.0 < w, "{p:?} at {w}x{h}"); }
    }
}
/// Someone with fewer lives than the last delver had has not just lost one.
#[test]
fn a_new_run_breaks_no_hearts() {
    let (atlas, _) = stage::atlas();
    let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
    let mut first = scene("face_kill");
    stage::play(&mut ui, &mut first, 640., 360., &mut out, |_, _| {});
    ui.frame(&ctx(&scene("title"), 640., 360.), &mut first.settings, &mut out);
    let next = scene("face_calm");
    ui.frame(&ctx(&next, 640., 360.), &mut first.settings, &mut out);
    assert!(ui.matter.bits.is_empty());
    first.world.as_mut().unwrap().player.lives = 1;
    ui.frame(&ctx(&first, 640., 360.), &mut first.settings.clone(), &mut out);
    assert!(!ui.matter.bits.is_empty(), "but losing one does");
}
/// Reduced motion: what is on the strip is the same picture from one frame to the next, even with the Warden's hand in it.
#[test]
fn calm_holds_still() {
    let (atlas, _) = stage::atlas();
    let mut sc = scene("ether_pulled");
    sc.settings.calm = true;
    let mut ui = Ui::new(&atlas);
    let mut out = UiFrame::default();
    stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
    assert_eq!(ui.matter.pull, 0.);
    let edge = |o: &UiFrame| o.quads.iter().filter(|q| q.y < 324. && q.y + q.h > 300. && q.w <= 2. && q.x < 160.).count();
    assert_eq!(edge(&out), 0, "nothing stands off the edge of the strip");
    sc.settings.calm = false;
    stage::play(&mut Ui::new(&atlas), &mut sc, 640., 360., &mut out, |_, _| {});
    assert!(out.quads.iter().filter(|q| q.y < 324. && q.y + q.h > 300. && q.w <= 2. && q.x > 400.).count() > 20, "and something does without it");
}
/// Yaw 0 looks east and y runs south, so a blow from the south comes from the right.
#[test]
fn a_blow_is_drawn_on_the_side_it_came_from() {
    let (atlas, _) = stage::atlas();
    let sc = scene("hud");
    let p = &sc.world.as_ref().unwrap().player;
    for (yaw, dx, dy, right, down) in [(0f32, 0., 3., 1, 0), (0., 0., -3., -1, 0), (0., 3., 0., 0, -1), (0., -3., 0., 0, 1), (std::f32::consts::FRAC_PI_2, 3., 0., -1, 0)] {
        let mut ui = Ui::new(&atlas);
        let (mut out, mut s) = (UiFrame::default(), sc.settings.clone());
        ui.events(sc.world.as_ref().unwrap(), &[Event { kind: Ev::Hurt, x: p.x + dx, y: p.y + dy, n: 1., ..Default::default() }]);
        ui.frame(&Ctx { view: View { yaw, ..View::default() }, ..ctx(&sc, 640., 360.) }, &mut s, &mut out);
        let red: Vec<_> = out.quads.iter().filter(|q| q.w == 2. && q.h == 2. && q.color[..3] == [255, 74, 58]).collect();
        assert!(!red.is_empty());
        let n = red.len() as f32;
        let (mx, my) = (red.iter().map(|q| q.x + 1. - 320.).sum::<f32>() / n, red.iter().map(|q| q.y + 1. - 180.).sum::<f32>() / n);
        let side = |v: f32| if v.abs() < 8. { 0 } else { v.signum() as i32 };
        assert_eq!((side(mx), side(my)), (right, down), "yaw {yaw}, from {dx} {dy}");
    }
}
#[test]
fn a_mouse_drag_swaps_two_things() {
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let mut sc = scene("satchel");
    let mut out = UiFrame::default();
    stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
    let (a, b) = (ui.nav.at(0).unwrap().mid(), ui.nav.at(5).unwrap().mid());
    let mut acts = vec![];
    for (p, down, up) in [(a, true, false), (b, false, false), (b, false, false), (b, false, true)] {
        let press = Press { pointer: Some(p), down_now: down, up_now: up, held: !up, ..Press::default() };
        acts.extend(ui.frame(&Ctx { press, ..ctx(&sc, 640., 360.) }, &mut sc.settings.clone(), &mut out));
    }
    assert!(acts.contains(&Action::Swap(0, 5)), "{acts:?}");
}
#[test]
fn the_map_only_changes_when_it_should() {
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let mut sc = scene("hud");
    let mut out = UiFrame::default();
    stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
    let v = out.map.version;
    sc.world.as_mut().unwrap().player.x += 0.3;
    ui.frame(&ctx(&sc, 640., 360.), &mut sc.settings.clone(), &mut out);
    assert_eq!(out.map.version, v);
    let world = sc.world.as_mut().unwrap();
    for r in &mut world.floor.rooms { r.visited = true; }
    ui.frame(&ctx(&sc, 640., 360.), &mut sc.settings.clone(), &mut out);
    assert_eq!(out.map.version, v + 1);
}
#[test]
fn fingers_find_their_buttons_and_only_in_play() {
    let (atlas, _) = stage::atlas();
    for (w, h) in SIZES {
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut scene("hud_touch"), w, h, &mut out, |_, _| {});
        let all = ui.touch_regions().to_vec();
        for t in &all {
            assert!(t.x >= -4. && t.y >= 0. && t.x + t.w <= w + 4. && t.y + t.h <= h + 4., "{t:?} at {w}x{h}");
            if !matches!(t.what, Touch::Stick | Touch::Look) { assert_eq!(ui.touch_at(t.x + t.w / 2., t.y + t.h / 2.), Some(t.what), "{w}x{h}"); }
        }
        assert_eq!(all.len(), 16);
        stage::play(&mut ui, &mut scene("pause"), w, h, &mut out, |_, _| {});
        assert!(ui.touch_regions().is_empty());
    }
}
#[test]
fn a_frame_is_cheap() {
    let (atlas, _) = stage::atlas();
    let mut worst: (f32, &str) = (0., "");
    let mut scenes = stage::scenes();
    for sc in &mut scenes {
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        stage::play(&mut ui, sc, 640., 360., &mut out, |_, _| {});
        let mut st = sc.settings.clone();
        // The quickest of many, so a busy machine does not count against it.
        let mut ms = f32::MAX;
        for _ in 0..200 { ui.log = Log::default(); let t = std::time::Instant::now(); ui.frame(&ctx(sc, 640., 360.), &mut st, &mut out); ms = ms.min(t.elapsed().as_secs_f32() * 1000.); }
        if ms > worst.0 { worst = (ms, sc.name); }
    }
    println!("worst frame {:.3} ms ({})", worst.0, worst.1);
    assert!(worst.0 < 0.5, "{worst:?}");
}
