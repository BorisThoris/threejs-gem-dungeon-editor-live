//! The page of pictures: each is there, on the page and by itself, and as large as the menus have room for.

use gem_art::*;
use gem_matter::Figure;

/// Every picture by name.
fn all(a: &Atlas) -> Vec<(String, Rect)> {
    use Figure::*;
    let mut to: Vec<(String, Rect)> = vec![];
    for (i, d) in a.delvers.iter().enumerate() { for (what, r) in d.front.iter().map(|r| ("front", r)).chain(d.back.iter().map(|r| ("back", r))).chain([("fallen", &d.fallen)]) { to.push((format!("delver {i} {what}"), *r)); } }
    to.extend(a.crown.iter().map(|r| ("crown".into(), *r)).chain(a.torch.iter().map(|r| ("torch".into(), *r))));
    to.extend([("stairs".into(), a.stairs), ("wall".into(), a.wall), ("floor".into(), a.floor)]);
    to.extend(carried().map(|f| (format!("{f:?}"), a.thing(f))));
    to.extend([WSword, WPick, ThrowingStar].map(|f| (format!("{f:?}"), a.thing(f))));
    to
}
fn carried() -> impl Iterator<Item = Figure> { use Figure::*; [Potion0, Potion1, Potion2, Potion3, Scroll, Snare, Rattle, Ward, Bomb, RChit, RHook, RGlove, RFlint, RCant, RCut].into_iter() }
fn pixels(a: &Atlas, r: Rect) -> Vec<[u8; 4]> { (0..r.h).flat_map(|y| (0..r.w).map(move |x| (x, y))).map(|(x, y)| { let i = ((r.y + y) as usize * a.w as usize + (r.x + x) as usize) * 4; a.color[i..i + 4].try_into().unwrap() }).collect() }

#[test]
fn every_picture_is_on_the_page_and_on_no_other() {
    let a = Atlas::load();
    assert_eq!(a.color.len(), (a.w * a.h * 4) as usize);
    assert!(a.w.max(a.h) <= 2048, "the smallest cards stop at 2048: {} x {}", a.w, a.h);
    let all = all(&a);
    for (i, (name, r)) in all.iter().enumerate() {
        assert!((r.x + r.w) as u32 <= a.w && (r.y + r.h) as u32 <= a.h, "{name} runs off the page: {r:?}");
        let full = pixels(&a, *r).iter().filter(|p| p[3] > 0).count();
        assert!(full >= 100 && full * 6 > r.w as usize * r.h as usize, "{name} has only {full} pixels: {r:?}");
        for (other, q) in &all[..i] { assert!(r.x + r.w <= q.x || q.x + q.w <= r.x || r.y + r.h <= q.y || q.y + q.h <= r.y, "{name} lies over {other}"); }
    }
    for r in [a.wall, a.floor] { assert!(pixels(&a, r).iter().all(|p| p[3] == 255), "a hole in what is laid"); }
}

/// At the size it is seen in a satchel each thing is told from every other, by its outline or by its colours.
#[test]
fn no_two_things_look_alike() {
    let a = Atlas::load();
    let seen: Vec<(Figure, Vec<[u8; 4]>)> = carried().map(|f| {
        let r = a.thing(f);
        assert!((12..=48).contains(&r.w.max(r.h)), "{f:?} {r:?}");
        let (p, (w, h)) = (pixels(&a, r), (r.w as i32, r.h as i32));
        // Each in the middle of the same square.
        (f, (0..48 * 48).map(|i| { let (x, y) = (i % 48 - 24 + w / 2, i / 48 - 24 + h / 2); if x < 0 || y < 0 || x >= w || y >= h { [0; 4] } else { p[(y * w + x) as usize] } }).collect())
    }).collect();
    for (i, (f, p)) in seen.iter().enumerate() { for (g, q) in &seen[..i] {
        let differ = p.iter().zip(q).filter(|(a, b)| a[3] != b[3] || (0..3).map(|k| (a[k] as i32 - b[k] as i32).abs()).sum::<i32>() > 60).count();
        assert!(differ >= 60, "{f:?} and {g:?} differ in {differ} pixels");
    } }
}

/// What is shown first is the same page, and whoever puts the Crown in its place later has all of it.
#[test]
fn the_crown_comes_later_and_goes_where_there_is_room_for_it() {
    let (whole, mut first) = (Atlas::load(), Atlas::first());
    assert!(whole.whole && !first.whole && first.crown == whole.crown && first.delvers == whole.delvers && first.stairs == whole.stairs);
    for (r, p) in first.crown.into_iter().zip((0..4).map(crown)) {
        assert_eq!((r.w as u32, r.h as u32), (p.w, p.h));
        assert!(pixels(&first, r).iter().all(|p| p[3] == 0));
        let edge = |x: u32, y: u32| p.rgba[((y * p.w + x) * 4 + 3) as usize] > 0;
        assert!((0..p.w).all(|x| !edge(x, 0)) && (0..p.h).all(|y| !edge(0, y) && !edge(p.w - 1, y)), "it does not go into its room");
        for y in 0..p.h { let (to, from) = (((r.y as u32 + y) * first.w + r.x as u32) as usize * 4, (y * p.w) as usize * 4); first.color[to..to + p.w as usize * 4].copy_from_slice(&p.rgba[from..from + p.w as usize * 4]); }
    }
    assert!(first.color == whole.color);
}

#[test]
fn a_thing_by_itself_fills_the_room_it_is_asked_for_and_no_more() {
    for side in [16, 32, 64] {
        let p = alone(Figure::Gem, side);
        assert!(p.w.max(p.h) <= side && p.w.max(p.h) * 4 >= side * 3, "{} x {} in {side}", p.w, p.h);
    }
}
