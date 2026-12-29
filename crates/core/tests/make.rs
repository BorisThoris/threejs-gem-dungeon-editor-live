//! The command that sets up something new: that it names it in every place, twice over if need be, and spoils nothing.
//! That what it writes also compiles is tried by hand, in a copy: see `docs`. Here it is only text.

#[allow(dead_code)]
#[path = "../examples/make/edits.rs"]
mod edits;
use edits::{Src, names};
use gem_matter::{Stuff, laws::LATE};

/// How many a list says it has, and how many there are.
fn counted(t: &str, from: &str, each: &str) -> (usize, usize) {
    let i = t.find(from).unwrap() + from.len();
    let n = t[i..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap();
    let a = i + t[i..].find('=').unwrap();
    let e = a + ["];", "] }", "\n}"].iter().filter_map(|c| t[a..].find(c)).min().unwrap();
    (n, t[a..e].matches(each).count())
}
fn whole(t: &str) -> bool { t.matches(['{', '(', '[']).count() == t.matches(['}', ')', ']']).count() }

#[test]
fn a_new_creature_is_named_wherever_one_has_to_be() {
    let mut s = Src::here();
    s.creature("lamp_man", None).unwrap();
    s.creature("tin_man", Some("Golem")).unwrap();
    for (at, of) in [("crates/matter/src/lib.rs", "    LampMan\n    TinMan\n}"), ("crates/matter/src/sheet.rs", "LampMan \"lamp_man\"\n        TinMan \"tin_man\"\n    }"), ("crates/core/src/map.rs", "    LampMan,\n    TinMan,\n}"), ("crates/core/src/kept.rs", "    (MobKind::LampMan, Figure::LampMan),\n    (MobKind::TinMan, Figure::TinMan),\n]"), ("crates/core/src/tries.rs", "LampMan,\n    TinMan,\n] }")] {
        assert!(s.now[at].contains(of), "{at}: {:#?}", s.changed());
        assert!(whole(&s.now[at]) || !whole(&std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().join(at)).unwrap()), "{at}");
    }
    // Their places in the list are where the list has them.
    let n = gem_core::tries::MOBS.len();
    let t = &s.now["crates/core/src/tries.rs"];
    assert!(t.contains(&format!("LampMan => {n},")) && t.contains(&format!("TinMan => {},", n + 1)) && t.contains(&format!("[MobKind; {}]", n + 2)));
    // Each has a letter on the plan of a floor that nobody else has.
    let plan = &s.now["crates/core/examples/floors/plan.rs"];
    let mut letters: Vec<char> = plan.split("    mob(").skip(1).map(|r| r.split('\'').nth(1).unwrap().chars().next().unwrap()).collect();
    letters.sort();
    letters.dedup();
    assert!(plan.contains("    mob(LampMan, '") && plan.contains("    mob(TinMan, '") && letters.len() == n + 2, "{letters:?}");
    assert!(s.now["crates/core/tests/codex.rs"].contains("Wick Outfitter LampMan TinMan) {"));
    let sheet = &s.now["crates/matter/sheets/tin_man.txt"];
    assert!(sheet.contains("like Golem\nwho a tin man\n"), "{sheet}");
    for (name, like) in [("wick", None), ("lamp_man", None), ("Lamp", None), ("other", Some("Nobody"))] { assert!(s.creature(name, like).is_err(), "{name}"); }
}
#[test]
fn a_new_room_is_named_wherever_one_has_to_be() {
    let mut s = Src::here();
    s.room("bath_house", Some("washhouse")).unwrap();
    s.room("larder", None).unwrap();
    let t = &s.now["crates/core/src/made.rs"];
    let (says, has) = counted(t, "pub const ALL: [Made; ", "Made::");
    assert!(says == has && says == gem_core::made::Made::ALL.len() + 2, "{says} {has}");
    let (says, has) = counted(&s.now["crates/core/src/scene.rs"], "pub const ALL: [Place; ", "Place::");
    assert!(says == has, "{says} {has}");
    assert!(s.now["crates/core/src/plans.rs"].contains("(Made::BathHouse, \"bath_house\", include_str!(\"../rooms/bath_house.txt\")),\n    (Made::Larder,"));
    assert!(s.room("kitchen", None).is_err() && s.room("pantry", Some("kitchen")).is_err());
}
#[test]
fn a_new_stuff_does_what_the_one_it_is_like_does() {
    let mut s = Src::here();
    let done = s.stuff("sea_brine", "water").unwrap();
    assert!(done.0.contains("the laws say"), "{done:?}");
    let bank = &s.now["crates/matter/src/bank.rs"];
    let row = bank.lines().find(|l| l.trim().starts_with("Stuff::SeaBrine => const { &Row { name: \"sea brine\"")).expect("its row");
    assert!(row.contains("freezes: None") && row.contains("boils: Some(100.0)"), "{row}");
    // A remark that speaks of water is not the arm that does.
    assert!(s.now["crates/matter/src/damp.rs"].contains("            Stuff::Water | Stuff::SeaBrine | Stuff::Quicksilver"), "{:#?}", s.changed());
    // Nobody writes what it does: it is water by nature, and the laws ask that. Only what is kept from water is kept from it.
    let laws = &s.now["crates/matter/src/laws.rs"];
    assert!(bank.matches("SeaBrine").count() == 2 && !listed(laws, "OWN").contains("SeaBrine") && listed(laws, "LATE").contains("(Gold, SeaBrine), (Gem, SeaBrine)") && laws.matches("SeaBrine").count() == LATE.iter().filter(|m| m.0 == Stuff::Water || m.1 == Stuff::Water).count(), "{:#?}", s.changed());
    // Told of by name wherever the bank has a list without a rest to it, and called something else in the air.
    // Whatever answers for every stuff there is answers for this one, in whatever file it stands.
    assert!(s.now["crates/matter/src/breaks.rs"].contains("Stuff::Water | Stuff::SeaBrine | Stuff::Blood"));
    for f in ["crates/matter/src/goes.rs", "crates/matter/src/kin.rs", "crates/matter/tests/decided.rs"] { assert!(s.now[f].contains("Stuff::Water | Stuff::SeaBrine =>"), "{f}"); }
    // Behind all the others in the test of the codex, whichever there are by now.
    let names = |t: &str| { let t = &t[t.find("in all!(Stuff: ").unwrap() + 15..]; t[..t.find(") {").unwrap()].split(' ').map(String::from).collect::<Vec<_>>() };
    let (mut was, is) = (names(include_str!("codex.rs")), names(&s.now["crates/core/tests/codex.rs"]));
    was.push("SeaBrine".into());
    assert_eq!(is, was);
    assert!(bank.contains("name: \"sea brine fumes\"") && bank.matches("name: \"steam\"").count() == 1);
    assert!(s.stuff("water", "blood").is_err() && s.stuff("mud", "porridge").is_err());
}
/// Wood burns by its tinder, and has no meeting with fire though the laws would give it one. What is made like it has none either.
#[test]
fn a_new_stuff_is_kept_out_of_what_the_one_it_is_like_is_kept_out_of() {
    let mut s = Src::here();
    let done = s.stuff("bog_oak", "wood").unwrap();
    let laws = &s.now["crates/matter/src/laws.rs"];
    assert!(listed(laws, "LATE").contains("(BogOak, Ember), (BogOak, Slag),") && !listed(laws, "OWN").contains("BogOak") && whole(laws) && done.0.contains("but for 2 lines"), "{done:?} {:#?}", s.changed());
}
/// One of the two lists of what the game has otherwise than the laws.
fn listed<'a>(laws: &'a str, name: &str) -> &'a str { let t = &laws[laws.find(&format!("pub const {name}: ")).unwrap()..]; &t[..t.find("];").unwrap()] }
#[test]
fn a_line_of_the_lab_goes_into_the_bank() {
    let mut s = Src::here();
    s.bank("lab1 at=assay seed=5 you=1,1,1 row=iron,edge,9 meet=lamp_oil,iron,eat meet=water,ember,nothing meet=bile,iron,temper").unwrap_err();
    let mut s2 = Src::here();
    s2.bank("lab1 at=assay seed=5 you=1,1,1 row=iron,edge,9 meet=lamp_oil,iron,eat meet=water,ember,nothing").unwrap();
    let (bank, laws) = (&s2.now["crates/matter/src/bank.rs"], &s2.now["crates/matter/src/laws.rs"]);
    assert!(bank.contains("Stuff::Iron => const { &Row { name: \"iron\", edge: 9.0"));
    // The laws have iron go tough in oil, and water put out a fire.
    assert!(listed(laws, "OWN").contains("\n    (Oil, Iron, Meet::Eat),\n") && listed(laws, "LATE").contains("\n    (Water, Ember),\n") && whole(laws), "{:#?}", s2.changed());
    // Back to what the laws say, and no line is left of it.
    s2.bank("lab1 meet=lamp_oil,stone,eat meet=wood,ember,light").unwrap();
    let laws = &s2.now["crates/matter/src/laws.rs"];
    assert!(listed(laws, "OWN").contains("(Oil, Stone, Meet::Eat),") && !listed(laws, "LATE").contains("(Wood, Ember)") && !listed(laws, "OWN").contains("Wood") && listed(laws, "LATE").contains("(Cloth, Slag), (Wood, Slag),"), "{:#?}", s2.changed());
    assert!(s.bank("lab1 at=assay seed=5").is_err());
}
#[test]
fn names_are_said_and_written() { assert_eq!(names("sea_brine"), Ok(("SeaBrine".into(), "sea brine".into()))); assert!(names("Sea").is_err() && names("").is_err() && names("a b").is_err()); }
