//! Every screen the interface has, set up by hand: the example draws them, the layout test measures them.
//! The parent names the interface crate `ui_api`, since the test lives inside it and the example outside.

use super::ui_api::{Action, Bench, Ctx, Device, Friends, Is, Mate, Panel, Press, Settings, Ui, UiFrame};
use gem_art::Atlas;
use gem_core::map::{DoorKind, MobKind, RoomKind, ThingKind};
use gem_core::inspect::{Lens, What};
use gem_core::*;
use gem_matter::{Stuff, Zone};

#[derive(Clone)]
pub struct Scene { pub name: &'static str, pub world: Option<World>, pub paused: bool, pub device: Device, pub records: Records, pub settings: Settings, pub resume: bool,
    /// Pressed one a frame, with a pause between, before the picture is taken.
    pub script: Vec<Press>, pub events: Vec<Event>, pub toast: Option<&'static str>,
    /// The events, and what they did, come only once all is settled, and the picture this many frames after.
    pub late: Option<u32>, pub then: fn(&mut World), pub panel: Option<Panel> }

pub fn png(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(px).unwrap();
    out
}
/// The baked atlas if there is one, else a stand-in with blocks of about the right size.
pub fn atlas() -> (Atlas, bool) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/");
    let read = |n: &str| std::fs::read(format!("{dir}{n}")).unwrap_or_default();
    let (c, a, t) = (read("color.png"), read("shape.png"), read("atlas.bin"));
    let frames: u32 = gem_art::SPECS.iter().map(gem_art::frame_count).sum();
    if !c.is_empty() && !a.is_empty() && t.len() == frames as usize * 12 { return (Atlas::decode(&c, &a, &t), true); }
    let mut px = vec![0u8; 256 * 256 * 4];
    for y in 0..256usize { for x in 0..256usize {
        let i = (y * 256 + x) * 4;
        let c = if y < 120 && x < 160 { let e = (y / 12) % 2 * 10; if y % 12 == 0 || (x + e) % 20 == 0 { [70, 64, 74, 255] } else { [112, 104, 116, 255] } }
            else if (170..194).contains(&x) && y < 36 { let (dx, dy) = (x as i32 - 182, y as i32); if (dy < 12 && dx * dx + (dy - 6) * (dy - 6) < 30) || (dy >= 11 && dx.abs() < 4 + dy / 5) { [150, 110, 84, 255] } else { [0; 4] } }
            else if (200..214).contains(&x) && y < 16 { let (dx, dy) = (x as i32 - 207, y as i32 - 8); if dx * dx + dy * dy < 40 { [96, 150, 170, 255] } else { [0; 4] } } else { [0; 4] };
        px[i..i + 4].copy_from_slice(&c);
    } }
    let mut table = vec![];
    for s in gem_art::SPECS { for _ in 0..gem_art::frame_count(s) {
        let v: [i16; 6] = if s.name.starts_with("floor_") || s.name.starts_with("top_") { [0, 0, 160, 120, 0, 0] } else if s.name.starts_with("wall_") { [0, 0, 160, 36, 0, 0] }
            else if s.name == "stairs" { [0, 0, 60, 34, 30, 34] } else if s.dirs == 8 || s.name == "crown" || s.name == "keeper" { [170, 0, 24, 36, 12, 35] } else { [200, 0, 14, 16, 7, 15] };
        for n in v { table.extend_from_slice(&n.to_le_bytes()); }
    } }
    let page = png(256, 256, &px);
    (Atlas::decode(&page, &page, &table), false)
}

fn at(k: impl Fn(&mut Press)) -> Press { let mut p = Press::default(); k(&mut p); p }
pub fn down() -> Press { at(|p| p.down = true) }
pub fn up() -> Press { at(|p| p.up = true) }
pub fn right() -> Press { at(|p| p.right = true) }
pub fn ok() -> Press { at(|p| p.accept = true) }

