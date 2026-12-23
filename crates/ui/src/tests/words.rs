//! What the game says, held to its place: every notice and every lesson at every shape of window, and no thing under two names.

use super::*;
use crate::lessons::Lesson;

/// Every line that the simulation says, read from where it says it, with something long where a name goes.
fn notices() -> Vec<String> {
    fn files(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).unwrap() { let p = e.unwrap().path(); if p.is_dir() { files(&p, out); } else if p.extension().is_some_and(|x| x == "rs") { out.push(p); } }
    }
    let mut all = vec![];
    files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/src"), &mut all);
    all.sort();
    let mut said = vec![];
    for p in all { for line in std::fs::read_to_string(&p).unwrap().lines() {
        for part in line.split("self.say(").skip(1) {
            // Every other piece between quotes is a string; an escaped quote stays in it.
            let part = part.replace("\\\"", "\u{201d}").replace("\\u{201c}", "\u{201c}").replace("\\u{201d}", "\u{201d}");
            let end = part.find(");").unwrap_or(part.len());
            for s in part[..end].split('"').skip(1).step_by(2).filter(|s| s.contains(' ') && !s.ends_with("{}") && s.starts_with(|c: char| c.is_uppercase() || c == '{' || c == '\u{201c}')) {
                let mut line = String::new();
                for (i, bit) in s.split('{').enumerate() { line += if i == 0 { bit } else { "Rootwater Works" }; if i > 0 { line += bit.split_once('}').map_or("", |b| b.1); } }
                said.push(line);
            }
        }
    } }
    for m in gem_core::made::Made::ALL { said.push(m.line().into()); }
    for i in Item::ALL { said.push(format!("It was a {}. {}", i.info().name, i.info().blurb)); }
    for r in Relic::ALL { said.push(format!("{}. {}", r.info().name, r.info().blurb)); }
    for p in Pair::ALL { said.push(format!("{} makes a pair: {}. {}", Relic::Tally.info().name, p.name(), p.blurb())); }
    for l in WRITINGS { said.push(format!("Scratched in the wall: \u{201c}{l}\u{201d}")); }
    said
}

/// It fits, and it leaves the middle of the picture alone, where the crosshair is.
#[test]
fn every_notice_fits_and_keeps_clear_of_the_crosshair() {
    let (atlas, _) = stage::atlas();
    let said = notices();
    assert!(said.len() > 90, "only {} found", said.len());
    let (mut bad, mut sc) = (vec![], scene("hud"));
    for (w, h) in SIZES { for device in [Device::Keyboard, Device::Touch] { for line in &said {
        sc.device = device;
        let world = sc.world.as_mut().unwrap();
        (world.notice, world.notice_at) = (line.clone(), world.time - 1.);
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        bad.extend(faults(line, w, h, &ui.log, &out));
        if ui.hud.low > h / 2. - 12. { bad.push(format!("{w}x{h}: \"{line}\" comes down to {}", ui.hud.low)); }
    } } }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} faults:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn every_lesson_fits_with_its_button() {
    let (atlas, _) = stage::atlas();
    let (mut bad, mut sc) = (vec![], scene("hud"));
    sc.world.as_mut().unwrap().notice.clear();
    for (w, h) in SIZES { for device in [Device::Keyboard, Device::Pad, Device::Touch] { for l in Lesson::all() {
        sc.device = device;
        sc.records.learnt = Default::default();
        // The aim would go before anything else.
        if !matches!(l, Lesson::Aim(_)) { sc.records.learnt.told.push("aim".into()); }
        sc.records.runs = 0;
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        ui.hints.raise(l);
        // Up, and then stood there a moment.
        for _ in 0..2 { ui.log = Log::default(); ui.frame(&Ctx { dt: 0.5, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out); }
        let first = l.line().split(' ').next().unwrap().to_string();
        assert!(ui.log.lines.iter().any(|b| b.2.starts_with(&first)), "{l:?} never came up");
        bad.extend(faults(&l.id(), w, h, &ui.log, &out));
        if ui.hud.low > h / 2. - 12. { bad.push(format!("{w}x{h}: {l:?} comes down to {}", ui.hud.low)); }
    } } }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} faults:\n{}", bad.len(), bad.join("\n"));
}

