use super::*;
use crate::tests::{SIZES, scene};
use gem_core::map::{Floor, MobKind};
use gem_core::*;
use std::f32::consts::PI;

/// A room with the player in the middle of it and nobody else, who looks along x.
fn room() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (6.5, 6.5);
    w
}
/// Somebody of this kind who stands there, and their number.
fn stands(w: &mut World, kind: MobKind, x: f32, y: f32) -> u32 {
    let mut f = Floor::lab(5);
    f.spawns = vec![gem_core::map::Spawn { kind, x, y, room: 0 }];
    let mut m = World::lab_on(f).mobs.iter().find(|m| m.kind == kind).unwrap_or_else(|| panic!("{kind:?} did not come")).clone();
    m.id = 900 + w.mobs.len() as u32;
    (m.x, m.y, m.px, m.py) = (x, y, x, y);
    m.set(Mode::Idle);
    w.mobs.push(m);
    w.mobs.last().unwrap().id
}
/// One more like the first there, right beside the player and at peace.
pub(crate) fn beside(w: &mut World) -> u32 {
    let mut m = w.mobs[0].clone();
    (m.id, m.gone, m.x, m.y) = (900, false, w.player.x + 0.5, w.player.y);
    (m.px, m.py) = (m.x, m.y);
    m.set(Mode::Idle);
    w.mobs.push(m);
    900
}
/// Where the eyes see a place, by the same rule as a lens.
fn eye(w: &World, yaw: f32, (wide, high): (f32, f32)) -> impl Fn(f32, f32, f32) -> (f32, f32) {
    let f = &w.floor;
    let (px, py, z) = (w.player.x, w.player.y, f.ground_at(w.player.x, w.player.y) + EYE_H);
    let grounds: Vec<f32> = (0..f.w * f.h).map(|i| f.ground_at((i % f.w) as f32 + 0.5, (i / f.w) as f32 + 0.5)).collect();
    let fw = f.w;
    move |x, y, h| {
        let (dx, dy) = (x - px, y - py);
        let (on, aside) = (dx * yaw.cos() + dy * yaw.sin(), dy * yaw.cos() - dx * yaw.sin());
        if on < 0.05 { return (-9999., -9999.); }
        let up = grounds[(y as i32 * fw + x as i32) as usize] + h - z;
        (wide / 2. + aside / on * high * 0.7, high / 2. - up / on * high * 0.7)
    }
}

struct Show { ui: Ui, w: World, yaw: f32, size: (f32, f32), settings: Settings, device: Device, time: f32, out: UiFrame }
impl Show {
    fn new(w: World, size: (f32, f32)) -> Show {
        let (atlas, _) = crate::tests::stage::atlas();
        Show { ui: Ui::new(&atlas), w, yaw: 0., size, settings: Settings::default(), device: Device::Keyboard, time: 0., out: UiFrame::default() }
    }
    /// Seconds go by while this can be heard.
    fn goes(&mut self, secs: f32, s: Option<Speech>) {
        let sc = scene("hud");
        for _ in 0..(secs * 60.).round().max(1.) as u32 {
            self.time += 1. / 60.;
            self.ui.log = Log::default();
            let to = eye(&self.w, self.yaw, self.size);
            let c = Ctx { speech: s, w: self.size.0, h: self.size.1, dt: 1. / 60., time: self.time, device: self.device, world: Some(&self.w), to_screen: &to, view: View { yaw: self.yaw, ..View::default() }, ..crate::tests::ctx(&sc, self.size.0, self.size.1) };
            self.ui.frame(&c, &mut self.settings, &mut self.out);
        }
    }
    fn plates(&self) -> &[(u32, R, bool)] { &self.ui.says.plates }
    /// What is written on that plate, without the name.
    fn reads(&self, b: R) -> String {
        self.ui.log.lines.iter().filter(|l| b.has(l.0.mid()) || l.0.and(b) == l.0).map(|l| l.2.as_str()).skip(1).collect::<Vec<_>>().join(" ").replace("  ", " ")
    }
    fn head(&self, id: u32) -> (f32, f32) {
        let m = self.w.mobs.iter().find(|m| m.id == id).unwrap();
        eye(&self.w, self.yaw, self.size)(m.x, m.y, m.top())
    }
    /// Nothing that is said lies on anything else of the interface, on the middle, off the screen or on something else said.
    fn in_its_place(&self, of: &str) {
        let screen = r(0., 0., self.size.0, self.size.1);
        let middle = r(self.size.0 / 2. - 16., self.size.1 / 2. - 12., 32., 24.);
        for (i, (id, b, _)) in self.plates().iter().enumerate() {
            assert_eq!(b.and(screen), *b, "{of}: it leaves the screen at {b:?}");
            let o = b.and(middle);
            assert!(o.w <= 0. || o.h <= 0., "{of}: it covers the middle at {b:?}");
            for (other, q, _) in &self.plates()[..i] { let o = b.and(*q); assert!(o.w <= 0. || o.h <= 0., "{of}: {id} is on top of {other}"); }
            for (at, _, s) in &self.ui.log.lines {
                let o = b.and(*at);
                assert!(at.and(*b) == *at || o.w <= 0. || o.h <= 0., "{of}: what is said at {b:?} is on top of \"{s}\" at {at:?}");
            }
        }
    }
}
const LINE_SAID: &str = "Water, Four! Lie down in the water, Four!";
fn said(mob: u32, at: f64, text: &str, spoken: usize) -> Speech<'_> { Speech { who: "Nine", mob, at, text, spoken, left: 5., ..Speech::default() } }