fn some_records() -> Records {
    Records { runs: 23, escapes: 4, best_haul: 17, deepest: 4, fastest: 1284., gems_ever: 188, escaped_as: vec![Delver::Vagrant, Delver::Courier, Delver::Pilgrim], deeds: vec![Deed::Escape, Deed::Haul, Deed::NotToday, Deed::ThroughWall], last_delver: Some(Delver::Robber), counted: 0,
        // A little of everything there is to find out, as an old hand's own save has it.
        learnt: Records::from_text("rec1 stuffs=bone,iron,cloth,flesh,ember,ether,ash,water,lamp_oil,tallow,slag,bile met=water+ember,lamp_oil+ember,slag+water told=pieces,wound_bleed,wound_chill,wound_burn,wound_arm,wound_leg,page_iron,page_bone,page_cloth,page_flesh \
            did=lamp_oil+slick,lamp_oil+fire,iron+blade,iron+fire,bone+blade,water+carries,slag+sears,flesh+fire found=lamp_oil+made_oilstore,lamp_oil+in_timber,water+bent_wet,water+in_cistern,iron+made_smithy,iron+in_ember,bone+in_bone \
            beasts=bonehand+seen,bonehand+clad,bonehand+struck,bonehand+cut,rat+seen,rat+struck,rat+killed,warden+seen,harrier+seen,louse+seen lost=bonehand+walk,bonehand+grip ate=rat+flesh,rat+tallow").learnt, open: 0, ..Default::default() }
}
/// Someone halfway down floor two with a bit of everything.
pub fn run(seed: u32, who: Delver) -> World {
    let mut w = World::new(seed, who);
    for _ in 0..240 { w.step(&Input::default()); }
    w.phase = Phase::Play;
    let near = w.floor.rooms[0].links.clone();
    w.floor.rooms[0].visited = true;
    for r in near { w.floor.rooms[r].visited = true; for n in w.floor.rooms[r].links.clone() { w.floor.rooms[n].visited = n % 2 == 0; } }
    w.player.gems = 2;
    w.player.lives = 2;
    w.player.items = vec![Item::Healing, Item::Bomb, Item::Gloom, Item::Snare, Item::Mapping, Item::Mire, Item::Rattle];
    w.player.known = vec![Item::Bomb, Item::Healing, Item::Gloom];
    w.lore.charge[Item::Healing as usize] = Charge::Blessed;
    w.lore.charge[Item::Gloom as usize] = Charge::Cursed;
    w.player.relics = vec![Relic::Chit, Relic::Glove, Relic::Hook];
    w.player.weapons = vec![Weapon::Sword, Weapon::Spear, Weapon::Axe, Weapon::Pistol, Weapon::Blunderbuss];
    w.player.charges = 11;
    w.player.keys = 1;
    w.player.lamp_up = true;
    w.player.raise = 1.;
    w.player.oil = 63.;
    w.player.exposure = 0.5;
    w.alarm = 2.;
    w.heat = 3.;
    w.warden_says = "The Warden heard something";
    w.stats.seconds = 417.;
    w.notice.clear();
    w.prompt = None;
    w
}
fn all_known(w: &mut World) {
    for r in &mut w.floor.rooms { r.visited |= r.kind != RoomKind::Secret && r.id % 4 != 3; r.charted = r.kind != RoomKind::Secret; }
    let crack = w.floor.doors.iter().find(|d| d.kind == DoorKind::Crack).map(|d| d.room);
    if let Some(r) = crack { w.floor.rooms[r].felt = true; }
    let mut n = 0;
    let time = w.time;
    for d in w.floor.doors.iter_mut().filter(|d| d.kind == DoorKind::Door) { n += 1; if n == 2 { d.barred = true; }
        if n == 5 { d.grate_until = time + 9.; } }
    w.floor.rooms[1].marked = true;
}

