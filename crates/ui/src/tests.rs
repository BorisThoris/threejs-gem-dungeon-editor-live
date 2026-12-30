//! Lays out every screen at every shape of window and holds it to: nothing cut short, nothing off the edge, no words on words.

#[path = "../examples/shared/stage.rs"]
pub(crate) mod stage;
mod words;
use crate as ui_api;
use crate::draw::{Log, r};
use crate::*;
use gem_core::*;

pub(crate) const SIZES: [(f32, f32); 4] = [(480., 270.), (640., 360.), (854., 360.), (360., 640.)];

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
        match pass { 0 => {} 1 => { sc.settings.high_contrast = true; sc.settings.captions = true; sc.device = Device::Pad; } _ => {} }
        let mut ui = Ui::new(&atlas);
        ui.finger = finger(h);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        // The script knows the menus as keys find them; a finger comes to the screen it ends on.
        if pass == 2 { sc.device = Device::Touch; ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out); }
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

#[test]
fn the_road_legend_fits_before_and_after_the_signs_go_up() {
    let (atlas, _) = stage::atlas();
    let mut sc = scene("map_before");
    let mut world = World::above(7, Delver::ALL[0]);
    for r in &mut world.floor.rooms { r.visited = true; }
    sc.world = Some(world);
    for (w, h) in SIZES {
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        for paid in [false, true] {
            sc.world.as_mut().unwrap().home.road = paid;
            ui.log = Log::default();
            ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
            let bad = faults("road", w, h, &ui.log, &out);
            assert!(bad.is_empty(), "{bad:?}");
            let has = |s: &str| ui.log.lines.iter().any(|l| l.2 == s);
            assert_eq!(has(&format!("Road signs {} wood", tuning::road::WOOD)), !paid);
            for s in ["1", "2", "Cave to floor 1", "Cellar to floor 2"] { assert_eq!(has(s), paid, "{w}x{h}: {s}"); }
        }
    }
}

#[test]
fn the_east_posts_fit_the_chart_legend() {
    let (atlas, _) = stage::atlas();
    let mut sc = scene("map_before");
    let mut home = gem_core::home::Home { road: true, ..Default::default() };
    let ilse = gem_core::folk::PEOPLE.iter().position(|p| p.kind == gem_core::map::MobKind::Watcher).unwrap();
    home.folk[ilse].dealt = true;
    sc.world = Some(World::above_as(7, Delver::ALL[0], 7, home, Default::default()));
    for (w, h) in SIZES {
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        ui.log = Log::default();
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        let bad = faults("east posts", w, h, &ui.log, &out);
        assert!(bad.is_empty(), "{bad:?}");
        for name in ["Lake survey", "Foothill pass", "Cave to floor 1", "Cellar to floor 2"] {
            assert!(ui.log.lines.iter().any(|l| l.2 == name), "{w}x{h}: {name}");
        }
    }
}

/// Forty of the page's own pixels, on the screens that come out at this height.
fn finger(h: f32) -> f32 { if h < 300. { 30. } else { 40. } }

/// On a phone the menus stood 15 high. What only shows something, and the racks beside the satchel, may be lower.
#[test]
fn every_button_is_tall_enough_for_a_finger() {
    let (atlas, _) = stage::atlas();
    for (w, h) in SIZES.into_iter().chain([(844., 393.), (540., 1170.)]) { for name in ["title", "worlds", "choose", "seed", "options", "records", "pause", "abandon", "satchel", "naming", "crossroads", "won", "lost", "forge", "forge_coals", "forge_arm"] {
        let mut sc = scene(name);
        let mut ui = Ui::new(&atlas);
        ui.finger = finger(h);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        sc.device = Device::Touch;
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        if name == "naming" { assert_eq!(ui.top(), crate::ui::Screen::Naming); }
        let all = ui.nav.all();
        assert!(!all.is_empty(), "{name}");
        for (i, (id, at, seen)) in all.iter().enumerate() {
            // The rows of the table at the anvil are only looked at; what does it is the button.
            let row = name.starts_with("forge") && *id < 40;
            assert!(!row || at.h >= 20., "{name} {w}x{h}: {id} is {} high", at.h);
            let rack = name == "satchel" && (30..60).contains(id) || row;
            assert!(rack || at.h >= finger(h).min((h / 8.).floor()), "{name} {w}x{h}: {id} is {} high", at.h);
            for (other, _, b) in &all[..i] { let o = seen.and(*b); assert!(o.w <= 0. || o.h <= 0., "{name} {w}x{h}: {id} lies on {other}"); }
        }
    } }
}
fn middle(_: f32, _: f32, _: f32) -> (f32, f32) { (180., 150.) }
pub(crate) fn ctx(sc: &stage::Scene, w: f32, h: f32) -> Ctx<'_> {
    Ctx { speech: None, w, h, time: 3., dt: 0.001, press: Press::default(), device: sc.device, world: sc.world.as_ref(), paused: sc.paused, view: View::default(), records: &sc.records, can_resume: true, version: "2.0.0", key_name: &stage::key_name, to_screen: &middle, can_exit: true, panel: sc.panel.as_ref(), tools: sc.panel.is_some() }
}

#[test]
fn what_is_hard_is_stood_on() {
    let mut w = scene("lost_told").world.unwrap();
    for (s, says) in [(gem_matter::Stuff::Ice, "You stood on ice."), (gem_matter::Stuff::Oil, "You stood in lamp oil."), (gem_matter::Stuff::Water, "You stood in water.")] {
        w.fate.losses.last_mut().unwrap().stood = Some(s);
        assert!(crate::reckoning::cause(&w).contains(says), "{}", crate::reckoning::cause(&w));
    }
}