#[test]
fn it_stands_over_the_head_of_whoever_speaks() {
    let mut tops = vec![];
    for kind in [MobKind::Rat, MobKind::Bonehand, MobKind::Golem] {
        let mut w = room();
        let id = stands(&mut w, kind, 13.5, 6.5);
        tops.push(w.mobs[0].top());
        let mut s = Show::new(w, (640., 360.));
        s.goes(0.5, Some(said(id, 1., LINE_SAID, 41)));
        let (who, b, over) = s.plates()[0];
        let head = s.head(id);
        assert!(who == id && over, "{kind:?} is written of below");
        assert!((b.mid().0 - head.0).abs() <= STRAYS && b.bottom() <= head.1 + 1. && head.1 - b.bottom() <= STRAYS, "{kind:?}: {b:?} is not over {head:?}");
        s.in_its_place(&format!("{kind:?}"));
    }
    assert!(tops[0] < tops[1] && tops[1] < tops[2], "a rat, a bonehand and a golem reach {tops:?}");
}

#[test]
fn it_follows_the_head_smoothly_and_comes_to_rest_over_it() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, 12.5, 5.5);
    let mut s = Show::new(w, (854., 360.));
    s.goes(0.2, Some(said(id, 1., "Here.", 5)));
    let mut last = s.plates()[0].1;
    for i in 0..60 {
        let m = &mut s.w.mobs[0];
        m.y = 5.5 + i as f32 / 60. * 0.8;
        m.py = m.y;
        s.goes(0., Some(said(id, 1., "Here.", 5)));
        let b = s.plates()[0].1;
        assert!((b.x - last.x).abs() <= 6. && (b.y - last.y).abs() <= 6., "it leaps from {last:?} to {b:?}");
        last = b;
    }
    s.goes(0.5, Some(said(id, 1., "Here.", 5)));
    assert!((s.plates()[0].1.mid().0 - s.head(id).0).abs() <= STRAYS);
}

/// From every side and as near as one can stand, at every shape of window, with a finger and without.
#[test]
fn it_never_leaves_the_screen_nor_covers_anything() {
    let mut seen = [0; 2];
    for size in SIZES { for device in [Device::Keyboard, Device::Touch] { for (kind, loud) in [(MobKind::Rat, Loud::Said), (MobKind::Bonehand, Loud::Shouted), (MobKind::Golem, Loud::Whispered)] {
        let mut w = room();
        let id = stands(&mut w, kind, 9.5, 6.5);
        let mut s = Show::new(w, size);
        s.device = device;
        for i in 0..24 {
            let a = i as f32 / 24. * 2. * PI;
            let far = [0.9, 1.8, 3.2][i % 3];
            let m = &mut s.w.mobs[0];
            (m.x, m.y) = (6.5 + far * a.cos(), 6.5 + far * a.sin());
            (m.px, m.py) = (m.x, m.y);
            s.settings.captions = i % 2 == 0;
            s.goes(0.1, Some(Speech { loud, afraid: true, ..said(id, i as f64, LINE_SAID, 41) }));
            assert_eq!(s.plates().len(), 1, "{kind:?} at {a} is written of nowhere at {size:?} on {device:?}");
            seen[s.plates()[0].2 as usize] += 1;
            s.in_its_place(&format!("{kind:?} at {a}, {far} off, {size:?}, {device:?}"));
        }
    } } }
    assert!(seen[0] > 100 && seen[1] > 20, "{seen:?}");
}

