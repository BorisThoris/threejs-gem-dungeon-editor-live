//! What strangers have made, and what they cannot do with it.

use gem_core::map::MobKind;
use gem_core::rng::Rng;
use gem_dungeon::game::{Game, Hands};
use gem_dungeon::platform::{Desk, alone::Town};
use gem_dungeon::store::Store;
use gem_dungeon::workshop::*;
use gem_ui::{Action, Device, Press, Taken};
use std::path::PathBuf;

const WICK: &str = include_str!("../../matter/sheets/wick.txt");
const WASHHOUSE: &str = include_str!("../../core/rooms/washhouse.txt");
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir { let d = std::env::temp_dir().join(format!("gem-dungeon-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); Dir(d) }
    fn item(&self, name: &str, files: &[(&str, &[u8])]) -> PathBuf { let d = self.0.join(name); std::fs::create_dir_all(&d).unwrap(); for (f, t) in files { std::fs::write(d.join(f), t).unwrap(); } d }
}
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

#[test]
fn a_folder_is_one_short_text_or_it_is_nothing() {
    let d = Dir::new("open");
    assert!(open(&d.item("good", &[("creature.txt", WICK.as_bytes()), ("preview.png", b"x"), ("run.exe", b"MZ")])).is_ok_and(|(k, t)| k == Kind::Creature && t == WICK));
    assert!(open(&d.item("room", &[("room.txt", WASHHOUSE.as_bytes())])).is_ok_and(|r| r.0 == Kind::Room));
    let bad: [(&str, &[(&str, &[u8])], &str); 6] = [("none", &[("run.exe", b"MZ")], "no creature.txt"), ("both", &[("creature.txt", b"x"), ("room.txt", b"x")], "at once"), ("long", &[("creature.txt", &[b'#'; 20_000])], "too long"),
        ("lines", &[("creature.txt", &[b'\n'; 300])], "too long"), ("bytes", &[("creature.txt", &[0xff, 0xfe, 0])], "not text"), ("bell", &[("creature.txt", b"like Bonehand\nwho a \x07")], "not text")];
    for (name, files, says) in bad { let e = open(&d.item(name, files)).unwrap_err(); assert!(e.contains(says), "{name}: {e}"); }
    assert!(open(&d.0.join("nowhere")).is_err());
    std::fs::create_dir_all(d.0.join("dir/creature.txt")).unwrap();
    assert!(open(&d.0.join("dir")).unwrap_err().contains("no file"));
    #[cfg(unix)]
    {
        let l = d.item("link", &[]);
        std::os::unix::fs::symlink("/etc/hostname", l.join("creature.txt")).unwrap();
        assert!(open(&l).unwrap_err().contains("no file"), "a link was followed");
    }
}

#[test]
fn what_the_game_has_is_taken_and_what_it_cannot_do_is_told_by_its_line() {
    assert_eq!((answer("creature", WICK), answer("room", WASHHOUSE)), ("fits".into(), "fits".into()));
    for (kind, text, says) in [("creature", "like Nobody", "line 1"), ("creature", "like Bonehand\nhp 9000", "line 2"), ("creature", "like Bonehand\nhp NaN", "line 2"), ("creature", "like Bonehand\nopen /etc/passwd", "line 2"), ("room", "line So.\nput Tub 800", "line 2"), ("door", "", "Nobody knows")] {
        let a = answer(kind, text);
        assert!(a.contains(says), "{text:?}: {a}");
    }
    let many = format!("like Bonehand\n{}", "bear WAxe as Held at 0,0,1\n".repeat(7));
    assert!(answer("creature", &many).contains("carries more"));
}

/// Sheets made of the right words in the wrong places. Whatever comes of them, it is an answer.
#[test]
fn no_sheet_out_of_a_hat_brings_the_game_down() {
    let mut dice = Rng::new(20);
    let (mut fits, mut not) = (0, 0);
    let words: Vec<&str> = WICK.lines().chain(WASHHOUSE.lines()).filter(|l| !l.starts_with('#')).flat_map(|l| l.split_whitespace()).chain(["-1", "0", "1e30", "NaN", "999999999999", "bear", "WAxe", "as", "cut", "bare", "both", "Core", "0,0,0", "399,399,399", "0.7", "1.3", "yes", "nothing"]).collect();
    for n in 0..120 {
        let (kind, from) = if n % 2 == 0 { ("creature", WICK) } else { ("room", WASHHOUSE) };
        let mut lines: Vec<String> = from.lines().filter(|l| !l.starts_with('#')).map(|l| l.into()).collect();
        for _ in 0..dice.int(1, 4) {
            let k = dice.int(0, lines.len() as i32 - 1) as usize;
            match dice.int(0, 3) {
                0 => { lines.remove(k); }
                1 => { let l = lines[k].clone(); let to = dice.int(0, lines.len() as i32 - 1) as usize; lines.insert(to, l); }
                _ => { let mut w: Vec<&str> = lines[k].split_whitespace().collect(); let i = dice.int(0, w.len() as i32 - 1) as usize; w[i] = dice.pick(&words); lines[k] = w.join(" "); }
            }
            if lines.is_empty() { break; }
        }
        let text = lines.join("\n");
        match std::panic::catch_unwind(|| answer(kind, &text)) { Ok(a) if a == "fits" => fits += 1, Ok(_) => not += 1, Err(_) => panic!("it fell over with:\n{text}") }
    }
    println!("{fits} fit, {not} do not");
    assert!(fits > 5 && not > 5);
}

fn frame(g: &mut Game) { g.frame(1. / 60., &Hands { input: Default::default(), look: (0., 0.), press: Press::default(), device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() }); }
/// From the shelf into the lab, and out again without a trace.
#[test]
fn a_guest_is_met_in_the_lab_and_nothing_of_it_counts() {
    unsafe { std::env::set_var("GEM_DUNGEON_ASIDE", env!("CARGO_BIN_EXE_gem_dungeon")); }
    let (d, town) = (Dir::new("guest"), Town::default());
    town.lay_out(vec![(1, d.item("a", &[("creature.txt", WICK.as_bytes())])), (2, d.item("b", &[("creature.txt", b"like Bonehand\nhp lots")])), (3, d.item("c", &[("room.txt", WASHHOUSE.as_bytes())]))]);
    let home = d.item("home", &[]);
    let mut g = Game::new(&gem_art::Atlas::load(), Store::Folder(home.clone()));
    g.record(true);
    let ann = town.person("Ann");
    let mut desk = Desk::new(Box::new(ann), "1");
    let mut turn = |g: &mut Game| { desk.frame(1. / 60., g); g.asks.clear(); };
    for _ in 0..12000 { frame(&mut g); turn(&mut g); if !g.ui.guests.is_empty() && g.ui.guests.iter().all(|g| g.taken != Taken::Trying) { break; } std::thread::sleep(std::time::Duration::from_millis(5)); }
    assert!(matches!(&g.ui.guests[..], [a, b, c] if a.taken == Taken::Yes && a.name == "a wick" && matches!(&b.taken, Taken::No(w) if w.contains("line 2")) && c.taken == Taken::Yes && c.room), "{:?}", g.ui.guests);
    let was: Vec<_> = ["records", "run", "above", "today"].map(|k| g.store().get(k)).to_vec();
    // One that was turned away does not come in by asking.
    g.act(Action::Visit(1));
    turn(&mut g);
    assert!(g.world.is_none());
    g.act(Action::Visit(0));
    turn(&mut g);
    assert!(g.world.as_ref().is_some_and(|w| w.mobs.iter().any(|m| m.kind == MobKind::Draft)));
    let mut asked = vec![];
    for _ in 0..600 { frame(&mut g); asked.append(&mut g.asks); }
    assert!(g.tape().is_none(), "a run with a stranger's file in it could be handed in");
    assert!(!asked.iter().any(|a| matches!(a, gem_dungeon::game::Ask::Score { .. } | gem_dungeon::game::Ask::Deed(_))));
    g.act(Action::Quit);
    assert_eq!(was, ["records", "run", "above", "today"].map(|k| g.store().get(k)).to_vec());
}
