//! What the game says, held to its place: every notice and every lesson at every shape of window, and no thing under two names.

use super::*;
use crate::lessons::Lesson;
use gem_core::map::MobKind;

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
    for p in Pair::ALL { for r in p.of() { said.push(format!("{} makes a pair: {}. {}", r.info().name, p.name(), p.blurb())); } }
    // A chest with as much to name as there can be.
    said.push("Inside: a blessed Scroll of Banishment, a cursed Potion of Swiftness, some powder, and gemstone enough for an edge.".into());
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
    for (w, h) in SIZES { for device in [Device::Keyboard, Device::Pad] { for line in &said {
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
    let mut yard = World::above(7, Delver::ALL[0]);
    yard.lab_store(gem_matter::Stuff::Wood, 1);
    for (w, h) in SIZES { for device in [Device::Keyboard, Device::Pad] { for l in Lesson::all() {
        sc.device = device;
        sc.records.learnt = Default::default();
        // The aim, and in the yard the way down, would go before anything else.
        if !matches!(l, Lesson::Aim(_)) { sc.records.learnt.told.push("aim".into()); }
        if l != Lesson::Down { sc.records.learnt.told.push("down".into()); }
        sc.records.runs = 0;
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        let before = if l == Lesson::RoadSigns { sc.world.replace(yard.clone()) } else { ui.hints.raise(l); None };
        // Up, and then stood there a moment.
        for _ in 0..2 { ui.log = Log::default(); ui.frame(&Ctx { dt: 0.5, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out); }
        let first = l.line().split(' ').next().unwrap().to_string();
        assert!(ui.log.lines.iter().any(|b| b.2.starts_with(&first)), "{l:?} never came up");
        bad.extend(faults(&l.id(), w, h, &ui.log, &out));
        if ui.hud.low > h / 2. - 12. { bad.push(format!("{w}x{h}: {l:?} comes down to {}", ui.hud.low)); }
        if before.is_some() {
            sc.world.as_mut().unwrap().set_road(true);
            ui.log = Log::default();
            ui.frame(&Ctx { dt: 0.5, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out);
            assert!(!ui.log.lines.iter().any(|b| b.2.starts_with(&first)), "a paid road still shows its invitation");
            sc.world = before;
        }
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

const WHITE_WALL: [f32; 3] = [255.; 3];
/// How well a line reads over this, as so much to 1. What stands behind it is a plain strip or the middle of a tag.
fn contrast(at: crate::draw::R, out: &UiFrame, behind: [f32; 3]) -> f32 {
    fn light(c: [f32; 3]) -> f32 { let l = c.map(|v| { let v = v / 255.; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }); 0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2] }
    let sheet = crate::sheet::Sheet::get();
    let [tx, ty, tw, th] = sheet.nine(crate::sheet::Nine::Tag).0.src();
    let tag = r(tx, ty, tw, th);
    let (mut wall, mut worst) = (behind, f32::MAX);
    for q in &out.quads {
        let to = r(q.x, q.y, q.w, q.h);
        let c = [q.color[0] as f32, q.color[1] as f32, q.color[2] as f32];
        let from = (q.src[0] + q.src[2] / 2., q.src[1] + q.src[3] / 2.);
        let (plain, tagged) = (q.src == [1., 1., 1., 1.], q.tex == crate::Tex::Sheet && tag.has(from));
        if (plain || tagged) && to.and(at) == at {
            let k = (from.1 as usize * sheet.w as usize + from.0 as usize) * 4;
            let px = if plain { [255; 4] } else { [0, 1, 2, 3].map(|i| sheet.px[k + i]) };
            let a = q.color[3] as f32 / 255. * px[3] as f32 / 255.;
            for i in 0..3 { wall[i] = wall[i] * (1. - a) + c[i] * px[i] as f32 / 255. * a; }
            // What was under it is no letter of this line.
            worst = f32::MAX;
        }
        // A letter, and not its dark edge.
        else if !plain && !tagged && at.has(to.mid()) && q.color[..3] != crate::draw::INK[..3] { let (a, b) = (light(c), light(wall)); worst = worst.min((a.max(b) + 0.05) / (a.min(b) + 0.05)); }
    }
    worst
}

/// Out of doors there is a sky behind it all: compass, clocks of what was drunk, captions, prompts. All but what stands on
/// the strip along the foot and on the map, and the names of keys, which are on the keys.
#[test]
fn every_line_over_the_room_reads_over_the_sky() {
    let (atlas, _) = stage::atlas();
    let mut bad = vec![];
    for (w, h) in SIZES { for name in ["hud", "hud_chased", "hud_gloom_pad", "hud_arena"] { for high in [false, true] { for sky in [WHITE_WALL, [63., 141., 240.]] { for loud in [crate::Loud::Whispered, crate::Loud::Said, crate::Loud::Shouted] {
        if loud != crate::Loud::Said && sky != WHITE_WALL { continue; }
        let mut sc = scene(name);
        sc.settings.high_contrast = high;
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w, h, &mut out, |_, _| {});
        ui.log = Log::default();
        let said = "Water, Four! Lie down in the water, Four!";
        let mob = crate::says::tests::beside(sc.world.as_mut().unwrap());
        ui.frame(&Ctx { speech: Some(crate::Speech { who: "Nine", mob, text: said, spoken: said.len(), left: 1., loud, afraid: high, ..Default::default() }), ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out);
        assert!(ui.log.lines.iter().any(|l| l.2.contains("Nine")), "what is said is not written in {name} at {w}x{h}");
        // The name and every row of the words, and all of the plate they stand on.
        let at = ui.says.plates[0].1;
        let own = |l: &(crate::draw::R, u32, String)| l.0.and(at) == l.0;
        let words: Vec<&str> = ui.log.lines.iter().filter(|l| own(l)).map(|l| l.2.as_str()).collect();
        assert_eq!(words.join(" ").replace("  ", " "), format!("Nine {said}"), "{name} at {w}x{h}");
        for l in ui.log.lines.iter().filter(|l| !own(l)) { assert!(l.0.x >= at.x + at.w || at.x >= l.0.x + l.0.w || l.0.y >= at.bottom() || at.y >= l.0.bottom(), "what is said is on top of \"{}\" in {name} at {w}x{h}", l.2); }
        let keys: Vec<String> = sc.settings.keys.iter().map(|k| stage::key_name(*k)).collect();
        let map = crate::hud::corner(&ctx(&sc, w, h));
        for (at, _, s) in ui.log.lines.iter().filter(|l| l.0.bottom() < h - crate::STRIP - 12. && !map.has(l.0.mid()) && !keys.contains(&l.2)) {
            let k = contrast(*at, &out, sky);
            if !(4.5..99.).contains(&k) { bad.push(format!("{name} {w}x{h}, high contrast {high}, over {sky:?}: \"{s}\" {k:.2} to 1")); }
        }
    } } } } }
    assert!(bad.is_empty(), "{} faults:\n{}", bad.len(), bad.join("\n"));
}

/// What stands at the top right, 4.5 to 1 at the least.
#[test]
fn the_mood_of_the_floor_reads_over_a_white_wall() {
    let (atlas, _) = stage::atlas();
    for (w, h) in SIZES { for name in ["hud", "hud_chased"] { for high in [false, true] { for heat in [0., 2., 4., 6., 8.] {
        let mut sc = scene(name);
        sc.settings.high_contrast = high;
        sc.settings.captions = false;
        let world = sc.world.as_mut().unwrap();
        world.heat = heat;
        let mood = crate::satchel::heading(world.heat_name());
        // Chased, one is not told that it is quiet, nor that the floor is only looking.
        let given_way = name == "hud_chased" && heat < 6.;
        let says = [(!given_way).then(|| mood.clone()), Some(world.warden_says.to_string())];
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        ui.frame(&ctx(&sc, w, h), &mut sc.settings.clone(), &mut out);
        assert_eq!(ui.log.lines.iter().any(|l| l.2 == mood), !given_way, "\"{mood}\" in {name} at {w}x{h}");
        for s in says.into_iter().flatten() {
            let at = ui.log.lines.iter().find(|l| l.2 == s).unwrap_or_else(|| panic!("no line \"{s}\" at {w}x{h}")).0;
            let k = contrast(at, &out, WHITE_WALL);
            assert!((4.5..99.).contains(&k), "\"{s}\" at {w}x{h}, high contrast {high}: {k:.2} to 1");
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

/// The same for whatever is said in the middle: narration, a lesson, a boss's warning, a clock. And a clock is alone there.
#[test]
fn what_is_said_in_the_middle_reads_over_a_white_wall_and_one_at_a_time() {
    let (atlas, _) = stage::atlas();
    let run = Lesson::Press(crate::Bind::Sprint);
    // Staged once: they take longer than all that is asked of them.
    let others: Vec<_> = stage::scenes().into_iter().filter_map(|s| s.world).collect();
    for (w, h) in SIZES { for high in [false, true] { for (what, lesson) in [("notice", None), ("lesson", Some(Lesson::Armour)), ("urgent", Some(run)), ("arena", Some(run)), ("boss", Some(run))] {
        let mut sc = scene("hud");
        sc.settings.high_contrast = high;
        sc.settings.captions = false;
        sc.records.learnt = gem_core::learn::Learnt { told: vec!["aim".into()], ..Default::default() };
        sc.records.runs = 0;
        let world = sc.world.as_mut().unwrap();
        world.prompt = None;
        (world.notice, world.notice_at) = (if matches!(what, "notice" | "urgent") { "Narration goes here." } else { "" }.into(), world.time - 1.);
        for other in &others {
            if what == "arena" && let Some(a) = &other.arena { world.arena = Some(a.clone()); }
            if what == "boss" && let Some(b) = &other.boss { world.boss = Some(b.clone()); }
        }
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        if let Some(l) = lesson { ui.hints.raise(l); }
        for _ in 0..2 { ui.log = Log::default(); ui.frame(&Ctx { dt: 0.5, ..ctx(&sc, w, h) }, &mut sc.settings.clone(), &mut out); }
        // The compass is above all this, and the strip along the foot below. The key's name is on the key.
        let mid: Vec<_> = ui.log.lines.iter().filter(|l| l.2 != "Left Shift" && l.0.y > 21. && l.0.y < h / 2. && (l.0.mid().0 - w / 2.).abs() < 3.).collect();
        let text = mid.iter().map(|l| l.2.as_str()).collect::<Vec<_>>().join(" ");
        assert_eq!([text.contains("Narration"), text.contains("Run: the"), text.contains("Armour can")], [what == "notice", what == "urgent", what == "lesson"], "{what} {w}x{h}: {text}");
        assert!(!text.is_empty(), "{what} {w}x{h}");
        for (at, _, s) in mid {
            let k = contrast(*at, &out, WHITE_WALL);
            assert!((4.5..99.).contains(&k), "\"{s}\" at {w}x{h}, high contrast {high}: {k:.2} to 1");
        }
    } } }
}

/// "The floor is quiet" stood beside three lit flames, over "The Warden has you".
#[test]
fn the_box_below_the_map_does_not_contradict_itself() {
    let (atlas, _) = stage::atlas();
    // How loud it was, how long one has been here, and who is after the player.
    let says = |alarm: f32, heat: f32, after: Option<MobKind>| {
        let mut sc = scene("hud");
        let world = sc.world.as_mut().unwrap();
        (world.alarm, world.heat) = (alarm, heat);
        for m in &mut world.mobs { if m.fightable() || m.kind == MobKind::Warden { m.mode = if Some(m.kind) == after { Mode::Chase } else { Mode::Wander }; } }
        assert!(after.is_none_or(|k| world.mobs.iter().any(|m| m.kind == k && m.mode == Mode::Chase)), "no {after:?} here");
        let mut ui = Ui::new(&atlas);
        ui.frame(&ctx(&sc, 640., 360.), &mut sc.settings.clone(), &mut UiFrame::default());
        ui.log.lines.iter().map(|l| l.2.clone()).find(|s| s.to_lowercase().starts_with("the floor is") || s.to_lowercase().starts_with("the floor has"))
    };
    assert_eq!(says(0., 0., None).as_deref(), Some("The floor is quiet"));
    assert_eq!(says(1., 0.5, None).as_deref(), Some("The floor is stirring"));
    assert_eq!(says(3., 1.5, None).as_deref(), Some("The floor is stirring"));
    for after in [MobKind::Warden, MobKind::Bonehand] {
        for heat in [0., 2., 4.] { assert_eq!(says(3., heat, Some(after)), None, "{after:?}"); }
        assert_eq!(says(3., 6., Some(after)).as_deref(), Some("The floor is awake"));
    }
}

/// Under the sky the box below the map said "The floor is quiet", with six lamps for an alarm that is not there; the card on
/// the way up "Floor 0 of 3"; and the end of a run up there that one stays down there.
#[test]
fn nothing_is_said_of_the_floor_above_ground() {
    let (atlas, _) = stage::atlas();
    for land in [true, false] { for phase in [gem_core::Phase::Play, gem_core::Phase::Descend, gem_core::Phase::Lost] {
        let mut sc = scene("hud");
        if land { sc.world = Some(World::above(7, Delver::ALL[0])); }
        let world = sc.world.as_mut().unwrap();
        (world.phase, world.phase_t, world.alarm) = (phase, 1., 0.);
        let mut ui = Ui::new(&atlas);
        for _ in 0..2 { ui.log = Log::default(); ui.frame(&Ctx { dt: 1., ..ctx(&sc, 640., 360.) }, &mut sc.settings.clone(), &mut UiFrame::default()); }
        let below = |s: &str| ["The floor", "Floor ", "You stay down", "In plain sight", "Half seen", "Hidden"].iter().any(|b| s.contains(b)) || s.ends_with(" of 3");
        let said: Vec<&str> = ui.log.lines.iter().map(|l| l.2.as_str()).filter(|s| below(s)).collect();
        assert!(!ui.log.lines.is_empty() && said.is_empty() == land, "above ground: {land}, {phase:?}: {said:?}");
    } }
}

/// Nobody sees the plate they stand on. The line for its sound says where it is for as long as they do, and there is a mark
/// at the foot of the picture, whether captions are on or not.
#[test]
fn a_trap_under_your_feet_says_so() {
    let (atlas, _) = stage::atlas();
    let mut sc = scene("hud");
    let w = sc.world.as_mut().unwrap();
    w.mobs.clear();
    let (x, y) = (w.player.x, w.player.y);
    let i = w.floor.add_thing(gem_core::map::ThingKind::Spikes, x, y, 0).id;
    let shown = |sc: &mut stage::Scene, on: bool| {
        let mut ui = Ui::new(&atlas);
        ui.hud.events(sc.world.as_ref().unwrap(), &[Event { kind: Ev::SpikesArm, x, y, ..Default::default() }]);
        let mut out = UiFrame::default();
        ui.frame(&ctx(sc, 640., 360.), &mut Settings { captions: on, ..sc.settings.clone() }, &mut out);
        (ui.log.lines.iter().any(|l| l.2 == "spikes grinding, under your feet"), out.quads.len())
    };
    let rests = shown(&mut sc, false);
    sc.world.as_mut().unwrap().floor.things[i].state = 1;
    let warns = shown(&mut sc, false);
    assert!(!rests.0 && !warns.0 && warns.1 > rests.1 + 20, "{rests:?} {warns:?}");
    assert!(shown(&mut sc, true).0);
    sc.world.as_mut().unwrap().player.x += 1.;
    assert_eq!((shown(&mut sc, true).0, shown(&mut sc, false).1 < warns.1), (false, true), "and not of one you have left");
}

/// A thing that breaks is told by its stuff, the last one last; crumbs that patter are not worth a line.
#[test]
fn what_breaks_and_falls_out_of_sight_has_a_caption() {
    use gem_matter::Stuff;
    let w = World::lab(5);
    let mut hud = crate::hud::Hud::default();
    let mut heard = |kind: Ev, of: Stuff, weighs: u64| {
        hud.events(&w, &[Event { kind, x: w.player.x + 5., y: w.player.y, n: of as usize as f32, cells: weighs, ..Default::default() }]);
        hud.captioned().join(", ")
    };
    assert_eq!(heard(Ev::PieceDown, Stuff::Stone, 20), "");
    assert_eq!(heard(Ev::ComesApart, Stuff::Stone, 900), "stone breaking");
    assert_eq!(heard(Ev::ComesApart, Stuff::Bone, 900), "bone breaking");
    assert_eq!(heard(Ev::ComesApart, Stuff::Wood, 900), "wood breaking");
    assert_eq!(heard(Ev::PieceDown, Stuff::Stone, 900), "wood breaking, something heavy coming down");
}