#[test]
fn two_who_speak_are_never_on_top_of_each_other() {
    for size in SIZES { for gap in [0.1, 0.5, 1.2] {
        let mut w = room();
        let (a, b) = (stands(&mut w, MobKind::Bonehand, 11.5, 6.5 - gap), stands(&mut w, MobKind::Bonehand, 11.5, 6.5 + gap));
        let mut s = Show::new(w, size);
        s.goes(0.5, Some(said(a, 1., LINE_SAID, 41)));
        s.goes(0.5, Some(Speech { who: "Four", ..said(b, 2., "I am lying in it. I have been lying in it.", 42) }));
        s.in_its_place(&format!("{gap} apart at {size:?}"));
        assert!(s.plates().iter().any(|p| p.0 == b), "whoever speaks now is written of nowhere at {size:?}");
        if size.0 > 800. { assert_eq!(s.plates().len(), 2, "{gap} apart, one of them is gone at {size:?}"); }
    } }
}

#[test]
fn what_is_said_behind_you_goes_below_with_an_arrow() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, 10.5, 6.5);
    let arrow = |s: &Show, i: Icon| { let src = Sheet::get().icon(i).src(); s.out.quads.iter().any(|q| q.src == src && s.plates()[0].1.has((q.x + q.w / 2., q.y + q.h / 2.))) };
    for (yaw, way) in [(PI, Icon::ArrowD), (PI / 2., Icon::ArrowL), (-PI / 2., Icon::ArrowR)] {
        let mut s = Show::new(w.clone(), (640., 360.));
        s.yaw = yaw;
        s.goes(0.1, Some(said(id, 1., LINE_SAID, 41)));
        let (_, b, over) = s.plates()[0];
        assert!(!over && b.y > 180., "{yaw}: {b:?}");
        assert!(arrow(&s, way), "no {way:?} at {yaw}");
        assert!(s.ui.log.lines.iter().any(|l| l.2 == "Nine" && b.has(l.0.mid())), "nobody's name is on it");
    }
    // And over the head again once they are looked at.
    let mut s = Show::new(w, (640., 360.));
    s.yaw = PI;
    s.goes(0.1, Some(said(id, 1., LINE_SAID, 41)));
    s.yaw = 0.;
    s.goes(0.5, Some(said(id, 1., LINE_SAID, 41)));
    assert!(s.plates()[0].2);
}

#[test]
fn what_is_said_behind_a_wall_goes_below_and_far_off_it_fades() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, 10.5, 6.5);
    let mut s = Show::new(w, (640., 360.));
    s.goes(0.1, Some(said(id, 1., LINE_SAID, 41)));
    assert!(s.plates()[0].2);
    for y in 0..s.w.floor.h { let i = (y * s.w.floor.w + 8) as usize; s.w.floor.tiles[i] = gem_core::map::Tile::Wall; s.w.floor.flags[i] |= gem_core::map::SOLID | gem_core::map::OPAQUE; }
    s.goes(0.1, Some(said(id, 1., LINE_SAID, 41)));
    assert!(s.plates()[0].2, "hidden for a moment is not hidden");
    s.goes(0.5, Some(said(id, 1., LINE_SAID, 41)));
    assert!(!s.plates()[0].2, "it is read through a wall");

    let plate = |far: f32| {
        let mut w = room();
        w.player.x = 2.5;
        let id = stands(&mut w, MobKind::Bonehand, 14.5, 6.5);
        w.player.x = 14.5 - far;
        let mut s = Show::new(w, (640., 360.));
        s.goes(0.1, Some(said(id, 1., LINE_SAID, 41)));
        s.plates().first().map(|p| p.1).map(|b| s.out.quads.iter().filter(|q| q.x >= b.x && q.y >= b.y && q.x + q.w <= b.right() && q.y + q.h <= b.bottom()).map(|q| q.color[3]).max().unwrap())
    };
    assert_eq!((plate(8.), plate(18.)), (Some(255), None));
    assert!((60..200).contains(&plate(15.5).unwrap()), "{:?}", plate(15.5));
}

#[test]
fn the_letters_come_with_the_noise_and_stop_where_it_is_cut_off() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, 11.5, 6.5);
    let mut s = Show::new(w, (640., 360.));
    for n in 1..=41 {
        s.goes(0., Some(said(id, 1., LINE_SAID, n)));
        let whole: String = LINE_SAID.chars().take(n).collect();
        let squeezed = |t: &str| t.replace(' ', "");
        assert_eq!(squeezed(&s.reads(s.plates()[0].1)), squeezed(&whole));
    }
    s.goes(0., Some(said(id, 2., LINE_SAID, 24)));
    s.goes(1., None);
    assert_eq!(s.reads(s.plates()[0].1), "Water, Four! Lie down in—");
    // Of what never came to a word nothing stays.
    s.goes(0., Some(said(id, 3., LINE_SAID, 5)));
    s.goes(0., None);
    assert!(s.plates().is_empty());
}