pub fn scenes() -> Vec<Scene> {
    let s = |name, world: Option<World>, paused, script: Vec<Press>| Scene { name, world, paused, device: Device::Keyboard, records: some_records(), settings: keyed(), resume: true, script, events: vec![], toast: None, late: None, then: |_| {}, panel: None };
    // Played once: every scene has the same four seconds behind it, and some forty of them begin there.
    let played = run(404, Delver::Robber);
    let base = || played.clone();
    let mut v = vec![
        s("title", None, false, vec![down()]),
        s("friends", None, false, vec![]),
        s("house", None, false, vec![down(), down(), ok()]),
        s("house_address", None, false, vec![down(), down(), ok(), right(), ok(), at(|p| p.digit = Some(1)), at(|p| p.digit = Some(9)), at(|p| p.digit = Some(11)), at(|p| p.digit = Some(12))]),
        s("friends_down", Some(base()), true, vec![]),
        s("choose", None, false, vec![down(), ok()]),
        Scene { device: Device::Pad, ..s("choose_pilgrim", None, false, vec![down(), ok(), right(), right(), right()]) },
        s("seed", None, false, vec![down(), ok(), up(), ok(), at(|p| p.digit = Some(4)), at(|p| p.digit = Some(0)), at(|p| p.digit = Some(4)), down()]),
        s("deeds", None, false, vec![down(), down(), ok(), down()]),
        s("handbook", None, false, vec![down(), down(), down(), ok(), down()]),
        Scene { device: Device::Touch, ..s("handbook_touch", Some(base()), true, vec![down(), down(), down(), ok()]) },
        s("handbook_new", Some(base()), true, vec![down(), down(), down(), ok()]),
        s("records", None, false, vec![up(), up(), up(), ok()]),
        s("options", None, false, vec![up(), up(), ok(), down()]),
        s("options_wounds", None, false, { let mut k = vec![up(), up(), ok()]; k.extend(vec![down(); 24]); k }),
        Scene { device: Device::Pad, ..s("handbook_wounds", None, false, vec![down(), down(), down(), ok(), up(), right(), right(), down()]) },
        s("options_keys", None, false, { let mut k = vec![up(), up(), ok()]; k.extend(vec![down(); 25]); k.push(ok()); k }),
    ];
    let downs = |n: usize, mut to: Vec<Press>| { to.extend(vec![down(); n]); to };
    for (name, n) in [("handbook_full", 19), ("handbook_oil", 8)] { v.push(s(name, Some(base()), true, downs(n, vec![down(), down(), down(), ok()]))); }
    for (name, n) in [("handbook_beast", 1), ("handbook_beast_warden", 2), ("handbook_beast_full", 1), ("handbook_beast_rat", 4), ("handbook_beast_crown", 12)] { v.push(s(name, None, false, downs(n, vec![down(), down(), down(), ok(), up(), right()]))); }
    v.iter_mut().filter(|s| s.name.ends_with("_full") || s.name.ends_with("_crown")).for_each(|s| s.records.learnt = gem_core::learn::Learnt::everything());
    // What somebody knows, at the crosshair: what eats at a guard in armour, what would carry a shot to him and to them, what he
    // walks on, and what is in a cask.
    for (name, spill, ether, near, pitch) in [("know_eats", Stuff::Bile, 0., false, -0.1f32), ("know_runs", Stuff::Water, 90., false, -0.1), ("know_you", Stuff::Water, 90., true, -0.1), ("know_legs", Stuff::Tallow, 0., false, -0.24)] {
        let mut w = World::lab(5);
        w.mobs.truncate(1);
        w.mobs[0].set(Mode::Stagger);
        (w.mobs[0].x, w.mobs[0].y, w.mobs[0].timer) = (9.5, 6.5, 99.);
        (w.player.x, w.player.y) = (9.5, 9.5);
        if name != "know_legs" { for x in [9.0, 10.0] { w.lab_pour(spill, x, 6.5); } }
        if near { for y in [7.3, 8.1, 8.9, 9.5] { w.lab_pour(spill, 9.5, y); } }
        if ether > 0. { w.equip(Weapon::Pistol); (w.player.charges, w.player.ether) = (0, ether); }
        for _ in 0..2 { w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch, ..Default::default() }); }
        // The line has to find a leg and not go by between them.
        if name == "know_legs" { for k in 0..80 {
            w.player.x = 9.4 + (k % 4) as f32 * 0.06;
            w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -0.2 - (k / 4) as f32 * 0.02, ..Default::default() });
            if w.codex_here().iter().any(|h| matches!(h, gem_core::codex::Would::Does(_, gem_matter::Can::Walk))) { break; }
        } }
        w.notice.clear();
        v.push(Scene { records: Records { runs: 9, learnt: gem_core::learn::Learnt::everything(), ..some_records() }, ..s(name, Some(w), false, vec![]) });
    }
    v.iter_mut().filter(|s| s.name == "handbook_new").for_each(|s| s.records.learnt = Default::default());
    let mut w = base();
    w.notice = "Inside: a cursed cloudy potion, and a coil of black wire.".into();
    w.notice_at = w.time - 1.;
    v.push(s("hud", Some(w), false, vec![]));

    // The longest thing the man with the counter says.
    let mut w = base();
    let (x, y) = (w.player.x, w.player.y);
    w.prompt = Some(Prompt { text: "Have him mend your blade and the lantern (1 gem)\nLook down: give him 150 gemstone for 2 gems".into(), x, y, ok: true });
    v.push(s("hud_counter", Some(w), false, vec![]));
    let mut w = base();
    let (x, y) = (w.player.x, w.player.y);
    w.prompt = Some(Prompt { text: "A bomb for the Keeper: the 1 you have, and you owe 1. The floor will hear of it\nHe wants 150 gemstone too, for 2 gems. You have 120".into(), x, y, ok: true });
    v.push(s("hud_counter_owes", Some(w), false, vec![]));

    let mut w = base();
    let t = w.time;
    w.player.gems = 6; w.player.lives = 1; w.player.oil = 9.; w.player.lamp_up = false; w.player.raise = 0.; w.player.exposure = 0.05;
    (w.player.swift_until, w.player.mire_until) = (t + 9., t + 5.);
    (w.player.ready_at, w.player.kick_at) = (t + 0.3, t + 0.8);
    w.alarm = 6.; w.heat = 9.; w.warden_says = "The Warden has you";
    if let Some(m) = w.mobs.iter_mut().find(|m| m.kind == MobKind::Warden) { (m.mode, m.x, m.y) = (Mode::Chase, w.player.x - 4., w.player.y + 3.); }
    let (px, py) = (w.player.x, w.player.y);
    w.prompt = Some(Prompt { text: "3 gems (leaves you short for the door): Drowned Man's Boot. Your kick is cold: it douses fire, freezes water, turns iron brittle.".into(), x: px + 1., y: py, ok: true });
    w.notice = "The Assayer's Chit makes a pair: The Full Count. Every chest also holds an edge of what you have least of.".into();
    w.notice_at = t;
    let mut c = s("hud_chased", Some(w), false, vec![]);
    c.settings.captions = true;
    c.events = [(Ev::Hurt, -2., 2.), (Ev::WardenStep, 4., 0.), (Ev::BarHit, -3., 1.), (Ev::ReaperComes, 0., 6.), (Ev::WardenReturns, 0., -5.)].map(|(kind, x, y)| Event { kind, x: px + x, y: py + y, n: 0., ..Default::default() }).to_vec();
    c.toast = Some("Deed: Behind the Wall");
    v.push(c);

    let mut w = base();
    w.prompt = Some(Prompt { text: "The door asks 5 gems. You are 3 short".into(), x: w.player.x, y: w.player.y - 1., ok: false });
    w.player.gloom_until = w.time + 20.;
    (w.player.weapon, w.player.charges) = (Weapon::Pistol, 0);
    v.push(Scene { device: Device::Pad, ..s("hud_gloom_pad", Some(w), false, vec![]) });

    let mut w = base();
    w.boss = Some(Boss { hp: 15, max: 24, x: 0., y: 0., beat: 1, warning: true, progress: 0.6, outer: true, radius: 3.6, crown: Default::default() });
    w.toll = 0; w.warden_says = "";
    w.prompt = Some(Prompt { text: "Take the gem".into(), x: w.player.x, y: w.player.y, ok: true });
    let mut c = s("hud_boss_contrast", Some(w), false, vec![]);
    c.settings.high_contrast = true;
    v.push(c);

    let mut w = base();
    w.prompt = Some(Prompt { text: "Open the chest".into(), x: w.player.x + 1., y: w.player.y, ok: true });
    w.arena = Some(Arena { x: 0., y: 0., from: 0., until: w.time + 8., angle: 0., arms: 3, inner: 1., outer: 5., room: 0 });
    w.player.weapon = Weapon::Blunderbuss;
    w.notice = "Grates drop over the doors. They lift when it stops turning.".into(); w.notice_at = w.time;
    v.push(Scene { device: Device::Touch, ..s("hud_touch", Some(w), false, vec![]) });

    // As much as there can ever be to say about what the player carries: most hearts, a whole suit, a blunt edge, a cracked lantern.
    let mut w = base();
    w.lab_gear(1., true, true);
    (w.player.max_lives, w.player.lives, w.player.gems, w.player.oil) = (9, 6, 12, 70.);
    v.push(s("hud_gear", Some(w), false, vec![]));
    // And at the most there is to say about its edge: bound, wet, everything there is kept for the next, and Draw to hand.
    let crafted = || {
        let mut w = base();
        w.lab_edge(gem_matter::Stuff::Gem);
        w.lab_edge(gem_matter::Stuff::Bile);
        for (i, k) in gem_matter::Stuff::ALL.into_iter().filter(|k| k.hone().is_some()).enumerate() { w.lab_store(k, 600 - i as u16 * 110); }
        (w.player.craft.power, w.player.ether) = (gem_core::powers::Power::Draw, 40.);
        w
    };
    v.push(s("hud_edge", Some(crafted()), false, vec![]));
    // The table at an anvil with everything on it, over an edge that is half gone; at coals with little; and with nothing yet.
    let at_work = |kind: ThingKind, kept: &[(gem_matter::Stuff, u16)]| {
        let mut w = base();
        (w.player.weapon, w.player.ether) = (Weapon::Sword, 31.);
        // Nothing but what is laid out here: whoever it is may have brought an edge, and stuff for another.
        (w.player.craft.store, w.player.gear.bound) = Default::default();
        let (x, y) = (w.player.x + w.player.face.cos(), w.player.y + w.player.face.sin());
        for t in &mut w.floor.things { if (t.x - x).hypot(t.y - y) < 2. { t.gone = true; } }
        w.floor.add_thing(kind, x, y, 0).on = true;
        for (s, n) in kept { w.lab_store(*s, *n); }
        w
    };
    {
        use gem_matter::Stuff::*;
        let mut w = at_work(ThingKind::Anvil, &[(Iron, 90), (Bone, 412), (Wood, 200), (Stone, 230), (Gem, 480)]);
        w.lab_edge(Bone);
        if let Some(e) = &mut w.player.gear.bound.edges[0] { e.left = 96; }
        v.push(s("forge", Some(w.clone()), true, vec![down(); 4]));
        v.push(Scene { device: Device::Touch, ..s("forge_touch", Some(w), true, vec![down(); 3]) });
        let mut w = at_work(ThingKind::Brazier, &[(Bone, 412), (Stone, 60)]);
        w.lab_gear(0.8, true, true);
        w.player.ether = 90.;
        w.lab_edge(Bone);
        v.push(Scene { device: Device::Pad, ..s("forge_coals", Some(w), true, vec![]) });
        let w = at_work(ThingKind::Anvil, &[(Wood, 20)]);
        v.push(s("forge_bare", Some(w), true, vec![down()]));
        // At a forge, with as much iron as an arm takes and an iron hand gone cold and half eaten: the longest the list gets.
        let mut w = at_work(ThingKind::Forge, &[(Iron, 400), (Bone, 412), (Wood, 200)]);
        w.player.ether = 60.;
        w.lab_limb(gem_core::limbs::Place::Legs, Iron, 0.4);
        v.push(s("forge_arm", Some(w), true, vec![up(), up()]));
    }
    v.push(s("satchel_edge", Some(crafted()), true, { let mut k = vec![down(), ok(), up(), up(), up()]; k.extend(vec![right(); 4]); k }));

    // One of each wound by itself, and all of them on whoever has as many hearts as there can be.
    for (k, a) in wounds::Ail::ALL.into_iter().enumerate() {
        let mut w = base();
        w.lab_wound(a, 0.35 + 0.12 * k as f32);
        let e = Event { kind: Ev::Wound, x: w.player.x, y: w.player.y, n: 0.5, cells: a as u64, ..Default::default() };
        v.push(Scene { events: vec![e], late: Some(3), ..s(["wound_bleed", "wound_chill", "wound_burn", "wound_arm", "wound_leg"][k], Some(w), false, vec![]) });
    }
    for (name, device) in [("wounds_all", Device::Keyboard), ("wounds_touch", Device::Touch), ("wounds_contrast", Device::Keyboard)] {
        let mut w = base();
        w.lab_gear(1., true, true);
        (w.player.max_lives, w.player.lives, w.player.gems, w.player.oil) = (9, 6, 12, 70.);
        for (k, a) in wounds::Ail::ALL.into_iter().enumerate() { w.lab_wound(a, 1. - 0.15 * k as f32); }
        let e = Event { kind: Ev::Wound, x: w.player.x, y: w.player.y, n: 0.5, cells: wounds::Ail::Arm as u64, ..Default::default() };
        let mut c = Scene { device, events: vec![e], late: Some(3), ..s(name, Some(w), false, vec![]) };
        (c.settings.captions, c.settings.high_contrast) = (true, name == "wounds_contrast");
        v.push(c);
    }

    // The faces, and the marks a blow leaves on either side.
    for (name, who, lives, kind) in [("face_hurt", Delver::Vagrant, 2, Ev::Hurt), ("face_last", Delver::Pilgrim, 1, Ev::Hit), ("face_kill", Delver::Courier, 3, Ev::Kill), ("face_calm", Delver::Ratcatcher, 2, Ev::Step)] {
        let mut w = run(404, who);
        (w.player.lives, w.player.weapon) = (lives, Weapon::Pistol);
        w.prompt = Some(Prompt { text: "Take the gem".into(), x: 0., y: 0., ok: true });
        let e = Event { kind, x: w.player.x + 3., y: w.player.y + 1., n: 0., ..Default::default() };
        v.push(Scene { events: vec![e], late: Some(3), ..s(name, Some(w), false, vec![]) });
    }
    // A blow that armour stopped, a limb that hangs loose and one that is gone, and something said about it.
    let lame: [(&str, fn(&mut World)); 3] = [("mark_armour", |_| {}), ("mark_loose", |w| w.mobs[0].strip(&[Zone::LegL])), ("mark_gone", |w| w.mobs[0].strip(&[Zone::LegL, Zone::LegR]))];
    for (name, then) in lame {
        let mut w = World::lab(5);
        (w.phase, w.player.x, w.player.y) = (Phase::Play, 9.5, 6.5);
        let e = Event { kind: Ev::Clang, x: 9.5, y: 5., n: 0.9, mob: Some(MobKind::Bonehand), ..Default::default() };
        let mut c = Scene { events: if name == "mark_armour" { vec![e] } else { vec![] }, late: Some(3), then, ..s(name, Some(w), false, vec![]) };
        c.settings.captions = true;
        v.push(c);
    }
    let mut w = World::lab(5);
    w.phase = Phase::Play;
    v.push(Scene { device: Device::Touch, events: vec![Event { kind: Ev::Arc, x: w.player.x, y: w.player.y, n: 20., ..Default::default() }], ..s("hint_long", Some(w), false, vec![]) });
    // The substance: lying in its vessel, dragged out of it, a life breaking and a life built.
    let mut w = base();
    (w.player.ether, w.player.charges, w.player.weapon) = (62., 0, Weapon::Pistol);
    let mut c = s("ether", Some(w), false, vec![]);
    c.records.runs = 1;
    let (x, y) = c.world.as_ref().map(|w| (w.player.x, w.player.y)).unwrap();
    c.records.learnt.told.push("aim".into());
    c.events = vec![Event { kind: Ev::Shed, x, y, ..Default::default() }];
    v.push(c);
    let mut w = base();
    (w.player.ether, w.player.gems, w.player.lives, w.warden_says, w.alarm) = (55., 16, 1, "The Warden has you", 6.);
    let (px, py, f) = (w.player.x, w.player.y, w.player.face);
    if let Some(m) = w.mobs.iter_mut().find(|m| m.kind == MobKind::Warden) { (m.mode, m.x, m.y) = (Mode::Chase, px - f.sin() * 2. + f.cos(), py + f.cos() * 2. + f.sin()); }
    let e = Event { kind: Ev::Pull, x: px - f.sin() * 2. + f.cos(), y: py + f.cos() * 2. + f.sin(), n: 1.5, ..Default::default() };
    let mut c = Scene { events: vec![e], ..s("ether_pulled", Some(w), false, vec![]) };
    c.settings.captions = true;
    v.push(c);
    let mut w = base();
    (w.player.ether, w.player.lives) = (30., 3);
    let e = Event { kind: Ev::Hurt, x: w.player.x + 1., y: w.player.y + 2., ..Default::default() };
    v.push(Scene { events: vec![e], late: Some(8), then: |w| w.player.lives = 2, ..s("ether_break", Some(w), false, vec![]) });
    let mut w = base();
    (w.player.ether, w.player.lives) = (97., 1);
    let (x, y) = (w.player.x.floor() as i32, w.player.y.floor() as i32);
    w.fires = vec![Fire { x: x + 1, y, heat: 1., fuel: 5. }];
    v.push(Scene { events: vec![Event { kind: Ev::Mend, n: 1., ..Default::default() }], late: Some(18), then: |w| (w.player.lives, w.player.ether) = (2, 0.), ..s("ether_mend", Some(w), false, vec![]) });
    // Whose ether it was: bone, a coat and what was under it, still their own colours; and gems landing in the count.
    let of = |n: f32, cs: &[u64]| -> Vec<Event> { (0..240).map(|i| Event { kind: Ev::Grain, n, cells: cs[i * 7 % cs.len()], ..Default::default() }).collect() };
    for (name, late) in [("gems_land", 15), ("ether_arrives", 50), ("ether_forgets", 180)] {
        let mut w = base();
        w.player.ether = 25.;
        let mut e = of(0., &[0xE4D8B8, 0xCDBB94, 0x9A8866, 0x8C2A34, 0x5B3A6E, 0x3A2E2A]);
        e.extend(of(1., &[0x78F0DC, 0x4AB6AE]));
        e.push(Event { kind: Ev::Unravel, n: 40., ..Default::default() });
        v.push(Scene { events: e, late: Some(late), then: |w| (w.player.ether, w.player.gems) = (65., w.player.gems + 1), ..s(name, Some(w), false, vec![]) });
    }
    v.push(s("pause", Some(base()), true, vec![down()]));
    for (name, world) in [("title_touch", None), ("pause_touch", Some(base()))] { let paused = world.is_some(); v.push(Scene { device: Device::Touch, ..s(name, world, paused, vec![]) }); }
    v.push(s("abandon", Some(base()), true, vec![up(), ok()]));
    v.push(s("satchel", Some(base()), true, vec![down(), ok(), right()]));
    v.push(s("satchel_use", Some(base()), true, vec![down(), ok(), right(), right(), ok()]));
    v.push(s("satchel_arms", Some(base()), true, { let mut k = vec![down(), ok(), up(), up(), up()]; k.extend(vec![right(); 4]); k.extend(vec![down(); 4]); k }));
    v.push(s("satchel_relic", Some(base()), true, { let mut k = vec![down(), ok(), up(), up(), up()]; k.extend(vec![right(); 4]); k.extend(vec![down(); 5]); k }));
    let mut w = base();
    w.player.items = Item::ALL.to_vec();
    w.player.known = vec![Item::Bomb, Item::Snare];
    v.push(s("naming", Some(w), true, vec![down(), ok(), down(), ok(), right(), down(), right(), right(), down(), right()]));
    let mut w = base();
    all_known(&mut w);
    v.push(s("map", Some(w), true, vec![down(), down(), ok()]));
    v.push(s("map_before", Some(base()), true, vec![down(), down(), ok()]));

    let mut w = base();
    (w.phase, w.phase_t, w.depth, w.toll) = (Phase::Descend, 2., 3, 7);
    v.push(s("floor", Some(w), false, vec![]));
    let mut w = base();
    (w.phase, w.depth, w.player.gems) = (Phase::Crossroads, 3, 11);
    v.push(s("crossroads", Some(w), false, vec![right()]));
    let mut w = base();
    (w.phase, w.depth, w.ended_by) = (Phase::Lost, 2, gem_core::blame::Spark::Slag.says());
    w.deeds = vec![Deed::Bombed];
    w.stats.kills = 9; w.stats.lives_lost = 3;
    v.push(s("lost", Some(w.clone()), false, vec![]));
    // As much as there can be to say: the longest of everything, and lives lost before.
    use gem_core::fate::{Help, Loss};
    let by = "the thing that comes when you stay";
    let blow = |by: &'static str, depth| Loss { by: by.into(), depth, cycle: 0, at: 200., lives: 1, iron: true, behind: true, past: true, stood: Some(gem_matter::Stuff::Oil) };
    w.ended_by = by;
    w.fate.losses = vec![blow("a sac, from too near", 1), blow("your own shot, through the wet", 1), blow("a fire that running slag had lit", 2), blow(by, 2)];
    w.fate.help = vec![Help::Wear, Help::Charge(gem_matter::Stuff::Water)];
    w.fate.tried = gem_matter::bank::Pair::all().take(3).collect();
    w.deeds = vec![Deed::Bombed, Deed::Unscathed, Deed::ThreeWays, Deed::Conductor, Deed::Doused];
    v.push(s("lost_told", Some(w.clone()), false, vec![]));
    // And as it mostly is.
    (w.ended_by, w.deeds) = ("a Bonehand", vec![]);
    w.fate.losses = vec![blow("a slime", 1), Loss { iron: false, past: false, stood: None, ..blow("a Bonehand", 2) }];
    w.fate.help = vec![Help::Still];
    v.push(s("lost_plain", Some(w), false, vec![]));
    let mut w = base();
    (w.phase, w.depth, w.player.gems, w.cycle, w.stats.seconds) = (Phase::Won, 4, 31, 2, 4210.);
    w.seed = u32::MAX;
    w.deeds = vec![Deed::Escape, Deed::Routed, Deed::EveryDraught, Deed::Slipped, Deed::Crowned, Deed::EveryDelver, Deed::Unspent, Deed::Reclaimed];
    v.push(s("won", Some(w), false, vec![right()]));
    // The inspector: on a guard in the lab, and on nothing in a run where everything else is being said as well.
    let mut w = World::lab(5);
    (w.phase, w.player.x, w.player.y) = (Phase::Play, 9.5, 6.5);
    // It sleeps sitting, so the eyes go down it until they meet it.
    let look = (0..12).find_map(|k| w.look_from(k as f32 * -0.08).filter(|l| matches!(l.what, What::Mob(_))));
    v.push(Scene { panel: Some(Panel { look, inside: None, lens: Lens::Off, work: 0.42, bench: Some(Bench { held: false, slow: 1, hand: false, back: 0., sheet: Default::default() }) }), ..s("inspect_lab", Some(w), false, vec![]) });
    v.push(Scene { device: Device::Touch, panel: Some(Panel { look: None, inside: None, lens: Lens::Stuff, work: 0.42, bench: Some(Bench { held: true, slow: 4, hand: false, back: 7.5, sheet: Default::default() }) }), ..s("inspect_touch", Some(World::lab(5)), false, vec![]) });
    // A page of the workbench under the keys, and one under fingers.
    for (name, page, device) in [("bench_paint", bench::Page::Paint, Device::Keyboard), ("bench_why", bench::Page::Why, Device::Keyboard), ("bench_bank", bench::Page::Bank, Device::Touch)] {
        let mut w = World::lab(5);
        (w.player.x, w.player.y) = (9.5, 6.5);
        w.watch(None);
        let look = (0..12).find_map(|k| w.look_from(k as f32 * -0.08).filter(|l| matches!(l.what, What::Mob(_))));
        if let Some(l) = &look { let eye = gem_matter::V(9.5, 6.5, tuning::EYE_H); let a = tries::Aim { eye, dir: (l.at - eye).norm(), spot: (9.5, 4.5), room: None }; for part in [Zone::ArmL, Zone::LegR] { let _ = w.lab_do(|w| w.lab_harm(tries::Harm::Cut, 1, 0., Some(part), &a)); } }
        let sheet = bench::Bench::on(page).sheet(&w);
        v.push(Scene { device, panel: Some(Panel { look, inside: None, lens: Lens::Off, work: 0.42, bench: Some(Bench { held: true, slow: 1, hand: name == "bench_paint", back: 7.5, sheet }) }), ..s(name, Some(w), false, vec![]) });
    }
    let mut w = base();
    let t = w.time;
    (w.player.swift_until, w.player.mire_until, w.player.gloom_until) = (t + 9., t + 5., t + 20.);
    w.notice = "The Assayer's Chit makes a pair: The Full Count. Every chest also holds an edge of what you have least of.".into();
    w.notice_at = t;
    w.prompt = Some(Prompt { text: "3 gems (leaves you short for the door): Drowned Man's Boot. Your kick is cold: it douses fire, freezes water, turns iron brittle.".into(), x: 0., y: 0., ok: true });
    v.push(Scene { panel: Some(Panel { look: None, inside: None, lens: Lens::Bonds, work: 0.42, bench: None }), ..s("inspect_run", Some(w), false, vec![]) });
    let _ = ThingKind::Gem;
    v
}
fn keyed() -> Settings { Settings { keys: std::array::from_fn(|i| i as u16 + 1), ..Settings::default() } }
pub fn key_name(k: u16) -> String {
    ["", "W", "S", "A", "D", "Left Shift", "E", "Left mouse", "Right mouse", "F", "R", "M", "Backspace", "Tab", "1", "2", "3", "4", "Q"].get(k as usize).unwrap_or(&"Num Enter").to_string()
}