/// One thing, one name; and no line said for two different things.
#[test]
fn nothing_goes_by_two_names() {
    let said = notices();
    for (i, a) in said.iter().enumerate() {
        assert!(!said[..i].contains(a), "said twice: {a}");
        if a.starts_with("Scratched") { continue; }
        assert!(a.ends_with(['.', '!', '\u{201d}']), "no end to it: {a}");
        let low = a.to_lowercase();
        for (no, yes) in [("the lamp ", "the lantern"), ("your lamp", "your lantern"), ("barricade", "planks"), (" bag", "satchel"), ("arena", "what is seen of it"), ("passage", "what the door asks"), ("coals", "a lit brazier")] { assert!(!low.contains(no), "\"{no}\" is {yes}: {a}"); }
    }
}

/// What stands at the top right is read over any room: 4.5 to 1 at the least, with the whitest wall there is behind it.
#[test]
fn the_mood_of_the_floor_reads_over_a_white_wall() {
    fn light(c: [f32; 3]) -> f32 { let l = c.map(|v| { let v = v / 255.; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }); 0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2] }
    let (atlas, _) = stage::atlas();
    for (w, h) in SIZES { for name in ["hud", "hud_chased"] { for contrast in [false, true] { for heat in [0., 2., 4., 6., 8.] {
        let mut sc = scene(name);
        sc.settings.high_contrast = contrast;
        sc.settings.captions = false;
        let world = sc.world.as_mut().unwrap();
        world.heat = heat;
        let says = [crate::satchel::heading(world.heat_name()), world.warden_says.to_string()];
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        for s in says {
            let at = ui.log.lines.iter().find(|l| l.2 == s).unwrap_or_else(|| panic!("no line \"{s}\" at {w}x{h}")).0;
            let (mut wall, mut worst) = ([255f32; 3], f32::MAX);
            for q in &out.quads {
                let to = r(q.x, q.y, q.w, q.h);
                let c = [q.color[0] as f32, q.color[1] as f32, q.color[2] as f32];
                if q.src == [1., 1., 1., 1.] && to.and(at) == at { let a = q.color[3] as f32 / 255.; for i in 0..3 { wall[i] = wall[i] * (1. - a) + c[i] * a; } }
                // A letter, and not its dark edge.
                else if at.has(to.mid()) && q.color[..3] != crate::draw::INK[..3] { let (a, b) = (light(c), light(wall)); worst = worst.min((a.max(b) + 0.05) / (a.min(b) + 0.05)); }
            }
            assert!((4.5..99.).contains(&worst), "\"{s}\" at {w}x{h}, high contrast {contrast}: {worst:.2} to 1");
        }
    } } } }
}

/// Whoever has no sound reads how often the Warden has knocked, on one line that counts along.
#[test]
fn the_wardens_count_can_be_read() {
    let (atlas, _) = stage::atlas();
    for (w, h) in SIZES {
        let mut sc = scene("hud");
        sc.settings.captions = true;
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        for n in 1..=12 {
            let world = sc.world.as_ref().unwrap();
            ui.events(world, &[Event { kind: Ev::Knock, x: world.player.x + 30., y: world.player.y, n: n as f32, cells: 12, mob: Some(map::MobKind::Warden), ..Default::default() }]);
            ui.log = Log::default();
            ui.frame(&Ctx { dt: 0.42, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out);
            let lines: Vec<&str> = ui.log.lines.iter().map(|l| l.2.as_str()).filter(|l| l.starts_with("a knock on iron")).collect();
            assert_eq!(lines, [format!("a knock on iron: {n}")], "{w}x{h}");
        }
        assert!(faults("knocks", w, h, &ui.log, &out).is_empty(), "{:?}", faults("knocks", w, h, &ui.log, &out));
    }
}