#[test]
fn it_stays_long_enough_to_read_unless_the_next_line_comes() {
    for text in ["Yes.", LINE_SAID, "There is a lamp by the door and nobody lit it."] {
        let mut w = room();
        let id = stands(&mut w, MobKind::Bonehand, 11.5, 6.5);
        let mut s = Show::new(w, (640., 360.));
        let n = text.chars().count();
        let reads = (1. + n as f32 / 15.).clamp(1.5, 7.);
        s.goes(0., Some(said(id, 1., text, n)));
        s.goes(reads - 0.1, None);
        assert_eq!(s.plates().len(), 1, "{text} was gone too soon");
        s.goes(0.2, None);
        assert!(s.plates().is_empty(), "{text} stays for ever");
        s.goes(0., Some(said(id, 2., text, n)));
        s.goes(0.1, Some(said(id, 3., "No.", 3)));
        assert_eq!((s.plates().len(), s.reads(s.plates()[0].1)), (1, "No.".into()));
    }
    // A thousand letters would be there for a minute.
    assert_eq!((stays(1), stays(1000)), (1.5, 7.));
}

/// Forty letters and two rows at once, all of it in the end, and each part for as long as it takes to read.
#[test]
fn a_long_line_goes_on_in_parts() {
    let long = "The lamp by the door is out again. I did not touch it, and neither did you. Somebody came through here with wet feet, and went on down, and did not shut the door behind them.";
    let text: Vec<char> = long.chars().collect();
    let all = pages(&text, ROWS, &|_, _| true);
    assert!(all.len() > 1);
    for p in &all { assert!(p.rows.len() <= 2 && p.rows.iter().all(|q| q.1 - q.0 <= 40), "{p:?}"); }
    let back: Vec<String> = all.iter().flat_map(|p| &p.rows).map(|q| text[q.0..q.1].iter().collect()).collect();
    assert_eq!(back.join(" "), long);
    assert_eq!(text[all[0].to - 1], '.', "a part ends with a sentence where it can");

    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, 11.5, 6.5);
    let mut s = Show::new(w, (640., 360.));
    let mut shown: Vec<(String, f32)> = vec![];
    for i in 0..60 * 30 {
        let n = (i as f32 / 60. * 23.) as usize;
        s.goes(0., (n <= text.len()).then(|| said(id, 1., long, n)));
        let Some(p) = s.plates().first() else { if i > 60 { break; } continue };
        let now = s.reads(p.1);
        let begins: String = now.chars().take(6).collect();
        match shown.last_mut() { Some(l) if l.0.starts_with(&begins) || begins.starts_with(&l.0) => { l.0 = now; l.1 += 1. / 60.; } _ => shown.push((now, 0.)) }
    }
    assert_eq!(shown.iter().map(|l| l.0.as_str()).collect::<Vec<_>>().join(" "), long);
    for (t, secs) in &shown { assert!(*secs >= t.chars().count() as f32 / 15., "\"{t}\" stood for {secs} s"); }
}

#[test]
fn mood_is_in_how_it_moves_and_calm_stills_it() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, 11.5, 6.5);
    let letters = |s: &Show| { let b = s.plates()[0].1; s.out.quads.iter().filter(|q| b.inset(-5.).has((q.x + q.w / 2., q.y + q.h / 2.))).map(|q| (q.x as i32, q.y as i32)).collect::<Vec<_>>() };
    let moves = |set: fn(&mut Settings), loud: Loud, afraid: bool| {
        let mut s = Show::new(w.clone(), (640., 360.));
        set(&mut s.settings);
        let line = Speech { loud, afraid, ..said(id, 1., LINE_SAID, 41) };
        s.goes(0., Some(line));
        let first = letters(&s);
        let early = (0..15).any(|_| { s.goes(0., Some(line)); letters(&s) != first });
        s.goes(0.5, Some(line));
        let first = letters(&s);
        (early, (0..30).any(|_| { s.goes(0., Some(line)); letters(&s) != first }))
    };
    assert_eq!(moves(|_| {}, Loud::Said, false), (false, false));
    assert_eq!(moves(|_| {}, Loud::Shouted, false), (true, false), "a shout jolts once");
    assert_eq!(moves(|_| {}, Loud::Said, true), (true, true), "fear goes on");
    for still in [(|s| s.calm = true) as fn(&mut Settings), |s| s.shake = false] { for (loud, afraid) in [(Loud::Shouted, false), (Loud::Said, true)] { assert_eq!(moves(still, loud, afraid), (false, false)); } }
    let high = |loud| { let mut s = Show::new(w.clone(), (640., 360.)); s.goes(0., Some(Speech { loud, ..said(id, 1., LINE_SAID, 41) })); s.ui.log.lines.iter().find(|l| l.2.starts_with("Water,")).unwrap().0.h };
    assert!(high(Loud::Whispered) < high(Loud::Said) && high(Loud::Said) < high(Loud::Shouted));
}