/// Plays a scene until it has settled, and leaves the last frame in `out`.
pub fn play(ui: &mut Ui, sc: &mut Scene, w: f32, h: f32, out: &mut UiFrame, mut each: impl FnMut(&mut Ui, &UiFrame)) -> Vec<Action> {
    let mut settings = sc.settings.clone();
    let mut acts = vec![];
    if let Some(t) = sc.toast { ui.say(t); }
    ui.kept = "The Rootwater Works, 2 lives".into();
    if sc.name.starts_with("forge") { ui.open_forge(); }
    ui.friends.can = sc.name.starts_with("house");
    if sc.name.starts_with("friends") {
        let mate = |name: &str, k: usize, is, leads, me| Mate { name: name.into(), delver: gem_core::Delver::ALL[k], is, leads, me, seat: k };
        ui.friends = Friends { can: true, asks: true, mates: vec![mate("Ann", 0, Is::Here, true, true), mate("Bo of the long and winding stair", 1, Is::Here, false, false), mate("Cy", 0, Is::Coming, false, false)], ..Friends::default() };
        ui.show_friends();
    }
    let world = &mut sc.world;
    let mut frame = |ui: &mut Ui, world: &Option<World>, events: &[Event], press: Press, t: f32, out: &mut UiFrame| {
        let to = |x: f32, y: f32, z: f32| { let p = world.as_ref().map_or((0., 0.), |w| (w.player.x, w.player.y)); (w / 2. + (x - p.0) * 20., h / 2. + (y - p.1) * 15. - z * 15.) };
        if let Some(world) = world { ui.events(world, events); }
        let ctx = Ctx { speech: None, w, h, time: t, dt: 1. / 30., press, device: sc.device, world: world.as_ref(), paused: sc.paused, view: View { yaw: world.as_ref().map_or(0., |w| w.player.face), pitch: 0. }, records: &sc.records, can_resume: sc.resume, version: "2.0.0", key_name: &key_name, to_screen: &to, can_exit: true, panel: sc.panel.as_ref(), tools: sc.panel.is_some() };
        acts.extend(ui.frame(&ctx, &mut settings, out));
    };
    let mut t = 1.;
    let early: &[Event] = if sc.late.is_none() { &sc.events } else { &[] };
    for p in std::iter::once(Press::default()).chain(sc.script.iter().copied()) {
        for i in 0..6 { frame(ui, world, early, if i == 0 { p } else { Press::default() }, t, out); t += 1. / 30.; }
    }
    for i in 0..24 { frame(ui, world, if i < 20 && early.iter().any(|e| e.kind == Ev::Pull) { early } else { &[] }, Press::default(), t, out); t += 1. / 30.; }
    if let (Some(_), Some(w)) = (sc.late, world.as_mut()) { (sc.then)(w); }
    if let Some(n) = sc.late {
        for i in 0..n { frame(ui, world, if i == 0 { &sc.events } else { &[] }, Press::default(), t, out); t += 1. / 30.; }
    }
    each(ui, out);
    acts
}