/// A deed done with the last blow is said as the ending comes up. What ended the run, and what might have been done, are read all the same.
#[test]
fn nothing_covers_what_ended_the_run() {
    let (atlas, _) = stage::atlas();
    let sc = scene("lost_told");
    for (w, h) in SIZES {
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        for d in [Deed::ThreeWays, Deed::Assayer, Deed::Doused] { ui.say(&format!("Deed done: {}", d.info().0)); }
        for _ in 0..3 { ui.log = Log::default(); ui.frame(&Ctx { dt: 0.5, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out); }
        let told: Vec<_> = ["Ended by", "plates lay near", "ether for a shot"].iter().map(|s| ui.log.lines.iter().find(|l| l.2.contains(s)).unwrap_or_else(|| panic!("no \"{s}\" at {w}x{h}"))).collect();
        for t in told { for l in &ui.log.lines {
            let o = l.0.and(t.0);
            assert!(l.2 == t.2 || o.w <= 1. || o.h <= 1., "{w}x{h}: \"{}\" lies over \"{}\"", l.2, t.2);
        } }
    }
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
        world.lore.charge = vec![c; Item::ALL.len()];
        world.lore.charge[Item::ThrowingStar as usize] = Charge::Plain;
        world.notice = format!("Scratched in the wall: “{}”", WRITINGS[i % WRITINGS.len()]);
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

/// A copy of one of them: to stage them all takes a good part of a second.
pub(crate) fn scene(name: &str) -> stage::Scene {
    static ALL: std::sync::LazyLock<Vec<stage::Scene>> = std::sync::LazyLock::new(stage::scenes);
    ALL.iter().find(|s| s.name == name).unwrap().clone()
}
fn drive(name: &str, script: Vec<Press>) -> (Ui, Vec<Action>) {
    let (atlas, _) = stage::atlas();
    let mut sc = scene(name);
    sc.script = script;
    let mut ui = Ui::new(&atlas);
    let acts = stage::play(&mut ui, &mut sc, 640., 360., &mut UiFrame::default(), |_, _| {});
    (ui, acts.into_iter().filter(|a| !matches!(a, Action::Sound(_))).collect())
}

#[test]
fn keyboard_and_pad_choose_the_two_handfuls_at_the_tally_stone() {
    use gem_core::barter::{Barter, Stack};
    use gem_core::share::Share;
    use gem_matter::Stuff::{Bone, Wood};

    let (atlas, _) = stage::atlas();
    let mut sc = scene("pause");
    let mut world = World::above(7, Delver::Courier);
    assert!(world.joins_courtyard(1, Delver::Courier));
    world.lab_stand(59.5, 51.5);
    world.by(1, |w| w.lab_stand(60.5, 52.5));
    world.lab_store(Wood, 30);
    world.by(1, |w| w.lab_store(Bone, 23));
    (sc.world, sc.paused, sc.device) = (Some(world), true, Device::Keyboard);
    let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
    ui.open_barter();
    let (w, h) = (480., 270.);
    let mut st = sc.settings.clone();
    let proposed = {
        let mut go = |ui: &mut Ui, press| ui.frame(&Ctx { press, ..ctx(&sc, w, h) }, &mut st, &mut out);
        for _ in 0..3 { go(&mut ui, Press::default()); }
        assert!(ui.barter_open());
        for id in [23, 34] { ui.nav.focus = id; go(&mut ui, stage::ok()); }
        ui.nav.focus = 70;
        go(&mut ui, stage::ok()).into_iter().find(|a| matches!(a, Action::Share(_))).expect("the keyboard selected an offer")
    };
    let Action::Share(share) = proposed else { unreachable!() };
    assert_eq!(share, Share::Barter(Barter::Offer(1, Stack { stuff: Wood, grains: 2 }, Stack { stuff: Bone, grains: 11 })));
    let world = sc.world.as_mut().unwrap();
    assert!(world.share(share));
    assert_eq!(world.seat(0).craft.store.of(Wood), 30, "an offer alone never moves the materials");
    world.sit(1);
    sc.device = Device::Pad;
    let mut ui = Ui::new(&atlas);
    ui.open_barter();
    for _ in 0..3 { ui.log = Log::default(); ui.frame(&ctx(&sc, w, h), &mut st, &mut out); }
    let labels: Vec<_> = ui.log.lines.iter().map(|l| l.2.as_str()).collect();
    assert!(labels.contains(&"11 grains of bone") && labels.contains(&"2 grains of wood"), "{labels:?}");
    let bad = faults("tally stone", w, h, &ui.log, &out);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    ui.nav.focus = 80;
    ui.frame(&Ctx { press: stage::right(), ..ctx(&sc, w, h) }, &mut st, &mut out);
    let acts = ui.frame(&Ctx { press: stage::ok(), ..ctx(&sc, w, h) }, &mut st, &mut out);
    let world = sc.world.as_mut().unwrap();
    let some = acts.into_iter().any(|a| matches!(a, Action::Share(share @ Share::Barter(Barter::Answer(_, true))) if world.share(share)));
    assert!(some, "the recipient confirmed with the pad");
    assert_eq!((world.seat(0).craft.store.of(Bone), world.player.craft.store.of(Wood)), (11, 2));
}

#[test]
fn a_run_can_be_started_by_keys_with_a_seed() {
    use stage::*;
    let digit = |d| Press { digit: Some(d), ..Press::default() };
    let (_, acts) = drive("title", vec![down(), ok(), right(), digit(4), digit(2), ok()]);
    // The last delver was the Robber; one to the right is the Ratcatcher.
    assert_eq!(acts, vec![Action::Start { delver: Delver::Ratcatcher, seed: Some(42) }]);
}
/// Typed, Enter is Done and not the lit digit; Backspace takes one away and leaves the panel where it is.
#[test]
fn a_seed_can_be_typed_and_mended() {
    use stage::*;
    let digit = |d| Press { digit: Some(d), ..Press::default() };
    let erase = || Press { digit: Some(10), back: true, ..Press::default() };
    let open = || vec![down(), ok(), up(), ok()];
    let mut k = open();
    k.extend([digit(4), digit(2), digit(9), erase(), ok()]);
    let (ui, acts) = drive("title", k.clone());
    assert_eq!((ui.choose.seed.as_str(), ui.choose.pad, acts), ("42", false, vec![]));
    // And the next press goes down with it.
    k.push(ok());
    assert!(matches!(drive("title", k).1[..], [Action::Start { seed: Some(42), .. }]));
    let mut k = open();
    k.extend([digit(4), erase(), erase()]);
    let (ui, _) = drive("title", k);
    assert!(ui.choose.pad && ui.choose.seed.is_empty());
}
#[test]
fn equipping_and_moving_from_the_satchel() {
    use stage::*;
    let (_, acts) = drive("pause", vec![down(), ok(), right(), ok(), ok()]);
    assert_eq!(acts, vec![Action::ReadyItem(1), Action::Pause(false)]);
    let (_, acts) = drive("pause", vec![down(), ok(), right(), ok(), right(), right(), ok()]);
    assert_eq!(acts, vec![Action::Toss(1), Action::Pause(false)]);
    let (_, acts) = drive("pause", vec![down(), ok(), ok(), right(), ok(), right(), right(), ok()]);
    assert_eq!(acts, vec![Action::Swap(0, 2)]);
}
#[test]
fn a_belt_key_in_the_satchel_moves_the_highlighted_item() {
    use stage::*;
    let bind = Press { belt_key: Some(3), ..Press::default() };
    let (_, acts) = drive("pause", vec![down(), ok(), right(), bind]);
    assert_eq!(acts, vec![Action::Swap(1, 3)]);
}
#[test]
fn a_world_is_gone_on_with_or_begun_or_deleted_once_it_is_sure() {
    use stage::*;
    let page = |more: Vec<Press>| drive("title", [vec![down(), down(), ok()], more].concat());
    assert_eq!(page(vec![ok()]).1, vec![Action::World(WorldDo::Open(0)), Action::Resume]);
    let (ui, acts) = page(vec![down(), ok()]);
    assert_eq!((ui.top(), acts), (crate::ui::Screen::Choose, vec![Action::World(WorldDo::Open(1))]), "where nobody is, somebody has to be chosen");
    // Asked once, and pressed twice in one breath, nothing is gone.
    let (ui, acts) = page(vec![right(), ok(), ok()]);
    assert!(ui.sure && ui.doomed == 0 && acts.is_empty());
    let wait = vec![Press::default(); 6];
    assert_eq!(page([vec![right(), ok()], wait.clone(), vec![ok()]].concat()).1, vec![Action::World(WorldDo::Delete(0))]);
    // Sure of one is not sure of the next.
    assert!(page([vec![right(), ok(), down()], wait, vec![ok()]].concat()).1.is_empty());
}
#[test]
fn a_run_can_be_left_without_ending_it() {
    use stage::*;
    assert_eq!(drive("pause", vec![up(), up(), ok()]).1, vec![Action::Leave]);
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
/// Keys and pads push it one way and the other, and stop at the ends; a finger, which only presses, comes round to all of them.
#[test]
fn how_fine_the_picture_is_can_be_chosen_with_anything() {
    use stage::*;
    let (atlas, _) = stage::atlas();
    for (device, row, of) in [Device::Keyboard, Device::Pad, Device::Touch].into_iter().flat_map(|d| [(d, "Picture", (|s| &mut s.quality) as fn(&mut Settings) -> &mut u32), (d, "Sharpness", |s| &mut s.sharp), (d, "Prefer", |s| &mut s.prefer), (d, "Frame rate", |s| &mut s.rate)]) {
        let last = match row { "Picture" => QUALITY.len(), "Prefer" => PREFER.len(), "Frame rate" => RATE.len(), _ => SHARP.len() } as u32 - 1;
        let mut sc = scene("options");
        let (mut ui, mut out, mut s) = (Ui::new(&atlas), UiFrame::default(), sc.settings.clone());
        // The way to this page is written for keys; for fingers the title stands two and two.
        stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
        sc.device = device;
        let mut press = |ui: &mut Ui, s: &mut Settings, press: Press| { ui.log = Log::default(); ui.frame(&Ctx { press, dt: 0.1, ..ctx(&sc, 640., 360.) }, s, &mut out) };
        for _ in 0..40 { if *of(&mut s) == 0 { press(&mut ui, &mut s, down()); let was = s.clone(); press(&mut ui, &mut s, right()); if *of(&mut s) == 0 { s = was; } } }
        assert_eq!(*of(&mut s), 1, "{device:?}");
        if device == Device::Touch {
            for _ in 0..20 { press(&mut ui, &mut s, Press::default()); }
            let at = ui.log.lines.iter().find(|l| l.2 == row).expect("the row is in view").0;
            let p = Press { pointer: Some((at.x + 20., at.y + at.h / 2.)), ..Press::default() };
            for want in (2..=last).chain([0, 1]) {
                press(&mut ui, &mut s, Press { down_now: true, held: true, ..p });
                press(&mut ui, &mut s, Press { up_now: true, ..p });
                press(&mut ui, &mut s, Press::default());
                assert_eq!(*of(&mut s), want);
            }
        } else {
            for want in (2..=last).chain([last]) { press(&mut ui, &mut s, right()); assert_eq!(*of(&mut s), want, "{device:?}"); }
            for want in (0..last).rev().chain([0]) { press(&mut ui, &mut s, Press { left: true, ..Press::default() }); assert_eq!(*of(&mut s), want, "{device:?}"); }
        }
    }
}
/// A finger has to look before it leaps: the first tap on a card only picks it, however long it rests there, and the second goes.
#[test]
fn one_tap_on_a_delver_does_not_begin_a_run() {
    let (atlas, _) = stage::atlas();
    for rests in [0, 3] { for (w, h) in [(640., 360.), (360., 640.)] { for card in 0..Delver::ALL.len() as u32 {
        let mut sc = scene("choose");
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        sc.device = Device::Touch;
        let mut s = sc.settings.clone();
        let mut frame = |ui: &mut Ui, press: Press| ui.frame(&Ctx { press, dt: 0.1, ..ctx(&sc, w, h) }, &mut s, &mut out);
        for _ in 0..5 { frame(&mut ui, Press::default()); }
        let mid = ui.nav.at(card).expect("a card").mid();
        let p = Press { pointer: Some(mid), ..Press::default() };
        let mut tap = |ui: &mut Ui| {
            let mut acts = if rests == 0 { frame(ui, Press { down_now: true, up_now: true, ..p }) } else { frame(ui, Press { down_now: true, held: true, ..p }) };
            for _ in 0..rests { acts.extend(frame(ui, Press { held: true, ..p })); }
            if rests > 0 { acts.extend(frame(ui, Press { up_now: true, ..p })); }
            for _ in 0..3 { acts.extend(frame(ui, Press::default())); }
            acts
        };
        let begins = |acts: &[Action]| acts.iter().any(|a| matches!(a, Action::Start { .. }));
        assert!(!begins(&tap(&mut ui)), "card {card} at {w}x{h}: one tap that rested {rests} frames");
        assert!(ui.choose.who == card as usize, "it is picked");
        let acts = tap(&mut ui);
        assert!(begins(&acts), "card {card} at {w}x{h}: the second goes: {acts:?}");
    } } }
}
/// Whoever pours one picture into the next needs to know which two, and where from.
#[test]
fn each_picture_says_what_it_is_and_what_was_chosen() {
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let mut out = UiFrame::default();
    assert_eq!(out.screen, Screen::Boot);
    let mut seen = vec![];
    for (name, want) in [("title", Screen::Title), ("choose", Screen::Choose), ("deeds", Screen::Deeds), ("handbook", Screen::Deeds), ("records", Screen::Records), ("options", Screen::Options), ("hud", Screen::Play), ("satchel", Screen::Satchel), ("naming", Screen::Satchel), ("map", Screen::Map), ("pause", Screen::Pause), ("abandon", Screen::Pause), ("floor", Screen::Floor), ("crossroads", Screen::Crossroads), ("won", Screen::Won), ("lost", Screen::Lost)] {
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
fn the_arrow_follows_the_view_and_an_empty_gun_keeps_its_point_of_aim() {
    let (atlas, _) = stage::atlas();
    let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
    let mut sc = scene("hud");
    let p = &mut sc.world.as_mut().unwrap().player;
    p.weapon = Weapon::Bailiff;
    p.arms.loaded = 0;
    for (n, (dx, dy)) in [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)].into_iter().enumerate() {
        let mut c = ctx(&sc, 640., 360.);
        c.time = 1.;
        c.view.yaw = n as f32 * std::f32::consts::FRAC_PI_2;
        ui.frame(&c, &mut sc.settings.clone(), &mut out);
        assert!(out.quads.iter().any(|q| (q.x, q.y, q.w, q.h) == (319., 179., 2., 2.)));
        let (x, y) = crate::hud::corner(&c).mid();
        let nose = |k: f32| out.quads.iter().any(|q| q.color[..3] == [88, 255, 230] && (q.x - x - dx * k).abs() <= 1. && (q.y - y - dy * k).abs() <= 1.);
        assert!(nose(6.) && !nose(-6.), "turn {n}");
    }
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
    for (w, h) in SIZES { for left in [false, true] {
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        let mut sc = scene("hud_touch");
        sc.settings.left_touch = left;
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        let all = ui.touch_regions().to_vec();
        for t in &all {
            assert!(t.x >= -4. && t.y >= 0. && t.x + t.w <= w + 4. && t.y + t.h <= h + 4., "{t:?} at {w}x{h}");
            if !matches!(t.what, Touch::Stick | Touch::Look) { assert_eq!(ui.touch_at(t.x + t.w / 2., t.y + t.h / 2.), Some(t.what), "{w}x{h}"); }
        }
        let expected = [Touch::Look, Touch::Stick, Touch::Attack, Touch::Use, Touch::Offhand, Touch::Kick, Touch::Run,
            Touch::Lamp, Touch::Bar, Touch::Heavy, Touch::Next, Touch::Quick, Touch::Power, Touch::Jump, Touch::Low, Touch::ThrowArm,
            Touch::Map, Touch::Pause, Touch::Bag, Touch::Mark, Touch::DropKey, Touch::Slot(0), Touch::Slot(1), Touch::Slot(2), Touch::Slot(3)];
        assert_eq!(all.len(), expected.len(), "{w}x{h}: {all:?}");
        for what in expected { assert_eq!(all.iter().filter(|t| t.what == what).count(), 1, "{what:?} at {w}x{h}"); }
        let stick = all.iter().find(|t| t.what == Touch::Stick).unwrap();
        assert_eq!(stick.x > w / 2., left);
        // No two that are pressed lie over each other, and all of them are on the glass.
        let zone = |t: &TouchRegion| matches!(t.what, Touch::Stick | Touch::Look);
        for (i, a) in all.iter().enumerate().filter(|a| !zone(a.1)) {
            assert!(a.w.min(a.h) >= 26., "{a:?} is too small for a thumb");
            for b in all[..i].iter().filter(|b| !zone(b)) {
                let (ax, ay, bx, by) = (a.x + a.w / 2., a.y + a.h / 2., b.x + b.w / 2., b.y + b.h / 2.);
                // A circle against a circle, a circle against the nearest of a box, and a box against a box.
                let near = |cx: f32, cy: f32, q: &TouchRegion| (cx - cx.clamp(q.x, q.x + q.w)).hypot(cy - cy.clamp(q.y, q.y + q.h));
                let clear = match (a.round, b.round) { (true, true) => (ax - bx).hypot(ay - by) >= (a.w + b.w) / 2. - 0.01, (true, false) => near(ax, ay, b) >= a.w / 2. - 0.01, (false, true) => near(bx, by, a) >= b.w / 2. - 0.01, _ => a.x >= b.x + b.w || b.x >= a.x + a.w || a.y >= b.y + b.h || b.y >= a.y + a.h };
                assert!(clear, "{:?} lies over {:?} at {w}x{h}", a.what, b.what);
            }
        }
        stage::play(&mut ui, &mut scene("pause"), w, h, &mut out, |_, _| {});
        assert!(ui.touch_regions().is_empty());
    } }
}
#[test]
fn a_frame_is_cheap() {
    if !gem_asked::clock() { return; }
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
/// The inspector: shut, it is not there at all; open, it says everything it can be asked to and stays out of the middle.
#[test]
fn the_inspector_fits_and_keeps_to_its_side() {
    use gem_core::inspect::{Lens, What};
    let (atlas, _) = stage::atlas();
    let mut bad = vec![];
    // A grain to have a full floor of, shot out of the lab's guard.
    let mut lab = World::lab(5);
    (lab.player.x, lab.player.y) = (9.5, 6.5);
    lab.equip(Weapon::Pistol);
    for i in 0..60 { lab.step(&Input { attack: i > 30, aim: Some(lab.player.face), ..Default::default() }); }
    let grain = *lab.grains.first().expect("a shot guard lets go of something");
    for (w, h) in SIZES { for name in ["inspect_lab", "inspect_run"] { for (device, contrast) in [(Device::Keyboard, false), (Device::Pad, true), (Device::Touch, false)] {
        let mut sc = scene(name);
        (sc.device, sc.settings.high_contrast) = (device, contrast);
        let open = sc.panel.take().unwrap();
        let quads = |sc: &stage::Scene, bad: &mut Vec<String>| {
            let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
            ui.frame(&ctx(sc, w, h), &mut sc.settings.clone(), &mut out);
            bad.extend(faults(name, w, h, &ui.log, &out));
            (out.quads.len(), ui.log.lines.iter().any(|l| l.2.starts_with("grains ")))
        };
        let shut = quads(&sc, &mut bad);
        assert!(!shut.1, "shut, it still says something");
        sc.panel = Some(open);
        assert!(quads(&sc, &mut bad).0 > shut.0);
        // The widest of everything there is to say.
        let world = sc.world.as_mut().unwrap();
        world.grains = vec![grain; 16000];
        let looks: Vec<_> = {
            let mut l = scene("inspect_lab").panel.unwrap().look.expect("the guard is in front of you");
            assert!(matches!(l.what, What::Mob(_)) && !l.able.is_empty() && l.armour > 0. && l.zone.is_some(), "{l:?}");
            (l.left, l.held_by, l.far) = ((8888, 8888), (12, 12), 11.9);
            [l.what, What::Prop(0), What::Lost(1), What::Grain, What::Pool].map(|what| { let mut l = l.clone(); l.what = what; if !matches!(what, What::Mob(_)) { l.able.clear(); } if matches!(what, What::Grain | What::Pool) { (l.zone, l.figure) = (None, None); } l }).to_vec()
        };
        for look in looks { for lens in Lens::ALL { for (held, slow, back) in [(false, 1, 0.), (true, 16, 8.)] {
            let p = sc.panel.as_mut().unwrap();
            (p.look, p.lens, p.work) = (Some(look.clone()), lens, 123.45);
            p.inside = matches!(look.what, What::Prop(_)).then_some("lamp oil");
            if let Some(b) = &mut p.bench { (b.held, b.slow, b.back, b.hand) = (held, slow, back, held); }
            quads(&sc, &mut bad);
        } } }
        // Clear of the crosshair and all it does, and of the hands. The lowest it can be pushed is under three draughts.
        let p = sc.panel.as_ref().unwrap();
        let touch = device == Device::Touch;
        let b = crate::inspect::place(&ctx(&sc, w, h), p, 59., touch);
        let (cx, cy) = (w / 2., h / 2.);
        for (what, keep) in [("the crosshair", r(cx - 22., cy - 22., 44., 44.)), ("the hands", r(cx - 28., cy, 56., cy))] { let o = b.and(keep); if o.w > 0. && o.h > 0. { bad.push(format!("{name} {w}x{h}: {b:?} covers {what}")); } }
        if b.y < 0. || b.bottom() > h - strip(w) { bad.push(format!("{name} {w}x{h}: {b:?} is on the strip")); }
    } } }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} faults:\n{}", bad.len(), bad.join("\n"));
}
#[test]
fn every_tool_has_a_key_of_its_own() {
    for (i, a) in Tool::ALL.iter().enumerate() {
        let k = a.key().0;
        // Eleven fills the screen; ten and twelve belong to the system and the browser.
        assert!((1..10).contains(&k));
        assert!(Tool::ALL[..i].iter().all(|b| b.key() != a.key()), "{a:?}");
    }
}
/// Every page of the workbench with every row turned to everything it can be, at every size, by key and by finger.
#[test]
fn every_page_of_the_bench_fits() {
    use gem_core::bench::{Bench, Page};
    let (atlas, _) = stage::atlas();
    let mut bad = vec![];
    let mut sc = scene("bench_paint");
    let mut world = World::lab(5);
    world.watch(None);
    // Every row of the bank that can come about, as the log says it.
    let mut told: Vec<String> = gem_matter::bank::Pair::all().map(gem_matter::bank::fact).collect();
    told.push("Bonehand right arm 12%: cannot hold a thing".into());
    for (w, h) in SIZES { for device in [Device::Keyboard, Device::Touch] {
        sc.device = device;
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        let mut show = |sheet, ui: &mut Ui, bad: &mut Vec<String>| {
            sc.panel.as_mut().unwrap().bench.as_mut().unwrap().sheet = sheet;
            ui.log = Log::default();
            ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
            bad.extend(faults("bench", w, h, &ui.log, &out));
        };
        for page in Page::ALL {
            let mut b = Bench::on(page);
            for _ in 0..b.sheet(&world).rows.len().max(1) {
                let first = b.sheet(&world);
                let mut current = first.clone();
                for _ in 0..80 {
                    show(current, &mut ui, &mut bad);
                    b.turn(&mut world, 1);
                    current = b.sheet(&world);
                    if current == first { break; }
                }
                b.next_row(&world);
            }
        }
        let why = Bench::on(Page::Why).sheet(&world);
        for t in &told {
            let mut b = why.clone();
            b.text = vec![t.clone()];
            show(b, &mut ui, &mut bad);
            assert!(ui.log.lines.iter().any(|l| t.starts_with(&l.2)), "{t} is not there at {w}x{h}");
        }
    } }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} faults:\n{}", bad.len(), bad.join("\n"));
}
/// Everything the tools can do is under some finger, big enough to hit, and shut there is a way back in.
#[test]
fn fingers_have_every_tool() {
    let (atlas, _) = stage::atlas();
    for (w, h) in SIZES { for (bench, want) in [(true, &Tool::ALL[..]), (false, &Tool::ALL[..2])] { for draughts in [false, true] {
        let mut sc = scene("inspect_touch");
        if !bench { sc.panel.as_mut().unwrap().bench = None; }
        if draughts { let world = sc.world.as_mut().unwrap(); let p = &mut world.player; (p.swift_until, p.mire_until, p.gloom_until) = (99., 99., 99.); }
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        assert!(faults("inspect_touch", w, h, &ui.log, &out).is_empty(), "{:?}", faults("inspect_touch", w, h, &ui.log, &out));
        let tools = |ui: &Ui| ui.touch_regions().iter().copied().filter(|t| matches!(t.what, Touch::Tool(_))).collect::<Vec<_>>();
        let got = tools(&ui);
        for t in want {
            let b = got.iter().find(|g| g.what == Touch::Tool(*t)).unwrap_or_else(|| panic!("no {t:?} at {w}x{h}"));
            assert!(b.w >= 32. && b.h >= 18. && b.y >= 0. && b.y + b.h <= h - strip(w), "{b:?} at {w}x{h}");
            for (x, y) in [(b.x + 1., b.y + 1.), (b.x + b.w - 1., b.y + b.h - 1.)] { assert_eq!(ui.touch_at(x, y), Some(b.what), "{w}x{h}"); }
        }
        assert_eq!(got.len(), want.len());
        // Shut: one button, and it opens. Where there is nothing to open, none.
        ui.frame(&Ctx { panel: None, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out);
        let [way] = tools(&ui)[..] else { panic!("no way in") };
        assert_eq!(ui.touch_at(way.x + way.w / 2., way.y + way.h / 2.), Some(Touch::Tool(Tool::Panel)));
        ui.frame(&Ctx { panel: None, tools: false, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out);
        assert!(tools(&ui).is_empty());
    } } }
}
/// Armour, flesh and a limb are three shapes, whatever the colours; and the first two can be told to be one again.
#[test]
fn a_blow_reads_by_its_shape() {
    let (atlas, _) = stage::atlas();
    let shape = |name: &str, kind: Option<Ev>, marks: bool| {
        let mut sc = scene(name);
        sc.settings.marks = marks;
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        ui.frame(&ctx(&sc, 640., 360.), &mut sc.settings.clone(), &mut out);
        (sc.then)(sc.world.as_mut().unwrap());
        let world = sc.world.as_ref().unwrap();
        // A hit says whose it was, and only one's own is marked.
        let cells = if kind == Some(Ev::Hit) { (world.seated() as u64 + 1) << 32 } else { 0 };
        if let Some(kind) = kind { ui.events(world, &[Event { kind, n: 0.9, x: world.player.x + 1., y: world.player.y, cells, mob: Some(map::MobKind::Bonehand), ..Default::default() }]); }
        ui.frame(&ctx(&sc, 640., 360.), &mut sc.settings.clone(), &mut out);
        let mut at: Vec<_> = out.quads.iter().filter(|q| q.w <= 12. && q.h <= 12. && (q.x - 320.).abs() < 24. && (q.y - 180.).abs() < 24.).map(|q| (q.x as i32, q.y as i32, q.w as i32, q.h as i32)).collect();
        at.sort();
        at
    };
    let all = [shape("mark_armour", None, true), shape("mark_armour", Some(Ev::Hit), true), shape("mark_armour", Some(Ev::Clang), true), shape("mark_armour", Some(Ev::Skids), true), shape("mark_armour", Some(Ev::Crunch), true), shape("mark_loose", None, true), shape("mark_gone", None, true)];
    for (i, a) in all.iter().enumerate() { for b in &all[..i] { assert_ne!(a, b, "{i}"); } }
    for (name, kind) in [("mark_armour", Some(Ev::Clang)), ("mark_gone", None)] { assert_eq!(shape(name, kind, false), all[0], "switched off, {name} says nothing"); }
}
/// The handbook goes from one part to the other by keys, by pad and by finger, and what has been looked at is reported once.
#[test]
fn the_handbook_is_leafed_through() {
    use stage::*;
    let open = || vec![down(), down(), down(), down(), ok()];
    let told = |a: &[Action]| a.iter().filter_map(|a| match a { Action::Told(t) => Some(t.clone()), _ => None }).collect::<Vec<_>>();
    let shows = |ui: &Ui, t: &str| ui.log.lines.iter().any(|l| l.2.contains(t));
    let with = |script: Vec<Press>| { let mut p = open(); p.extend(script); drive("handbook", p) };
    let (ui, acts) = with(vec![up(), right(), down(), down()]);
    assert!(shows(&ui, "Warden") && shows(&ui, "Made of"), "{:?}", ui.log.lines);
    assert!(told(&acts).contains(&"page_warden".to_string()) && !told(&acts).contains(&"page_rat".to_string()), "{acts:?}");
    let t = told(&acts);
    for (i, a) in t.iter().enumerate() { assert!(!t[..i].contains(a), "{a} twice"); }
    // Next to the creatures is what they leave on you.
    let (ui, _) = with(vec![up(), right(), right(), down(), down()]);
    assert!(shows(&ui, "Chilled") && shows(&ui, "drives it out"), "{:?}", ui.log.lines);
    // The first of the stuffs has been read before.
    let (_, acts) = with(vec![]);
    assert_eq!(told(&acts), Vec::<String>::new());
    // A finger on the second part and then on the third name in it.
    let (atlas, _) = atlas();
    let mut sc = scene("handbook_touch");
    let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
    play(&mut ui, &mut sc, 360., 640., &mut out, |_, _| {});
    for id in [901, 2] {
        let at = ui.nav.at(id).expect("it is there").mid();
        for (down_now, up_now) in [(true, false), (false, true)] { ui.frame(&Ctx { press: Press { pointer: Some(at), down_now, up_now, held: down_now, ..Default::default() }, ..ctx(&sc, 360., 640.) }, &mut sc.settings.clone(), &mut out); }
        ui.frame(&ctx(&sc, 360., 640.), &mut sc.settings.clone(), &mut out);
    }
    ui.log = Log::default();
    ui.frame(&ctx(&sc, 360., 640.), &mut sc.settings.clone(), &mut out);
    assert!(ui.log.lines.iter().any(|l| l.2.starts_with("Made of")), "{:?}", ui.log.lines);
}
/// How much there still is to find is nobody's business: no screen counts it, and what has not been met has no row that could
/// be counted instead.
#[test]
fn nothing_counts_what_is_hidden() {
    use stage::*;
    let (atlas, _) = atlas();
    let shown = |name: &str, learnt: Option<gem_core::learn::Learnt>, deeds: Option<Vec<Deed>>, more: Vec<Press>| {
        let mut sc = scene(name);
        if let Some(l) = learnt { sc.records.learnt = l; }
        if let Some(d) = deeds { sc.records.deeds = d; }
        sc.script.extend(more);
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        // Tall enough for every row to be drawn.
        play(&mut ui, &mut sc, 960., 540., &mut out, |_, _| {});
        let rows = ui.nav.all().iter().filter(|n| n.0 < 100).count();
        (ui.log.lines.iter().map(|l| l.2.clone()).collect::<Vec<String>>(), rows)
    };
    let share = |l: &String| { let w: Vec<&str> = l.split_whitespace().collect(); w.windows(3).any(|w| w[1] == "of" && [w[0], w[2]].iter().all(|n| n.chars().next().is_some_and(|c| c.is_ascii_digit()))) };
    assert!(share(&"Stuffs, 3 of 27".to_string()));
    for name in ["handbook", "handbook_new", "handbook_wounds", "handbook_beast", "deeds", "records"] { let (l, _) = shown(name, None, None, vec![]); assert!(!l.iter().any(share), "{name}: {l:?}"); }
    let (l, _) = shown("lost_told", None, None, vec![]);
    assert!(l.iter().any(|l| l.ends_with(" pairs") || l == "1 pair") && !l.iter().any(|l| l.contains("pair") && share(l)), "{l:?}");

    // As many rows as there are things known, and with nothing known a line about what will come there.
    let known = scene("handbook").records.learnt;
    let (l, rows) = shown("handbook", None, None, vec![]);
    assert_eq!(rows, known.stuffs.len());
    assert!(l.contains(&format!("Stuffs, {rows}")), "{l:?}");
    for (turn, says) in [(vec![], "Whatever you see"), (vec![right()], "Whoever you come"), (vec![right(), right()], "Whatever a blow")] {
        let (l, rows) = shown("handbook_new", None, None, turn);
        assert!(rows == 0 && l.iter().any(|l| l.starts_with(says)), "{says}: {rows}, {l:?}");
    }

    // A deed about somebody is told once that somebody has been met, or it is done.
    let name = |d: Deed| d.info().0.to_string();
    let (l, rows) = shown("deeds", Some(Default::default()), Some(vec![Deed::Spiked]), vec![]);
    for d in Deed::ALL.iter().copied() { assert_eq!(l.contains(&name(d)), d.about().is_none() || d == Deed::Spiked, "{d:?}"); }
    assert_eq!(rows, Deed::ALL.iter().filter(|d| d.about().is_none()).count() + 1);
    let (_, rows) = shown("deeds", Some(gem_core::learn::Learnt::everything()), Some(vec![]), vec![]);
    assert_eq!(rows, Deed::ALL.len());
    // Whoever is named in one is whom it is about.
    for d in Deed::ALL.iter().copied() { for k in gem_core::tries::MOBS {
        let n = crate::satchel::heading(&crate::pages::beast(k));
        if d.info().1.split(|c: char| !c.is_alphabetic()).any(|w| w == n) { assert!(d.about().is_some_and(|a| a == k || a == gem_core::map::MobKind::Crown), "{d:?} gives {n} away"); }
    } }
}
/// The satchel tells of a pair of relics from the first half on, and not before.
#[test]
fn a_pair_is_told_once_there_is_half_of_it() {
    let (atlas, _) = stage::atlas();
    let told = |relics: Vec<Relic>| {
        let mut sc = scene("satchel");
        sc.world.as_mut().unwrap().player.relics = relics;
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
        let l: Vec<String> = ui.log.lines.iter().map(|l| l.2.clone()).collect();
        (Pair::ALL.iter().copied().filter(|p| l.iter().any(|l| l == p.name())).collect::<Vec<_>>(), l.iter().any(|l| l == "Relics"))
    };
    assert!(told(vec![]) == (vec![], false));
    for &p in Pair::ALL {
        for r in p.of() { assert!(told(vec![r]) == (vec![p], true), "{}", r.info().name); }
        assert!(told(p.of().to_vec()) == (vec![p], true), "{}", p.name());
    }
}
/// What is known is said where it would work, and with the marks off it is not.
#[test]
fn know_how_can_be_switched_off() {
    let (atlas, _) = stage::atlas();
    for (name, says) in [("know_eats", "Bile eats iron"), ("know_runs", "to it"), ("know_you", "and you"), ("know_legs", "It walks with this")] { for on in [true, false] {
        let mut sc = scene(name);
        sc.settings.marks = on;
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
        assert_eq!(ui.log.lines.iter().any(|l| l.2.contains(says)), on, "{name} {on}: {:?}", ui.log.lines);
    } }
}
/// A line that is said is reported, so that it can be kept.
#[test]
fn a_line_is_told_once_and_reported() {
    let (ui, acts) = drive("hint_long", vec![]);
    assert_eq!(acts.iter().filter(|a| matches!(a, Action::Told(_))).count(), 1, "{acts:?}");
    assert!(ui.log.lines.iter().any(|l| l.2.contains("charge")));
}

/// Keys choose and do in one; a finger looks first and presses the button after; and what cannot be done is not asked for.
#[test]
fn the_table_at_the_anvil_asks_for_what_was_chosen() {
    use gem_core::craft::Work;
    use gem_matter::Stuff;
    use stage::*;
    assert_eq!(drive("forge", vec![down(), down(), down(), down(), ok()]).1, vec![Action::Work(Work::Bind(Stuff::ALL.into_iter().filter(|s| s.hone().is_some()).nth(4).unwrap())), Action::Pause(false)]);
    // There is not enough of the first.
    let mut sc = scene("forge");
    let w = sc.world.as_mut().unwrap();
    let short = w.bench().unwrap().jobs.iter().position(|j| j.can.is_err()).expect("one of them is short");
    let mut k = vec![down(); short];
    k.push(ok());
    assert_eq!(drive("forge", k).1, vec![]);
    // What is held and what it takes are said apart, and what is on already is no fault.
    let words = |name: &str| drive(name, vec![]).0.log.lines.iter().map(|l| l.2.to_string()).collect::<Vec<_>>();
    assert!(words("forge").iter().any(|l| l == "480, takes 200") && words("forge").iter().any(|l| l == "90 of 200"), "{:?}", words("forge"));
    assert!(words("forge_coals").iter().any(|l| l == "on the blade"), "{:?}", words("forge_coals"));
    // Leaving goes straight back to the game.
    assert_eq!(drive("forge", vec![Press { back: true, ..Press::default() }]).1, vec![Action::Pause(false)]);
    assert!(matches!(drive("forge_coals", vec![ok()]).1[..], [Action::Work(Work::Mend { .. })]));

    // The arm stands under the edges, and the hand under that.
    let arm = |k: usize| drive("forge_arm", { let mut v = vec![down(); k]; v.push(ok()); v }).1;
    let edges = Stuff::ALL.into_iter().filter(|s| s.hone().is_some()).count();
    assert_eq!(arm(edges), vec![Action::Work(Work::Mould(Stuff::Iron)), Action::Pause(false)]);
    assert_eq!(arm(edges + 1), vec![Action::Work(Work::Heat), Action::Pause(false)]);

    let (atlas, _) = stage::atlas();
    for (w, h) in SIZES {
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        let mut sc = scene("forge_touch");
        sc.script = vec![];
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        let mut tap = |ui: &mut Ui, id: u32| {
            let at = ui.nav.at(id).unwrap().mid();
            let mut acts = vec![];
            for (down, up) in [(true, false), (false, false), (false, true), (false, false)] {
                let press = Press { pointer: Some(at), down_now: down, up_now: up, held: !up, ..Press::default() };
                acts.extend(ui.frame(&Ctx { press, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out));
            }
            acts.into_iter().filter(|a| !matches!(a, Action::Sound(_))).collect::<Vec<_>>()
        };
        assert_eq!(tap(&mut ui, 4), vec![], "{w}x{h}");
        assert!(matches!(tap(&mut ui, 40)[..], [Action::Work(Work::Bind(_)), Action::Pause(false)]), "{w}x{h}");
    }
}

/// Without a board and without strangers the page is as it was, and with both everything on it has room.
#[test]
fn who_goes_down_has_room_for_today_and_for_others() {
    let (atlas, _) = stage::atlas();
    for (w, h) in [(640., 360.), (640., 400.), (480., 270.)] { for (boards, others) in [(false, false), (true, false), (true, true)] {
        let mut sc = stage::scenes().into_iter().find(|s| s.name.starts_with("choose")).unwrap();
        let mut ui = Ui::new(&atlas);
        ui.boards = boards;
        if others { ui.guests = vec![Guest { name: "a wick".into(), room: false, taken: Taken::Yes }]; }
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        ui.log = Log::default();
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        let has = |t: &str| ui.log.lines.iter().any(|l| l.2.contains(t));
        assert_eq!((has("Today"), has("By others")), (boards, others));
        let bad = faults(sc.name, w, h, &ui.log, &out);
        assert!(bad.is_empty(), "{w}x{h}: {bad:?}");
    } }
}
#[test]
fn the_page_for_friends_fits_however_long_their_names_are() {
    let (atlas, _) = stage::atlas();
    let mate = |name: &str, is, leads, me| Mate { name: name.into(), is, leads, me, ..Mate::default() };
    let four = [mate("Ann", Is::Here, false, true), mate("Somebody whose name goes on and on and on", Is::Here, true, false), mate("Cy", Is::Coming, false, false), mate("Di", Is::Away, false, false)];
    let title = stage::scenes().into_iter().find(|s| s.name == "title").unwrap();
    for (w, h) in SIZES { for touch in [false, true] { for many in [0, 1, 4] { for note in ["", "Your game and theirs are not the same version. Bring both up to date."] {
        let mut sc = title.clone();
        let mut ui = Ui::new(&atlas);
        ui.finger = finger(h);
        let mut out = UiFrame::default();
        if touch { sc.device = Device::Touch; }
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        ui.friends = Friends { can: true, asks: true, mates: four[..many].to_vec(), note: note.into(), ..Friends::default() };
        // The title with one line more, and then the page.
        for page in [false, true] {
            if page { ui.show_friends(); }
            for _ in 0..40 { ui.log = Log::default(); ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out); }
            let bad = faults(if page { "friends" } else { "title" }, w, h, &ui.log, &out);
            assert!(bad.is_empty(), "{many} there, fingers {touch}: {bad:?}");
            if !page { assert!(ui.log.lines.iter().any(|l| l.2 == "Play with a friend")); }
        }
    } } } }
}
/// Every prompt shows the pad in hand, and never a key: all screens are drawn with each kind of pad and what is written is looked at.
#[test]
fn with_a_pad_in_hand_nothing_asks_for_a_key() {
    let (atlas, _) = stage::atlas();
    // As the interface comes out on a Deck.
    let (w, h) = (640., 400.);
    for kind in PadKind::ALL { for mut sc in stage::scenes() {
        sc.device = Device::Pad;
        let mut ui = Ui::new(&atlas);
        ui.pad = kind;
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        if sc.name.starts_with("options") || sc.name.starts_with("inspect") || sc.name.starts_with("bench") { continue; } // Where keys are bound, and the tools that only a key opens.
        ui.log = Log::default();
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        for (_, _, s) in &ui.log.lines { assert!(!s.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "Esc" | "Enter" | "Tab" | "Space" | "Shift" | "WASD" | "key" | "mouse" | "click")) || s.contains("key") && !s.to_lowercase().contains("press"), "{} on {kind:?}: {s}", sc.name); }
        let bad = faults(sc.name, w, h, &ui.log, &out);
        assert!(bad.is_empty(), "{kind:?}: {bad:?}");
    } }
}
#[test]
fn a_button_is_called_what_is_written_on_it() {
    use PadButton::*;
    let row = |k: PadKind| [A, B, X, Y, Lb, Rt].map(|b| k.label(b).unwrap_or("-"));
    assert_eq!(PadKind::ALL.map(row), [["A", "B", "X", "Y", "LB", "RT"], ["-", "-", "-", "-", "L1", "R2"], ["B", "A", "Y", "X", "L", "ZR"], ["A", "B", "X", "Y", "L1", "R2"]]);
    assert_eq!([(Some(0x054c), "Wireless Controller"), (Some(0x057e), ""), (Some(0x045e), "Xbox"), (None, "Sony DualSense"), (Some(0x28de), "Steam Deck")].map(|(v, n)| PadKind::of(v, n)), [PadKind::Sony, PadKind::Nintendo, PadKind::Xbox, PadKind::Sony, PadKind::Deck]);
}
/// Asked once when the title comes up, and again by whoever would go on; put off, nothing is chosen.
#[test]
fn of_two_runs_one_is_picked_or_none() {
    let choices = [run_line(Some(&World::new(1, Delver::ALL[0]))), run_line(None)];
    let (atlas, _) = stage::atlas();
    let mut sc = scene("title");
    for (w, h) in SIZES { for (press, want) in [(stage::ok(), Some(true)), (stage::right(), Some(false)), (Press { back: true, ..Press::default() }, None)] {
        let mut ui = Ui::new(&atlas);
        ui.ask_which(Some(choices.clone()));
        let mut out = UiFrame::default();
        let mut s = sc.settings.clone();
        sc.device = Device::Keyboard;
        let mut go = |ui: &mut Ui, press: Press| ui.frame(&Ctx { press, ..ctx(&sc, w, h) }, &mut s, &mut out);
        for _ in 0..3 { go(&mut ui, Press::default()); }
        let mut acts = go(&mut ui, press);
        if want == Some(false) { acts = go(&mut ui, stage::ok()); }
        assert_eq!(acts.iter().find_map(|a| if let Action::Which { here } = a { Some(*here) } else { None }), want);
        for _ in 0..3 { go(&mut ui, Press::default()); }
        assert_eq!((ui.top() == crate::ui::Screen::Title, ui.two.is_some()), (true, want.is_none()));
    } }
}

/// Over a lit brazier with a bare blade there is more than one thing to do, and the prompt says so before anybody puts the fire
/// out by mistake. With an edge bound there is only one, and the prompt names it.
#[test]
fn the_prompt_says_when_there_is_a_choice() {
    let (atlas, _) = stage::atlas();
    let mut sc = scene("satchel_use");
    (sc.paused, sc.script) = (false, vec![]);
    let mut w = World::lab(5);
    w.mobs.clear();
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py) = (9.5, 8.5, 9.5, 8.5);
    let i = w.floor.add_thing(map::ThingKind::Brazier, 9.5, 7.4, 0).id;
    (w.floor.things[i].on, w.floor.things[i].state) = (true, map::TENDED);
    for (edge, says) in [(false, "Choose what to do here"), (true, "Snuff")] {
        w.player.gear.bound.edges = Default::default();
        if edge { w.lab_edge(gem_matter::Stuff::Bone); }
        w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
        assert!(w.prompt.is_some());
        sc.world = Some(w.clone());
        for (sw, sh) in SIZES { for device in [Device::Keyboard, Device::Pad, Device::Touch] {
            sc.device = device;
            let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
            ui.frame(&ctx(&sc, sw, sh), &mut sc.settings.clone(), &mut out);
            assert!(ui.log.lines.iter().any(|l| l.2.contains(says)), "{sw}x{sh} {device:?} edge {edge}: {:?}", ui.log.lines.iter().map(|l| &l.2).collect::<Vec<_>>());
            let bad = faults("the prompt", sw, sh, &ui.log, &out);
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        } }
    }
}

/// Whoever plays with fewer buttons reads at the crosshair that Interact bars the door ahead. Nobody else is told so.
#[test]
fn fewer_buttons_offer_the_door_ahead() {
    let (atlas, _) = stage::atlas();
    let mut sc = scene("satchel_use");
    (sc.paused, sc.script) = (false, vec![]);
    let mut made = World::lab(5);
    made.lab_leaf(9., 7.);
    made.floor.doors[0].barred = false;
    let mut w = World::lab_on(made.floor);
    w.mobs.clear();
    for t in &mut w.floor.things { t.gone = true; }
    let (x, y) = w.floor.doors[0].center();
    w.lab_stand(x + 1.2, y);
    w.player.kits = 1;
    for _ in 0..4 { w.step(&Input { aim: Some(std::f32::consts::PI), ..Default::default() }); }
    assert!(w.prompt.is_none());
    sc.world = Some(w);
    for (sw, sh) in SIZES { for device in [Device::Keyboard, Device::Pad, Device::Touch] { for simple in [false, true] {
        sc.device = device;
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        ui.frame(&ctx(&sc, sw, sh), &mut Settings { simple, ..sc.settings.clone() }, &mut out);
        assert_eq!(ui.log.lines.iter().any(|l| l.2 == "Bar the door"), simple, "{sw}x{sh} {device:?}");
        let bad = faults("the door ahead", sw, sh, &ui.log, &out);
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    } } }
}

/// Over an open satchel what Use would do is said low, out of the way of what one chooses between: the thing in one line, and what
/// is given for it in another.
#[test]
fn an_open_satchel_is_not_covered_by_the_prompt() {
    let (atlas, _) = stage::atlas();
    let mut sc = scene("satchel_use");
    (sc.paused, sc.script) = (false, vec![]);
    let w = looking_into_a_satchel(None);
    let said = w.prompt.clone().expect("something to take");
    let (first, more) = said.text.split_once('\n').expect("and what for");
    assert!(first.starts_with("Take the scroll ") && more.starts_with("for the ") && w.satchel_asks(), "{}", said.text);
    sc.world = Some(w);
    for (sw, sh) in SIZES { for device in [Device::Keyboard, Device::Pad, Device::Touch] {
        sc.device = device;
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        ui.frame(&ctx(&sc, sw, sh), &mut sc.settings.clone(), &mut out);
        let line = |t: &str| ui.log.lines.iter().find(|l| l.2 == t).unwrap_or_else(|| panic!("{sw}x{sh} {device:?}: no line of its own for {t}"));
        assert!(line(first).0.y > sh * 0.62 && line(more).0.y > line(first).0.y, "{sw}x{sh} {device:?}");
        let bad = faults("the satchel's prompt", sw, sh, &ui.log, &out);
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    } }
}

#[test]
fn entrance_shows_practice_and_an_outfit_before_anything_is_spent() {
    let (atlas, _) = stage::atlas();
    let mut sc = scene("satchel");
    sc.world = Some(World::new(11, Delver::Vagrant));
    assert!(sc.world.as_ref().unwrap().outfitter());
    let mut ui = Ui::new(&atlas);
    let mut out = UiFrame::default();
    stage::play(&mut ui, &mut sc, 480., 270., &mut out, |_, _| {});
    ui.nav.focus = 29;
    let mut s = sc.settings.clone();
    let mut key = |ui: &mut Ui, press| ui.frame(&Ctx { press, dt: 0.1, ..ctx(&sc, 480., 270.) }, &mut s, &mut out).into_iter().filter(|a| !matches!(a, Action::Sound(_))).collect::<Vec<_>>();
    assert!(key(&mut ui, stage::ok()).is_empty());
    assert!(key(&mut ui, Press::default()).is_empty());
    assert_eq!(ui.selected, 20);
    assert!(ui.nav.all().iter().any(|(id, _, b)| *id == 250 && b.h >= 17.));
    assert!(key(&mut ui, stage::right()).is_empty());
    assert!((40..58).contains(&ui.selected));
    assert!(key(&mut ui, Press { left: true, ..Default::default() }).is_empty());
    assert_eq!(ui.selected, 250);
    assert!(key(&mut ui, stage::down()).is_empty());
    assert_eq!(ui.selected, 20);
    assert!(key(&mut ui, stage::ok()).is_empty());
    assert_eq!(key(&mut ui, stage::ok()), vec![Action::Bench(20)]);
    assert!(key(&mut ui, stage::up()).is_empty());
    assert!(key(&mut ui, stage::ok()).is_empty());
    assert_eq!(key(&mut ui, stage::ok()), vec![Action::Practice]);
}

#[test]
fn picking_up_an_oversized_weapon_puts_the_readied_supply_away() {
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let mut w = gem_core::World::lab(7);
    w.mobs.clear();
    w.lab_stand(8.5, 6.5);
    w.player.face = 0.;
    let arm = Weapon::Spear;
    w.player.weapons = vec![Weapon::Sword, arm];
    assert!(w.equip(arm).is_empty() && w.lay_arm(arm));
    w.player.items = vec![Item::Bomb];
    ui.ready = Some((0, Item::Bomb));
    let look = gem_core::Input { pitch: -1., aim: Some(0.), ..Default::default() };
    for _ in 0..50 { w.step(&look); }
    w.events.clear();
    w.step(&gem_core::Input { use_: true, ..look });
    ui.events(&w, &w.events);
    assert_eq!(w.player.weapon, arm);
    assert_eq!(w.player.at(0), Some(Item::Bomb));
    assert!(ui.ready.is_none());
}

#[test]
fn armory_fits_and_only_apply_spends_a_step() {
    let (atlas, _) = stage::atlas();
    let mut bad = vec![];
    for (w, h) in SIZES { for device in [Device::Keyboard, Device::Pad, Device::Touch] {
        let mut sc = scene("satchel");
        let mut ui = Ui::new(&atlas);
        ui.finger = finger(h);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        sc.device = device;
        let mut s = sc.settings.clone();
        ui.open(crate::ui::Screen::Armory);
        let p = &mut sc.world.as_mut().unwrap().player;
        p.loot.put(p.weapon, gem_core::make::Make::roll(123, 6, p.weapon));
        p.loot.offer = Some((Weapon::Greatsword, gem_core::make::Make::roll(543, 8, Weapon::Greatsword)));
        for id in [1, 6, 7, 14, 15, 16, 40 + Weapon::Greatsword as u32, 60, 251, 300, 100, 108, 109, 110, 112, 113, 1] {
            ui.nav.focus = id;
            for _ in 0..3 {
                ui.log = Log::default();
                let acts = ui.frame(&Ctx { dt: 0.1, ..ctx(&sc, w, h) }, &mut s, &mut out);
                assert!(!acts.iter().any(|a| matches!(a, Action::Bench(_))));
            }
            if id == 108 {
                assert!(ui.log.lines.iter().any(|l| l.2.contains("Reach")));
                assert!(!ui.nav.all().iter().any(|(id, _, _)| *id == 401));
            }
            if id == 251 { assert!(ui.log.lines.iter().any(|l| l.2 == "Go unarmed")); }
            bad.extend(faults("armory", w, h, &ui.log, &out));
        }
        let mut choose = || ui.frame(&Ctx { press: stage::ok(), ..ctx(&sc, w, h) }, &mut s, &mut out).into_iter().filter(|a| !matches!(a, Action::Sound(_))).collect::<Vec<_>>();
        assert!(choose().is_empty());
        assert_eq!(choose(), vec![Action::Bench(1)]);
    } }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_rare_weapon_has_a_colour_and_a_word_of_its_own() {
    use gem_core::make::Make;
    let (atlas, _) = stage::atlas();
    let mark = |a: Weapon, stock: u8| Make::read(&format!("00000001{:02x}10{stock:x}0", a as u8)).expect("a mark that can be read");
    let plain = (0..).map(|n| Make::roll(n, 1, Weapon::Sword)).find(|m| m.tier() == 1).unwrap();
    let shown = [(Weapon::Sword, mark(Weapon::Sword, 8), "Unique"), (Weapon::Knife, mark(Weapon::Knife, 11), "Cursed"), (Weapon::Sword, plain, "Tier 1")];
    for (i, &(a, m, word)) in shown.iter().enumerate() { for screen in [crate::ui::Screen::Satchel, crate::ui::Screen::Armory] {
        let mut sc = scene("satchel");
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
        let mut s = sc.settings.clone();
        let p = &mut sc.world.as_mut().unwrap().player;
        (p.weapon, p.weapons, p.loot.offer) = (a, vec![a], None);
        p.loot.put(a, m);
        // The first arm beside the satchel, or the same one in the list of arms.
        let id = if screen == crate::ui::Screen::Armory { ui.open(screen); 300 + a as u32 } else { 30 };
        for _ in 0..3 {
            ui.nav.focus = id;
            ui.log = Log::default();
            ui.frame(&Ctx { dt: 0.1, ..ctx(&sc, 640., 360.) }, &mut s, &mut out);
        }
        assert!(ui.log.lines.iter().any(|l| l.2.contains(word)), "{screen:?} does not say {word}");
        for (j, (_, other, name)) in shown.iter().enumerate() {
            let there = out.quads.iter().any(|q| q.color[..3] == other.grade().rgb());
            assert_eq!(there, i == j, "{screen:?} with {word} in hand, and the colour of {name}");
        }
    } }
}

#[test]
fn the_whole_rack_fits_the_strip() {
    let (atlas, _) = stage::atlas();
    let mut bad = vec![];
    for (w, h) in SIZES {
        let mut ui = Ui::new(&atlas);
        let mut sc = scene("hud_touch");
        let mut out = UiFrame::default();
        let mut s = sc.settings.clone();
        let rack: Vec<_> = Weapon::ALL.iter().copied().filter(|a| *a != Weapon::Found).collect();
        sc.world.as_mut().unwrap().player.weapons = rack.clone();
        for a in rack {
            let p = &mut sc.world.as_mut().unwrap().player;
            p.weapon = a;
            p.loot.put(a, gem_core::make::Make::roll(635, 8, a));
            p.arms.arrows = u8::MAX;
            p.arms.loaded = 2;
            p.arms.draw = 0.75;
            ui.log = Log::default();
            ui.frame(&Ctx { dt: 0.1, ..ctx(&sc, w, h) }, &mut s, &mut out);
            bad.extend(faults(a.info().name, w, h, &ui.log, &out));
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_handbook_only_lists_patterns_that_were_learned() {
    let (atlas, _) = stage::atlas();
    for (w, h) in SIZES {
        let mut sc = scene("handbook");
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        ui.nav.focus = 903;
        let mut s = sc.settings.clone();
        for learned in [0, 1, u16::MAX] {
            sc.records.learnt.patterns = learned;
            ui.log = Log::default();
            ui.frame(&Ctx { press: stage::ok(), ..ctx(&sc, w, h) }, &mut s, &mut out);
            let bad = faults("patterns", w, h, &ui.log, &out);
            assert!(bad.is_empty(), "{}", bad.join("\n"));
            let count = ui.nav.all().iter().filter(|(id, _, _)| *id < 100).count();
            assert_eq!(count, learned.count_ones() as usize);
            assert_eq!(ui.log.lines.iter().any(|l| l.2.contains("Unbutton")), learned != 0);
        }
    }
}

#[test]
fn a_quick_drag_between_belt_and_pack_needs_no_frame_in_between() {
    let (atlas, _) = stage::atlas();
    for device in [Device::Keyboard, Device::Touch] {
        let mut ui = Ui::new(&atlas);
        let mut sc = scene("satchel");
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
        sc.device = device;
        ui.frame(&ctx(&sc, 640., 360.), &mut sc.settings.clone(), &mut out);
        let slot = |i| ui.nav.at(i).unwrap().mid();
        let (a, b, empty, rack) = (slot(0), slot(5), slot(9), slot(30));
        for (from, to, want) in [(a, empty, Some((0, 9))), (b, a, Some((5, 0))), (a, rack, None), (empty, b, None)] {
            let mut acts = vec![];
            for (p, down) in [(from, true), (to, false)] {
                let press = Press { pointer: Some(p), down_now: down, up_now: !down, held: down, ..Press::default() };
                acts.extend(ui.frame(&Ctx { press, ..ctx(&sc, 640., 360.) }, &mut sc.settings.clone(), &mut out));
            }
            acts.retain(|a| !matches!(a, Action::Sound(_)));
            assert_eq!(acts, want.map(|(i, j)| Action::Swap(i, j)).into_iter().collect::<Vec<_>>(), "{device:?} {from:?} to {to:?}");
        }
    }
}

#[test]
fn shift_click_uses_a_gap_and_never_displaces_a_full_belt() {
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let mut sc = scene("satchel");
    let mut out = UiFrame::default();
    stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
    for (from, to) in [(5, None), (2, Some(7)), (5, Some(2))] {
        let pointer = Some(ui.nav.at(from).unwrap().mid());
        let mut acts = vec![];
        for down in [true, false] {
            let press = Press { pointer, down_now: down, up_now: !down, held: down, quick_move: true, ..Press::default() };
            acts.extend(ui.frame(&Ctx { press, ..ctx(&sc, 640., 360.) }, &mut sc.settings.clone(), &mut out));
        }
        acts.retain(|a| !matches!(a, Action::Sound(_)));
        assert_eq!(acts, to.map(|i| Action::Swap(from as usize, i)).into_iter().collect::<Vec<_>>());
        if let Some(i) = to { sc.world.as_mut().unwrap().swap(from as usize, i); }
    }
}

#[test]
fn a_finger_brings_an_item_from_play_into_the_pack() {
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let mut sc = scene("hud");
    sc.device = Device::Touch;
    sc.world.as_mut().unwrap().player.items = vec![Item::Snare];
    let mut out = UiFrame::default();
    let mut s = sc.settings.clone();
    let mut frame = |ui: &mut Ui, paused, press| ui.frame(&Ctx { press, paused, ..ctx(&sc, 640., 360.) }, &mut s, &mut out)
        .into_iter().filter(|a| !matches!(a, Action::Sound(_))).collect::<Vec<_>>();
    frame(&mut ui, false, Press::default());
    let p = Press { held: true, pointer: Some((300., 200.)), ..Press::default() };
    assert_eq!(frame(&mut ui, false, Press { belt_drag: Some(0), ..p }), vec![Action::Pause(true)]);
    assert!(frame(&mut ui, true, p).is_empty());
    let pointer = Some(ui.nav.at(8).unwrap().mid());
    assert_eq!(frame(&mut ui, true, Press { pointer, up_now: true, ..Press::default() }), vec![Action::Swap(0, 8)]);
}

fn looking_into_a_satchel(back: Option<Weapon>) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py) = (7.5, 7.5, 7.5, 7.5);
    (p.items, p.gaps, p.slots) = (vec![Item::Bomb, Item::Snare, Item::Rattle, Item::Bomb, Item::Mapping, Item::Mapping, Item::Mapping, Item::Mapping, Item::Mapping], 0, 16);
    if let Some(arm) = back {
        p.weapon = Weapon::Sword;
        p.weapons = vec![Weapon::Sword, arm];
        assert!(p.strap(arm));
    }
    w.step(&Input { aim: Some(0.), bag: true, ..Default::default() });
    let k = w.floor.things.iter().find(|t| !t.gone && t.kind == map::ThingKind::Drop && t.n == Item::Mapping as i32).expect("one in it").id;
    let (_, m, _) = w.goods_lie(k).unwrap();
    let (dx, dy) = (m.0 - 7.5, m.1 - 7.5);
    w.step(&Input { aim: Some(dy.atan2(dx)), pitch: ((m.2 - 1.35) / dx.hypot(dy)).atan(), ..Default::default() });
    w
}

#[test]
fn the_satchel_rack_draws_a_grounded_weapon_to_the_chosen_hand() {
    use gem_core::wield::Hand;
    let (atlas, _) = stage::atlas();
    let arm = Weapon::Bow;
    for (device, w, h) in [(Device::Keyboard, 640., 360.), (Device::Touch, 854., 360.)] {
        for (hand, id, alt) in [(Hand::Right, 106, false), (Hand::Left, 90, false),
            (if device == Device::Keyboard { Hand::Left } else { Hand::Right }, 30, false),
            (Hand::Right, 30, true)]
        {
            if alt && device == Device::Touch { continue; }
            let mut sc = scene("satchel");
            sc.world = Some(looking_into_a_satchel(Some(arm)));
            let world = sc.world.as_ref().unwrap();
            let pack = world.open_pack().expect("the satchel is within reach");
            assert_eq!(world.satchel_arm(pack), Some(arm));
            let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
            stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
            sc.device = device;
            ui.finger = finger(h);
            ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
            let pointer = Some(ui.nav.at(id).expect("the weapon is in the rack").mid());
            let mut acts = vec![];
            for down in [true, false] {
                let press = if alt { Press { pointer, secondary_down: down, secondary_up: !down, secondary_held: down, ..Press::default() } }
                    else { Press { pointer, down_now: down, up_now: !down, held: down, ..Press::default() } };
                acts.extend(ui.frame(&Ctx { press, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out));
            }
            acts.retain(|a| !matches!(a, Action::Sound(_)));
            assert_eq!(acts, [Action::AssignLoadout(hand, arm)], "{device:?}, {hand:?}");
            let world = sc.world.as_mut().unwrap();
            assert!(world.assign_loadout(hand, arm).is_empty());
            assert_eq!(world.satchel_arm(pack), None);
            assert_eq!(world.player.visible_weapon_in(hand), Some(arm));
        }
    }
}

#[test]
fn a_weapon_click_keeps_the_same_target_through_pagination_and_reordering() {
    use gem_core::wield::Hand;
    let (atlas, _) = stage::atlas();
    let mut sc = scene("hud");
    sc.device = Device::Keyboard;
    sc.settings.calm = true;
    sc.paused = false;
    let mut world = looking_into_a_satchel(None);
    world.player.weapons = vec![Weapon::Sword, Weapon::Axe, Weapon::Spear, Weapon::Maul, Weapon::Flail, Weapon::Pistol, Weapon::Knife];
    let pack = world.open_pack().unwrap();
    sc.world = Some(world);
    let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
    ui.open_pack(pack);
    let draw = |ui: &mut Ui, out: &mut UiFrame, sc: &stage::Scene, press| {
        ui.log = Log::default();
        ui.frame(&Ctx { press, ..ctx(sc, 480., 220.) }, &mut sc.settings.clone(), out)
    };
    let point = |ui: &Ui, text| Some(ui.log.lines.iter().find(|line| line.2 == text).unwrap_or_else(|| {
        panic!("{text:?} is missing from {:?}", ui.log.lines.iter().map(|line| &line.2).collect::<Vec<_>>())
    }).0.mid());
    assert!(draw(&mut ui, &mut out, &sc, Press::default()).is_empty());
    let sword = point(&ui, Weapon::Sword.info().name);
    for down in [true, false] {
        let press = Press { pointer: sword, secondary_down: down, secondary_up: !down, secondary_held: down, ..Press::default() };
        let acts = draw(&mut ui, &mut out, &sc, press);
        if down { assert!(acts.is_empty()); }
        else { assert_eq!(acts, [Action::AssignLoadout(Hand::Right, Weapon::Sword)]); }
    }
    let down = Press { pointer: sword, down_now: true, held: true, ..Press::default() };
    assert!(draw(&mut ui, &mut out, &sc, down).is_empty());
    sc.world.as_mut().unwrap().player.weapons.swap(0, 1);
    let up = Press { pointer: sword, up_now: true, ..Press::default() };
    assert!(draw(&mut ui, &mut out, &sc, up).is_empty(), "the row now belongs to the axe");
    let next = point(&ui, ">");
    for down in [true, false] {
        let press = Press { pointer: next, down_now: down, up_now: !down, held: down, ..Press::default() };
        assert!(draw(&mut ui, &mut out, &sc, press).is_empty());
    }
    draw(&mut ui, &mut out, &sc, Press::default());
    assert!(ui.log.lines.iter().any(|line| line.2.starts_with("Arms 2/")));
}

#[test]
fn the_belt_can_be_emptied_into_an_open_satchel_on_the_ground() {
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let mut sc = scene("satchel");
    sc.world = Some(looking_into_a_satchel(None));
    let mut out = UiFrame::default();
    stage::play(&mut ui, &mut sc, 640., 360., &mut out, |_, _| {});
    let a = ui.nav.at(0).unwrap().mid();
    let b = ui.log.lines.iter().find(|l| l.2 == "Drop here to pack").expect("the open satchel").0.mid();
    let mut acts = vec![];
    for (q, down) in [(a, true), (b, false)] {
        let press = Press { pointer: Some(q), down_now: down, up_now: !down, held: down, ..Press::default() };
        acts.extend(ui.frame(&Ctx { press, ..ctx(&sc, 640., 360.) }, &mut sc.settings.clone(), &mut out));
    }
    acts.retain(|a| !matches!(a, Action::Sound(_)));
    assert_eq!(acts, vec![Action::Toss(0), Action::Pause(false)]);
}

/// A satchel open on the floor, seen from straight above by somebody with a pad. A mouse lies forgotten in the middle of it.
struct PadAtSatchel { ui: Ui, out: UiFrame, sc: stage::Scene, bag: usize, size: (f32, f32) }
impl PadAtSatchel {
    fn new(size: (f32, f32)) -> Self {
        let (atlas, _) = stage::atlas();
        let mut sc = scene("hud");
        (sc.device, sc.settings.calm, sc.paused) = (Device::Pad, true, false);
        let world = looking_into_a_satchel(None);
        let bag = world.open_pack().expect("the satchel is within reach");
        sc.world = Some(world);
        let mut ui = Ui::new(&atlas);
        ui.open_pack(bag);
        let mut s = Self { ui, out: UiFrame::default(), sc, bag, size };
        for _ in 0..2 { assert!(s.press(Press::default()).is_empty()); }
        s
    }
    fn press(&mut self, press: Press) -> Vec<Action> {
        let (w, h) = self.size;
        let world = self.sc.world.as_ref().unwrap();
        let (a, b) = (world.satchel_spot(self.bag, 0).unwrap(), world.satchel_spot(self.bag, 11).unwrap());
        let (x0, y0) = ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
        let above = move |x: f32, y: f32, _: f32| (w * 0.5 + (y - y0) * h * 0.6, h * 0.45 - (x - x0) * h * 0.6);
        let press = Press { pointer: Some((w * 0.5, h * 0.45)), ..press };
        self.ui.log = Log::default();
        self.ui.frame(&Ctx { press, to_screen: &above, ..ctx(&self.sc, w, h) }, &mut self.sc.settings.clone(), &mut self.out)
            .into_iter().filter(|a| !matches!(a, Action::Sound(_))).collect()
    }
    fn lights(&mut self) -> &mut crate::nav::Nav { self.ui.ground.lights.as_mut().expect("a pad has a place lit") }
    fn turn(&mut self, way: usize) {
        assert!(self.press(Press { up: way == 0, down: way == 1, left: way == 2, right: way == 3, ..Press::default() }).is_empty());
    }
    /// Every place that can be lit from here, and the turns that lead to it.
    fn ways(&mut self) -> Vec<(u32, Vec<usize>)> {
        self.press(Press::default());
        let from = self.lights().focus;
        let mut found: Vec<(u32, Vec<usize>)> = vec![(from, vec![])];
        let mut n = 0;
        while n < found.len() {
            let (at, way) = found[n].clone();
            for d in 0..4 {
                self.lights().focus = at;
                self.turn(d);
                let to = self.lights().focus;
                if !found.iter().any(|f| f.0 == to) { found.push((to, way.iter().copied().chain([d]).collect())); }
            }
            n += 1;
        }
        self.lights().focus = from;
        found
    }
    fn go(&mut self, to: u32) {
        let way = self.ways().into_iter().find(|f| f.0 == to).expect("a way there").1;
        for d in way { self.turn(d); }
        // The picture after a turn is the first that shows it.
        assert!(self.press(Press::default()).is_empty());
        assert_eq!(self.lights().focus, to);
    }
}

#[test]
fn a_pad_moves_a_thing_from_the_belt_into_the_open_satchel() {
    let mut s = PadAtSatchel::new((640., 360.));
    let (accept, back) = (Press { accept: true, ..Press::default() }, Press { back: true, ..Press::default() });
    assert_eq!(s.lights().focus, 4, "the first full pocket, past the belt");
    s.go(0);
    assert!(s.press(accept).is_empty(), "it is only taken up");
    s.go(13);
    let bag = s.bag;
    assert_eq!(s.press(accept), [Action::Pack(bag, 0, 13, Item::Bomb)]);
    let w = s.sc.world.as_mut().unwrap();
    assert!(w.move_in_pack(bag, 0, 13, Item::Bomb));
    assert!(w.player.at(0).is_none() && w.satchel_holds(bag).iter().any(|h| h.1 == 9));
    assert!(s.press(accept).is_empty(), "taken up again");
    assert!(s.press(back).is_empty(), "the way out first lets go of it");
    assert_eq!(s.press(back), [Action::WearPack]);
}

#[test]
fn a_guest_with_a_pad_asks_for_the_lit_find() {
    use gem_core::share::Share;
    let mut s = PadAtSatchel::new((640., 360.));
    let bag = s.bag;
    let w = s.sc.world.as_mut().unwrap();
    assert_eq!(w.joins(Delver::Courier), Some(1));
    w.sit(1);
    w.lab_stand(7.5, 8.5);
    assert!(w.visiting_pack(bag), "near enough to look in");
    s.ui.inspect_pack(bag);
    for _ in 0..2 { assert!(s.press(Press::default()).is_empty()); }
    assert!(s.lights().all().iter().all(|a| a.0 >= 4), "nobody chooses from their own belt here");
    s.go(5);
    let asks = Share::Request(bag, 1, Item::Mapping);
    assert_eq!(s.press(Press { accept: true, ..Press::default() }), [Action::Share(asks)]);
    let w = s.sc.world.as_mut().unwrap();
    assert!(w.share(asks));
    w.sit(0);
    assert!(w.share_waiting().is_some_and(|h| (h.receiver, h.place, h.item) == (1, 1, Item::Mapping)), "the owner is asked");
}

/// What is held is shown once: by the glove over a pocket, and flat over the belt.
#[test]
fn over_the_leather_the_glove_has_what_is_held_and_over_the_belt_it_is_a_picture() {
    let mut s = PadAtSatchel::new((640., 360.));
    let accept = Press { accept: true, ..Press::default() };
    let own = Some((Item::Mapping, Some(0)));
    let flat = |s: &PadAtSatchel| {
        let of = s.ui.art.item(Item::Mapping, &s.sc.world.as_ref().unwrap().lore);
        s.out.quads.iter().filter(|q| q.tex == Tex::Atlas && q.src == [of.x, of.y, of.w, of.h].map(f32::from)).count()
    };
    s.go(4);
    assert_eq!(s.out.reach, Some(Reach { over: Some(0), holds: None }));
    s.press(accept);
    assert_eq!(s.out.reach, Some(Reach { over: Some(0), holds: own }));
    s.go(13);
    assert_eq!((s.out.reach, flat(&s)), (Some(Reach { over: Some(9), holds: own }), 0));
    s.go(0);
    assert_eq!(s.out.reach, Some(Reach { over: None, holds: own }));
    assert!(flat(&s) > 0, "it is drawn over the belt");
    s.press(Press { back: true, ..Press::default() });
    s.press(Press::default());
    s.press(accept);
    s.go(13);
    assert_eq!(s.out.reach, Some(Reach { over: Some(9), holds: Some((Item::Bomb, None)) }));
}

/// On a pad it is the button that accepts in a menu that takes an offer, and not the one that uses things.
#[test]
fn an_offer_is_answered_with_the_buttons_that_are_shown() {
    use gem_core::share::Share;
    let mut s = PadAtSatchel::new((640., 360.));
    let bag = s.bag;
    let w = s.sc.world.as_mut().unwrap();
    assert_eq!(w.joins(Delver::Courier), Some(1));
    w.sit(1);
    w.lab_stand(7.5, 8.5);
    assert!(w.share(Share::Request(bag, 1, Item::Mapping)));
    w.sit(0);
    assert!(w.share_waiting().is_some());
    s.press(Press::default());
    let lines = &s.ui.log.lines;
    let y = |of: &str| lines.iter().find(|l| l.2 == of).unwrap_or_else(|| panic!("no {of}")).0;
    for (button, word) in [("A", "Accept"), ("B", "Decline")] {
        let at = y(word);
        assert!(lines.iter().any(|l| l.2 == button && l.0.x < at.x + at.w && (l.0.mid().1 - at.mid().1).abs() < 6.), "{word} is not beside {button}");
    }
}

#[test]
fn every_place_in_the_open_satchel_can_be_reached_without_a_pointer() {
    for size in SIZES {
        let mut s = PadAtSatchel::new(size);
        let found = s.ways();
        let all = s.lights().all();
        for (id, at, _) in &all { assert!(found.iter().any(|f| f.0 == *id), "{size:?}: no way to {id} at {at:?}"); }
        for place in 0..16 { assert!(all.iter().any(|a| a.0 == place), "{size:?}: place {place} is never lit"); }
        for word in ["Close and wear", "Leave here", "L", "B", "R", "Stow weapons"] {
            assert!(s.ui.log.lines.iter().any(|l| l.2 == word && all.iter().any(|a| a.1.has(l.0.mid()))), "{size:?}: {word} is never lit");
        }
    }
}

#[test]
fn village_work_fits_and_opens_from_pause_with_each_input() {
    use crate::ui::Screen as Page;
    use gem_core::home::Home;
    let (atlas, _) = stage::atlas();
    let mut scene = scene("pause");
    scene.world = Some(World::above_as(7, Delver::ALL[0], 7, Home { road: true, ..Default::default() }, Default::default()));
    let mut settings = scene.settings.clone();

    for (w, h) in SIZES.into_iter().chain([(360., 270.)]) {
        for device in [Device::Keyboard, Device::Pad, Device::Touch] {
            scene.device = device;
            settings.high_contrast = device != Device::Keyboard;
            scene.world.as_mut().unwrap().home.road = false;
            let mut ui = Ui::new(&atlas);
            ui.finger = finger(h);
            let mut out = UiFrame::default();
            let frame = |ui: &mut Ui, settings: &mut Settings, out: &mut UiFrame, scene: &stage::Scene, press| {
                ui.frame(&Ctx { press, ..ctx(scene, w, h) }, settings, out);
            };
            for _ in 0..3 { frame(&mut ui, &mut settings, &mut out, &scene, Press::default()); }
            assert!(ui.nav.at(5).is_some() && ui.nav.at(6).is_none());
            scene.world.as_mut().unwrap().home.road = true;
            frame(&mut ui, &mut settings, &mut out, &scene, Press::default());
            assert!(ui.nav.at(5).is_some());
            if device == Device::Touch {
                let b = ui.nav.at(6).expect("the village work button");
                assert!(b.h >= ui.finger.min((h / 8.).floor()));
                tap_village_button(&mut ui, &mut settings, &mut out, &scene, b.mid(), frame);
            } else {
                for _ in 0..6 { frame(&mut ui, &mut settings, &mut out, &scene, Press { down: true, ..Default::default() }); }
                assert_eq!(ui.nav.focus, 6);
                frame(&mut ui, &mut settings, &mut out, &scene, Press { accept: true, ..Default::default() });
            }
            assert_eq!(ui.top(), Page::Village, "{w}x{h} {device:?}");
            for (ledger, status) in [
                ("above1 road=1", format!("{} iron at the upper handle", tuning::hoist::IRON)),
                ("above1 road=1 hoist=1:empty", "Restored. The basket is empty.".into()),
                ("above1 road=1 hoist=2:iron", format!("{} iron waiting at the upper handle", tuning::hoist::LOAD)),
            ] {
                scene.world.as_mut().unwrap().home = Home::from_text(ledger);
                ui.log = Log::default();
                frame(&mut ui, &mut settings, &mut out, &scene, Press::default());
                let bad = faults("village", w, h, &ui.log, &out);
                assert!(bad.is_empty(), "{device:?}: {bad:?}");
                let shown = |s: &str| ui.log.lines.iter().any(|l| l.2.contains(s));
                let words = ui.log.lines.iter().map(|l| l.2.as_str()).collect::<Vec<_>>().join(" ");
                assert!(shown("Quiet Watch coat") && shown("Cellar hoist"));
                assert!(shown(&format!("{} iron at Orra", tuning::gear::WATCH_IRON)));
                assert!(words.contains("Timber saw at the lean-to for 82 wood and 13 iron."), "{device:?} {w}x{h}: {words}");
                assert!(words.contains(&status) && words.contains("survive death"), "{device:?} {w}x{h}: {words}");
            }
            if device == Device::Touch {
                let b = ui.nav.at(0).expect("the back button");
                assert!(b.h >= ui.finger.min((h / 8.).floor()));
                tap_village_button(&mut ui, &mut settings, &mut out, &scene, b.mid(), frame);
            } else {
                frame(&mut ui, &mut settings, &mut out, &scene, Press { back: true, ..Default::default() });
            }
            assert_eq!(ui.top(), Page::Pause, "{w}x{h} {device:?}");
        }
    }
}

fn tap_village_button(ui: &mut Ui, settings: &mut Settings, out: &mut UiFrame, scene: &stage::Scene, at: (f32, f32),
    frame: impl Fn(&mut Ui, &mut Settings, &mut UiFrame, &stage::Scene, Press)) {
    let at = Some(at);
    frame(ui, settings, out, scene, Press { pointer: at, down_now: true, held: true, ..Default::default() });
    frame(ui, settings, out, scene, Press { pointer: at, up_now: true, ..Default::default() });
}

#[test]
fn road_orders_fit_and_offer_ice_practice_after_the_break() {
    use crate::ui::Screen as Page;
    let (atlas, _) = stage::atlas();
    let mut scene = scene("pause");
    let mut world = World::above_as(7, Delver::ALL[0], 7, home::Home { road: true, ..Default::default() }, Default::default());
    world.lab_store(gem_matter::Stuff::Iron, tuning::hoist::IRON);
    scene.world = Some(world);
    scene.records = Records::from_text("rec1 returns=2 lake_practice=1");
    let mut settings = scene.settings.clone();

    for (w, h, commission) in SIZES.into_iter().chain([(360., 270.)]).flat_map(|(w, h)| [(w, h, false), (w, h, true)]) {
        if let Some(world) = &mut scene.world {
            world.home = home::Home::from_text(if commission { "above1 road=1 hoist=2:wood" } else { "above1 road=1" });
        }
        scene.device = Device::Touch;
        let mut ui = Ui::new(&atlas);
        ui.finger = finger(h);
        let mut out = UiFrame::default();
        for _ in 0..3 { ui.frame(&ctx(&scene, w, h), &mut settings, &mut out); }
        ui.open(Page::Village);
        ui.frame(&ctx(&scene, w, h), &mut settings, &mut out);
        let at = ui.nav.at(1).expect("Road orders").mid();
        let frame = |ui: &mut Ui, settings: &mut Settings, out: &mut UiFrame, scene: &stage::Scene, press| {
            ui.frame(&Ctx { press, ..ctx(scene, w, h) }, settings, out);
        };
        tap_village_button(&mut ui, &mut settings, &mut out, &scene, at, frame);
        assert_eq!(ui.top(), Page::RoadOrders);
        ui.log = Log::default();
        ui.frame(&ctx(&scene, w, h), &mut settings, &mut out);
        let bad = faults("road orders", w, h, &ui.log, &out);
        assert!(bad.is_empty(), "{w}x{h}: {bad:?}");
        let words = ui.log.lines.iter().map(|l| l.2.as_str()).collect::<Vec<_>>().join(" ");
        for s in ["Builder", "Explorer", "Heist", "Cave kept", "Practice ice"] {
            assert!(words.contains(s), "{w}x{h}: {words}");
        }
        if commission {
            assert!(words.contains("Crouch at the upper handle") && words.contains("2 iron"), "{w}x{h}: {words}");
            let quote = format!("Bring Bram {} wood for {} iron", tuning::village_jobs::SUPPLY_WOOD, tuning::village_jobs::SUPPLY_IRON);
            assert!(words.contains(&quote), "{w}x{h}: {words}");
        }
    }
}

#[test]
fn projects_fit_and_mark_one_site_in_the_current_yard() {
    use crate::{icons::Icon, ui::Screen as Page};
    use gem_core::road_orders::Project;

    let (atlas, _) = stage::atlas();
    let mut scene = scene("pause");
    let home = home::Home { road: true, ..Default::default() };
    scene.world = Some(World::above_as(7, Delver::ALL[0], 7, home.clone(), Default::default()));
    let other = World::above_as(8, Delver::ALL[0], 7, home, Default::default());
    let mut settings = scene.settings.clone();
    let signs = |ui: &Ui, world: &World| {
        let mut found = vec![];
        ui.map_signs(world, |s| if s.icon == Icon::Hammer { found.push((s.x, s.y)); });
        found
    };
    let world = scene.world.as_ref().unwrap();
    let known: Vec<_> = world.floor.rooms.iter().map(|r| (r.visited, r.charted)).collect();

    for (w, h) in SIZES.into_iter().chain([(360., 270.)]) {
        scene.device = Device::Touch;
        let mut ui = Ui::new(&atlas);
        ui.finger = finger(h);
        let mut out = UiFrame::default();
        let frame = |ui: &mut Ui, settings: &mut Settings, out: &mut UiFrame, scene: &stage::Scene, press| {
            ui.frame(&Ctx { press, ..ctx(scene, w, h) }, settings, out);
        };
        for _ in 0..3 { frame(&mut ui, &mut settings, &mut out, &scene, Press::default()); }
        ui.open(Page::RoadOrders);
        frame(&mut ui, &mut settings, &mut out, &scene, Press::default());
        let at = ui.nav.at(2).expect("Projects in Road orders").mid();
        tap_village_button(&mut ui, &mut settings, &mut out, &scene, at, frame);
        assert_eq!(ui.top(), Page::Projects);
        assert!(signs(&ui, scene.world.as_ref().unwrap()).is_empty());

        for (i, project) in Project::ALL.into_iter().enumerate() {
            frame(&mut ui, &mut settings, &mut out, &scene, Press::default());
            let at = ui.nav.at(i as u32 + 1).unwrap().mid();
            tap_village_button(&mut ui, &mut settings, &mut out, &scene, at, frame);
            ui.log = Log::default();
            frame(&mut ui, &mut settings, &mut out, &scene, Press::default());
            let bad = faults("projects", w, h, &ui.log, &out);
            assert!(bad.is_empty(), "{bad:?}");
            let mark = ui.nav.at(Project::ALL.len() as u32 + 1).expect("Project mark").mid();
            if project == Project::Lightstone {
                assert!(scene.world.as_ref().unwrap().project_brief(project).unwrap().at.is_none());
                assert!(ui.log.lines.iter().any(|b| b.2.contains("Ask Ilse")));
                tap_village_button(&mut ui, &mut settings, &mut out, &scene, mark, frame);
                assert_eq!(ui.project_mark.unwrap().project, Project::Brushwood);
                continue;
            }
            tap_village_button(&mut ui, &mut settings, &mut out, &scene, mark, frame);
            let world = scene.world.as_ref().unwrap();
            assert_eq!(ui.project_mark.unwrap().project, project);
            let point = world.project_brief(project).unwrap().at.unwrap();
            assert_eq!(signs(&ui, world), vec![point]);
            if project == Project::Iron {
                let mut spent = world.clone();
                let seam = spent.floor.things.iter_mut().find(|t| (t.x, t.y) == point && t.kind == gem_core::map::ThingKind::Ore).unwrap();
                seam.gone = true;
                assert!(signs(&ui, &spent).is_empty());
            }
            assert!(signs(&ui, &other).is_empty());
            assert!(world.floor.rooms.iter().map(|r| (r.visited, r.charted)).eq(known.iter().copied()));
        }
        let pinned = Project::ALL.iter().position(|&p| p == ui.project_mark.unwrap().project).unwrap();
        frame(&mut ui, &mut settings, &mut out, &scene, Press::default());
        let row = ui.nav.at(pinned as u32 + 1).expect("Marked project").mid();
        tap_village_button(&mut ui, &mut settings, &mut out, &scene, row, frame);
        frame(&mut ui, &mut settings, &mut out, &scene, Press::default());
        let at = ui.nav.at(Project::ALL.len() as u32 + 1).expect("Clear mark").mid();
        tap_village_button(&mut ui, &mut settings, &mut out, &scene, at, frame);
        assert!(signs(&ui, scene.world.as_ref().unwrap()).is_empty());
    }
}

#[test]
fn the_tally_board_confirms_the_terms_that_were_read() {
    use crate::{market::{Lot, MarketAction, Order, Terms}, ui::Screen};
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let sc = scene("pause");
    let mut settings = sc.settings.clone();
    let mut out = UiFrame::default();
    let c = ctx(&sc, 640., 360.);
    let terms = Terms {
        version: 1, kind: "wanted".into(),
        give: Lot { material: "wood".into(), grains: 15 },
        want: Lot { material: "iron".into(), grains: 12 },
    };
    ui.market.available = true;
    ui.market.orders.push(Order { id: "one".into(), mine: false, terms: terms.clone() });
    ui.frame(&c, &mut settings, &mut out);
    ui.open(Screen::Market);
    ui.frame(&c, &mut settings, &mut out);
    ui.nav.focus = 70;
    let accept = Press { accept: true, ..Default::default() };
    assert!(ui.frame(&Ctx { press: accept, ..c }, &mut settings, &mut out).iter().all(|a| !matches!(a, Action::Market(_))));
    ui.market.orders[0].terms.version = 2;
    ui.market.orders[0].terms.want.grains = 20;
    ui.frame(&c, &mut settings, &mut out);
    assert!(ui.log.lines.iter().any(|entry| entry.2 == "You give 12 iron and receive 15 wood"));
    ui.nav.focus = 87;
    assert!(ui.frame(&Ctx { press: accept, ..c }, &mut settings, &mut out).contains(&Action::Market(MarketAction::Claim { id: "one".into(), terms })));
}

#[test]
fn the_ether_plane_takes_pointer_only_for_panels_and_crossing() {
    use crate::channel::{PlaneHud, PlaneKind, PlaneMark, PlanePanel, PlanePicture};
    let (atlas, _) = stage::atlas();
    let mut ui = Ui::new(&atlas);
    let sc = scene("hud");
    let mut settings = sc.settings.clone();
    let mut out = UiFrame::default();
    let c = ctx(&sc, 640., 360.);
    let back = Press { back: true, pause: true, ..Default::default() };
    let picture = PlanePicture {
        departure: None,
        marks: vec![PlaneMark { x: 2., y: 1., kind: PlaneKind::Home, lit: true, selected: true, seed: 1 }],
    };
    ui.frame(&c, &mut settings, &mut out);
    let underneath = ui.base;
    let c = Ctx { world: None, ..c };
    ui.channel.plane = Some(PlaneHud { picture: picture.clone(), focus: "Return to your courtyard".into(), ready: true, panel: None });
    ui.show_channel();
    assert!(!ui.wants_pointer());
    ui.frame(&Ctx { device: Device::Touch, ..c }, &mut settings, &mut out);
    assert_eq!(ui.base, underneath);
    assert_eq!(out.plane.as_ref(), Some(&picture));
    assert_eq!(out.screen, Screen::Channel);
    assert!(out.pack.is_none() && out.casting.is_none());
    for input in [Touch::Stick, Touch::Look, Touch::Use, Touch::Pause, Touch::Map] {
        assert!(ui.touch_regions().iter().any(|r| r.what == input));
    }
    for panel in [PlanePanel::Directory, PlanePanel::Keeper, PlanePanel::Market] {
        ui.plane_panel(Some(panel));
        assert!(ui.wants_pointer());
        ui.frame(&c, &mut settings, &mut out);
        if panel == PlanePanel::Market {
            assert!(ui.log.lines.iter().any(|entry| entry.2 == "The tally board is unavailable."));
        }
        let actions = ui.frame(&Ctx { press: back, ..c }, &mut settings, &mut out);
        assert!(actions.iter().all(|a| !matches!(a, Action::Party(Party::ShutChannel))));
        assert_eq!(ui.channel.plane.as_ref().and_then(|p| p.panel), None);
        assert!(!ui.wants_pointer());
        assert_eq!(out.plane.as_ref(), Some(&picture));
    }
    ui.channel.plane.as_mut().unwrap().picture.departure = Some(0.5);
    assert!(ui.wants_pointer());
    ui.frame(&c, &mut settings, &mut out);
    assert_eq!(out.screen, Screen::Play);
    ui.channel.plane.as_mut().unwrap().picture.departure = None;
    for crossing in [false, true] {
        ui.channel.crossing = crossing;
        assert_eq!(ui.wants_pointer(), crossing);
        let acts = ui.frame(&Ctx { press: back, ..c }, &mut settings, &mut out);
        assert_eq!(acts.iter().filter(|a| **a == Action::Party(Party::ShutChannel)).count(), 1);
    }
}