#[test]
fn over_a_menu_only_what_goes_on_there_is_written_at_its_foot() {
    for size in SIZES { for device in [Device::Keyboard, Device::Pad, Device::Touch] { for goes_on in [false, true] {
        let mut sc = scene("satchel");
        sc.device = device;
        let mob = beside(sc.world.as_mut().unwrap());
        let (atlas, _) = crate::tests::stage::atlas();
        let (mut ui, mut out) = (Ui::new(&atlas), UiFrame::default());
        crate::tests::stage::play(&mut ui, &mut sc, size.0, size.1, &mut out, |_, _| {});
        ui.log = Log::default();
        ui.frame(&Ctx { speech: Some(Speech { who: "Marek", over_menu: goes_on, ..said(mob, 1., "That fits you.", 14) }), ..crate::tests::ctx(&sc, size.0, size.1) }, &mut sc.settings.clone(), &mut out);
        let at = ui.log.lines.iter().find(|l| l.2 == "That fits you.").map(|l| l.0);
        assert_eq!(at.is_some(), goes_on, "{size:?} on {device:?}");
        let Some(at) = at else { continue };
        for l in ui.log.lines.iter().filter(|l| l.0 != at) { let o = l.0.and(at); assert!(o.w <= 0. || o.h <= 0., "it is on top of \"{}\" at {size:?} on {device:?}", l.2); }
    } } }
}

#[test]
fn whoever_chose_to_read_below_or_nothing_gets_that() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, 11.5, 6.5);
    let mut s = Show::new(w, (640., 360.));
    s.settings.over_heads = false;
    s.goes(0.5, Some(said(id, 1., LINE_SAID, 41)));
    assert!(!s.plates()[0].2 && s.plates()[0].1.y > 180.);
    s.settings.subtitles = false;
    s.goes(0.1, Some(said(id, 1., LINE_SAID, 41)));
    assert!(s.plates().is_empty() && !s.ui.log.lines.iter().any(|l| l.2.contains("Water")));
}

#[test]
fn what_somebody_says_is_not_written_at_the_top_too() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, 11.5, 6.5);
    (w.notice, w.notice_at) = (format!("\u{201c}{LINE_SAID}\u{201d}"), w.time - 1.);
    let mut s = Show::new(w, (640., 360.));
    let at_top = |s: &Show| s.ui.log.lines.iter().any(|l| l.2.starts_with('\u{201c}'));
    s.goes(0.1, None);
    assert!(at_top(&s), "nobody says it, so it is written");
    s.goes(0.1, Some(said(id, 1., LINE_SAID, 41)));
    assert!(!at_top(&s) && s.plates().len() == 1);
    s.goes(0.1, None);
    assert!(!at_top(&s), "it does not come back once it has been said");
    s.settings.subtitles = false;
    s.goes(0.1, Some(said(id, 1., LINE_SAID, 41)));
    assert!(at_top(&s), "whoever reads no speech still gets the notice");
}

#[test]
fn what_is_said_costs_little() {
    if !gem_asked::clock() { return; }
    for behind in [false, true] {
        let mut w = room();
        let id = stands(&mut w, MobKind::Bonehand, 11.5, 6.5);
        let mut s = Show::new(w, (854., 360.));
        s.yaw = if behind { PI } else { 0. };
        let mut quickest = |line: Option<Speech>| (0..200).map(|_| { let t = std::time::Instant::now(); s.goes(0., line); t.elapsed().as_secs_f32() * 1000. }).fold(f32::MAX, f32::min);
        let without = quickest(None);
        let with = quickest(Some(said(id, 1., LINE_SAID, 41)));
        println!("{without:.3} ms without a word, {with:.3} ms with one");
        assert!(with - without < 0.3, "{without} {with}");
    }
}
